//! Typed runtime YAML; no arbitrary key/value bag and no database settings.
use photosuite_application::{
    runtime::{
        MaintenanceRunState, MaintenanceState, MaintenanceTask, RuntimeState, TranscriptionState,
    },
    transcription::queue::Mode,
};
use std::{fs, io::Read, path::Path};
const FILE: &str = "yaml/runtime.yaml";
#[derive(serde::Deserialize)]
struct VersionTag {
    version: u32,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentV1 {
    version: u32,
    transcription: Transcription,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Transcription {
    mode: ModeDto,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum ModeDto {
    Running,
    Paused,
    Stopped,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentV2 {
    version: u32,
    transcription: Transcription,
    maintenance: MaintenanceDto,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MaintenanceDto {
    last_step: Option<TaskDto>,
    state: Option<RunStateDto>,
    started_at: Option<String>,
    finished_at: Option<String>,
    number_of_files: Option<u64>,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum TaskDto {
    CollectionInventory,
    AudioInventory,
    AudioDurations,
    MediaAssociations,
    GpsLocations,
    PlaceResolution,
    TranscriptionCandidates,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum RunStateDto {
    Running,
    Completed,
    Failed,
}

fn mode(dto: ModeDto) -> Mode {
    match dto {
        ModeDto::Running => Mode::Running,
        ModeDto::Paused => Mode::Paused,
        ModeDto::Stopped => Mode::Stopped,
    }
}
fn task(dto: TaskDto) -> MaintenanceTask {
    match dto {
        TaskDto::CollectionInventory => MaintenanceTask::CollectionInventory,
        TaskDto::AudioInventory => MaintenanceTask::AudioInventory,
        TaskDto::AudioDurations => MaintenanceTask::AudioDurations,
        TaskDto::MediaAssociations => MaintenanceTask::MediaAssociations,
        TaskDto::GpsLocations => MaintenanceTask::GpsLocations,
        TaskDto::PlaceResolution => MaintenanceTask::PlaceResolution,
        TaskDto::TranscriptionCandidates => MaintenanceTask::TranscriptionCandidates,
    }
}
fn task_dto(task: MaintenanceTask) -> TaskDto {
    match task {
        MaintenanceTask::CollectionInventory => TaskDto::CollectionInventory,
        MaintenanceTask::AudioInventory => TaskDto::AudioInventory,
        MaintenanceTask::AudioDurations => TaskDto::AudioDurations,
        MaintenanceTask::MediaAssociations => TaskDto::MediaAssociations,
        MaintenanceTask::GpsLocations => TaskDto::GpsLocations,
        MaintenanceTask::PlaceResolution => TaskDto::PlaceResolution,
        MaintenanceTask::TranscriptionCandidates => TaskDto::TranscriptionCandidates,
    }
}
fn run_state(dto: RunStateDto) -> MaintenanceRunState {
    match dto {
        RunStateDto::Running => MaintenanceRunState::Running,
        RunStateDto::Completed => MaintenanceRunState::Completed,
        RunStateDto::Failed => MaintenanceRunState::Failed,
    }
}
fn run_state_dto(state: MaintenanceRunState) -> RunStateDto {
    match state {
        MaintenanceRunState::Running => RunStateDto::Running,
        MaintenanceRunState::Completed => RunStateDto::Completed,
        MaintenanceRunState::Failed => RunStateDto::Failed,
    }
}
fn valid_timestamp(value: &str) -> bool {
    let b = value.as_bytes();
    let shape = b.len() == 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
        && b[11..13].iter().all(u8::is_ascii_digit)
        && b[14..16].iter().all(u8::is_ascii_digit)
        && b[17..19].iter().all(u8::is_ascii_digit);
    shape
        && value[0..4].parse::<u16>().is_ok_and(|v| v > 0)
        && value[5..7]
            .parse::<u8>()
            .is_ok_and(|v| (1..=12).contains(&v))
        && value[8..10]
            .parse::<u8>()
            .is_ok_and(|v| (1..=31).contains(&v))
        && value[11..13].parse::<u8>().is_ok_and(|v| v < 24)
        && value[14..16].parse::<u8>().is_ok_and(|v| v < 60)
        && value[17..19].parse::<u8>().is_ok_and(|v| v < 60)
}
fn validate_maintenance(state: &MaintenanceState) -> Result<(), String> {
    let valid = match (state.last_step, state.state) {
        (None, None) => {
            state.started_at.is_none()
                && state.finished_at.is_none()
                && state.number_of_files.is_none()
        }
        (Some(_), Some(MaintenanceRunState::Running)) => {
            state.started_at.as_deref().is_some_and(valid_timestamp)
                && state.finished_at.is_none()
                && state.number_of_files.is_none()
        }
        (Some(_), Some(MaintenanceRunState::Completed)) => {
            state.started_at.as_deref().is_some_and(valid_timestamp)
                && state.finished_at.as_deref().is_some_and(valid_timestamp)
                && state.started_at <= state.finished_at
        }
        (Some(_), Some(MaintenanceRunState::Failed)) => {
            state.started_at.as_deref().is_some_and(valid_timestamp)
                && state.finished_at.as_deref().is_some_and(valid_timestamp)
                && state.started_at <= state.finished_at
                && state.number_of_files.is_none()
        }
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err("Inkonsistenter Wartungsstatus in runtime.yaml".into())
    }
}
fn read_document(bytes: &[u8]) -> Result<RuntimeState, String> {
    let version: VersionTag = serde_saphyr::from_slice(bytes)
        .map_err(|e| format!("Betriebszustand bleibt unverändert: {e}"))?;
    let (transcription, maintenance) = match version.version {
        1 => {
            let doc: DocumentV1 = serde_saphyr::from_slice(bytes)
                .map_err(|e| format!("Betriebszustand bleibt unverändert: {e}"))?;
            if doc.version != 1 {
                return Err("Unbekannte Version von runtime.yaml".into());
            }
            (doc.transcription, MaintenanceState::default())
        }
        2 => {
            let doc: DocumentV2 = serde_saphyr::from_slice(bytes)
                .map_err(|e| format!("Betriebszustand bleibt unverändert: {e}"))?;
            if doc.version != 2 {
                return Err("Unbekannte Version von runtime.yaml".into());
            }
            let m = doc.maintenance;
            (
                doc.transcription,
                MaintenanceState {
                    last_step: m.last_step.map(task),
                    state: m.state.map(run_state),
                    started_at: m.started_at,
                    finished_at: m.finished_at,
                    number_of_files: m.number_of_files,
                },
            )
        }
        _ => return Err("Unbekannte Version von runtime.yaml".into()),
    };
    let state = RuntimeState {
        transcription: TranscriptionState {
            mode: mode(transcription.mode),
        },
        maintenance,
    };
    validate_maintenance(&state.maintenance)?;
    Ok(state)
}
pub fn read(root: &Path) -> Result<(RuntimeState, Option<Vec<u8>>), String> {
    let path = crate::metadata_fs::library_path(root, FILE, false)?;
    if !crate::metadata_fs::check_file(&path)? {
        return Ok((RuntimeState::default(), None));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(16385)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16384 {
        return Err("runtime.yaml überschreitet 16 KiB".into());
    }
    Ok((read_document(&bytes)?, Some(bytes)))
}
pub(crate) fn save(
    root: &Path,
    state: &RuntimeState,
    expected: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = WRITE
        .lock()
        .map_err(|_| "Betriebszustand-Schreibsperre unterbrochen")?;
    validate_maintenance(&state.maintenance)?;
    let doc = DocumentV2 {
        version: 2,
        transcription: Transcription {
            mode: match state.transcription.mode {
                Mode::Running => ModeDto::Running,
                Mode::Paused => ModeDto::Paused,
                Mode::Stopped => ModeDto::Stopped,
            },
        },
        maintenance: MaintenanceDto {
            last_step: state.maintenance.last_step.map(task_dto),
            state: state.maintenance.state.map(run_state_dto),
            started_at: state.maintenance.started_at.clone(),
            finished_at: state.maintenance.finished_at.clone(),
            number_of_files: state.maintenance.number_of_files,
        },
    };
    let bytes = serde_saphyr::to_string(&doc)
        .map_err(|e| e.to_string())?
        .into_bytes();
    let path = crate::metadata_fs::library_path(root, FILE, true)?;
    crate::metadata_fs::atomic_write_if_current(&path, &bytes, expected)?;
    Ok(bytes)
}

pub(crate) struct MaintenanceStore;
impl photosuite_application::processing::rotation::Store for MaintenanceStore {
    fn now(&self) -> String {
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    }

    fn load(&self, root: &Path) -> Result<(MaintenanceState, Option<Vec<u8>>), String> {
        let (state, revision) = read(root)?;
        Ok((state.maintenance, revision))
    }

    fn save(
        &self,
        root: &Path,
        maintenance: &MaintenanceState,
        expected: Option<&[u8]>,
    ) -> Result<Vec<u8>, String> {
        let (mut state, revision) = read(root)?;
        if revision.as_deref() != expected {
            return Err("runtime.yaml geändert; Tageswartung wird erneut geprüft".into());
        }
        let transition = if maintenance.state == Some(MaintenanceRunState::Running) {
            "begin"
        } else if maintenance.state == Some(MaintenanceRunState::Completed) {
            "complete"
        } else {
            "failed"
        };
        state.maintenance = maintenance.clone();
        let result = save(root, &state, expected)?;
        if let Some(task) = maintenance.last_step {
            crate::diagnostics::event(
                root,
                format!(
                    "maintenance.rotation.{transition} task={} files={}",
                    task.key(),
                    maintenance.number_of_files.unwrap_or(0)
                ),
            );
        }
        Ok(result)
    }
}

pub(crate) fn mode_from_revision(bytes: &[u8]) -> Result<Mode, String> {
    Ok(read_document(bytes)?.transcription.mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_runtime_value_has_a_typed_model_and_external_yaml_edits_are_preserved() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, revision) = read(root.path()).unwrap();
        assert_eq!(state.transcription.mode, Mode::Running);
        assert!(!root.path().join("yaml").exists());
        state.transcription.mode = Mode::Paused;
        let revision = save(root.path(), &state, revision.as_deref()).unwrap();
        assert_eq!(read(root.path()).unwrap().0, state);
        let path = root.path().join(FILE);
        let edited = b"version: 1\ntranscription:\n  mode: stopped\n";
        std::fs::write(&path, edited).unwrap();
        assert!(save(root.path(), &state, Some(&revision)).is_err());
        assert_eq!(
            read(root.path()).unwrap().0.transcription.mode,
            Mode::Stopped
        );
        assert_eq!(std::fs::read(&path).unwrap(), edited);
        std::fs::write(
            &path,
            b"version: 1\ntranscription:\n  mode: paused\nunknown: true\n",
        )
        .unwrap();
        assert!(read(root.path()).is_err());
    }
}

#[cfg(test)]
mod format_contract {
    use super::*;
    #[test]
    fn runtime_v1_upgrades_to_v2_without_losing_transcription_mode() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("yaml")).unwrap();
        let path = dir.path().join(FILE);
        let fixture = include_bytes!("../tests/fixtures/formats/runtime/v1/runtime.yaml");
        fs::write(&path, fixture).unwrap();
        let (state, expected) = read(dir.path()).unwrap();
        assert_eq!(state.transcription.mode, Mode::Paused);
        assert_eq!(state.maintenance, MaintenanceState::default());
        let bytes = save(dir.path(), &state, expected.as_deref()).unwrap();
        let upgraded: serde_json::Value = serde_saphyr::from_slice(&bytes).unwrap();
        assert_eq!(upgraded["version"], 2);
        assert_eq!(upgraded["transcription"]["mode"], "paused");
        assert_eq!(
            upgraded["maintenance"]["last_step"],
            serde_json::Value::Null
        );
        assert_eq!(read(dir.path()).unwrap().0, state);
        // The frozen v1 source fixture remains byte-identical and is only read as input.
        assert_eq!(
            fixture,
            include_bytes!("../tests/fixtures/formats/runtime/v1/runtime.yaml")
        );
        let future = b"version: 999\ntranscription:\n  mode: paused\n";
        fs::write(&path, future).unwrap();
        assert!(read(dir.path()).is_err());
        assert_eq!(fs::read(path).unwrap(), future);
    }

    #[test]
    fn frozen_runtime_v2_preserves_scheduler_state_and_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("yaml")).unwrap();
        let path = dir.path().join(FILE);
        let fixture = include_bytes!("../tests/fixtures/formats/runtime/v2/runtime.yaml");
        fs::write(&path, fixture).unwrap();
        let (state, expected) = read(dir.path()).unwrap();
        assert_eq!(state.transcription.mode, Mode::Paused);
        assert_eq!(
            state.maintenance.last_step,
            Some(MaintenanceTask::AudioDurations)
        );
        assert_eq!(
            state.maintenance.state,
            Some(MaintenanceRunState::Completed)
        );
        assert_eq!(
            state.maintenance.started_at.as_deref(),
            Some("2026-11-30T08:00:00Z")
        );
        assert_eq!(
            state.maintenance.finished_at.as_deref(),
            Some("2026-11-30T08:00:12Z")
        );
        assert_eq!(state.maintenance.number_of_files, Some(512));
        let bytes = save(dir.path(), &state, expected.as_deref()).unwrap();
        assert_eq!(
            serde_saphyr::from_slice::<serde_json::Value>(&bytes).unwrap(),
            serde_saphyr::from_slice::<serde_json::Value>(fixture).unwrap()
        );
    }

    #[test]
    fn invalid_v2_maintenance_state_is_rejected_without_rewriting_source() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("yaml")).unwrap();
        let path = dir.path().join(FILE);
        let invalid = b"version: 2\ntranscription:\n  mode: running\nmaintenance:\n  last_step: audio_durations\n  state: running\n  started_at: null\n  finished_at: null\n  number_of_files: null\n";
        fs::write(&path, invalid).unwrap();
        assert!(read(dir.path()).is_err());
        assert_eq!(fs::read(path).unwrap(), invalid);
    }
}
