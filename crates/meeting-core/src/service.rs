//! The application service: owns the data and the store, applies each user action
//! transactionally (validate, mutate, save, roll back if the save fails) and returns
//! DTOs shaped for the UI. The Tauri layer is a thin shell over this type.
//!
//! Time is passed in as `now_ms` so tests never depend on the wall clock.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::data::{Data, HomeSummary};
use crate::error::{DataError, MeetingError};
use crate::meeting::{EventKind, Meeting, Status};
use crate::money::{MoneyError, parse_dollars};
use crate::store::{Store, StoreError};

// ----- errors -----

/// Machine-readable error category so the UI can attach messages to the right field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    BlankGradeName,
    DuplicateGradeName,
    InvalidRate,
    GradeNotFound,
    MeetingNotFound,
    ActiveMeetingExists,
    NoGrades,
    BlankMeetingName,
    NotRunning,
    NotPaused,
    MeetingFinished,
    NegativeHeadcount,
    UnknownGrade,
    /// Stored data could not be loaded; nothing can be changed or saved.
    StorageUnavailable,
    /// A save failed; the change was rolled back.
    Storage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Error)]
#[error("{message}")]
pub struct AppError {
    pub kind: ErrorKind,
    pub message: String,
}

impl AppError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl From<MeetingError> for AppError {
    fn from(e: MeetingError) -> Self {
        let kind = match e {
            MeetingError::BlankName => ErrorKind::BlankMeetingName,
            MeetingError::NotRunning => ErrorKind::NotRunning,
            MeetingError::NotPaused => ErrorKind::NotPaused,
            MeetingError::Finished => ErrorKind::MeetingFinished,
            MeetingError::NegativeHeadcount => ErrorKind::NegativeHeadcount,
            MeetingError::UnknownGrade => ErrorKind::UnknownGrade,
        };
        Self::new(kind, e.to_string())
    }
}

impl From<DataError> for AppError {
    fn from(e: DataError) -> Self {
        let kind = match &e {
            DataError::BlankGradeName => ErrorKind::BlankGradeName,
            DataError::DuplicateGradeName(_) => ErrorKind::DuplicateGradeName,
            DataError::InvalidRate(_) => ErrorKind::InvalidRate,
            DataError::GradeNotFound => ErrorKind::GradeNotFound,
            DataError::MeetingNotFound => ErrorKind::MeetingNotFound,
            DataError::ActiveMeetingExists => ErrorKind::ActiveMeetingExists,
            DataError::NoGrades => ErrorKind::NoGrades,
            DataError::Meeting(inner) => return (*inner).into(),
        };
        Self::new(kind, e.to_string())
    }
}

impl From<MoneyError> for AppError {
    fn from(e: MoneyError) -> Self {
        Self::new(ErrorKind::InvalidRate, e.to_string())
    }
}

impl From<StoreError> for AppError {
    fn from(e: StoreError) -> Self {
        Self::new(ErrorKind::Storage, e.to_string())
    }
}

// ----- DTOs (camelCase, money as integer cents) -----

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeDto {
    pub id: Uuid,
    pub name: String,
    pub rate_cents: i64,
}

/// Initial headcount for one grade when starting a meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadcountInput {
    pub grade_id: Uuid,
    pub count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingGradeDto {
    pub grade_id: Uuid,
    pub name: String,
    /// Rate frozen when the meeting started.
    pub cents_per_hour: i64,
    pub headcount: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEventDto {
    pub at_ms: i64,
    /// "started" | "paused" | "resumed" | "finished" | "headcount"
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDto {
    pub id: Uuid,
    pub name: String,
    pub notes: String,
    pub status: Status,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub elapsed_ms: i64,
    pub cost_cents: i64,
    pub burn_cents_per_hour: i64,
    pub grades: Vec<MeetingGradeDto>,
    pub timeline: Vec<TimelineEventDto>,
}

/// The small payload polled every tick while a meeting runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalsDto {
    pub id: Uuid,
    pub status: Status,
    pub elapsed_ms: i64,
    pub cost_cents: i64,
    pub burn_cents_per_hour: i64,
}

fn meeting_dto(m: &Meeting, now_ms: i64) -> MeetingDto {
    let grades = m
        .rates()
        .iter()
        .zip(m.headcount())
        .map(|(rate, (_, headcount))| MeetingGradeDto {
            grade_id: rate.grade_id,
            name: rate.name.clone(),
            cents_per_hour: rate.cents_per_hour.0,
            headcount,
        })
        .collect();

    let name_of = |id: Uuid| {
        m.rates()
            .iter()
            .find(|r| r.grade_id == id)
            .map(|r| r.name.clone())
    };
    let timeline = m
        .events()
        .iter()
        .map(|e| {
            let (kind, grade_id, delta) = match &e.kind {
                EventKind::Started => ("started", None, None),
                EventKind::Paused => ("paused", None, None),
                EventKind::Resumed => ("resumed", None, None),
                EventKind::Finished => ("finished", None, None),
                EventKind::Headcount { grade_id, delta } => {
                    ("headcount", Some(*grade_id), Some(*delta))
                }
            };
            TimelineEventDto {
                at_ms: e.at_ms,
                kind,
                grade_id,
                grade_name: grade_id.and_then(name_of),
                delta,
            }
        })
        .collect();

    MeetingDto {
        id: m.id(),
        name: m.name().to_owned(),
        notes: m.notes().to_owned(),
        status: m.status(),
        started_at_ms: m.started_at_ms().unwrap_or(0),
        ended_at_ms: m.ended_at_ms(),
        elapsed_ms: m.elapsed_ms_at(now_ms),
        cost_cents: m.cost_cents_at(now_ms).0,
        burn_cents_per_hour: m.burn_cents_per_hour().0,
        grades,
        timeline,
    }
}

// ----- service -----

pub struct Service {
    data: Data,
    store: Box<dyn Store>,
    /// Set when stored data existed but could not be loaded. While set, every change is
    /// refused and nothing is ever saved, so the unreadable file is never overwritten.
    load_error: Option<String>,
}

impl Service {
    /// Loads stored data. A meeting that was running when the app last closed comes back
    /// paused, and that pause is saved so the log stays honest.
    pub fn load(store: Box<dyn Store>) -> Self {
        match store.load() {
            Ok(mut data) => {
                if data.restore_after_load() > 0 {
                    // Best effort: the pause is derived from the log, so if this save fails
                    // the next launch reconstructs exactly the same state.
                    let _ = store.save(&data);
                }
                Self {
                    data,
                    store,
                    load_error: None,
                }
            }
            Err(e) => Self {
                data: Data::default(),
                store,
                load_error: Some(e.to_string()),
            },
        }
    }

    /// The reason stored data could not be loaded, if that happened.
    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    /// Validate, mutate, save; if either the change or the save fails, memory is rolled
    /// back so it never gets ahead of what is on disk.
    fn mutate<T>(
        &mut self,
        change: impl FnOnce(&mut Data) -> Result<T, DataError>,
    ) -> Result<T, AppError> {
        if let Some(reason) = &self.load_error {
            return Err(AppError::new(
                ErrorKind::StorageUnavailable,
                format!("Stored data could not be loaded, so changes are disabled: {reason}"),
            ));
        }
        let backup = self.data.clone();
        let value = match change(&mut self.data) {
            Ok(value) => value,
            Err(e) => {
                self.data = backup;
                return Err(e.into());
            }
        };
        if let Err(e) = self.store.save(&self.data) {
            self.data = backup;
            return Err(e.into());
        }
        Ok(value)
    }

    fn meeting_dto(&self, id: Uuid, now_ms: i64) -> Result<MeetingDto, AppError> {
        Ok(meeting_dto(self.data.meeting(id)?, now_ms))
    }

    // ----- settings -----

    pub fn list_grades(&self) -> Vec<GradeDto> {
        self.data
            .grades()
            .iter()
            .map(|g| GradeDto {
                id: g.id,
                name: g.name.clone(),
                rate_cents: g.rate.0,
            })
            .collect()
    }

    /// `rate` is the dollar amount as typed, e.g. "135.50".
    pub fn add_grade(&mut self, name: &str, rate: &str) -> Result<GradeDto, AppError> {
        let rate = parse_dollars(rate)?;
        let grade = self.mutate(|d| d.add_grade(name, rate))?;
        Ok(GradeDto {
            id: grade.id,
            name: grade.name,
            rate_cents: grade.rate.0,
        })
    }

    pub fn update_grade(&mut self, id: Uuid, name: &str, rate: &str) -> Result<GradeDto, AppError> {
        let rate = parse_dollars(rate)?;
        let grade = self.mutate(|d| d.update_grade(id, name, rate))?;
        Ok(GradeDto {
            id: grade.id,
            name: grade.name,
            rate_cents: grade.rate.0,
        })
    }

    pub fn delete_grade(&mut self, id: Uuid) -> Result<(), AppError> {
        self.mutate(|d| d.delete_grade(id))
    }

    // ----- meetings -----

    pub fn start_meeting(
        &mut self,
        name: &str,
        notes: &str,
        headcount: &[HeadcountInput],
        now_ms: i64,
    ) -> Result<MeetingDto, AppError> {
        let initial: Vec<(Uuid, i32)> = headcount.iter().map(|h| (h.grade_id, h.count)).collect();
        let id = self.mutate(|d| d.start_meeting(name, notes, &initial, now_ms))?;
        self.meeting_dto(id, now_ms)
    }

    pub fn adjust_headcount(
        &mut self,
        id: Uuid,
        grade_id: Uuid,
        delta: i32,
        now_ms: i64,
    ) -> Result<MeetingDto, AppError> {
        self.mutate(|d| {
            Ok(d.meeting_mut(id)?
                .adjust_headcount(grade_id, delta, now_ms)?)
        })?;
        self.meeting_dto(id, now_ms)
    }

    pub fn pause_meeting(&mut self, id: Uuid, now_ms: i64) -> Result<MeetingDto, AppError> {
        self.mutate(|d| Ok(d.meeting_mut(id)?.pause(now_ms)?))?;
        self.meeting_dto(id, now_ms)
    }

    pub fn resume_meeting(&mut self, id: Uuid, now_ms: i64) -> Result<MeetingDto, AppError> {
        self.mutate(|d| Ok(d.meeting_mut(id)?.resume(now_ms)?))?;
        self.meeting_dto(id, now_ms)
    }

    pub fn finish_meeting(&mut self, id: Uuid, now_ms: i64) -> Result<MeetingDto, AppError> {
        self.mutate(|d| Ok(d.meeting_mut(id)?.finish(now_ms)?))?;
        self.meeting_dto(id, now_ms)
    }

    pub fn set_notes(&mut self, id: Uuid, notes: &str) -> Result<(), AppError> {
        self.mutate(|d| {
            d.meeting_mut(id)?.set_notes(notes);
            Ok(())
        })
    }

    // ----- reads -----

    /// Cheap per-tick read for the active meeting; `None` when there isn't one.
    pub fn active_totals(&self, now_ms: i64) -> Option<TotalsDto> {
        let m = self.data.active_meeting()?;
        Some(TotalsDto {
            id: m.id(),
            status: m.status(),
            elapsed_ms: m.elapsed_ms_at(now_ms),
            cost_cents: m.cost_cents_at(now_ms).0,
            burn_cents_per_hour: m.burn_cents_per_hour().0,
        })
    }

    pub fn active_meeting(&self, now_ms: i64) -> Option<MeetingDto> {
        self.data.active_meeting().map(|m| meeting_dto(m, now_ms))
    }

    pub fn get_meeting(&self, id: Uuid, now_ms: i64) -> Result<MeetingDto, AppError> {
        self.meeting_dto(id, now_ms)
    }

    pub fn home_summary(&self, now_ms: i64) -> HomeSummary {
        self.data.home_summary(now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Cents;
    use crate::store::{JsonStore, MemoryStore};
    use std::fs;
    use std::sync::{Arc, Mutex};

    const MIN: i64 = 60_000;
    const HOUR: i64 = 3_600_000;

    /// A store whose saves can be made to fail, to prove rollback.
    #[derive(Clone, Default)]
    struct FlakyStore {
        saved: Arc<Mutex<Data>>,
        fail_saves: Arc<Mutex<bool>>,
    }
    impl Store for FlakyStore {
        fn load(&self) -> Result<Data, StoreError> {
            Ok(self.saved.lock().unwrap().clone())
        }
        fn save(&self, data: &Data) -> Result<(), StoreError> {
            if *self.fail_saves.lock().unwrap() {
                return Err(std::io::Error::other("disk full").into());
            }
            *self.saved.lock().unwrap() = data.clone();
            Ok(())
        }
    }

    fn service() -> Service {
        Service::load(Box::new(MemoryStore::default()))
    }

    /// Service with Junior $60/h and Senior $120/h; returns their ids.
    fn service_with_grades() -> (Service, Uuid, Uuid) {
        let mut s = service();
        let junior = s.add_grade("Junior", "60").unwrap().id;
        let senior = s.add_grade("Senior", "120.00").unwrap().id;
        (s, junior, senior)
    }

    fn input(grade_id: Uuid, count: i32) -> HeadcountInput {
        HeadcountInput { grade_id, count }
    }

    // ----- settings commands -----

    #[test]
    fn settings_round_trip_with_dollar_strings() {
        let mut s = service();
        let g = s.add_grade("Senior", "135.50").unwrap();
        assert_eq!(g.rate_cents, 13_550);
        assert_eq!(s.list_grades(), vec![g.clone()]);

        let g = s.update_grade(g.id, "Senior", "140").unwrap();
        assert_eq!(g.rate_cents, 14_000);
        s.delete_grade(g.id).unwrap();
        assert!(s.list_grades().is_empty());
    }

    #[test]
    fn invalid_settings_input_maps_to_error_kinds_and_changes_nothing() {
        let mut s = service();
        s.add_grade("Senior", "120").unwrap();
        let kind = |r: Result<GradeDto, AppError>| r.unwrap_err().kind;

        assert_eq!(kind(s.add_grade("", "1")), ErrorKind::BlankGradeName);
        assert_eq!(
            kind(s.add_grade("senior", "1")),
            ErrorKind::DuplicateGradeName
        );
        assert_eq!(kind(s.add_grade("X", "-5")), ErrorKind::InvalidRate);
        assert_eq!(kind(s.add_grade("X", "abc")), ErrorKind::InvalidRate);
        assert_eq!(kind(s.add_grade("X", "10.999")), ErrorKind::InvalidRate);
        assert_eq!(
            kind(s.update_grade(Uuid::new_v4(), "X", "1")),
            ErrorKind::GradeNotFound
        );
        assert_eq!(
            s.delete_grade(Uuid::new_v4()).unwrap_err().kind,
            ErrorKind::GradeNotFound
        );
        assert_eq!(s.list_grades().len(), 1);
        assert!(s.add_grade("Zero", "0").is_ok());
    }

    // ----- meeting commands -----

    #[test]
    fn full_meeting_flow() {
        let (mut s, junior, senior) = service_with_grades();
        // 3 Junior + 1 Senior = $300/h
        let m = s
            .start_meeting(
                "Weekly sync",
                "agenda",
                &[input(junior, 3), input(senior, 1)],
                0,
            )
            .unwrap();
        assert_eq!(m.status, Status::Running);
        assert_eq!(m.burn_cents_per_hour, 30_000);
        assert_eq!(m.grades[0].headcount, 3);

        let t = s.active_totals(30 * MIN).unwrap();
        assert_eq!((t.elapsed_ms, t.cost_cents), (30 * MIN, 15_000));

        // a senior joins: $420/h from 30 min
        let m = s.adjust_headcount(m.id, senior, 1, 30 * MIN).unwrap();
        assert_eq!(m.burn_cents_per_hour, 42_000);
        assert_eq!(m.grades[1].headcount, 2);

        let m = s.pause_meeting(m.id, 60 * MIN).unwrap();
        assert_eq!(m.status, Status::Paused);
        // 30 min at $300 + 30 min at $420 = $150 + $210 = $360
        assert_eq!(m.cost_cents, 36_000);
        let paused = s.active_totals(5 * HOUR).unwrap();
        assert_eq!(paused.cost_cents, 36_000, "paused: nothing ticks");

        let m = s.resume_meeting(m.id, 2 * HOUR).unwrap();
        assert_eq!(m.status, Status::Running);
        s.set_notes(m.id, "decided: cancel it").unwrap();
        let m = s.finish_meeting(m.id, 2 * HOUR + 30 * MIN).unwrap();
        assert_eq!(m.status, Status::Finished);
        assert_eq!(m.elapsed_ms, 90 * MIN);
        assert_eq!(m.cost_cents, 36_000 + 21_000);
        assert_eq!(m.notes, "decided: cancel it");
        assert!(s.active_totals(3 * HOUR).is_none());
        assert!(s.active_meeting(3 * HOUR).is_none());

        let summary = s.home_summary(3 * HOUR);
        assert_eq!(summary.total_elapsed_ms, 90 * MIN);
        assert_eq!(summary.total_cost, Cents(57_000));
        assert_eq!(summary.finished.len(), 1);
    }

    #[test]
    fn meeting_details_include_timeline_and_frozen_rates() {
        let (mut s, junior, senior) = service_with_grades();
        let id = s
            .start_meeting("Planning", "", &[input(junior, 1)], 0)
            .unwrap()
            .id;
        s.adjust_headcount(id, senior, 1, 20 * MIN).unwrap();
        s.adjust_headcount(id, senior, -1, 35 * MIN).unwrap();
        s.pause_meeting(id, 40 * MIN).unwrap();
        s.finish_meeting(id, 45 * MIN).unwrap();
        // settings changes later must not leak into the details
        s.update_grade(senior, "Senior", "999").unwrap();

        let m = s.get_meeting(id, 10 * HOUR).unwrap();
        let kinds: Vec<_> = m.timeline.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                "started",
                "headcount",
                "headcount",
                "headcount",
                "paused",
                "finished"
            ]
        );
        let join = &m.timeline[2];
        assert_eq!(join.at_ms, 20 * MIN);
        assert_eq!(join.grade_name.as_deref(), Some("Senior"));
        assert_eq!(join.delta, Some(1));
        let leave = &m.timeline[3];
        assert_eq!((leave.at_ms, leave.delta), (35 * MIN, Some(-1)));
        assert_eq!(m.grades[1].cents_per_hour, 12_000);
        assert_eq!(m.started_at_ms, 0);
        assert_eq!(m.ended_at_ms, Some(45 * MIN));
    }

    #[test]
    fn meeting_errors_map_to_kinds() {
        let (mut s, junior, _) = service_with_grades();
        let kind = |r: Result<MeetingDto, AppError>| r.unwrap_err().kind;

        assert_eq!(
            kind(s.start_meeting("  ", "", &[], 0)),
            ErrorKind::BlankMeetingName
        );
        assert_eq!(
            kind(s.start_meeting("x", "", &[input(Uuid::new_v4(), 1)], 0)),
            ErrorKind::UnknownGrade
        );
        let id = s.start_meeting("x", "", &[], 0).unwrap().id;
        assert_eq!(
            kind(s.start_meeting("y", "", &[], 1)),
            ErrorKind::ActiveMeetingExists
        );
        assert_eq!(kind(s.resume_meeting(id, 1)), ErrorKind::NotPaused);
        assert_eq!(
            kind(s.adjust_headcount(id, junior, -1, 1)),
            ErrorKind::NegativeHeadcount
        );
        s.pause_meeting(id, 2).unwrap();
        assert_eq!(kind(s.pause_meeting(id, 3)), ErrorKind::NotRunning);
        s.finish_meeting(id, 4).unwrap();
        assert_eq!(kind(s.pause_meeting(id, 5)), ErrorKind::MeetingFinished);
        assert_eq!(
            kind(s.get_meeting(Uuid::new_v4(), 5)),
            ErrorKind::MeetingNotFound
        );
        assert_eq!(
            s.set_notes(Uuid::new_v4(), "n").unwrap_err().kind,
            ErrorKind::MeetingNotFound
        );
    }

    #[test]
    fn starting_without_grades_is_refused() {
        let mut s = service();
        let err = s.start_meeting("x", "", &[], 0).unwrap_err();
        assert_eq!(err.kind, ErrorKind::NoGrades);
    }

    #[test]
    fn notes_save_without_pausing_and_after_finish() {
        let (mut s, junior, _) = service_with_grades();
        let id = s.start_meeting("x", "", &[input(junior, 1)], 0).unwrap().id;
        s.set_notes(id, "typed while running").unwrap();
        assert_eq!(s.active_totals(MIN).unwrap().status, Status::Running);
        s.finish_meeting(id, HOUR).unwrap();
        let cost = s.get_meeting(id, HOUR).unwrap().cost_cents;
        s.set_notes(id, "edited after").unwrap();
        let m = s.get_meeting(id, 2 * HOUR).unwrap();
        assert_eq!((m.notes.as_str(), m.cost_cents), ("edited after", cost));
    }

    // ----- persistence -----

    #[test]
    fn every_change_is_saved_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let mut s = Service::load(Box::new(JsonStore::new(&path)));
        // Reads the file as it is right now, without the restore-on-launch step.
        let on_disk = || JsonStore::new(&path).load().unwrap();

        let junior = s.add_grade("Junior", "60").unwrap().id;
        assert_eq!(on_disk().grades().len(), 1);

        let id = s.start_meeting("m", "", &[input(junior, 1)], 0).unwrap().id;
        assert_eq!(on_disk().meeting(id).unwrap().headcount()[0].1, 1);

        // force-quit right after the change: the headcount change is already on disk
        s.adjust_headcount(id, junior, 1, 5 * MIN).unwrap();
        let saved = on_disk();
        let m = saved.meeting(id).unwrap();
        assert_eq!(m.headcount()[0].1, 2);
        assert_eq!(m.events().len(), 3);

        s.set_notes(id, "n").unwrap();
        assert_eq!(on_disk().meeting(id).unwrap().notes(), "n");
        s.pause_meeting(id, 6 * MIN).unwrap();
        assert_eq!(on_disk().meeting(id).unwrap().status(), Status::Paused);
        s.finish_meeting(id, 7 * MIN).unwrap();
        assert_eq!(on_disk().meeting(id).unwrap().status(), Status::Finished);
    }

    #[test]
    fn failed_save_rolls_the_change_back() {
        let store = FlakyStore::default();
        let mut s = Service::load(Box::new(store.clone()));
        s.add_grade("Junior", "60").unwrap();

        *store.fail_saves.lock().unwrap() = true;
        let err = s.add_grade("Senior", "120").unwrap_err();
        assert_eq!(err.kind, ErrorKind::Storage);
        assert_eq!(
            s.list_grades().len(),
            1,
            "memory must not get ahead of disk"
        );

        *store.fail_saves.lock().unwrap() = false;
        assert!(s.add_grade("Senior", "120").is_ok());
        assert_eq!(s.list_grades().len(), 2);
    }

    #[test]
    fn relaunch_restores_a_running_meeting_as_paused_and_saves_that() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let id = {
            let mut s = Service::load(Box::new(JsonStore::new(&path)));
            let junior = s.add_grade("Junior", "60").unwrap().id;
            let id = s.start_meeting("m", "", &[input(junior, 1)], 0).unwrap().id;
            s.adjust_headcount(id, junior, 1, 20 * MIN).unwrap();
            id
            // app "closed" while running
        };

        let s = Service::load(Box::new(JsonStore::new(&path)));
        let day_later = 24 * HOUR;
        let m = s.get_meeting(id, day_later).unwrap();
        assert_eq!(m.status, Status::Paused);
        assert_eq!(m.elapsed_ms, 20 * MIN);
        // 20 min of 1 Junior at $60/h
        assert_eq!(m.cost_cents, 2_000);
        assert_eq!(s.active_totals(day_later).unwrap().status, Status::Paused);

        // the synthetic pause was written back to the file
        let on_disk = fs::read_to_string(&path).unwrap();
        assert!(on_disk.contains("\"paused\""), "{on_disk}");
        let third = Service::load(Box::new(JsonStore::new(&path)));
        assert_eq!(
            third.get_meeting(id, day_later).unwrap().timeline.len(),
            m.timeline.len()
        );
    }

    // ----- unreadable data -----

    #[test]
    fn corrupt_file_disables_changes_and_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let garbage: &[u8] = b"{ definitely not valid json";
        fs::write(&path, garbage).unwrap();

        let mut s = Service::load(Box::new(JsonStore::new(&path)));
        let reason = s.load_error().expect("load error is surfaced");
        assert!(reason.contains("data.json"), "{reason}");

        // reads still work (empty), every kind of write is refused
        assert!(s.list_grades().is_empty());
        assert!(s.active_totals(0).is_none());
        let refused = |kind: ErrorKind| assert_eq!(kind, ErrorKind::StorageUnavailable);
        refused(s.add_grade("Junior", "60").unwrap_err().kind);
        refused(s.update_grade(Uuid::new_v4(), "J", "1").unwrap_err().kind);
        refused(s.delete_grade(Uuid::new_v4()).unwrap_err().kind);
        refused(s.start_meeting("m", "", &[], 0).unwrap_err().kind);
        refused(s.pause_meeting(Uuid::new_v4(), 0).unwrap_err().kind);
        refused(s.set_notes(Uuid::new_v4(), "n").unwrap_err().kind);

        assert_eq!(
            fs::read(&path).unwrap(),
            garbage,
            "file must be byte-identical"
        );
    }

    #[test]
    fn healthy_service_reports_no_load_error() {
        assert!(service().load_error().is_none());
    }

    #[test]
    fn dto_json_is_camel_case_with_integer_cents() {
        let (mut s, junior, _) = service_with_grades();
        let m = s.start_meeting("x", "", &[input(junior, 1)], 0).unwrap();
        let v = serde_json::to_value(&m).unwrap();
        assert!(v["costCents"].is_i64());
        assert_eq!(v["burnCentsPerHour"], 6_000);
        assert_eq!(v["status"], "running");
        assert_eq!(v["grades"][0]["centsPerHour"], 6_000);
        assert_eq!(v["timeline"][0]["kind"], "started");
        assert!(v["timeline"][0].get("gradeId").is_none());

        let h = serde_json::to_value(s.home_summary(0)).unwrap();
        assert_eq!(h["totalCostCents"], 0);
        assert_eq!(h["active"]["costCents"], 0);

        let e = serde_json::to_value(AppError::from(DataError::NoGrades)).unwrap();
        assert_eq!(e["kind"], "no_grades");
        assert!(e["message"].is_string());
    }
}
