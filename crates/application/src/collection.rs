//! Incremental read-only collection loading, one worker with user-selected priority.
use crate::{domain::Media, ports::MediaRepository};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};
const COLLECTION_BATCH_SIZE: usize = 128;
struct Request {
    repository: Arc<dyn MediaRepository>,
    root: PathBuf,
}
enum Event {
    Cached(Vec<Media>),
    CacheWarning(String),
    Index(Vec<String>),
    Started(String),
    Progress { inspected: usize },
    PublishingSnapshot,
    Batch(Vec<Media>, usize, usize),
    PartitionComplete(String),
    Failed(String),
    Complete,
}
#[derive(Default)]
struct Priority {
    next: Option<String>,
    current: Option<String>,
    completed: std::collections::BTreeSet<String>,
}
struct Active {
    root: PathBuf,
    receiver: mpsc::Receiver<Event>,
    cancel: Arc<AtomicBool>,
    scan_cancel: Arc<AtomicBool>,
    priority: Arc<Mutex<Priority>>,
}
pub struct Refresh {
    pub years: Vec<String>,
    pub items: Vec<Media>,
    pub removed: Vec<PathBuf>,
}
pub struct Collection {
    pub root: PathBuf,
    pub items: Vec<Media>,
    pub unreadable: usize,
    pub removed: Vec<PathBuf>,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct CollectionProgress {
    pub partitions_total: usize,
    pub partitions_completed: usize,
    pub current_partition: Option<String>,
    pub entries_inspected: usize,
    pub media_loaded: usize,
    pub publishing_snapshot: bool,
    pub publication_failed: bool,
    pub cached_snapshot: bool,
    pub cache_warning: Option<String>,
}
#[derive(Default)]
pub struct CollectionSession {
    active: Option<Active>,
    request: Option<Request>,
    years: Vec<String>,
    groups: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    unreadable: usize,
    progress: CollectionProgress,
    cached_paths: std::collections::BTreeSet<PathBuf>,
}
impl CollectionSession {
    pub fn progress(&self) -> &CollectionProgress {
        &self.progress
    }
    pub fn groups(
        &self,
    ) -> &std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        &self.groups
    }
    pub fn years(&self) -> &[String] {
        &self.years
    }
    pub fn partition_loaded(&self, year: &str) -> bool {
        self.active
            .as_ref()
            .is_none_or(|active| active.priority.lock().unwrap().completed.contains(year))
    }
    pub fn prioritize(&mut self, year: &str) {
        if !self.years.iter().any(|y| y == year) {
            return;
        }
        if let Some(active) = &self.active {
            let mut priority = active.priority.lock().unwrap();
            if priority.completed.contains(year)
                || (priority.current.as_deref() == Some(year)
                    && !active.scan_cancel.load(Ordering::Relaxed))
            {
                return;
            }
            priority.next = Some(year.into());
            active.scan_cancel.store(true, Ordering::Relaxed);
        }
    }
    pub fn request(&mut self, repository: Arc<dyn MediaRepository>, root: PathBuf) {
        if let Some(active) = &self.active {
            active.cancel.store(true, Ordering::Relaxed);
            active.scan_cancel.store(true, Ordering::Relaxed);
        }
        self.years.clear();
        self.groups.clear();
        self.unreadable = 0;
        self.progress = CollectionProgress::default();
        self.cached_paths.clear();
        self.request = Some(Request { repository, root });
        self.launch();
    }
    /// Stream a confirmed rotation snapshot without another filesystem scan.
    pub fn publish_refresh(&mut self, root: PathBuf, refresh: Refresh) {
        if self.is_loading() {
            return;
        }
        let (sender, receiver) = mpsc::sync_channel(2);
        let cancel = Arc::new(AtomicBool::new(false));
        self.groups.clear();
        self.years.clear();
        self.unreadable = 0;
        self.progress = CollectionProgress::default();
        self.cached_paths = refresh.removed.into_iter().collect();
        self.active = Some(Active {
            root,
            receiver,
            cancel: cancel.clone(),
            scan_cancel: Arc::default(),
            priority: Arc::default(),
        });
        std::thread::spawn(move || {
            let mut years = refresh.years;
            years.sort_unstable_by(|a, b| b.cmp(a));
            if sender.send(Event::Index(years)).is_err() {
                return;
            }
            let mut items = refresh.items.into_iter();
            loop {
                let batch: Vec<_> = items.by_ref().take(COLLECTION_BATCH_SIZE).collect();
                if batch.is_empty() || cancel.load(Ordering::Relaxed) {
                    break;
                }
                if sender.send(Event::Batch(batch, 0, 0)).is_err() {
                    return;
                }
            }
            let _ = sender.send(Event::Complete);
        });
    }
    fn launch(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some(request) = self.request.take() else {
            return;
        };
        let (sender, receiver) = mpsc::sync_channel(2);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let scan_cancel = Arc::new(AtomicBool::new(false));
        let scan_stop = scan_cancel.clone();
        let priority = Arc::new(Mutex::new(Priority::default()));
        let next = priority.clone();
        self.active = Some(Active {
            root: request.root.clone(),
            receiver,
            cancel,
            scan_cancel,
            priority,
        });
        std::thread::spawn(move || {
            let root = request.root;
            match request.repository.cached_media(&root) {
                Ok(Some(items)) if !items.is_empty() => {
                    for batch in items.chunks(COLLECTION_BATCH_SIZE) {
                        if stop.load(Ordering::Relaxed)
                            || sender.send(Event::Cached(batch.to_vec())).is_err()
                        {
                            return;
                        }
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    if sender.send(Event::CacheWarning(error)).is_err() {
                        return;
                    }
                }
            }
            let indexed = match request.repository.partitions(&root) {
                Ok(value) => value,
                Err(error) => {
                    let _ = sender.send(Event::Failed(error));
                    return;
                }
            };
            let Some(mut remaining) = indexed else {
                let (items, errors) = request.repository.scan_cancellable(&root, &scan_stop);
                if errors == 0 && !stop.load(Ordering::Relaxed) {
                    if sender.send(Event::PublishingSnapshot).is_err() {
                        return;
                    }
                    let paths = items
                        .iter()
                        .map(|item| item.path().to_owned())
                        .collect::<Vec<_>>();
                    if let Err(error) = request
                        .repository
                        .store_collection_inventory(&root, &paths, &stop)
                    {
                        let _ = sender.send(Event::CacheWarning(error));
                    }
                }
                let inspected = items.len();
                let _ = sender.send(Event::Batch(items, errors, inspected));
                let _ = sender.send(Event::Complete);
                return;
            };
            let mut inventory_paths = std::collections::BTreeSet::new();
            let mut scan_errors = 0;
            remaining.sort();
            remaining.dedup();
            remaining.reverse();
            if sender.send(Event::Index(remaining.clone())).is_err() {
                return;
            }
            remaining.push(String::new()); // Files directly in the library stay discoverable.
            while !remaining.is_empty() && !stop.load(Ordering::Relaxed) {
                let partition = {
                    let mut priority = next.lock().unwrap();
                    scan_stop.store(false, Ordering::Relaxed);
                    let index = priority
                        .next
                        .take()
                        .and_then(|name| remaining.iter().position(|p| *p == name))
                        .unwrap_or(0);
                    let partition = remaining.remove(index);
                    priority.current = Some(partition.clone());
                    partition
                };
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if sender.send(Event::Started(partition.clone())).is_err() {
                    return;
                }
                let partition_complete = request.repository.scan_partition_streaming(
                    &root,
                    &partition,
                    &scan_stop,
                    &mut |items, errors, inspected| {
                        if stop.load(Ordering::Relaxed) {
                            return false;
                        }
                        scan_errors += errors;
                        inventory_paths.extend(items.iter().map(|item| item.path().to_owned()));
                        let event = if items.is_empty() && errors == 0 {
                            Event::Progress { inspected }
                        } else {
                            Event::Batch(items, errors, inspected)
                        };
                        sender.send(event).is_ok()
                    },
                );
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                {
                    let mut priority = next.lock().unwrap();
                    priority.current = None;
                    if scan_stop.load(Ordering::Relaxed) || !partition_complete {
                        remaining.push(partition);
                        continue;
                    }
                    priority.completed.insert(partition.clone());
                }
                if sender.send(Event::PartitionComplete(partition)).is_err() {
                    return;
                }
            }
            if !stop.load(Ordering::Relaxed) && scan_errors == 0 {
                let paths = inventory_paths.into_iter().collect::<Vec<_>>();
                if sender.send(Event::PublishingSnapshot).is_err() {
                    return;
                }
                if let Err(error) = request
                    .repository
                    .store_collection_inventory(&root, &paths, &stop)
                    && sender.send(Event::CacheWarning(error)).is_err()
                {
                    return;
                }
            }
            let _ = sender.send(Event::Complete);
        });
    }
    pub fn is_loading(&self) -> bool {
        self.active.is_some()
    }
    pub fn poll(&mut self) -> Option<Result<Collection, String>> {
        let active = self.active.as_ref()?;
        let event = active.receiver.try_recv();
        if matches!(event, Err(mpsc::TryRecvError::Empty)) {
            return None;
        }
        if active.cancel.load(Ordering::Relaxed) {
            // Drain obsolete bounded events until the old worker has actually finished.
            if matches!(
                event,
                Ok(Event::Complete) | Err(mpsc::TryRecvError::Disconnected) | Ok(Event::Failed(_))
            ) {
                self.active.take();
                self.launch();
            }
            return None;
        }
        let root = active.root.clone();
        match event {
            Ok(Event::Cached(items)) => {
                self.progress.cached_snapshot = true;
                self.progress.media_loaded += items.len();
                for item in &items {
                    self.cached_paths.insert(item.path().to_owned());
                    let group = item.group();
                    let year = group
                        .split(std::path::MAIN_SEPARATOR)
                        .next()
                        .unwrap_or(group);
                    self.groups
                        .entry(year.into())
                        .or_default()
                        .insert(group.into());
                }
                Some(Ok(Collection {
                    root,
                    items,
                    unreadable: self.unreadable,
                    removed: Vec::new(),
                }))
            }
            Ok(Event::CacheWarning(error)) => {
                self.progress.publication_failed = self.progress.publishing_snapshot;
                self.progress.cache_warning = Some(error);
                None
            }
            Ok(Event::Index(years)) => {
                self.progress.partitions_total = years.len();
                for year in &years {
                    self.groups.entry(year.clone()).or_default();
                }
                self.years = years;
                None
            }
            Ok(Event::Started(partition)) => {
                self.progress.current_partition = (!partition.is_empty()).then_some(partition);
                self.progress.entries_inspected = 0;
                None
            }
            Ok(Event::Progress { inspected }) => {
                self.progress.entries_inspected = inspected;
                None
            }
            Ok(Event::PublishingSnapshot) => {
                self.progress.publishing_snapshot = true;
                None
            }
            Ok(Event::Batch(items, errors, inspected)) => {
                for item in &items {
                    if !self.cached_paths.remove(item.path()) {
                        self.progress.media_loaded += 1;
                    }
                }
                self.progress.entries_inspected = inspected;
                for item in &items {
                    let group = item.group();
                    let year = group
                        .split(std::path::MAIN_SEPARATOR)
                        .next()
                        .unwrap_or(group);
                    self.groups
                        .entry(year.into())
                        .or_default()
                        .insert(group.into());
                }
                self.unreadable += errors;
                Some(Ok(Collection {
                    root,
                    items,
                    unreadable: self.unreadable,
                    removed: Vec::new(),
                }))
            }
            Ok(Event::PartitionComplete(partition)) => {
                if !partition.is_empty() {
                    self.progress.partitions_completed += 1;
                }
                self.progress.current_partition = None;
                self.progress.entries_inspected = 0;
                None
            }
            Ok(Event::Complete) => {
                self.active.take();
                let removed = if self.unreadable == 0 {
                    std::mem::take(&mut self.cached_paths).into_iter().collect()
                } else {
                    Vec::new()
                };
                self.progress.media_loaded =
                    self.progress.media_loaded.saturating_sub(removed.len());
                Some(Ok(Collection {
                    root,
                    items: Vec::new(),
                    unreadable: self.unreadable,
                    removed,
                }))
            }
            Ok(Event::Failed(error)) => {
                self.active.take();
                Some(Err(error))
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.active.take();
                Some(Err(
                    "Sammlung konnte nicht geladen werden: Hintergrundauftrag unerwartet beendet"
                        .into(),
                ))
            }
            Err(mpsc::TryRecvError::Empty) => unreachable!(),
        }
    }
}
impl Drop for CollectionSession {
    fn drop(&mut self) {
        if let Some(active) = &self.active {
            active.cancel.store(true, Ordering::Relaxed);
            active.scan_cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::Path,
        sync::{Mutex, atomic::AtomicUsize},
        time::{Duration, Instant},
    };
    #[test]
    fn first_media_batch_is_available_before_a_partition_finishes() {
        struct Streaming {
            emitted_first: AtomicBool,
            release: AtomicBool,
        }
        impl MediaRepository for Streaming {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("partition streaming should be used")
            }
            fn partitions(&self, _: &Path) -> Result<Option<Vec<String>>, String> {
                Ok(Some(vec!["2026".into()]))
            }
            fn scan_partition_streaming(
                &self,
                root: &Path,
                year: &str,
                cancel: &AtomicBool,
                emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
            ) -> bool {
                if year.is_empty() {
                    return emit(Vec::new(), 0, 0);
                }
                let first =
                    Media::from_path(root.join(year).join("first.jpg"), "2026/01".into()).unwrap();
                if !emit(vec![first], 0, 1) {
                    return false;
                }
                self.emitted_first.store(true, Ordering::SeqCst);
                while !self.release.load(Ordering::SeqCst) && !cancel.load(Ordering::Relaxed) {
                    std::thread::yield_now();
                }
                if cancel.load(Ordering::Relaxed) {
                    return false;
                }
                let second =
                    Media::from_path(root.join(year).join("second.jpg"), "2026/01".into()).unwrap();
                emit(vec![second], 0, 2)
            }
        }

        let repository = Arc::new(Streaming {
            emitted_first: AtomicBool::new(false),
            release: AtomicBool::new(false),
        });
        let mut session = CollectionSession::default();
        session.request(repository.clone(), "library".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        let first_batch = loop {
            if let Some(result) = session.poll()
                && !result.as_ref().unwrap().items.is_empty()
            {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };

        assert_eq!(first_batch.items.len(), 1);
        assert!(session.is_loading());
        assert_eq!(session.progress().media_loaded, 1);
        assert!(repository.emitted_first.load(Ordering::SeqCst));

        repository.release.store(true, Ordering::SeqCst);
        let mut loaded = first_batch.items.len();
        while session.is_loading() {
            if let Some(result) = session.poll() {
                loaded += result.unwrap().items.len();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(loaded, 2);
        assert_eq!(session.progress().partitions_completed, 1);
    }

    #[test]
    fn cached_inventory_renders_first_and_scan_reconciles_stale_entries() {
        struct Cached {
            release_scan: AtomicBool,
        }
        impl MediaRepository for Cached {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("partition streaming should be used")
            }
            fn cached_media(&self, root: &Path) -> Result<Option<Vec<Media>>, String> {
                Ok(Some(vec![
                    Media::from_path(root.join("2025/stale.jpg"), "2025/01".into()).unwrap(),
                    Media::from_path(root.join("2026/known.jpg"), "2026/01".into()).unwrap(),
                ]))
            }
            fn partitions(&self, _: &Path) -> Result<Option<Vec<String>>, String> {
                Ok(Some(vec!["2025".into(), "2026".into()]))
            }
            fn scan_partition_streaming(
                &self,
                root: &Path,
                year: &str,
                cancel: &AtomicBool,
                emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
            ) -> bool {
                if year.is_empty() {
                    return emit(Vec::new(), 0, 0);
                }
                while !self.release_scan.load(Ordering::SeqCst) && !cancel.load(Ordering::Relaxed) {
                    std::thread::yield_now();
                }
                if cancel.load(Ordering::Relaxed) {
                    return false;
                }
                let items = if year == "2026" {
                    vec![
                        Media::from_path(root.join("2026/known.jpg"), "2026/01".into()).unwrap(),
                        Media::from_path(root.join("2026/new.jpg"), "2026/01".into()).unwrap(),
                    ]
                } else {
                    Vec::new()
                };
                emit(items, 0, 2)
            }
        }

        let repository = Arc::new(Cached {
            release_scan: AtomicBool::new(false),
        });
        let mut session = CollectionSession::default();
        session.request(repository.clone(), "library".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        let cached = loop {
            if let Some(result) = session.poll()
                && !result.as_ref().unwrap().items.is_empty()
            {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert!(session.is_loading());
        assert!(session.progress().cached_snapshot);
        assert_eq!(cached.items.len(), 2);

        repository.release_scan.store(true, Ordering::SeqCst);
        let mut confirmed = 0;
        let mut removed = Vec::new();
        while session.is_loading() {
            if let Some(result) = session.poll() {
                let collection = result.unwrap();
                confirmed += collection.items.len();
                removed.extend(collection.removed);
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(confirmed, 2);
        assert_eq!(removed, [PathBuf::from("library/2025/stale.jpg")]);
        assert_eq!(session.progress().media_loaded, 2);
    }

    #[test]
    fn cached_inventory_is_published_in_ui_sized_batches() {
        struct Cached {
            release_scan: AtomicBool,
        }
        impl MediaRepository for Cached {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("partition streaming should be used")
            }
            fn cached_media(&self, root: &Path) -> Result<Option<Vec<Media>>, String> {
                Ok(Some(
                    (0..300)
                        .map(|index| {
                            Media::from_path(
                                root.join(format!("2026/{index:04}.jpg")),
                                "2026/01".into(),
                            )
                            .unwrap()
                        })
                        .collect(),
                ))
            }
            fn partitions(&self, _: &Path) -> Result<Option<Vec<String>>, String> {
                Ok(Some(vec!["2026".into()]))
            }
            fn scan_partition_streaming(
                &self,
                _: &Path,
                _: &str,
                cancel: &AtomicBool,
                emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
            ) -> bool {
                while !self.release_scan.load(Ordering::SeqCst) && !cancel.load(Ordering::Relaxed) {
                    std::thread::yield_now();
                }
                !cancel.load(Ordering::Relaxed) && emit(Vec::new(), 0, 300)
            }
        }

        let repository = Arc::new(Cached {
            release_scan: AtomicBool::new(false),
        });
        let mut session = CollectionSession::default();
        session.request(repository.clone(), "library".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        let first = loop {
            if let Some(result) = session.poll()
                && !result.as_ref().unwrap().items.is_empty()
            {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };

        assert_eq!(first.items.len(), COLLECTION_BATCH_SIZE);
        assert!(session.is_loading());
        assert!(session.progress().cached_snapshot);
        assert_eq!(session.progress().media_loaded, COLLECTION_BATCH_SIZE);

        repository.release_scan.store(true, Ordering::SeqCst);
        let mut loaded = first.items.len();
        while session.is_loading() {
            if let Some(result) = session.poll() {
                loaded += result.unwrap().items.len();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(loaded, 300);
    }

    #[test]
    fn snapshot_publication_has_an_explicit_progress_phase() {
        struct SlowPublisher {
            writing: AtomicBool,
            release: AtomicBool,
        }
        impl MediaRepository for SlowPublisher {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("partition streaming should be used")
            }
            fn partitions(&self, _: &Path) -> Result<Option<Vec<String>>, String> {
                Ok(Some(vec!["2026".into()]))
            }
            fn scan_partition_streaming(
                &self,
                root: &Path,
                _: &str,
                _: &AtomicBool,
                emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
            ) -> bool {
                emit(
                    vec![Media::from_path(root.join("2026/photo.jpg"), "2026/01".into()).unwrap()],
                    0,
                    1,
                )
            }
            fn store_collection_inventory(
                &self,
                _: &Path,
                _: &[PathBuf],
                _: &AtomicBool,
            ) -> Result<(), String> {
                self.writing.store(true, Ordering::SeqCst);
                while !self.release.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                Ok(())
            }
        }

        let repository = Arc::new(SlowPublisher {
            writing: AtomicBool::new(false),
            release: AtomicBool::new(false),
        });
        let mut session = CollectionSession::default();
        session.request(repository.clone(), "library".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        while !session.progress().publishing_snapshot {
            session.poll();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(repository.writing.load(Ordering::SeqCst));
        assert!(session.is_loading());

        repository.release.store(true, Ordering::SeqCst);
        while session.is_loading() {
            session.poll();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    #[test]
    fn shallow_index_precedes_contents_and_selected_year_interrupts_background_scan() {
        struct Indexed {
            calls: Mutex<Vec<String>>,
            release: AtomicBool,
        }
        impl MediaRepository for Indexed {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("must use partitions")
            }
            fn partitions(&self, _: &Path) -> Result<Option<Vec<String>>, String> {
                Ok(Some(vec!["2023".into(), "2025".into(), "2024".into()]))
            }
            fn scan_partition(
                &self,
                root: &Path,
                year: &str,
                cancel: &AtomicBool,
            ) -> (Vec<Media>, usize) {
                self.calls.lock().unwrap().push(year.into());
                if year != "2023" {
                    while !self.release.load(Ordering::SeqCst) && !cancel.load(Ordering::Relaxed) {
                        std::thread::yield_now();
                    }
                }
                (
                    vec![
                        Media::from_path(root.join(year).join("a.jpg"), format!("{year}/01"))
                            .unwrap(),
                    ],
                    0,
                )
            }
        }
        let repository = Arc::new(Indexed {
            calls: Mutex::new(Vec::new()),
            release: AtomicBool::new(false),
        });
        let mut session = CollectionSession::default();
        session.request(repository.clone(), "library".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        while session.years().is_empty() || repository.calls.lock().unwrap().is_empty() {
            assert!(session.poll().is_none());
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(session.years(), ["2025", "2024", "2023"]);
        assert!(session.is_loading());
        session.prioritize("2023");
        let batch = loop {
            if let Some(result) = session.poll() {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(batch.items.len(), 1);
        assert_eq!(batch.items[0].group(), "2023/01");
        assert_eq!(&repository.calls.lock().unwrap()[..2], ["2025", "2023"]);
        // Completed years do not interrupt the next scan.
        session.prioritize("2023");
        repository.release.store(true, Ordering::SeqCst);
        let mut paths: Vec<_> = batch
            .items
            .into_iter()
            .map(|m| m.path().to_owned())
            .collect();
        while session.is_loading() {
            if let Some(result) = session.poll() {
                paths.extend(
                    result
                        .unwrap()
                        .items
                        .into_iter()
                        .map(|m| m.path().to_owned()),
                );
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(paths.len(), 4); // No partial results or repeated batches.
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), 4); // Three directories plus root files.
        assert_eq!(
            repository
                .calls
                .lock()
                .unwrap()
                .iter()
                .filter(|y| *y == "2023")
                .count(),
            1
        );
    }

    #[derive(Default)]
    struct Repository {
        calls: Mutex<Vec<PathBuf>>,
        release: AtomicBool,
        active: AtomicUsize,
        maximum: AtomicUsize,
    }
    impl MediaRepository for Repository {
        fn scan(&self, root: &Path) -> (Vec<Media>, usize) {
            let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.maximum.fetch_max(active, Ordering::SeqCst);
            self.calls.lock().unwrap().push(root.into());
            if root == Path::new("old") {
                while !self.release.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
            }
            self.active.fetch_sub(1, Ordering::SeqCst);
            (
                vec![Media::from_path(root.join("a.jpg"), "2023/01".into()).unwrap()],
                0,
            )
        }
    }
    #[test]
    fn rapid_switching_is_single_flight_and_only_latest_collection_is_published() {
        let repo = Arc::new(Repository::default());
        let mut session = CollectionSession::default();
        session.request(repo.clone(), "old".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        while repo.calls.lock().unwrap().is_empty() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        session.request(repo.clone(), "middle".into());
        session.request(repo.clone(), "new".into());
        assert!(session.poll().is_none());
        assert_eq!(repo.calls.lock().unwrap().len(), 1);
        repo.release.store(true, Ordering::SeqCst);
        let collection = loop {
            if let Some(result) = session.poll() {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(collection.root, PathBuf::from("new"));
        assert_eq!(collection.items[0].path(), Path::new("new/a.jpg"));
        assert_eq!(
            *repo.calls.lock().unwrap(),
            vec![PathBuf::from("old"), PathBuf::from("new")]
        );
        assert_eq!(repo.maximum.load(Ordering::SeqCst), 1);
        while session.is_loading() {
            session.poll();
            assert!(Instant::now() < deadline);
        }
    }
    #[test]
    fn worker_failure_is_terminal_and_a_later_request_recovers() {
        struct Broken;
        impl MediaRepository for Broken {
            fn scan(&self, _: &Path) -> (Vec<Media>, usize) {
                panic!("simulated repository failure")
            }
        }
        let mut session = CollectionSession::default();
        session.request(Arc::new(Broken), "bad".into());
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(result) = session.poll() {
                assert!(result.is_err());
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!session.is_loading());
        session.request(Arc::new(Repository::default()), "new".into());
        loop {
            if let Some(result) = session.poll() {
                assert_eq!(result.unwrap().root, PathBuf::from("new"));
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }
}

/// Incremental summary for an append-only loaded collection; reset when the library reloads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaCounts {
    pub total: usize,
    pub photos: usize,
    pub audios: usize,
    pub videos: usize,
}
impl MediaCounts {
    pub fn observe(&mut self, items: &[Media]) {
        if items.len() < self.total {
            *self = Self::default();
        }
        for media in &items[self.total..] {
            if media.is_photo() {
                self.photos += 1;
            } else if media.is_audio() {
                self.audios += 1;
            } else {
                self.videos += 1;
            }
        }
        self.total = items.len();
    }
}

#[cfg(test)]
mod count_tests {
    use super::*;
    #[test]
    fn counts_increment_without_recounting_and_reset_on_reload() {
        let mut counts = MediaCounts::default();
        let mut items = vec![Media::from_path("a.jpg".into(), "2023/01".into()).unwrap()];
        counts.observe(&items);
        counts.observe(&items);
        assert_eq!(counts.photos, 1);
        items.push(
            Media::from_library_path("comment_20230101_120000.mp4".into(), "2023/audio".into())
                .unwrap(),
        );
        items.push(Media::from_path("a.mp4".into(), "2023/01".into()).unwrap());
        counts.observe(&items);
        assert_eq!(
            counts,
            MediaCounts {
                total: 3,
                photos: 1,
                audios: 1,
                videos: 1
            }
        );
        counts.observe(&[]);
        assert_eq!(counts, MediaCounts::default());
    }
}
