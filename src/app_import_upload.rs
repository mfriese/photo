//! Authenticated REST adapter. Only validated staged recordings reach Application.
use crate::app_import_receipts::FileReceipts;
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Multipart, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use photosuite_application::{
    app_import::{
        publication::{Outcome, Publisher, StagedRecording},
        receipts::ReceiptStore,
    },
    application::Services,
};
use photosuite_domain::{CaptureTime, app_import::RecordingIdentity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

pub struct ImportService {
    pub root: PathBuf,
    importer: Arc<dyn photosuite_application::import::ImportAdapter>,
    duplicates: Arc<dyn photosuite_application::duplicates::DuplicateImages>,
    comments: Arc<dyn photosuite_application::comments::CommentRepository>,
    audio: Arc<dyn photosuite_application::diary::AudioSource>,
    pub pairing: Mutex<Option<String>>,
    pub counts: Mutex<Counts>,
}
#[derive(Clone, Copy, Default, Serialize)]
pub struct Counts {
    pub imported: u64,
    pub already_imported: u64,
    pub failed: u64,
}
impl ImportService {
    pub fn new(root: PathBuf, services: &Services) -> Self {
        Self {
            root,
            importer: services.importer.clone(),
            duplicates: services.duplicates.clone(),
            comments: services.comments.clone(),
            audio: services.audio_source.clone(),
            pairing: Mutex::new(None),
            counts: Mutex::new(Counts::default()),
        }
    }
}
#[derive(Clone)]
pub struct ApiState {
    pub service: Arc<ImportService>,
    pub token: String,
    pub last_peer: Arc<AtomicU32>,
    pub cancel: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
}
impl ApiState {
    pub fn new(
        service: Arc<ImportService>,
        token: String,
        last_peer: Arc<AtomicU32>,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        Self {
            service,
            token,
            last_peer,
            cancel,
            busy: Arc::new(AtomicBool::new(false)),
        }
    }
    fn authorize(&self, headers: &HeaderMap, peer: SocketAddr) -> Result<(), ApiError> {
        let supplied = headers
            .get("authorization")
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .unwrap_or("");
        let different = supplied.len() != self.token.len()
            || supplied
                .bytes()
                .zip(self.token.bytes())
                .fold(0u8, |v, (a, b)| v | (a ^ b))
                != 0;
        if different {
            return Err(ApiError(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Kopplung ungültig",
            ));
        }
        if let SocketAddr::V4(peer) = peer {
            self.last_peer
                .store(u32::from(*peer.ip()), Ordering::Relaxed);
        }
        Ok(())
    }
}
struct ApiError(StatusCode, &'static str, &'static str);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(serde_json::json!({"code": self.1, "message": self.2})),
        )
            .into_response()
    }
}
fn invalid() -> ApiError {
    ApiError(
        StatusCode::BAD_REQUEST,
        "invalid_request",
        "Ungültige Importanfrage",
    )
}
fn internal() -> ApiError {
    ApiError(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        "Import konnte nicht abgeschlossen werden",
    )
}
fn invalid_media() -> ApiError {
    ApiError(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_media",
        "Ungültige Mediendatei",
    )
}
fn checksum() -> ApiError {
    ApiError(
        StatusCode::UNPROCESSABLE_ENTITY,
        "checksum_mismatch",
        "Prüfsumme stimmt nicht überein",
    )
}
fn too_large() -> ApiError {
    ApiError(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        "Upload überschreitet das Größenlimit",
    )
}
fn storage() -> ApiError {
    ApiError(
        StatusCode::INSUFFICIENT_STORAGE,
        "insufficient_storage",
        "Temporäre Datei konnte nicht gespeichert werden",
    )
}
type ApiResult<T> = Result<T, ApiError>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Connect {
    version: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    id: String,
    recorded_at: String,
    audio_sha256: String,
    photo_sha256: Option<String>,
}
impl Identity {
    fn value(&self) -> ApiResult<RecordingIdentity> {
        RecordingIdentity::new(
            &self.id,
            &self.recorded_at,
            &self.audio_sha256,
            self.photo_sha256.as_deref(),
        )
        .map_err(|_| invalid())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    recordings: Vec<Identity>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    id: String,
    kind: String,
    recorded_at: String,
    duration_ms: u64,
    title: String,
    audio_sha256: String,
    photo: Option<Photo>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Photo {
    filename: String,
    taken_at: String,
    exif_taken_at: Option<String>,
    similarity_hash: Option<String>,
    sha256: String,
}
impl Metadata {
    fn validate(&self) -> ApiResult<RecordingIdentity> {
        if self.duration_ms == 0
            || self.title.len() > 8192
            || !matches!(
                (self.kind.as_str(), self.photo.is_some()),
                ("diary", false) | ("photo", true)
            )
        {
            return Err(invalid());
        }
        if let Some(photo) = &self.photo {
            photosuite_domain::comments::RecordedAt::parse(&photo.taken_at)
                .map_err(|_| invalid())?;
            if let Some(exif) = &photo.exif_taken_at {
                CaptureTime::parse(exif, "App-Foto").map_err(|_| invalid())?;
            }
            if photo.filename.len() > 512
                || photo.filename.contains(['/', '\\', '\0'])
                || photo
                    .similarity_hash
                    .as_ref()
                    .is_some_and(|h| h.len() != 16 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err(invalid());
            }
        }
        RecordingIdentity::new(
            &self.id,
            &self.recorded_at,
            &self.audio_sha256,
            self.photo.as_ref().map(|p| p.sha256.as_str()),
        )
        .map_err(|_| invalid())
    }
}
#[derive(Serialize)]
struct ResultRow {
    id: String,
    status: &'static str,
}
async fn ping(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<crate::app_import_server::Peer>,
    headers: HeaderMap,
) -> ApiResult<&'static str> {
    state.authorize(&headers, peer.0)?;
    Ok("pong")
}
async fn connect(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<crate::app_import_server::Peer>,
    headers: HeaderMap,
    input: Result<Json<Connect>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<serde_json::Value>> {
    state.authorize(&headers, peer.0)?;
    let Json(input) = input.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            invalid()
        }
    })?;
    if input.version != 1 {
        return Err(invalid());
    }
    Ok(Json(serde_json::json!({"version":1})))
}
async fn check(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<crate::app_import_server::Peer>,
    headers: HeaderMap,
    input: Result<Json<Check>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<serde_json::Value>> {
    state.authorize(&headers, peer.0)?;
    let Json(input) = input.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            invalid()
        }
    })?;
    if input.recordings.len() > 500 {
        return Err(too_large());
    }
    let ids = input
        .recordings
        .iter()
        .map(Identity::value)
        .collect::<ApiResult<Vec<_>>>()?;
    let rows = tokio::task::spawn_blocking(move || {
        let store = FileReceipts {
            root: &state.service.root,
        };
        ids.into_iter()
            .map(|id| {
                let status = match store.load(&id.id).map_err(|_| internal())? {
                    None => "new",
                    Some(receipt) if receipt.identity != id => "conflict",
                    Some(receipt) if receipt.completed => "already_imported",
                    Some(_) => "resume",
                };
                Ok(ResultRow {
                    id: id.id.as_str().into(),
                    status,
                })
            })
            .collect::<ApiResult<Vec<_>>>()
    })
    .await
    .map_err(|_| internal())??;
    Ok(Json(serde_json::json!({"results":rows})))
}
async fn status(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<crate::app_import_server::Peer>,
    headers: HeaderMap,
) -> ApiResult<Json<Counts>> {
    state.authorize(&headers, peer.0)?;
    Ok(Json(*state.service.counts.lock().map_err(|_| internal())?))
}
struct Busy(Arc<AtomicBool>);
impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
fn multipart_error(error: axum::extract::multipart::MultipartError) -> ApiError {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
        too_large()
    } else {
        invalid()
    }
}
async fn next_chunk(
    field: &mut axum::extract::multipart::Field<'_>,
) -> ApiResult<Option<axum::body::Bytes>> {
    tokio::time::timeout(std::time::Duration::from_secs(30), field.chunk())
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::REQUEST_TIMEOUT,
                "timeout",
                "Upload unterbrochen",
            )
        })?
        .map_err(multipart_error)
}
async fn next_field<'a>(
    multipart: &'a mut Multipart,
) -> ApiResult<Option<axum::extract::multipart::Field<'a>>> {
    tokio::time::timeout(std::time::Duration::from_secs(30), multipart.next_field())
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::REQUEST_TIMEOUT,
                "timeout",
                "Upload unterbrochen",
            )
        })?
        .map_err(multipart_error)
}
async fn field_bytes(
    field: &mut axum::extract::multipart::Field<'_>,
    max: usize,
) -> ApiResult<Vec<u8>> {
    let mut result = Vec::new();
    while let Some(chunk) = next_chunk(field).await? {
        if result.len().saturating_add(chunk.len()) > max {
            return Err(too_large());
        }
        result.extend_from_slice(&chunk);
    }
    Ok(result)
}
async fn stage(
    field: &mut axum::extract::multipart::Field<'_>,
    path: &Path,
    max: usize,
    expected: &str,
    cancel: &AtomicBool,
) -> ApiResult<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| storage())?;
    let mut digest = Sha256::new();
    let mut bytes = 0usize;
    while let Some(chunk) = next_chunk(field).await? {
        if cancel.load(Ordering::Relaxed) {
            return Err(internal());
        }
        bytes = bytes.saturating_add(chunk.len());
        if bytes > max {
            return Err(too_large());
        }
        file.write_all(&chunk).map_err(|_| storage())?;
        digest.update(&chunk);
    }
    file.sync_all().map_err(|_| storage())?;
    if bytes == 0 || format!("{:x}", digest.finalize()) != expected {
        return Err(checksum());
    }
    Ok(())
}
fn photo_extension(photo: &Photo) -> ApiResult<String> {
    let ext = Path::new(&photo.filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "tiff" | "tif" | "gif" | "bmp"
    ) {
        return Err(ApiError(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media",
            "Nicht unterstütztes Fotoformat",
        ));
    }
    Ok(ext)
}
fn validate_photo(path: &Path, p: &Photo) -> ApiResult<CaptureTime> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|_| invalid_media())?
        .with_guessed_format()
        .map_err(|_| invalid_media())?;
    let expected = image::ImageFormat::from_path(path).map_err(|_| invalid_media())?;
    if reader.format() != Some(expected) {
        return Err(invalid_media());
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits.max_image_width = Some(16000);
    limits.max_image_height = Some(16000);
    reader.limits(limits);
    reader.decode().map_err(|_| invalid_media())?;
    let taken =
        photosuite_domain::comments::RecordedAt::parse(&p.taken_at).map_err(|_| invalid())?;
    let exif = exif::Reader::new()
        .read_from_container(&mut std::io::BufReader::new(
            std::fs::File::open(path).map_err(|_| invalid_media())?,
        ))
        .ok();
    let embedded = exif
        .as_ref()
        .and_then(|r| r.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY))
        .and_then(|f| match &f.value {
            exif::Value::Ascii(v) => v.first(),
            _ => None,
        })
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(|s| s.trim_end_matches('\0'));
    if let Some(date) = embedded.or(p.exif_taken_at.as_deref()) {
        return CaptureTime::parse(date, "App-Foto EXIF").map_err(|_| invalid());
    }
    Ok(taken.time().clone())
}
async fn upload(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<crate::app_import_server::Peer>,
    headers: HeaderMap,
    multipart: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> ApiResult<(StatusCode, Json<ResultRow>)> {
    state.authorize(&headers, peer.0)?;
    if state
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "busy",
            "Ein Import läuft bereits",
        ));
    }
    let busy = Busy(state.busy.clone());
    let mut multipart = multipart.map_err(|_| invalid())?;
    let result = upload_inner(&state, &mut multipart, busy).await;
    if let Err(error) = &result {
        crate::diagnostics::event(
            &state.service.root,
            format!("app_import.upload_failed code={}", error.1),
        );
        if let Ok(mut counts) = state.service.counts.lock() {
            counts.failed += 1;
        }
    }
    result
}
async fn upload_inner(
    state: &ApiState,
    multipart: &mut Multipart,
    busy: Busy,
) -> ApiResult<(StatusCode, Json<ResultRow>)> {
    let temp = tempfile::tempdir().map_err(|_| storage())?;
    let mut field = next_field(multipart).await?.ok_or_else(invalid)?;
    if field.name() != Some("metadata") {
        return Err(invalid());
    }
    let metadata: Metadata =
        serde_json::from_slice(&field_bytes(&mut field, 65536).await?).map_err(|_| invalid())?;
    let identity = metadata.validate()?;
    drop(field);
    let mut field = next_field(multipart).await?.ok_or_else(invalid)?;
    if field.name() != Some("audio") {
        return Err(invalid());
    }
    let audio = temp.path().join("recording.m4a");
    stage(
        &mut field,
        &audio,
        512 * 1024 * 1024,
        &identity.audio_sha256,
        &state.cancel,
    )
    .await?;
    drop(field);
    let photo = if let Some(photo) = &metadata.photo {
        let mut field = next_field(multipart).await?.ok_or_else(invalid)?;
        if field.name() != Some("photo") {
            return Err(invalid());
        }
        let path = temp
            .path()
            .join(format!("photo.{}", photo_extension(photo)?));
        stage(
            &mut field,
            &path,
            128 * 1024 * 1024,
            identity.photo_sha256.as_deref().ok_or_else(invalid)?,
            &state.cancel,
        )
        .await?;
        Some(path)
    } else {
        None
    };
    if next_field(multipart).await?.is_some() {
        return Err(invalid());
    }
    let state = state.clone();
    tokio::task::spawn_blocking(move || {
        let _busy = busy;
        let _temp = temp;
        let mut signature = [0u8; 8];
        std::fs::File::open(&audio)
            .and_then(|mut f| f.read_exact(&mut signature))
            .map_err(|_| invalid_media())?;
        if &signature[4..] != b"ftyp" {
            return Err(invalid_media());
        }
        let probe = state
            .service
            .audio
            .probe(&audio)
            .map_err(|_| invalid_media())?;
        if !probe.audio_only || !probe.duration.is_finite() || probe.duration <= 0. {
            return Err(invalid_media());
        }
        let photo = match (photo, metadata.photo) {
            (Some(path), Some(meta)) => {
                let date = validate_photo(&path, &meta)?;
                Some((path, date))
            }
            (None, None) => None,
            _ => return Err(invalid()),
        };
        let id = identity.id.as_str().to_owned();
        let store = FileReceipts {
            root: &state.service.root,
        };
        let _operation = crate::diagnostics::operation(&state.service.root, "app_import.publish");
        let publisher = Publisher {
            root: &state.service.root,
            receipts: &store,
            importer: state.service.importer.as_ref(),
            duplicates: state.service.duplicates.as_ref(),
            comments: state.service.comments.as_ref(),
        };
        let outcome = publisher
            .publish(
                &StagedRecording {
                    identity,
                    audio,
                    photo,
                },
                &state.cancel,
            )
            .map_err(|_| internal())?;
        let mut counts = state.service.counts.lock().map_err(|_| internal())?;
        let (code, status) = match outcome {
            Outcome::Imported => {
                counts.imported += 1;
                (StatusCode::CREATED, "imported")
            }
            Outcome::AlreadyImported => {
                counts.already_imported += 1;
                (StatusCode::OK, "already_imported")
            }
            Outcome::Conflict => {
                return Err(ApiError(
                    StatusCode::CONFLICT,
                    "uuid_conflict",
                    "UUID mit abweichenden Inhalten bereits vorhanden",
                ));
            }
        };
        Ok((code, Json(ResultRow { id, status })))
    })
    .await
    .map_err(|_| internal())?
}
async fn no_store(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}
pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/api/v1/ping", get(ping))
        .route("/api/v1/session/connect", post(connect))
        .route("/api/v1/import/check", post(check))
        .route("/api/v1/import/status", get(status))
        .route(
            "/api/v1/import/recordings",
            post(upload).layer(DefaultBodyLimit::max(641 * 1024 * 1024)),
        )
        .layer(axum::middleware::from_fn(no_store))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::connect_info::Connected;
    use axum::serve::IncomingStream;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    impl Connected<IncomingStream<'_, tokio::net::TcpListener>> for crate::app_import_server::Peer {
        fn connect_info(stream: IncomingStream<'_, tokio::net::TcpListener>) -> Self {
            Self(*stream.remote_addr())
        }
    }

    struct TestAudio;
    impl photosuite_application::diary::AudioSource for TestAudio {
        fn probe(&self, _: &Path) -> Result<photosuite_application::diary::AudioProbe, String> {
            Ok(photosuite_application::diary::AudioProbe {
                duration: 1.,
                audio_only: true,
                file_created: None,
            })
        }
        fn capture_time(&self, _: &Path) -> Result<CaptureTime, String> {
            CaptureTime::parse("2026:12:05 10:30:00", "Test")
        }
    }
    pub(super) fn test_service(root: PathBuf) -> Arc<ImportService> {
        let audio = Arc::new(TestAudio);
        let priority = Arc::new(photosuite_application::work_priority::WorkPriority::default());
        Arc::new(ImportService {
            root,
            importer: Arc::new(crate::import_fs::FileImportAdapter {
                audio: audio.clone(),
                tool: crate::exiftool::ExifTool::development(),
                repository: Arc::new(crate::infrastructure::FileSystemRepository {
                    priority: priority.clone(),
                    audio: audio.clone(),
                }),
            }),
            duplicates: Arc::new(crate::duplicates_fs::PixelDuplicates),
            comments: Arc::new(crate::comments_fs::SqliteComments {
                priority,
                database: Arc::new(crate::library_db::Database),
            }),
            audio,
            pairing: Mutex::new(None),
            counts: Mutex::new(Counts::default()),
        })
    }

    async fn request(
        address: SocketAddr,
        method: &str,
        path: &str,
        authorization: &str,
        content_type: &str,
        body: &[u8],
    ) -> String {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let header = format!(
            "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nAuthorization: Bearer {authorization}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(header.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        let mut bytes = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            stream.read_to_end(&mut bytes),
        )
        .await
        .unwrap()
        .unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[tokio::test]
    async fn authenticated_upload_checks_hash_and_uuid_on_retry() {
        let root = tempfile::tempdir().unwrap();
        let service = test_service(root.path().into());
        let token = "test-token";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let api = router(ApiState::new(
            service.clone(),
            token.into(),
            Arc::new(AtomicU32::new(0)),
            Arc::new(AtomicBool::new(false)),
        ));
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                api.into_make_service_with_connect_info::<crate::app_import_server::Peer>(),
            )
            .await
            .unwrap();
        });
        let id = "abcdefab-0000-4000-8000-000000000001";
        let audio = b"\0\0\0\x18ftypM4A synthetic audio used by test adapter";
        let digest = format!("{:x}", Sha256::digest(audio));
        let check_body = serde_json::json!({"recordings":[{"id":id,"recorded_at":"2026-12-05T10:30:00+01:00","audio_sha256":digest,"photo_sha256":null}]}).to_string();
        let response = request(
            address,
            "POST",
            "/api/v1/import/check",
            "wrong",
            "application/json",
            check_body.as_bytes(),
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
        let response = request(
            address,
            "POST",
            "/api/v1/import/check",
            token,
            "application/json",
            check_body.as_bytes(),
        )
        .await;
        assert!(response.contains("\"status\":\"new\""), "{response}");
        let original = serde_json::json!({"id":id,"kind":"diary","recorded_at":"2026-12-05T10:30:00+01:00","duration_ms":1000,"title":"","audio_sha256":digest,"photo":null});
        let multipart = |metadata: &serde_json::Value, audio: &[u8]| {
            let mut bytes = format!("--b\r\nContent-Disposition: form-data; name=\"metadata\"\r\nContent-Type: application/json\r\n\r\n{metadata}\r\n--b\r\nContent-Disposition: form-data; name=\"audio\"; filename=\"audio.m4a\"\r\nContent-Type: audio/mp4\r\n\r\n").into_bytes();
            bytes.extend_from_slice(audio);
            bytes.extend_from_slice(b"\r\n--b--\r\n");
            bytes
        };
        let bad = multipart(&original, b"wrong bytes");
        let response = request(
            address,
            "POST",
            "/api/v1/import/recordings",
            token,
            "multipart/form-data; boundary=b",
            &bad,
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 422"), "{response}");
        assert!(response.contains("checksum_mismatch"), "{response}");
        let body = multipart(&original, audio);
        let response = request(
            address,
            "POST",
            "/api/v1/import/recordings",
            token,
            "multipart/form-data; boundary=b",
            &body,
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 201"), "{response}");
        let response = request(
            address,
            "POST",
            "/api/v1/import/recordings",
            token,
            "multipart/form-data; boundary=b",
            &body,
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.contains("already_imported"), "{response}");
        let response = request(
            address,
            "POST",
            "/api/v1/import/check",
            token,
            "application/json",
            check_body.as_bytes(),
        )
        .await;
        assert!(response.contains("already_imported"), "{response}");
        let different_audio = b"\0\0\0\x18ftypM4A another synthetic recording";
        let mut different = original.clone();
        different["audio_sha256"] =
            serde_json::Value::String(format!("{:x}", Sha256::digest(different_audio)));
        let conflict = multipart(&different, different_audio);
        let response = request(
            address,
            "POST",
            "/api/v1/import/recordings",
            token,
            "multipart/form-data; boundary=b",
            &conflict,
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 409"), "{response}");
        assert!(response.contains("uuid_conflict"), "{response}");
        assert_eq!(
            std::fs::read(root.path().join("2026/audio/diary/aud_20261205_103000.m4a")).unwrap(),
            audio
        );
        assert_eq!(
            std::fs::read_dir(root.path().join("2026/audio/diary"))
                .unwrap()
                .count(),
            1
        );
        server.abort();
    }
}
