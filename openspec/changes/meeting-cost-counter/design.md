# Design

## Context

Greenfield repository: no code, no existing specs. See `proposal.md` for motivation and the `specs/` capabilities for required behavior. The author wants to learn Rust, so the design keeps the interesting logic in Rust and keeps the React frontend thin. The machine has Node and pnpm but no Rust toolchain yet.

## Goals / Non-Goals

**Goals:**
- Put all domain logic (time, cost, state transitions, persistence) in Rust, in a crate that is unit-testable without Tauri or a UI.
- Make cost exact (integer arithmetic) and reproducible (derived from history only).
- Keep Rust as the single source of truth for numbers, so the frontend never re-implements cost math.

**Non-Goals:**
- Database, sync, multi-user, installers beyond what `tauri build` produces by default.
- Surviving system clock changes or laptop sleep perfectly (see Risks).
- Generating TypeScript types from Rust (possible later).

## Decisions

### 1. Layout: Cargo workspace with a Tauri-free core crate

```
Cargo.toml                 workspace
crates/meeting-core/       model, event log, cost math, state machine, Store trait, JsonStore
src-tauri/                 Tauri app: managed state + thin #[tauri::command] fns
src/                       React + TypeScript (Vite)
```

`meeting-core` depends only on `serde`, `serde_json`, `uuid`, `thiserror`. `cargo test -p meeting-core` therefore skips compiling Tauri and its webview dependencies, which is the slow part. Alternative: one crate with a `core` module. Rejected because every test run would build Tauri.

### 2. Meetings are an append-only event log

```
Meeting {
  id, name, notes,                       // name and notes are plain mutable fields
  rates: Vec<GradeRate>,                 // frozen at start: { grade_id, name, cents_per_hour }
  events: Vec<Event>,                    // { at_ms: i64, kind: EventKind }
}
EventKind = Started | Paused | Resumed | Finished | Headcount { grade_id, delta: i32 }
```

Status, current headcount, elapsed time and cost are all derived by folding over `events`. This matches the spec requirement that headcount changes over time are tracked, and it makes the history view and cost-calculation tests trivial. Alternative: store segments `(start, end, burn_rate)`. Rejected because it must be re-derived to show who joined or left, and it makes illegal states easier to store.

A state machine in core validates every appended event, rejecting illegal ones with typed errors: pause when not running, resume when not paused, any event after `Finished`, and a headcount that would go below zero. Headcount changes are allowed while paused.

### 3. Time and cost arithmetic

- Timestamps are `i64` unix milliseconds. The clock is injected (`now_ms` passed in), so tests never sleep and no time library is needed in core. Formatting for display happens in TypeScript.
- A new event's timestamp is clamped to be no earlier than the last event, so a backwards wall-clock jump never yields negative durations.
- Cost accumulates exactly as `headcount_rate_cents_per_hour x duration_ms` in an `i128` accumulator, and is divided by 3,600,000 with round-half-up once at the end. This gives the "round once" behavior in `meeting-cost-calculation` (e.g. 1 s at $60/h is 1.67 c, shown as 2 c).
- Money is `Cents(i64)`. Rates are entered as dollars in the UI and parsed as a decimal string into cents, never via `f64`. Alternative: the `rust_decimal` crate. Rejected as unnecessary because integers are sufficient and are a good Rust lesson.

### 4. Rust is the source of truth; the UI polls for ticks

React calls a `get_active_totals` command about every 250 ms while a meeting is running. Rust computes `elapsed_ms` and `cost_cents` at its own `now` and returns them. IPC is local and cheap at this rate, and the cost math exists in only one place. Alternatives: (a) mirror the math in TypeScript, rejected because the duplicate logic can drift and floats are tempting; (b) have Rust push `emit` events from a background thread, deferred as a good later Rust exercise but more moving parts than needed now.

### 5. Draft is frontend-only; Rust sees a meeting at Start

The "new counter" form (name, notes, initial headcount) is held in React state. `start_meeting(name, notes, initial_headcount)` validates the name, snapshots current grades and rates, and appends `Started` plus one `Headcount` event per non-zero grade, all with the same timestamp. This means no persisted draft state, and unfinished meetings are only ever running or paused.

### 6. Tauri layer: managed state and thin commands

`AppState { data: Mutex<Data>, store: Box<dyn Store + Send>, load_error: Option<String> }`, registered with `.manage(...)`. Each command locks, calls a core function, saves through the store, and returns a DTO that the UI can render. Core errors are mapped into one serializable `AppError` for the frontend. Commands:

| Area | Commands |
|---|---|
| Settings | `list_grades`, `add_grade`, `update_grade`, `delete_grade` |
| Meeting | `start_meeting`, `adjust_headcount`, `pause_meeting`, `resume_meeting`, `finish_meeting`, `set_notes`, `get_active_totals` |
| Home | `get_home_summary` (totals, list, active meeting), `get_meeting` (details and timeline) |

The "at most one unfinished meeting" rule is enforced in core, not in the UI.

### 7. Storage: trait plus atomic JSON file

```
trait Store { fn load(&self) -> Result<Data, StoreError>; fn save(&self, data: &Data) -> Result<(), StoreError>; }
JsonStore { path }   // data.json under the Tauri app data dir
```

`Data { schema_version, grades, meetings }` is serialized as a single file rewritten on every change (a few KB, so cost is irrelevant). `save` writes to `data.json.tmp`, fsyncs, then renames over the target, so an interrupted save leaves the old or new complete file. A missing file loads as empty `Data`. An unparseable file returns `StoreError::Corrupt`: the app then enters a read-only error state, shows the message, and never saves, so the original file is not overwritten. `schema_version` exists so a future migration to SQLite has a hook. Alternative: `tauri-plugin-store`. Rejected because it hides exactly the Rust and serde work the author wants to learn, and it would couple storage to Tauri.

### 8. Restoring an unfinished meeting

On load, if a meeting's last event is `Started` or `Resumed`, core appends a synthetic `Paused` event at the timestamp of its last recorded event. Time the app was closed is therefore never billed. Because every event is persisted immediately, the loss is bounded to the time since the last event of that meeting. The synthetic event is saved so the log stays honest.

### 9. Frontend

Vite + React + TypeScript, `react-router` with three routes (`/`, `/counter`, `/settings`), plain CSS, and local hooks for state with no state library. A single `api.ts` wraps `invoke` with hand-written types mirroring the DTOs. Money arrives as integer cents and is formatted for display only. Alternative: generate types with `ts-rs` or `specta`. Deferred because it adds a build step; drift risk is small with about ten DTOs.

## Risks / Trade-offs

- **Wall-clock time can jump or pause** (NTP change, laptop sleep while running) → Backwards jumps are clamped; sleep counts as running time until the user pauses. Accepted for v1; a user-visible mitigation is the pause button.
- **Polling IPC every 250 ms** → Negligible locally; polling only runs while a meeting is running. Revisit with backend `emit` if it ever shows.
- **Whole-file rewrite per event** → Fine at personal scale; the `Store` trait allows swapping to SQLite if history grows.
- **Hand-mirrored TS types can drift from Rust DTOs** → Keep DTOs small; add `ts-rs` later if drift occurs.
- **Rust learning curve slows early progress** → Isolating pure logic in `meeting-core` with unit tests keeps compiler feedback fast and small.
- **Toolchain not installed** → The first task installs `rustup` and the Tauri prerequisites for macOS.
- **Frozen rates mean a typo in a rate cannot be fixed retroactively** → Accepted by design; no edit-past-meeting feature in this change.

## Migration Plan

None: greenfield. `schema_version` in the data file is the hook for later migrations (for example JSON to SQLite). Rollback is not applicable.

## Open Questions

- Should the live counter also be available as a small separate, always-on-top "mini" window? Because Rust owns the state and the UI only polls, a second window can reuse the same commands without a redesign. The current plan renders the counter as a page in the main window.
- App name, identifier and icon.
