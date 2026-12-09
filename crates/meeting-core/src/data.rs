//! The whole persisted data set: grade settings plus all meetings.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DataError;
use crate::meeting::{GradeRate, Meeting, Status};
use crate::money::Cents;

pub const SCHEMA_VERSION: u32 = 1;

/// A grade as configured in settings. Rates are cents per hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grade {
    pub id: Uuid,
    pub name: String,
    pub rate: Cents,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {
    pub schema_version: u32,
    grades: Vec<Grade>,
    meetings: Vec<Meeting>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            grades: Vec::new(),
            meetings: Vec::new(),
        }
    }
}

/// One row of the home page list (also used for the active meeting card).
/// Serialized in camelCase as sent to the frontend; not part of the stored file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    pub id: Uuid,
    pub name: String,
    pub status: Status,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub elapsed_ms: i64,
    #[serde(rename = "costCents")]
    pub cost: Cents,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeSummary {
    /// Finished meetings only.
    pub total_elapsed_ms: i64,
    #[serde(rename = "totalCostCents")]
    pub total_cost: Cents,
    /// Finished meetings, newest first.
    pub finished: Vec<MeetingSummary>,
    pub active: Option<MeetingSummary>,
}

impl Data {
    // ----- grades -----

    pub fn grades(&self) -> &[Grade] {
        &self.grades
    }

    pub fn add_grade(&mut self, name: &str, rate: Cents) -> Result<Grade, DataError> {
        let name = self.validate_grade(None, name, rate)?;
        let grade = Grade {
            id: Uuid::new_v4(),
            name,
            rate,
        };
        self.grades.push(grade.clone());
        Ok(grade)
    }

    pub fn update_grade(&mut self, id: Uuid, name: &str, rate: Cents) -> Result<Grade, DataError> {
        let name = self.validate_grade(Some(id), name, rate)?;
        let grade = self
            .grades
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or(DataError::GradeNotFound)?;
        grade.name = name;
        grade.rate = rate;
        Ok(grade.clone())
    }

    /// Existing meetings keep their frozen copy of the grade, so deleting is always safe.
    pub fn delete_grade(&mut self, id: Uuid) -> Result<(), DataError> {
        let before = self.grades.len();
        self.grades.retain(|g| g.id != id);
        if self.grades.len() == before {
            return Err(DataError::GradeNotFound);
        }
        Ok(())
    }

    /// Checks name and rate; returns the trimmed name. `editing` is excluded from the
    /// duplicate-name check so a grade can be re-saved under its own name.
    fn validate_grade(
        &self,
        editing: Option<Uuid>,
        name: &str,
        rate: Cents,
    ) -> Result<String, DataError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DataError::BlankGradeName);
        }
        if rate.0 < 0 {
            return Err(crate::money::MoneyError::Negative.into());
        }
        let lower = name.to_lowercase();
        if self
            .grades
            .iter()
            .any(|g| Some(g.id) != editing && g.name.to_lowercase() == lower)
        {
            return Err(DataError::DuplicateGradeName(name.to_owned()));
        }
        Ok(name.to_owned())
    }

    // ----- meetings -----

    pub fn meetings(&self) -> &[Meeting] {
        &self.meetings
    }

    pub fn meeting(&self, id: Uuid) -> Result<&Meeting, DataError> {
        self.meetings
            .iter()
            .find(|m| m.id() == id)
            .ok_or(DataError::MeetingNotFound)
    }

    pub fn meeting_mut(&mut self, id: Uuid) -> Result<&mut Meeting, DataError> {
        self.meetings
            .iter_mut()
            .find(|m| m.id() == id)
            .ok_or(DataError::MeetingNotFound)
    }

    /// The single unfinished (running or paused) meeting, if any.
    pub fn active_meeting(&self) -> Option<&Meeting> {
        self.meetings
            .iter()
            .find(|m| m.status() != Status::Finished)
    }

    /// Starts a meeting, freezing the current grades and rates into it. At most one
    /// unfinished meeting may exist, and at least one grade must be defined.
    pub fn start_meeting(
        &mut self,
        name: &str,
        notes: &str,
        initial_headcount: &[(Uuid, i32)],
        now_ms: i64,
    ) -> Result<Uuid, DataError> {
        if self.active_meeting().is_some() {
            return Err(DataError::ActiveMeetingExists);
        }
        if self.grades.is_empty() {
            return Err(DataError::NoGrades);
        }
        let rates = self
            .grades
            .iter()
            .map(|g| GradeRate {
                grade_id: g.id,
                name: g.name.clone(),
                cents_per_hour: g.rate,
            })
            .collect();
        let meeting = Meeting::start(
            Uuid::new_v4(),
            name,
            notes,
            rates,
            initial_headcount,
            now_ms,
        )?;
        let id = meeting.id();
        self.meetings.push(meeting);
        Ok(id)
    }

    /// Call after loading from storage: any meeting that was running when the app closed
    /// is paused at its last recorded event. Returns how many meetings changed, so the
    /// caller knows whether to save.
    pub fn restore_after_load(&mut self) -> usize {
        self.meetings
            .iter_mut()
            .filter_map(|m| m.restore_paused().then_some(()))
            .count()
    }

    // ----- home page -----

    pub fn home_summary(&self, now_ms: i64) -> HomeSummary {
        let summarize = |m: &Meeting| MeetingSummary {
            id: m.id(),
            name: m.name().to_owned(),
            status: m.status(),
            started_at_ms: m.started_at_ms().unwrap_or(0),
            ended_at_ms: m.ended_at_ms(),
            elapsed_ms: m.elapsed_ms_at(now_ms),
            cost: m.cost_cents_at(now_ms),
        };

        let mut finished: Vec<MeetingSummary> = self
            .meetings
            .iter()
            .filter(|m| m.status() == Status::Finished)
            .map(summarize)
            .collect();
        finished.sort_by(|a, b| {
            b.ended_at_ms
                .cmp(&a.ended_at_ms)
                .then(b.started_at_ms.cmp(&a.started_at_ms))
        });

        HomeSummary {
            total_elapsed_ms: finished.iter().map(|m| m.elapsed_ms).sum(),
            total_cost: Cents(finished.iter().map(|m| m.cost.0).sum()),
            active: self.active_meeting().map(summarize),
            finished,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::MeetingError;
    use crate::money::MoneyError;

    const MIN: i64 = 60_000;
    const HOUR: i64 = 3_600_000;

    fn data_with_grades() -> (Data, Uuid, Uuid) {
        let mut d = Data::default();
        let junior = d.add_grade("Junior", Cents(6_000)).unwrap().id;
        let senior = d.add_grade("Senior", Cents(12_000)).unwrap().id;
        (d, junior, senior)
    }

    // ----- grades -----

    #[test]
    fn add_edit_delete_grade() {
        let mut d = Data::default();
        assert!(d.grades().is_empty());
        let g = d.add_grade("  Senior ", Cents(12_000)).unwrap();
        assert_eq!(g.name, "Senior");
        assert_eq!(d.grades(), std::slice::from_ref(&g));

        let edited = d.update_grade(g.id, "Senior", Cents(13_550)).unwrap();
        assert_eq!(edited.rate, Cents(13_550));
        assert_eq!(d.grades()[0].rate, Cents(13_550));

        d.delete_grade(g.id).unwrap();
        assert!(d.grades().is_empty());
        assert_eq!(d.delete_grade(g.id), Err(DataError::GradeNotFound));
    }

    #[test]
    fn grade_validation() {
        let mut d = Data::default();
        assert_eq!(d.add_grade("   ", Cents(1)), Err(DataError::BlankGradeName));
        assert_eq!(
            d.add_grade("Senior", Cents(-1)),
            Err(DataError::InvalidRate(MoneyError::Negative))
        );
        d.add_grade("Senior", Cents(12_000)).unwrap();
        assert_eq!(
            d.add_grade("senior", Cents(1)),
            Err(DataError::DuplicateGradeName("senior".into()))
        );
        assert_eq!(d.grades().len(), 1);
        // zero rate is allowed
        assert!(d.add_grade("Intern", Cents(0)).is_ok());
    }

    #[test]
    fn renaming_can_keep_own_name_but_not_take_another() {
        let (mut d, junior, _senior) = data_with_grades();
        // re-save under its own name (different case) is fine
        d.update_grade(junior, "JUNIOR", Cents(7_000)).unwrap();
        assert_eq!(d.grades()[0].name, "JUNIOR");
        assert_eq!(
            d.update_grade(junior, "senior", Cents(7_000)),
            Err(DataError::DuplicateGradeName("senior".into()))
        );
        assert_eq!(d.grades()[0].name, "JUNIOR");
        assert_eq!(
            d.update_grade(Uuid::new_v4(), "Ghost", Cents(1)),
            Err(DataError::GradeNotFound)
        );
    }

    // ----- starting meetings -----

    #[test]
    fn start_snapshots_rates_and_validates_name() {
        let (mut d, junior, senior) = data_with_grades();
        assert_eq!(
            d.start_meeting("  ", "", &[], 0),
            Err(DataError::Meeting(MeetingError::BlankName))
        );
        assert!(d.meetings().is_empty());

        let id = d
            .start_meeting("Weekly sync", "agenda", &[(junior, 3), (senior, 1)], 0)
            .unwrap();
        let m = d.meeting(id).unwrap();
        assert_eq!(m.name(), "Weekly sync");
        assert_eq!(m.notes(), "agenda");
        assert_eq!(m.rates().len(), 2);
        assert_eq!(m.status(), Status::Running);
        assert_eq!(m.burn_cents_per_hour(), Cents(3 * 6_000 + 12_000));
    }

    #[test]
    fn start_needs_at_least_one_grade() {
        let mut d = Data::default();
        assert_eq!(d.start_meeting("x", "", &[], 0), Err(DataError::NoGrades));
    }

    #[test]
    fn only_one_unfinished_meeting_at_a_time() {
        let (mut d, junior, _) = data_with_grades();
        let first = d.start_meeting("one", "", &[(junior, 1)], 0).unwrap();
        assert_eq!(
            d.start_meeting("two", "", &[], MIN),
            Err(DataError::ActiveMeetingExists)
        );
        d.meeting_mut(first).unwrap().pause(MIN).unwrap();
        assert_eq!(
            d.start_meeting("two", "", &[], 2 * MIN),
            Err(DataError::ActiveMeetingExists),
            "a paused meeting still blocks a new one"
        );
        assert_eq!(d.active_meeting().unwrap().id(), first);

        d.meeting_mut(first).unwrap().finish(3 * MIN).unwrap();
        assert!(d.active_meeting().is_none());
        assert!(d.start_meeting("two", "", &[], 4 * MIN).is_ok());
        assert_eq!(d.meetings().len(), 2);
    }

    #[test]
    fn editing_or_deleting_a_grade_does_not_change_existing_meetings() {
        let (mut d, junior, senior) = data_with_grades();
        let id = d
            .start_meeting("m", "", &[(junior, 1), (senior, 1)], 0)
            .unwrap();
        let before = d.meeting(id).unwrap().clone();
        assert_eq!(before.cost_cents_at(HOUR), Cents(18_000));

        d.update_grade(senior, "Senior", Cents(20_000)).unwrap();
        d.update_grade(junior, "Renamed", Cents(1)).unwrap();
        d.delete_grade(senior).unwrap();

        let after = d.meeting(id).unwrap();
        assert_eq!(after, &before);
        assert_eq!(after.rates()[1].name, "Senior");
        assert_eq!(after.rates()[1].cents_per_hour, Cents(12_000));
        assert_eq!(after.cost_cents_at(HOUR), Cents(18_000));

        // and the meeting still offers the deleted grade's headcount controls
        d.meeting_mut(id)
            .unwrap()
            .adjust_headcount(senior, 1, HOUR)
            .unwrap();

        // a meeting started afterwards uses the new settings
        d.meeting_mut(id).unwrap().finish(HOUR).unwrap();
        let next = d.start_meeting("n", "", &[(junior, 1)], 2 * HOUR).unwrap();
        assert_eq!(d.meeting(next).unwrap().rates().len(), 1);
        assert_eq!(d.meeting(next).unwrap().rates()[0].cents_per_hour, Cents(1));
    }

    #[test]
    fn restore_after_load_pauses_only_running_meetings() {
        let (mut d, junior, _) = data_with_grades();
        let a = d.start_meeting("a", "", &[(junior, 1)], 0).unwrap();
        d.meeting_mut(a).unwrap().finish(10 * MIN).unwrap();
        let b = d.start_meeting("b", "", &[(junior, 1)], 20 * MIN).unwrap();

        assert_eq!(d.restore_after_load(), 1);
        assert_eq!(d.meeting(a).unwrap().status(), Status::Finished);
        assert_eq!(d.meeting(b).unwrap().status(), Status::Paused);
        assert_eq!(d.meeting(b).unwrap().elapsed_ms_at(100 * HOUR), 0);
        assert_eq!(d.restore_after_load(), 0, "idempotent");
    }

    // ----- home summary -----

    #[test]
    fn home_summary_empty() {
        let s = Data::default().home_summary(0);
        assert_eq!(s.total_elapsed_ms, 0);
        assert_eq!(s.total_cost, Cents(0));
        assert!(s.finished.is_empty());
        assert!(s.active.is_none());
    }

    #[test]
    fn home_totals_cover_finished_meetings_only() {
        let (mut d, junior, senior) = data_with_grades();
        // 1h at $60 + $120 = $180
        let a = d
            .start_meeting("a", "", &[(junior, 1), (senior, 1)], 0)
            .unwrap();
        d.meeting_mut(a).unwrap().finish(HOUR).unwrap();
        // 30m at $120 = $60
        let b = d.start_meeting("b", "", &[(senior, 1)], 2 * HOUR).unwrap();
        d.meeting_mut(b)
            .unwrap()
            .finish(2 * HOUR + 30 * MIN)
            .unwrap();
        // running meeting at $60/h, 1h in: excluded from totals
        d.start_meeting("c", "", &[(junior, 1)], 3 * HOUR).unwrap();

        let s = d.home_summary(4 * HOUR);
        assert_eq!(s.total_elapsed_ms, HOUR + 30 * MIN);
        assert_eq!(s.total_cost, Cents(18_000 + 6_000));
        assert_eq!(s.finished.len(), 2);

        let active = s.active.unwrap();
        assert_eq!(active.name, "c");
        assert_eq!(active.status, Status::Running);
        assert_eq!(active.elapsed_ms, HOUR);
        assert_eq!(active.cost, Cents(6_000));
    }

    #[test]
    fn total_equals_sum_of_listed_rounded_costs() {
        let (mut d, junior, _) = data_with_grades();
        // two meetings of 1 s at $60/h: each rounds to 2 cents
        for start in [0, HOUR] {
            let id = d.start_meeting("m", "", &[(junior, 1)], start).unwrap();
            d.meeting_mut(id).unwrap().finish(start + 1_000).unwrap();
        }
        let s = d.home_summary(10 * HOUR);
        assert_eq!(s.total_cost, Cents(4));
        assert_eq!(
            s.total_cost.0,
            s.finished.iter().map(|m| m.cost.0).sum::<i64>()
        );
    }

    #[test]
    fn finished_meetings_are_listed_newest_first() {
        let (mut d, junior, _) = data_with_grades();
        for (name, start) in [
            ("monday", 0),
            ("tuesday", 24 * HOUR),
            ("wednesday", 48 * HOUR),
        ] {
            let id = d.start_meeting(name, "", &[(junior, 1)], start).unwrap();
            d.meeting_mut(id).unwrap().finish(start + MIN).unwrap();
        }
        let names: Vec<_> = d
            .home_summary(100 * HOUR)
            .finished
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(names, ["wednesday", "tuesday", "monday"]);
    }

    #[test]
    fn data_serde_round_trip() {
        let (mut d, junior, _) = data_with_grades();
        let id = d.start_meeting("m", "n", &[(junior, 2)], 5).unwrap();
        d.meeting_mut(id).unwrap().pause(10).unwrap();
        let json = serde_json::to_string(&d).unwrap();
        assert_eq!(serde_json::from_str::<Data>(&json).unwrap(), d);
    }
}
