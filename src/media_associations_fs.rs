//! Stage derived associations in bounded transactions, then publish the complete projection.
use crate::{
    domain::tags::LibraryFile,
    library_db::{self, Database, Section, invalid},
    media_records_fs::{self as records, Record},
};
use photosuite_application::{
    audio_library::{Progress, ProgressPhase},
    work_priority::WorkPriority,
};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

const BATCH_SIZE: usize = 128;

fn stamp(path: &Path) -> Result<String, String> {
    let m = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err(format!("Keine reguläre Medien-YAML: {}", path.display()));
    }
    let time = m.modified().map_err(|e| e.to_string())?;
    Ok(format!("{}:{time:?}", m.len()))
}

fn sources(
    root: &Path,
    stop: &AtomicBool,
    priority: &WorkPriority,
) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    records::visit_paths(root, stop, priority, |path| {
        let relative =
            path.strip_prefix(root).ok().and_then(Path::to_str).ok_or(
                "Medien-YAML liegt außerhalb der Bibliothek oder hat einen ungültigen Pfad",
            )?;
        files.insert(relative.to_owned(), stamp(path)?);
        Ok(())
    })?;
    Ok(files)
}

#[derive(serde::Serialize)]
struct Projection {
    tags: std::collections::BTreeSet<String>,
    comments: BTreeMap<String, String>,
    date: Option<String>,
}

fn projection(record: Record) -> Result<String, String> {
    let date = record
        .corrected_date()?
        .map(|d| d.exif_value().replacen(':', "-", 2));
    serde_json::to_string(&Projection {
        tags: record.tags.unwrap_or_default(),
        comments: record.comments,
        date,
    })
    .map_err(|error| error.to_string())
}

struct Source {
    path: String,
    stamp: String,
    owner: String,
    projection: String,
}

fn index_revision(tx: &rusqlite::Connection) -> rusqlite::Result<(String, i64)> {
    tx.query_row(
        "SELECT instance, change_sequence FROM index_state WHERE id=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// Only the completed snapshot becomes visible to tag, comment and date readers.
pub(crate) fn refresh(
    database: &Database,
    priority: &WorkPriority,
    root: &Path,
    force: bool,
    stop: &AtomicBool,
    progress: &dyn Fn(Progress),
) -> Result<(), String> {
    let _operation = crate::diagnostics::operation(root, "media_associations.reconcile");
    progress(Progress {
        phase: ProgressPhase::ReadingInventory,
        ..Default::default()
    });
    let inventory = database
        .collection_inventory(root)?
        .ok_or("Bestätigter Medienbestand fehlt")?;
    let total = inventory.len();
    let report = |checked, phase| {
        progress(Progress {
            checked,
            total,
            current: None,
            phase,
        })
    };
    report(0, ProgressPhase::ListingMetadata);
    let (base, saved, complete) = database.read(root, |tx| {
        let mut query = tx.prepare("SELECT path,stamp FROM media_association_stage")?;
        let saved = query
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
        let complete = tx.query_row(
            "SELECT tags_revision > 0 AND comments_revision > 0
             AND EXISTS (SELECT 1 FROM sqlite_schema WHERE name='capture_date_overrides')
             FROM index_state WHERE id=1",
            [],
            |row| row.get::<_, bool>(0),
        )?;
        Ok((index_revision(tx)?, saved, complete))
    })?;
    if complete && !force {
        use photosuite_application::runtime::{MaintenanceRunState, MaintenanceTask};
        // An interrupted daily refresh resumes in the rotation after startup.
        let daily_resume = !saved.is_empty()
            && crate::runtime_state_fs::read(root).is_ok_and(|(state, _)| {
                state.maintenance.last_step == Some(MaintenanceTask::MediaAssociations)
                    && state.maintenance.state == Some(MaintenanceRunState::Running)
            });
        if saved.is_empty() || daily_resume {
            report(total, ProgressPhase::Work);
            return Ok(());
        }
    }

    let files = sources(root, stop, priority)?;
    // A medium without a sidecar is already fully checked. In a basename collision,
    // a medium becomes done only once both of its possible sidecars were checked.
    let mut waiting = vec![0_u8; total];
    let mut dependent: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, relative) in inventory.into_iter().enumerate() {
        if stop.load(Relaxed) {
            return Err("Medienzuordnungen unterbrochen".into());
        }
        let file = LibraryFile::new(relative)?;
        for path in [file.metadata_path()?, file.metadata_collision_path()?] {
            if files.contains_key(&path) {
                waiting[index] += 1;
                dependent.entry(path).or_default().push(index);
            }
        }
    }
    let mut checked = waiting.iter().filter(|&&count| count == 0).count();
    let mut done = checked;
    let mut mark = |path: &str| {
        if let Some(media) = dependent.remove(path) {
            for index in media {
                waiting[index] -= 1;
                checked += usize::from(waiting[index] == 0);
            }
        }
        checked
    };
    for (path, fingerprint) in &files {
        if saved.get(path) == Some(fingerprint) {
            done = mark(path);
        }
    }
    report(done, ProgressPhase::CheckingMetadata);

    crate::diagnostics::event(
        root,
        format!(
            "media_associations.begin media={total} sidecars={} checkpoints={}",
            files.len(),
            saved.len()
        ),
    );
    let mut staged = Vec::new();
    for (path, fingerprint) in &files {
        if !priority.wait_background(stop) {
            return Err("Medienzuordnungen unterbrochen".into());
        }
        if saved.get(path) == Some(fingerprint) {
            continue;
        }
        let full = root.join(path);
        let bytes = records::read(&full)?.ok_or("Medien-YAML während der Zuordnung entfernt")?;
        let record = records::parse(&bytes)?;
        let file = LibraryFile::new(record.file.clone())?;
        if records::path(root, &file, false)? != full {
            return Err(format!("Medien-YAML liegt am falschen Ort: {path}"));
        }
        staged.push(Source {
            owner: file.as_str().into(),
            path: path.clone(),
            stamp: fingerprint.clone(),
            projection: projection(record)?,
        });
        if staged.len() == BATCH_SIZE {
            save_batch(database, root, &staged, stop)?;
            for row in staged.drain(..) {
                done = mark(&row.path);
            }
            report(done, ProgressPhase::CheckingMetadata);
        }
    }
    if !staged.is_empty() {
        save_batch(database, root, &staged, stop)?;
        for row in staged.drain(..) {
            done = mark(&row.path);
        }
        report(done, ProgressPhase::CheckingMetadata);
    }

    // The active index stays intact if any source was added, removed or changed during the scan.
    report(done, ProgressPhase::VerifyingSources);
    if sources(root, stop, priority)? != files || stop.load(Relaxed) {
        return Err("Medien-YAML während der Zuordnung geändert; erneut versuchen".into());
    }
    report(done, ProgressPhase::SavingIndex);
    database.transaction(root, |tx| {
        if index_revision(tx)? != base || stop.load(Relaxed) {
            return Err(invalid("Bibliotheksindex während der Zuordnung geändert; erneut versuchen"));
        }
        tx.execute_batch("CREATE TEMP TABLE current_association_paths(path TEXT PRIMARY KEY) WITHOUT ROWID;")?;
        {
            let mut insert = tx.prepare("INSERT INTO current_association_paths VALUES(?1)")?;
            for path in files.keys() {
                insert.execute([path])?;
            }
        }
        tx.execute("DELETE FROM media_association_stage WHERE path NOT IN (SELECT path FROM current_association_paths)", [])?;
        publish(tx, stop)
    })?;
    crate::diagnostics::event(root, format!("media_associations.complete media={total}"));
    Ok(())
}

fn save_batch(
    database: &Database,
    root: &Path,
    rows: &[Source],
    stop: &AtomicBool,
) -> Result<(), String> {
    database.transaction(root, |tx| {
        if stop.load(Relaxed) {
            return Err(invalid("Medienzuordnungen unterbrochen"));
        }
        let mut upsert = tx.prepare(
            "INSERT INTO media_association_stage VALUES(?1,?2,?3,?4)
             ON CONFLICT(path) DO UPDATE SET stamp=excluded.stamp, owner=excluded.owner, projection=excluded.projection"
        )?;
        for row in rows {
            upsert.execute((&row.path, &row.stamp, &row.owner, &row.projection))?;
        }
        Ok(())
    })
}

fn publish(tx: &rusqlite::Transaction<'_>, stop: &AtomicBool) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS capture_date_overrides(media_path TEXT PRIMARY KEY REFERENCES media(path) ON DELETE CASCADE) STRICT;"
    )?;
    {
        let mut query = tx.prepare(
            "SELECT owner FROM media_association_stage
             UNION SELECT c.value FROM media_association_stage s, json_each(s.projection, '$.comments') c"
        )?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            if stop.load(Relaxed) {
                return Err(invalid("Medienzuordnungen unterbrochen"));
            }
            library_db::media(tx, &LibraryFile::new(row.get(0)?).map_err(invalid)?)?;
        }
    }
    let duplicate: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM media_association_stage GROUP BY owner HAVING count(*) > 1)",
        [],
        |row| row.get(0),
    )?;
    if duplicate {
        return Err(invalid("Mehrere Medien-YAMLs beanspruchen dasselbe Medium"));
    }
    tx.execute_batch(
        "UPDATE media AS m SET metadata_path=s.path
         FROM media_association_stage s WHERE s.owner=m.path;
         DELETE FROM media_tags;
         INSERT INTO media_tags
         SELECT s.owner,t.value FROM media_association_stage s, json_each(s.projection, '$.tags') t;
         DELETE FROM audio_comments;
         INSERT INTO audio_comments
         SELECT c.key,s.owner,c.value FROM media_association_stage s, json_each(s.projection, '$.comments') c;
         DELETE FROM capture_date_overrides;
         INSERT INTO capture_date_overrides
         SELECT owner FROM media_association_stage WHERE json_type(projection, '$.date')='text';
         UPDATE media SET reference_at=recorded_at WHERE reference_at IS NOT recorded_at;
         UPDATE media AS m SET reference_at=json_extract(s.projection, '$.date')
         FROM media_association_stage s
         WHERE s.owner=m.path AND json_type(s.projection, '$.date')='text';
         UPDATE media AS m SET reference_at=(SELECT p.reference_at FROM audio_comments c JOIN media p ON p.path=c.photo_path WHERE c.audio_path=m.path)
         WHERE m.path IN (SELECT audio_path FROM audio_comments);
         DELETE FROM media_association_stage;"
    )?;
    let years_exist: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='audio_year_blocks')",
        [],
        |row| row.get(0),
    )?;
    if years_exist {
        tx.execute("DELETE FROM audio_year_blocks", [])?;
    }
    for section in [Section::Tags, Section::Comments] {
        let revision = library_db::revision(tx, section)?;
        library_db::publish(tx, section, revision.as_deref())?;
    }
    if stop.load(Relaxed) {
        return Err(invalid("Medienzuordnungen unterbrochen"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn cancellation_keeps_committed_batches_and_resume_rechecks_changed_sources() {
        let library = tempfile::tempdir().unwrap();
        let root = library.path();
        let db = Database;
        let priority = WorkPriority::default();
        let stop = AtomicBool::new(false);
        let mut inventory = Vec::new();
        for i in 0..=BATCH_SIZE {
            let file = LibraryFile::new(format!("2024/01/photo-{i:04}.jpg")).unwrap();
            let relative = file.metadata_path().unwrap();
            let destination = root.join(&relative);
            std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
            std::fs::write(
                &destination,
                format!("version: 3\nfile: {}\ntags: [initial]\n", file.as_str()),
            )
            .unwrap();
            inventory.push(file.as_str().to_owned());
        }
        let no_metadata = "2024/01/standalone.jpg";
        inventory.push(no_metadata.into());
        db.replace_collection_inventory(root, &inventory, &stop)
            .unwrap();

        // Simulate an existing complete live projection.
        db.transaction(root, |tx| {
            let file = LibraryFile::new(inventory[0].clone()).unwrap();
            library_db::media(tx, &file)?;
            tx.execute(
                "INSERT INTO media_tags VALUES(?1,'old-index')",
                [file.as_str()],
            )?;
            Ok(())
        })
        .unwrap();
        let progress = RefCell::new(Vec::new());
        assert!(
            refresh(&db, &priority, root, true, &stop, &|update| {
                if matches!(
                    update.phase,
                    ProgressPhase::ListingMetadata | ProgressPhase::CheckingMetadata
                ) {
                    progress.borrow_mut().push((update.checked, update.total));
                }
                if update.checked == BATCH_SIZE + 1 {
                    stop.store(true, Relaxed);
                }
            })
            .is_err()
        );
        assert!(
            progress
                .borrow()
                .contains(&(BATCH_SIZE + 1, inventory.len()))
        );
        db.read(root, |tx| {
            let staged: usize =
                tx.query_row("SELECT count(*) FROM media_association_stage", [], |row| {
                    row.get(0)
                })?;
            let old: String =
                tx.query_row("SELECT tag_name FROM media_tags", [], |row| row.get(0))?;
            assert_eq!(staged, BATCH_SIZE);
            assert_eq!(old, "old-index");
            Ok(())
        })
        .unwrap();

        let changed = LibraryFile::new(inventory[0].clone()).unwrap();
        let path = root.join(changed.metadata_path().unwrap());
        std::fs::write(
            &path,
            format!(
                "version: 3\nfile: {}\ntags: [edited-after-cancel]\n",
                changed.as_str()
            ),
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        stop.store(false, Relaxed);
        progress.borrow_mut().clear();
        // Non-forced startup also resumes a cancelled manual or daily refresh.
        refresh(&db, &priority, root, false, &stop, &|update| {
            if matches!(
                update.phase,
                ProgressPhase::ListingMetadata | ProgressPhase::CheckingMetadata
            ) {
                progress.borrow_mut().push((update.checked, update.total));
            }
        })
        .unwrap();
        assert_eq!(
            &*progress.borrow(),
            &[
                (0, inventory.len()),
                (BATCH_SIZE, inventory.len()),
                (inventory.len(), inventory.len())
            ]
        );
        db.read(root, |tx| {
            let tags: usize =
                tx.query_row("SELECT count(*) FROM media_tags", [], |row| row.get(0))?;
            let edited: String = tx.query_row(
                "SELECT tag_name FROM media_tags WHERE media_path=?1",
                [changed.as_str()],
                |row| row.get(0),
            )?;
            let staged: usize =
                tx.query_row("SELECT count(*) FROM media_association_stage", [], |row| {
                    row.get(0)
                })?;
            assert_eq!(tags, BATCH_SIZE + 1);
            assert_eq!(edited, "edited-after-cancel");
            assert_eq!(staged, 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
