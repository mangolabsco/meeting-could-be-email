//! A meeting is an append-only event log plus a frozen snapshot of grade rates.
//! Status, headcount, elapsed time and cost are always derived by replaying the
//! log, so evaluating the same log at the same instant gives the same answer.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::MeetingError;
use crate::money::Cents;

const MS_PER_HOUR: i128 = 3_600_000;

/// A grade's name and hourly rate, copied into a meeting when it starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeRate {
    pub grade_id: Uuid,
    pub name: String,
    pub cents_per_hour: Cents,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    Started,
    Paused,
    Resumed,
    Finished,
    Headcount { grade_id: Uuid, delta: i32 },
}

/// One recorded change, stamped with unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub at_ms: i64,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Paused,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    id: Uuid,
    name: String,
    notes: String,
    rates: Vec<GradeRate>,
    events: Vec<Event>,
}

/// Result of folding the event log up to some instant.
struct Replay {
    status: Status,
    elapsed_ms: i64,
    /// Exact accrued cost in cents * milliseconds / hour. Divided and rounded once, last.
    cost_acc: i128,
    headcount: HashMap<Uuid, u32>,
    burn_cents_per_hour: i128,
}

impl Meeting {
    /// Starts a meeting: records `Started` plus one `Headcount` event per grade with a
    /// non-zero initial count, all at the same instant.
    pub fn start(
        id: Uuid,
        name: &str,
        notes: &str,
        rates: Vec<GradeRate>,
        initial_headcount: &[(Uuid, i32)],
        now_ms: i64,
    ) -> Result<Self, MeetingError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MeetingError::BlankName);
        }
        for &(grade_id, count) in initial_headcount {
            if !rates.iter().any(|r| r.grade_id == grade_id) {
                return Err(MeetingError::UnknownGrade);
            }
            if count < 0 {
                return Err(MeetingError::NegativeHeadcount);
            }
        }

        let mut events = vec![Event {
            at_ms: now_ms,
            kind: EventKind::Started,
        }];
        events.extend(
            initial_headcount
                .iter()
                .filter(|&&(_, count)| count > 0)
                .map(|&(grade_id, count)| Event {
                    at_ms: now_ms,
                    kind: EventKind::Headcount {
                        grade_id,
                        delta: count,
                    },
                }),
        );

        Ok(Self {
            id,
            name: name.to_owned(),
            notes: notes.to_owned(),
            rates,
            events,
        })
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    /// The grade rates frozen when the meeting started.
    pub fn rates(&self) -> &[GradeRate] {
        &self.rates
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn started_at_ms(&self) -> Option<i64> {
        self.events.first().map(|e| e.at_ms)
    }

    /// Set only once the meeting has finished.
    pub fn ended_at_ms(&self) -> Option<i64> {
        match self.events.last() {
            Some(Event {
                at_ms,
                kind: EventKind::Finished,
            }) => Some(*at_ms),
            _ => None,
        }
    }

    // ----- derived values -----

    pub fn status(&self) -> Status {
        self.replay(0).status
    }

    /// Current headcount per grade, in the order the grades were frozen.
    pub fn headcount(&self) -> Vec<(Uuid, u32)> {
        let replay = self.replay(0);
        self.rates
            .iter()
            .map(|r| {
                (
                    r.grade_id,
                    replay.headcount.get(&r.grade_id).copied().unwrap_or(0),
                )
            })
            .collect()
    }

    /// Cost per hour at the current headcount.
    pub fn burn_cents_per_hour(&self) -> Cents {
        Cents(self.replay(0).burn_cents_per_hour as i64)
    }

    /// Time spent running (paused time excluded) as of `now_ms`.
    pub fn elapsed_ms_at(&self, now_ms: i64) -> i64 {
        self.replay(now_ms).elapsed_ms
    }

    /// Exact accrued cost as of `now_ms`, rounded once to the nearest cent (half up).
    pub fn cost_cents_at(&self, now_ms: i64) -> Cents {
        let acc = self.replay(now_ms).cost_acc;
        Cents(((acc + MS_PER_HOUR / 2) / MS_PER_HOUR) as i64)
    }

    fn replay(&self, now_ms: i64) -> Replay {
        let rate_of: HashMap<Uuid, i128> = self
            .rates
            .iter()
            .map(|r| (r.grade_id, i128::from(r.cents_per_hour.0)))
            .collect();

        let mut replay = Replay {
            status: Status::Paused,
            elapsed_ms: 0,
            cost_acc: 0,
            headcount: HashMap::new(),
            burn_cents_per_hour: 0,
        };
        let mut running = false;
        let mut last_ms = 0_i64;

        let accrue = |replay: &mut Replay, dt_ms: i64| {
            replay.elapsed_ms += dt_ms;
            replay.cost_acc += replay.burn_cents_per_hour * i128::from(dt_ms);
        };

        for event in &self.events {
            if running {
                accrue(&mut replay, event.at_ms - last_ms);
            }
            match &event.kind {
                EventKind::Started | EventKind::Resumed => {
                    running = true;
                    replay.status = Status::Running;
                }
                EventKind::Paused => {
                    running = false;
                    replay.status = Status::Paused;
                }
                EventKind::Finished => {
                    running = false;
                    replay.status = Status::Finished;
                }
                EventKind::Headcount { grade_id, delta } => {
                    let count = replay.headcount.entry(*grade_id).or_insert(0);
                    let old = *count;
                    let new = (i64::from(old) + i64::from(*delta)).clamp(0, i64::from(u32::MAX));
                    *count = new as u32;
                    replay.burn_cents_per_hour += (i128::from(new) - i128::from(old))
                        * rate_of.get(grade_id).copied().unwrap_or(0);
                }
            }
            last_ms = event.at_ms;
        }
        if running {
            // A running meeting is evaluated up to now, never before its last event.
            accrue(&mut replay, now_ms.max(last_ms) - last_ms);
        }
        replay
    }

    // ----- state machine -----

    pub fn pause(&mut self, now_ms: i64) -> Result<(), MeetingError> {
        match self.status() {
            Status::Running => {
                self.push(now_ms, EventKind::Paused);
                Ok(())
            }
            Status::Paused => Err(MeetingError::NotRunning),
            Status::Finished => Err(MeetingError::Finished),
        }
    }

    pub fn resume(&mut self, now_ms: i64) -> Result<(), MeetingError> {
        match self.status() {
            Status::Paused => {
                self.push(now_ms, EventKind::Resumed);
                Ok(())
            }
            Status::Running => Err(MeetingError::NotPaused),
            Status::Finished => Err(MeetingError::Finished),
        }
    }

    /// Finishes a running or paused meeting.
    pub fn finish(&mut self, now_ms: i64) -> Result<(), MeetingError> {
        match self.status() {
            Status::Running | Status::Paused => {
                self.push(now_ms, EventKind::Finished);
                Ok(())
            }
            Status::Finished => Err(MeetingError::Finished),
        }
    }

    /// Adds `delta` people of a grade (negative to remove). Allowed while running or
    /// paused; while paused the change only affects cost after resume.
    pub fn adjust_headcount(
        &mut self,
        grade_id: Uuid,
        delta: i32,
        now_ms: i64,
    ) -> Result<(), MeetingError> {
        if self.status() == Status::Finished {
            return Err(MeetingError::Finished);
        }
        if !self.rates.iter().any(|r| r.grade_id == grade_id) {
            return Err(MeetingError::UnknownGrade);
        }
        if delta == 0 {
            return Ok(());
        }
        let current = self
            .headcount()
            .into_iter()
            .find(|&(id, _)| id == grade_id)
            .map_or(0, |(_, count)| count);
        if i64::from(current) + i64::from(delta) < 0 {
            return Err(MeetingError::NegativeHeadcount);
        }
        self.push(now_ms, EventKind::Headcount { grade_id, delta });
        Ok(())
    }

    /// Notes can be edited in any status, including after the meeting finished.
    pub fn set_notes(&mut self, notes: &str) {
        self.notes = notes.to_owned();
    }

    pub fn set_name(&mut self, name: &str) -> Result<(), MeetingError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MeetingError::BlankName);
        }
        self.name = name.to_owned();
        Ok(())
    }

    /// Used when loading saved data: a meeting that was running when the app closed is
    /// paused at its last recorded event, so the time the app was closed is never billed.
    /// Returns whether an event was added.
    pub fn restore_paused(&mut self) -> bool {
        if self.status() != Status::Running {
            return false;
        }
        let at_ms = self.events.last().map_or(0, |e| e.at_ms);
        self.events.push(Event {
            at_ms,
            kind: EventKind::Paused,
        });
        true
    }

    /// Appends an event, clamping its time so the log never goes backwards.
    fn push(&mut self, now_ms: i64, kind: EventKind) {
        let at_ms = self.events.last().map_or(now_ms, |e| e.at_ms.max(now_ms));
        self.events.push(Event { at_ms, kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    const HOUR: i64 = 3_600_000;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }
    const JUNIOR: u128 = 1;
    const SENIOR: u128 = 2;
    const EXEC: u128 = 3;

    fn rates() -> Vec<GradeRate> {
        vec![
            GradeRate {
                grade_id: id(JUNIOR),
                name: "Junior".into(),
                cents_per_hour: Cents(6_000),
            },
            GradeRate {
                grade_id: id(SENIOR),
                name: "Senior".into(),
                cents_per_hour: Cents(12_000),
            },
            GradeRate {
                grade_id: id(EXEC),
                name: "Exec".into(),
                cents_per_hour: Cents(30_000),
            },
        ]
    }

    /// 5 Junior + 2 Senior = $540/hour, started at t = 0.
    fn standard() -> Meeting {
        Meeting::start(
            id(100),
            "Weekly sync",
            "",
            rates(),
            &[(id(JUNIOR), 5), (id(SENIOR), 2)],
            0,
        )
        .unwrap()
    }

    #[test]
    fn serde_round_trip_preserves_meeting() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, 20 * MIN).unwrap();
        m.pause(30 * MIN).unwrap();
        m.set_notes("decided to cancel the standing meeting");

        let json = serde_json::to_string(&m).unwrap();
        let back: Meeting = serde_json::from_str(&json).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.cost_cents_at(HOUR), m.cost_cents_at(HOUR));
    }

    #[test]
    fn events_serialize_with_flat_type_tag() {
        let e = Event {
            at_ms: 5,
            kind: EventKind::Headcount {
                grade_id: id(JUNIOR),
                delta: -1,
            },
        };
        let v: serde_json::Value = serde_json::to_value(&e).unwrap();
        assert_eq!(v["type"], "headcount");
        assert_eq!(v["at_ms"], 5);
        assert_eq!(v["delta"], -1);
        let started = serde_json::to_value(Event {
            at_ms: 1,
            kind: EventKind::Started,
        })
        .unwrap();
        assert_eq!(started["type"], "started");
    }

    #[test]
    fn start_requires_a_name_and_known_grades() {
        let blank = Meeting::start(id(1), "   ", "", rates(), &[], 0);
        assert_eq!(blank.unwrap_err(), MeetingError::BlankName);

        let unknown = Meeting::start(id(1), "x", "", rates(), &[(id(99), 1)], 0);
        assert_eq!(unknown.unwrap_err(), MeetingError::UnknownGrade);

        let negative = Meeting::start(id(1), "x", "", rates(), &[(id(JUNIOR), -1)], 0);
        assert_eq!(negative.unwrap_err(), MeetingError::NegativeHeadcount);
    }

    #[test]
    fn start_records_started_then_initial_headcount_at_same_instant() {
        let m = Meeting::start(
            id(1),
            " Planning ",
            "",
            rates(),
            &[(id(JUNIOR), 3), (id(SENIOR), 0), (id(EXEC), 1)],
            1_000,
        )
        .unwrap();
        assert_eq!(m.name(), "Planning");
        assert_eq!(m.events().len(), 3); // Started + Junior + Exec, zero count skipped
        assert!(m.events().iter().all(|e| e.at_ms == 1_000));
        assert_eq!(m.status(), Status::Running);
        assert_eq!(
            m.headcount(),
            vec![(id(JUNIOR), 3), (id(SENIOR), 0), (id(EXEC), 1)]
        );
        assert_eq!(m.burn_cents_per_hour(), Cents(3 * 6_000 + 30_000));
    }

    // ----- state machine -----

    #[test]
    fn illegal_transitions_are_rejected() {
        let mut m = standard();
        assert_eq!(m.resume(MIN), Err(MeetingError::NotPaused));
        m.pause(MIN).unwrap();
        assert_eq!(m.pause(2 * MIN), Err(MeetingError::NotRunning));
        m.resume(3 * MIN).unwrap();
        m.finish(4 * MIN).unwrap();

        assert_eq!(m.pause(5 * MIN), Err(MeetingError::Finished));
        assert_eq!(m.resume(5 * MIN), Err(MeetingError::Finished));
        assert_eq!(m.finish(5 * MIN), Err(MeetingError::Finished));
        assert_eq!(
            m.adjust_headcount(id(JUNIOR), 1, 5 * MIN),
            Err(MeetingError::Finished)
        );
        // rejected operations leave the log untouched
        assert_eq!(m.events().last().unwrap().kind, EventKind::Finished);
    }

    #[test]
    fn headcount_cannot_go_below_zero() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, MIN).unwrap();
        m.adjust_headcount(id(EXEC), -1, 2 * MIN).unwrap();
        let events_before = m.events().len();
        assert_eq!(
            m.adjust_headcount(id(EXEC), -1, 3 * MIN),
            Err(MeetingError::NegativeHeadcount)
        );
        assert_eq!(
            m.adjust_headcount(id(JUNIOR), -6, 3 * MIN),
            Err(MeetingError::NegativeHeadcount)
        );
        assert_eq!(m.events().len(), events_before);
        assert_eq!(
            m.adjust_headcount(id(99), 1, 3 * MIN),
            Err(MeetingError::UnknownGrade)
        );
    }

    #[test]
    fn headcount_can_change_while_paused() {
        let mut m = standard();
        m.pause(10 * MIN).unwrap();
        m.adjust_headcount(id(EXEC), 1, 11 * MIN).unwrap();
        assert_eq!(m.status(), Status::Paused);
        assert_eq!(m.headcount()[2], (id(EXEC), 1));
    }

    #[test]
    fn finish_works_from_running_and_paused() {
        let mut running = standard();
        running.finish(HOUR).unwrap();
        assert_eq!(running.status(), Status::Finished);
        assert_eq!(running.ended_at_ms(), Some(HOUR));

        let mut paused = standard();
        paused.pause(30 * MIN).unwrap();
        paused.finish(HOUR).unwrap();
        assert_eq!(paused.status(), Status::Finished);
        // finishing from paused keeps the totals as of the pause
        assert_eq!(paused.elapsed_ms_at(10 * HOUR), 30 * MIN);
        assert_eq!(paused.cost_cents_at(10 * HOUR), Cents(27_000));
    }

    #[test]
    fn notes_and_name_editable_after_finish() {
        let mut m = standard();
        m.finish(HOUR).unwrap();
        let cost = m.cost_cents_at(HOUR);
        m.set_notes("follow-ups: none");
        m.set_name("Renamed").unwrap();
        assert_eq!(m.notes(), "follow-ups: none");
        assert_eq!(m.name(), "Renamed");
        assert_eq!(m.cost_cents_at(HOUR), cost);
        assert_eq!(m.set_name("  "), Err(MeetingError::BlankName));
        assert_eq!(m.name(), "Renamed");
    }

    #[test]
    fn event_times_never_go_backwards() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, 10 * MIN).unwrap();
        // wall clock jumps back 5 minutes
        m.pause(5 * MIN).unwrap();
        let times: Vec<i64> = m.events().iter().map(|e| e.at_ms).collect();
        assert!(times.windows(2).all(|w| w[0] <= w[1]), "{times:?}");
        assert_eq!(m.elapsed_ms_at(0), 10 * MIN);
    }

    #[test]
    fn restore_pauses_a_running_meeting_at_its_last_event() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, 20 * MIN).unwrap();
        assert!(m.restore_paused());
        assert_eq!(m.status(), Status::Paused);
        // a day later: closed-app time is not billed
        let day_later = 24 * HOUR;
        assert_eq!(m.elapsed_ms_at(day_later), 20 * MIN);
        assert_eq!(m.cost_cents_at(day_later), Cents(18_000)); // 20 min at $540/h

        assert!(!m.restore_paused(), "already paused: nothing to do");
        let mut finished = standard();
        finished.finish(MIN).unwrap();
        assert!(!finished.restore_paused());
    }

    // ----- cost calculation -----

    #[test]
    fn constant_headcount_for_one_hour_costs_540_dollars() {
        assert_eq!(standard().cost_cents_at(HOUR), Cents(54_000));
        assert_eq!(standard().elapsed_ms_at(HOUR), HOUR);
    }

    #[test]
    fn late_exec_adds_to_burn_rate_from_that_moment() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, HOUR).unwrap();
        // $540 + ($840 x 0.5) = $960
        assert_eq!(m.cost_cents_at(HOUR + 30 * MIN), Cents(96_000));
        // cost already accrued is unaffected by the change
        assert_eq!(m.cost_cents_at(HOUR), Cents(54_000));
    }

    #[test]
    fn exec_leaving_stops_their_cost() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, 20 * MIN).unwrap();
        m.adjust_headcount(id(EXEC), -1, 35 * MIN).unwrap();
        // 20 min at 540 + 15 min at 840 + 25 min at 540 = 180 + 210 + 225 = $615
        assert_eq!(m.cost_cents_at(HOUR), Cents(61_500));
        assert_eq!(m.burn_cents_per_hour(), Cents(54_000));
    }

    #[test]
    fn paused_time_is_excluded_from_elapsed_and_cost() {
        let mut m = standard();
        m.pause(30 * MIN).unwrap();
        m.resume(45 * MIN).unwrap();
        // 30 min + 30 min running, 15 min paused
        assert_eq!(m.elapsed_ms_at(75 * MIN), HOUR);
        assert_eq!(m.cost_cents_at(75 * MIN), Cents(54_000));
        // while paused, nothing advances
        let mut p = standard();
        p.pause(30 * MIN).unwrap();
        assert_eq!(p.cost_cents_at(30 * MIN), p.cost_cents_at(5 * HOUR));
        assert_eq!(p.elapsed_ms_at(30 * MIN), p.elapsed_ms_at(5 * HOUR));
    }

    #[test]
    fn headcount_added_while_paused_counts_only_after_resume() {
        let mut m = Meeting::start(id(1), "x", "", rates(), &[(id(JUNIOR), 1)], 0).unwrap();
        m.pause(30 * MIN).unwrap(); // $30 accrued
        m.adjust_headcount(id(EXEC), 1, 40 * MIN).unwrap();
        m.resume(50 * MIN).unwrap();
        // pause cost nothing; after resume 1 Junior + 1 Exec = $360/h for 1h
        assert_eq!(m.cost_cents_at(50 * MIN), Cents(3_000));
        assert_eq!(m.cost_cents_at(50 * MIN + HOUR), Cents(3_000 + 36_000));
    }

    #[test]
    fn zero_headcount_advances_clock_but_not_cost() {
        let m = Meeting::start(id(1), "x", "", rates(), &[], 0).unwrap();
        assert_eq!(m.elapsed_ms_at(HOUR), HOUR);
        assert_eq!(m.cost_cents_at(HOUR), Cents(0));
    }

    #[test]
    fn running_meeting_includes_its_open_period() {
        let m = standard();
        assert_eq!(m.cost_cents_at(30 * MIN), Cents(27_000));
        assert_eq!(m.cost_cents_at(60 * MIN), Cents(54_000));
        // asking about a time before the last event never yields negative values
        assert_eq!(m.elapsed_ms_at(-5), 0);
        assert_eq!(m.cost_cents_at(-5), Cents(0));
    }

    #[test]
    fn one_second_at_sixty_dollars_an_hour_rounds_to_two_cents() {
        let m = Meeting::start(id(1), "x", "", rates(), &[(id(JUNIOR), 1)], 0).unwrap();
        assert_eq!(m.cost_cents_at(1_000), Cents(2)); // 1.67 cents
        // half-up: $60/h for 0.3s = 0.5 cents -> 1 cent; 0.299s -> 0.4983 -> 0
        assert_eq!(m.cost_cents_at(300), Cents(1));
        assert_eq!(m.cost_cents_at(299), Cents(0));
    }

    #[test]
    fn rounding_happens_once_not_per_interval() {
        // 3600 one-second running intervals separated by one-second pauses.
        // Exact: 3600 s of one Junior at $60/h = $60.00 = 6000 cents.
        // Rounding each 1.67-cent interval would give 3600 * 2 = 7200 cents.
        let mut m = Meeting::start(id(1), "x", "", rates(), &[(id(JUNIOR), 1)], 0).unwrap();
        let mut t = 0;
        for _ in 0..3_600 {
            t += 1_000;
            m.pause(t).unwrap();
            t += 1_000;
            m.resume(t).unwrap();
        }
        assert_eq!(m.elapsed_ms_at(t), 3_600_000);
        assert_eq!(m.cost_cents_at(t), Cents(6_000));
    }

    #[test]
    fn same_log_same_instant_same_answer() {
        let mut m = standard();
        m.adjust_headcount(id(EXEC), 1, 20 * MIN).unwrap();
        m.finish(50 * MIN).unwrap();
        let a = (m.elapsed_ms_at(HOUR), m.cost_cents_at(HOUR));
        let b = (m.elapsed_ms_at(100 * HOUR), m.cost_cents_at(100 * HOUR));
        assert_eq!(a, b, "a finished meeting no longer depends on 'now'");
        // 20 min at $540/h + 30 min at $840/h = $180 + $420
        assert_eq!(a, (50 * MIN, Cents(60_000)));
    }

    #[test]
    fn frozen_rates_ignore_unknown_grades_in_old_events() {
        // a deserialized log mentioning a grade outside the snapshot contributes nothing
        let json = format!(
            r#"{{"id":"{}","name":"x","notes":"","rates":[],"events":[
                {{"at_ms":0,"type":"started"}},
                {{"at_ms":0,"type":"headcount","grade_id":"{}","delta":3}}]}}"#,
            id(1),
            id(99)
        );
        let m: Meeting = serde_json::from_str(&json).unwrap();
        assert_eq!(m.cost_cents_at(HOUR), Cents(0));
    }
}
