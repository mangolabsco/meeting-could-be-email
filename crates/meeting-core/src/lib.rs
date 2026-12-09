//! Domain logic for the meeting cost counter. Deliberately free of Tauri so
//! `cargo test -p meeting-core` stays fast.

pub mod data;
pub mod error;
pub mod meeting;
pub mod money;
pub mod service;
pub mod store;

pub use data::{Data, Grade, HomeSummary, MeetingSummary};
pub use error::{DataError, MeetingError};
pub use meeting::{Event, EventKind, GradeRate, Meeting, Status};
pub use money::{Cents, MoneyError, parse_dollars};
pub use service::{
    AppError, ErrorKind, GradeDto, HeadcountInput, MeetingDto, MeetingGradeDto, Service,
    TimelineEventDto, TotalsDto,
};
pub use store::{JsonStore, MemoryStore, Store, StoreError};
pub use uuid::Uuid;
