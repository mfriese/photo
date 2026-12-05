//! Local WLAN TLS listener; the REST adapter owns staged upload handling.
use axum::{
    extract::connect_info::Connected,
    serve::{IncomingStream, Listener},
};
use photosuite_application::app_import::{ConnectionService, Event};
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

#[cfg(test)]
use axum::{
    Router,
    extract::{ConnectInfo, State},
    http::header,
    routing::get,
};
#[cfg(test)]
pub const PING_PATH: &str = "/api/v1/ping";
const POLL_INTERVAL: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Interface {
    address: Ipv4Addr,
    mask: u32,
    index: u32,
}

impl Interface {
    fn contains(self, peer: Ipv4Addr) -> bool {
        self.mask != 0
            && (u32::from(peer) & self.mask) == (u32::from(self.address) & self.mask)
            && !peer.is_unspecified()
            && !peer.is_multicast()
    }
}

#[cfg(target_os = "macos")]
fn wifi() -> Result<Interface, String> {
    unsafe extern "C" {
        fn photosuite_wifi_ipv4(address: *mut u32, mask: *mut u32, index: *mut u32) -> i32;
    }
    let (mut address, mut mask, mut index) = (0, 0, 0);
    if unsafe { photosuite_wifi_ipv4(&mut address, &mut mask, &mut index) } != 0
        || mask == 0
        || index == 0
        || (!mask & (!mask).wrapping_add(1)) != 0
    {
        return Err("Keine aktive WLAN-Verbindung mit lokaler IPv4-Adresse gefunden.".into());
    }
    Ok(Interface {
        address: address.into(),
        mask,
        index,
    })
}

#[cfg(not(target_os = "macos"))]
fn wifi() -> Result<Interface, String> {
    Err("App Import ist derzeit nur unter macOS verfügbar.".into())
}

#[cfg(target_os = "macos")]
fn bind_interface(listener: &TcpListener, interface: Interface) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let index = interface.index;
    let result = unsafe {
        libc::setsockopt(
            listener.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_BOUND_IF,
            (&index as *const u32).cast(),
            std::mem::size_of_val(&index) as libc::socklen_t,
        )
    };
    if result != 0 {
        return Err(format!(
            "WLAN-Schnittstelle konnte nicht gebunden werden: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn bind_interface(_: &TcpListener, _: Interface) -> Result<(), String> {
    Err("WLAN-Schnittstelle nicht verfügbar".into())
}

pub struct WlanServer(pub Arc<crate::app_import_upload::ImportService>);

impl ConnectionService for WlanServer {
    fn serve(&self, stop: &AtomicBool, notify: &dyn Fn(Event)) -> Result<(), String> {
        let interface = wifi()?;
        let listener = TcpListener::bind(SocketAddrV4::new(interface.address, 0))
            .map_err(|error| format!("App Import konnte nicht gestartet werden: {error}"))?;
        bind_interface(&listener, interface)?;
        let mut last_check = Instant::now();
        run_secure(listener, interface, stop, notify, self.0.clone(), || {
            if last_check.elapsed() >= Duration::from_secs(1) {
                last_check = Instant::now();
                if wifi()? != interface {
                    return Err("WLAN-Verbindung wurde geändert. App Import erneut starten.".into());
                }
            }
            Ok(())
        })
    }
}

/// Filter peers before handing sockets to the HTTP server.
#[cfg(test)]
struct LocalListener {
    listener: tokio::net::TcpListener,
    interface: Interface,
}

#[cfg(test)]
impl Listener for LocalListener {
    type Io = tokio::net::TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (stream, address) = Listener::accept(&mut self.listener).await;
            if matches!(address, SocketAddr::V4(peer) if self.interface.contains(*peer.ip())) {
                return (stream, address);
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

#[derive(Clone)]
pub(crate) struct Peer(pub SocketAddr);

#[cfg(test)]
impl Connected<IncomingStream<'_, LocalListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, LocalListener>) -> Self {
        Self(*stream.remote_addr())
    }
}

#[cfg(test)]
async fn ping(
    ConnectInfo(peer): ConnectInfo<Peer>,
    State(last_peer): State<Arc<AtomicU32>>,
) -> ([(header::HeaderName, &'static str); 2], &'static str) {
    if let SocketAddr::V4(peer) = peer.0 {
        last_peer.store(u32::from(*peer.ip()), Ordering::Relaxed);
    }
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::CONNECTION, "close"),
        ],
        "pong",
    )
}

#[cfg(test)]
fn run(
    listener: TcpListener,
    interface: Interface,
    stop: &AtomicBool,
    notify: &dyn Fn(Event),
    mut check_interface: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let SocketAddr::V4(address) = listener.local_addr().map_err(|e| e.to_string())? else {
        return Err("IPv4-Adresse benötigt".into());
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async {
        let listener = LocalListener {
            listener: tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?,
            interface,
        };
        let last_peer = Arc::new(AtomicU32::new(0));
        let router = Router::new().route(PING_PATH, get(ping)).with_state(last_peer.clone());
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        notify(Event::Listening(address));
        let monitor = async {
            let mut reported_peer = 0;
            loop {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                check_interface()?;
                let peer = last_peer.load(Ordering::Relaxed);
                if peer != 0 && peer != reported_peer {
                    reported_peer = peer;
                    notify(Event::Ping(peer.into()));
                }
                tokio::time::sleep(POLL_INTERVAL).await;
            }
        };

        // Dropping the dedicated runtime closes all accepted sockets as well as
        // the listener, including connections whose headers are incomplete.
        tokio::select! {
            result = async { axum::serve(listener, router.into_make_service_with_connect_info::<Peer>()).await } => {
                result.map_err(|error| format!("Verbindungsdienst: {error}"))
            },
            result = monitor => result,
        }
    })
}

struct SecureListener {
    listener: tokio::net::TcpListener,
    interface: Interface,
    tls: tokio_rustls::TlsAcceptor,
}
impl Listener for SecureListener {
    type Io = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;
    type Addr = SocketAddr;
    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (stream, address) = Listener::accept(&mut self.listener).await;
            if !matches!(address, SocketAddr::V4(peer) if self.interface.contains(*peer.ip())) {
                continue;
            }
            if let Ok(Ok(stream)) =
                tokio::time::timeout(Duration::from_secs(3), self.tls.accept(stream)).await
            {
                return (stream, address);
            }
        }
    }
    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}
impl Connected<IncomingStream<'_, SecureListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, SecureListener>) -> Self {
        Self(*stream.remote_addr())
    }
}
struct PairingMaterial {
    config: tokio_rustls::rustls::ServerConfig,
    token: String,
    qr: String,
    #[cfg(test)]
    certificate: tokio_rustls::rustls::pki_types::CertificateDer<'static>,
}
fn pairing_material(address: SocketAddrV4) -> Result<PairingMaterial, String> {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    use tokio_rustls::rustls::{
        ServerConfig,
        pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    };
    let rcgen::CertifiedKey { cert, signing_key } =
        rcgen::generate_simple_self_signed(vec![address.ip().to_string()])
            .map_err(|_| "TLS-Zertifikat konnte nicht erzeugt werden")?;
    let fingerprint = format!("{:x}", Sha256::digest(cert.der().as_ref()));
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(signing_key.serialize_der())),
        )
        .map_err(|_| "TLS konnte nicht eingerichtet werden")?;
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|_| "Sitzungsschlüssel konnte nicht erzeugt werden")?;
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
    let qr = serde_json::json!({"protocol":"photosuite-app-import","version":1,"base_url":format!("https://{address}"),"certificate_sha256":fingerprint,"session_token":token}).to_string();
    Ok(PairingMaterial {
        config,
        token,
        qr,
        #[cfg(test)]
        certificate: cert.der().clone(),
    })
}
fn run_secure(
    listener: TcpListener,
    interface: Interface,
    stop: &AtomicBool,
    notify: &dyn Fn(Event),
    service: Arc<crate::app_import_upload::ImportService>,
    mut check_interface: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let SocketAddr::V4(address) = listener.local_addr().map_err(|e| e.to_string())? else {
        return Err("IPv4 benötigt".into());
    };
    let PairingMaterial {
        config, token, qr, ..
    } = pairing_material(address)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let service_for_run = service.clone();
    let cancel_for_run = cancel.clone();
    let result = runtime.block_on(async {
        let listener = SecureListener { listener: tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?, interface, tls: tokio_rustls::TlsAcceptor::from(Arc::new(config)) };
        let peer = Arc::new(AtomicU32::new(0));
        let router = crate::app_import_upload::router(crate::app_import_upload::ApiState::new(service_for_run.clone(), token, peer.clone(), cancel_for_run.clone()));
        if stop.load(Ordering::Relaxed) { return Ok(()); }
        *service_for_run.pairing.lock().map_err(|_| "Kopplung nicht verfügbar")? = Some(qr);
        notify(Event::Listening(address));
        let monitor = async {
            let mut reported = 0;
            loop {
                if stop.load(Ordering::Relaxed) { return Ok(()); }
                check_interface()?;
                let current = peer.load(Ordering::Relaxed);
                if current != 0 && current != reported { reported = current; notify(Event::Ping(current.into())); }
                tokio::time::sleep(POLL_INTERVAL).await;
            }
        };
        tokio::select! {
            result = async { axum::serve(listener, router.into_make_service_with_connect_info::<Peer>()).await } => result.map_err(|_| "Verbindungsdienst beendet".into()),
            result = monitor => result,
        }
    });
    cancel.store(true, Ordering::Relaxed);
    drop(runtime);
    if let Ok(mut pairing) = service.pairing.lock() {
        *pairing = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpStream,
    };

    #[tokio::test]
    async fn tls_pairing_contains_the_actual_certificate_fingerprint_and_accepts_pinned_client() {
        use sha2::{Digest, Sha256};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio_rustls::rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let SocketAddr::V4(address) = listener.local_addr().unwrap() else {
            panic!("IPv4")
        };
        let material = pairing_material(address).unwrap();
        let qr: serde_json::Value = serde_json::from_str(&material.qr).unwrap();
        assert_eq!(
            qr["certificate_sha256"],
            format!("{:x}", Sha256::digest(material.certificate.as_ref()))
        );
        assert_eq!(qr["base_url"], format!("https://{address}"));
        assert_eq!(qr["session_token"], material.token);
        assert_ne!(pairing_material(address).unwrap().token, material.token);
        let mut roots = RootCertStore::empty();
        roots.add(material.certificate).unwrap();
        let client = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let secure = SecureListener {
            listener,
            interface: Interface {
                address: *address.ip(),
                mask: 0xff000000,
                index: 1,
            },
            tls: tokio_rustls::TlsAcceptor::from(Arc::new(material.config)),
        };
        let server = tokio::spawn(async move {
            axum::serve(
                secure,
                Router::new().route("/ping", get(|| async { "pong" })),
            )
            .await
            .unwrap();
        });
        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let mut stream = tokio_rustls::TlsConnector::from(Arc::new(client))
            .connect(
                ServerName::IpAddress(std::net::IpAddr::V4(*address.ip()).into()),
                stream,
            )
            .await
            .unwrap();
        stream
            .write_all(b"GET /ping HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut response))
            .await
            .unwrap()
            .unwrap();
        let response = String::from_utf8(response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.contains("pong"), "{response}");
        server.abort();
    }

    #[test]
    fn local_subnet_excludes_other_networks() {
        let interface = Interface {
            address: Ipv4Addr::new(192, 168, 178, 42),
            mask: 0xffffff00,
            index: 1,
        };
        assert!(interface.contains(Ipv4Addr::new(192, 168, 178, 80)));
        assert!(!interface.contains(Ipv4Addr::new(192, 168, 179, 80)));
        assert!(!interface.contains(Ipv4Addr::new(8, 8, 8, 8)));
    }

    #[test]
    fn listener_rejects_peer_outside_configured_subnet() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            run(
                listener,
                Interface {
                    address: Ipv4Addr::new(192, 168, 1, 1),
                    mask: 0xffffff00,
                    index: 0,
                },
                &cancelled,
                &|event| {
                    let _ = sender.send(event);
                },
                || Ok(()),
            )
            .unwrap();
        });
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
            Event::Listening(_)
        ));
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let _ = stream.write_all(b"GET /api/v1/ping HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        assert!(reply.is_empty());
        assert!(receiver.try_recv().is_err());
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
    }

    #[test]
    fn real_loopback_ping_and_shutdown_with_incomplete_request() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            run(
                listener,
                Interface {
                    address: Ipv4Addr::LOCALHOST,
                    mask: u32::MAX,
                    index: 0,
                },
                &signal,
                &|event| {
                    let _ = sender.send(event);
                },
                || Ok(()),
            )
            .unwrap();
        });
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
            Event::Listening(_)
        ));
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(b"GET /api/v1/ping HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(reply.ends_with("\r\n\r\npong"));
        for (request, expected) in [
            ("POST /api/v1/ping HTTP/1.1", "405"),
            ("GET /api/v1/other HTTP/1.1", "404"),
        ] {
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            write!(
                stream,
                "{request}\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            assert!(reply.starts_with(&format!("HTTP/1.1 {expected}")));
        }

        assert!(
            matches!(receiver.recv_timeout(Duration::from_secs(2)).unwrap(), Event::Ping(peer) if peer == Ipv4Addr::LOCALHOST)
        );
        let mut incomplete = TcpStream::connect(address).unwrap();
        incomplete.write_all(b"GET /api/v1/ping").unwrap();
        let started = Instant::now();
        stop.store(true, Ordering::Relaxed);
        worker.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(TcpStream::connect_timeout(&address, Duration::from_millis(100)).is_err());
    }
}
