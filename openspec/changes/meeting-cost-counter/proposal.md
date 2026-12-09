# Proposal

## Why

Meetings feel free because nobody sees the bill. A live counter that shows dollars accruing as the clock runs, based on who is actually in the room and what each grade costs per hour, makes the cost of a meeting visible while it happens and leaves a record afterwards. It is also a small, well-bounded project for learning Rust with Tauri.

## What Changes

- New cross-platform desktop app built with Tauri (Rust core) and a React + TypeScript frontend. The project starts from an empty repository.
- **Settings page**: define grades (name) and a dollar-per-hour rate for each.
- **Live counter page**: a stopwatch-style clock plus a ticking dollar amount. Requires a name or description, has a notes field, and has `+` / `-` controls per grade to change headcount while the meeting runs. Supports start, pause, resume and finish.
- **Home page**: total hours and total dollars across all finished meetings, a list of past meetings, and a "New counter" action.
- Meetings are stored as an append-only event log (start, headcount changes, pause, resume, finish). Elapsed time and cost are always derived by replaying that log, so headcount changes over time are tracked exactly.
- Grade rates are frozen into each meeting when it starts. Later edits or deletions in Settings never alter existing meetings.
- Money is held as integer cents. Data is persisted to a local JSON file behind a storage abstraction so a database can replace it later.

Out of scope: SQLite or any database, cloud sync or multi-device, crash recovery of a running meeting, user accounts, exports, per-person (rather than per-grade) tracking.

## Capabilities

### New Capabilities
- `grade-rate-settings`: create, edit and delete grades and their hourly rates.
- `meeting-counter`: the live meeting lifecycle (create with name, start, pause, resume, finish), per-grade headcount changes over time, notes, and the live ticking clock and cost display.
- `meeting-cost-calculation`: derive elapsed time and cost from a meeting's event log and frozen rate snapshot, using integer cents.
- `meeting-history`: the home page totals (hours, dollars), the past-meeting list with details, and the entry point to start a new counter.
- `meeting-storage`: local JSON persistence of settings and meetings, behind a replaceable storage interface.

### Modified Capabilities
<!-- None: the project has no existing specs. -->

## Impact

- New code: a Tauri app (`src-tauri/` Rust crate with a pure core module, a storage module and thin Tauri commands; a React + TypeScript frontend).
- New toolchain requirements: Rust (via `rustup`), Tauri CLI, Node and pnpm (Node and pnpm are already installed).
- New dependencies, to be settled in design: `serde` / `serde_json`, and a time library (e.g. `chrono` or `time`).
- No existing code, APIs or data are affected.
