//! Small, typed library operating state, persisted independently of disposable indexes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuntimeState {
    pub transcription: TranscriptionState,
    pub maintenance: MaintenanceState,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranscriptionState {
    pub mode: crate::transcription::queue::Mode,
}

/// Fixed round-robin order for independent background refreshes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaintenanceTask {
    CollectionInventory,
    AudioInventory,
    AudioDurations,
    MediaAssociations,
    GpsLocations,
    PlaceResolution,
    TranscriptionCandidates,
}
impl MaintenanceTask {
    pub const ORDER: [Self; 7] = [
        Self::CollectionInventory,
        Self::AudioInventory,
        Self::AudioDurations,
        Self::MediaAssociations,
        Self::GpsLocations,
        Self::PlaceResolution,
        Self::TranscriptionCandidates,
    ];
    pub fn next(self) -> Self {
        let index = Self::ORDER
            .iter()
            .position(|candidate| *candidate == self)
            .unwrap();
        Self::ORDER[(index + 1) % Self::ORDER.len()]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::CollectionInventory => "Bibliotheksbestand",
            Self::AudioInventory => "Audiobestand",
            Self::AudioDurations => "Audiodauern",
            Self::MediaAssociations => "Medienzuordnungen",
            Self::GpsLocations => "GPS-Prüfung",
            Self::PlaceResolution => "Ortsauflösung",
            Self::TranscriptionCandidates => "Transkriptionsprüfung",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::CollectionInventory => "collection_inventory",
            Self::AudioInventory => "audio_inventory",
            Self::AudioDurations => "audio_durations",
            Self::MediaAssociations => "media_associations",
            Self::GpsLocations => "gps_locations",
            Self::PlaceResolution => "place_resolution",
            Self::TranscriptionCandidates => "transcription_candidates",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaintenanceRunState {
    Running,
    Completed,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaintenanceState {
    pub last_step: Option<MaintenanceTask>,
    pub state: Option<MaintenanceRunState>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub number_of_files: Option<u64>,
}
impl MaintenanceState {
    /// Interrupted work is retried; otherwise the fixed order advances from the last task.
    pub fn next_task(&self) -> MaintenanceTask {
        match (self.last_step, self.state) {
            (Some(task), Some(MaintenanceRunState::Running)) => task,
            (Some(task), _) => task.next(),
            (None, _) => MaintenanceTask::ORDER[0],
        }
    }

    /// Run at most one new task per UTC calendar day; interrupted work may resume immediately.
    pub fn eligible_on_utc_day(&self, now: &str) -> bool {
        if self.state == Some(MaintenanceRunState::Running) || self.last_step.is_none() {
            return true;
        }
        let Some(finished) = self.finished_at.as_deref() else {
            return true;
        };
        now.get(..10)
            .zip(finished.get(..10))
            .is_some_and(|(today, last)| today > last)
    }

    pub fn begin(&mut self, task: MaintenanceTask, started_at: String) {
        self.last_step = Some(task);
        self.state = Some(MaintenanceRunState::Running);
        self.started_at = Some(started_at);
        self.finished_at = None;
        self.number_of_files = None;
    }

    pub fn complete(&mut self, finished_at: String, number_of_files: u64) {
        self.state = Some(MaintenanceRunState::Completed);
        self.finished_at = Some(finished_at);
        self.number_of_files = Some(number_of_files);
    }

    pub fn fail(&mut self, finished_at: String) {
        self.state = Some(MaintenanceRunState::Failed);
        self.finished_at = Some(finished_at);
        self.number_of_files = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintenance_tasks_follow_a_fixed_round_robin_and_resume_interrupted_work() {
        let mut state = MaintenanceState::default();
        assert_eq!(state.next_task(), MaintenanceTask::CollectionInventory);
        assert!(state.eligible_on_utc_day("2026-12-01T08:00:00Z"));
        state.begin(
            MaintenanceTask::CollectionInventory,
            "2026-12-01T08:00:00Z".into(),
        );
        assert_eq!(state.next_task(), MaintenanceTask::CollectionInventory);
        assert!(state.eligible_on_utc_day("2026-12-01T09:00:00Z"));
        state.complete("2026-12-01T08:00:12Z".into(), 512);
        assert_eq!(state.next_task(), MaintenanceTask::AudioInventory);
        assert!(!state.eligible_on_utc_day("2026-12-01T23:59:59Z"));
        assert!(state.eligible_on_utc_day("2026-12-02T00:00:00Z"));
        state.begin(
            MaintenanceTask::AudioInventory,
            "2026-12-02T08:00:00Z".into(),
        );
        state.fail("2026-12-02T08:00:15Z".into());
        assert_eq!(state.next_task(), MaintenanceTask::AudioDurations);
        assert_eq!(MaintenanceTask::ORDER[6].next(), MaintenanceTask::ORDER[0]);
    }
}
