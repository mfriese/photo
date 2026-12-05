//! Lifetime of an explicitly opened local app-import connection.
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Listening {
        address: SocketAddrV4,
        last_peer: Option<Ipv4Addr>,
    },
    Failed(String),
    Stopped,
}

pub enum Event {
    Listening(SocketAddrV4),
    Ping(Ipv4Addr),
}

pub trait ConnectionService: Send + Sync + 'static {
    fn serve(&self, stop: &AtomicBool, notify: &dyn Fn(Event)) -> Result<(), String>;
}

struct Worker {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

pub struct Session {
    status: Arc<Mutex<Status>>,
    worker: Option<Worker>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new(Status::Stopped)),
            worker: None,
        }
    }
}

impl Session {
    pub fn status(&mut self) -> Status {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.handle.is_finished())
            && let Some(worker) = self.worker.take()
            && worker.handle.join().is_err()
        {
            *self.status.lock().unwrap() =
                Status::Failed("Verbindungsdienst unerwartet beendet.".into());
        }
        self.status.lock().unwrap().clone()
    }

    pub fn start(&mut self, service: Arc<dyn ConnectionService>) {
        self.shutdown();
        *self.status.lock().unwrap() = Status::Starting;
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let status = self.status.clone();
        let result = std::thread::Builder::new()
            .name("app-import".into())
            .spawn(move || {
                let result = service.serve(&cancelled, &|event| {
                    let mut status = status.lock().unwrap();
                    match event {
                        Event::Listening(address) => {
                            *status = Status::Listening {
                                address,
                                last_peer: None,
                            }
                        }
                        Event::Ping(peer) => {
                            if let Status::Listening { last_peer, .. } = &mut *status {
                                *last_peer = Some(peer);
                            }
                        }
                    }
                });
                *status.lock().unwrap() = match result {
                    Ok(()) if cancelled.load(Ordering::Relaxed) => Status::Stopped,
                    Ok(()) => Status::Failed("Verbindungsdienst wurde unerwartet beendet.".into()),
                    Err(error) => Status::Failed(error),
                };
            });
        match result {
            Ok(handle) => self.worker = Some(Worker { stop, handle }),
            Err(error) => *self.status.lock().unwrap() = Status::Failed(error.to_string()),
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop.store(true, Ordering::Relaxed);
            let _ = worker.handle.join();
        }
        *self.status.lock().unwrap() = Status::Stopped;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    struct Service;
    impl ConnectionService for Service {
        fn serve(&self, stop: &AtomicBool, notify: &dyn Fn(Event)) -> Result<(), String> {
            notify(Event::Listening("192.168.1.10:1234".parse().unwrap()));
            notify(Event::Ping("192.168.1.15".parse().unwrap()));
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(())
        }
    }

    #[test]
    fn startup_failure_is_visible_and_retry_has_a_fresh_session() {
        struct Fails;
        impl ConnectionService for Fails {
            fn serve(&self, _: &AtomicBool, _: &dyn Fn(Event)) -> Result<(), String> {
                Err("WLAN unavailable".into())
            }
        }
        let mut session = Session::default();
        session.start(Arc::new(Fails));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(session.status(), Status::Failed(_)) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(session.status(), Status::Failed("WLAN unavailable".into()));
        session.start(Arc::new(Service));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(
            session.status(),
            Status::Listening {
                last_peer: Some(_),
                ..
            }
        ) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        session.shutdown();
    }

    #[test]
    fn session_starts_updates_and_joins_on_shutdown() {
        let mut session = Session::default();
        session.start(Arc::new(Service));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(
            session.status(),
            Status::Listening {
                last_peer: Some(_),
                ..
            }
        ) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        session.shutdown();
        assert_eq!(session.status(), Status::Stopped);
        assert!(session.worker.is_none());
        session.shutdown();
    }
}
pub mod publication;
pub mod receipts;
