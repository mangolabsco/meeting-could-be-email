use thiserror::Error;

use crate::money::MoneyError;

/// Errors from the per-meeting state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MeetingError {
    #[error("meeting name must not be blank")]
    BlankName,
    #[error("meeting is not running")]
    NotRunning,
    #[error("meeting is not paused")]
    NotPaused,
    #[error("meeting is already finished")]
    Finished,
    #[error("headcount cannot go below zero")]
    NegativeHeadcount,
    #[error("grade is not part of this meeting")]
    UnknownGrade,
}

/// Errors from operations on the whole data set (grades, meetings).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DataError {
    #[error("grade name must not be blank")]
    BlankGradeName,
    #[error("a grade named \"{0}\" already exists")]
    DuplicateGradeName(String),
    #[error("invalid rate: {0}")]
    InvalidRate(#[from] MoneyError),
    #[error("grade not found")]
    GradeNotFound,
    #[error("meeting not found")]
    MeetingNotFound,
    #[error("a meeting is already in progress")]
    ActiveMeetingExists,
    #[error("define at least one grade in settings before starting a meeting")]
    NoGrades,
    #[error(transparent)]
    Meeting(#[from] MeetingError),
}
