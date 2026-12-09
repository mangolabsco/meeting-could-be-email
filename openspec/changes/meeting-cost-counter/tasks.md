# Tasks

## 1. Toolchain and scaffolding

- [x] 1.1 Install Rust with `rustup` and the macOS Tauri prerequisites; verify `rustc --version`, `cargo --version` and `pnpm --version` all print versions
- [x] 1.2 Scaffold the Tauri v2 app with the React + TypeScript template at the repo root; verify `pnpm tauri dev` opens a window showing the template page
- [x] 1.3 Convert to a Cargo workspace with a `crates/meeting-core` library crate (deps: `serde`, `serde_json`, `uuid`, `thiserror`) and make `src-tauri` depend on it; verify `cargo test -p meeting-core` runs (zero tests is fine) without compiling Tauri

## 2. Core: money, events and state machine (`meeting-core`)

- [x] 2.1 Implement `Cents`, a decimal-string-to-cents parser for dollar input, and `Event`, `EventKind`, `Meeting` and `GradeRate` types with serde; verify unit tests cover parsing `"120"`, `"135.50"`, rejecting `"-5"`, `"abc"` and `"10.999"`, and a serde round trip of a meeting
- [x] 2.2 Implement the meeting state machine (start, pause, resume, finish, adjust headcount, set name and notes) with typed errors and timestamp clamping; verify tests cover each illegal transition, headcount at zero, headcount while paused, and events after finish
- [x] 2.3 Implement derived values `status`, `headcount_by_grade`, `elapsed_ms_at(now)` and `cost_cents_at(now)` using the `i128` accumulator and a single round-half-up; verify tests reproduce the spec examples ($540.00 for one hour, $960.00 with the late Exec, pause excluded, zero headcount, 1 s at $60/h = 2 cents) and that a running meeting includes its open period
- [x] 2.4 Implement `Data`, grade add/edit/delete with validation (blank, case-insensitive duplicate, rate rules), meeting start with rate snapshot and name validation, the one-unfinished-meeting rule, and restore-as-paused on load; verify tests cover each rule plus that editing or deleting a grade leaves an existing meeting's rates unchanged
- [x] 2.5 Implement `home_summary` (finished-only totals of hours and cents, newest-first list, active meeting); verify tests for no meetings, active meeting excluded from totals, and ordering

## 3. Core: storage

- [x] 3.1 Define the `Store` trait and `JsonStore` with atomic write (temp file, fsync, rename) and `schema_version`; verify tests using a temp directory cover missing file loads empty, save-then-load round trip, and no leftover temp file after a successful save
- [x] 3.2 Make `load` return `StoreError::Corrupt` for unparseable content without modifying the file; verify a test that writes garbage, loads, expects the error, and asserts the file bytes are unchanged
- [x] 3.3 Add a store-contract test helper that runs the same action sequence against `JsonStore` and an in-memory `Store`; verify both produce identical results

## 4. Tauri backend

- [x] 4.1 Add `AppState` (mutex-guarded `Data`, boxed `Store`, optional load error) built in `setup` from the app data dir, apply restore-as-paused on load, and persist the synthetic pause; verify launching with a pre-seeded data file containing a running meeting shows it paused with totals up to its last event
- [x] 4.2 Implement a serializable `AppError` and the settings commands `list_grades`, `add_grade`, `update_grade`, `delete_grade`; verify with `cargo test` for the command logic and a manual `invoke` from the dev console that valid and invalid inputs return the expected result or error
- [x] 4.3 Implement the meeting commands `start_meeting`, `adjust_headcount`, `pause_meeting`, `resume_meeting`, `finish_meeting`, `set_notes` and `get_active_totals`, each saving through the store; verify each persists by restarting the app and observing the data
- [x] 4.4 Implement `get_home_summary` and `get_meeting` (details with timeline and frozen rates); verify the returned DTO against a seeded data file
- [x] 4.5 When the store reports a load error, make commands refuse to mutate or save and surface the message; verify launching with a corrupt `data.json` shows the error and leaves the file byte-identical

## 5. Frontend

- [x] 5.1 Add `react-router`, an `api.ts` wrapper over `invoke` with typed DTOs, a shared cents/duration formatter, and app shell navigation between Home, Counter and Settings; verify the three routes render and the formatter has unit tests (e.g. 54000 cents shows `$540.00`, 3,725,000 ms shows `01:02:05`)
- [x] 5.2 Build the Settings page (list, add, edit, delete grades with inline validation errors and an empty state); verify in the running app that all scenarios in `grade-rate-settings` behave as specified
- [x] 5.3 Build the new-counter form (name, notes, per-grade initial headcount with `+`/`-`, start button disabled with an error when the name is blank, link to Settings when no grades exist); verify starting with and without a name and with no grades
- [x] 5.4 Build the live counter view: clock and dollars driven by polling `get_active_totals` about every 250 ms, per-grade `+`/`-` (disabled at zero), burn-rate display, pause/resume, finish, and auto-saving notes; verify the display ticks, pause freezes it, resume continues from the same totals, and a headcount change alters the burn rate from that moment
- [x] 5.5 Build the Home page: totals, empty state, past-meeting list newest first, the active-meeting card with live ticking and return link in place of "New counter", and a meeting details view with notes, timeline and frozen rates; verify against a seeded set of meetings

## 6. Integration

- [x] 6.1 Walk through the whole flow in `pnpm tauri dev`: set grades, start a meeting with people, add and remove people, pause, resume, finish, edit notes, check Home totals, quit and relaunch; verify the numbers match a hand calculation and all data survives
- [x] 6.2 Run `cargo test --workspace`, `cargo clippy --workspace`, `pnpm tsc --noEmit` and the frontend tests; verify all pass with no warnings
- [x] 6.3 Run `pnpm tauri build`; verify a macOS app bundle is produced and launches
- [x] 6.4 Add a short `README.md` covering prerequisites, `pnpm tauri dev`, running tests and the data file location; verify the commands run exactly as written

## Workflow follow-up

- Archive the change once implementation is complete and verified.
