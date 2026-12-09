# Meeting Could Be an Email

A desktop stopwatch that shows what a meeting costs while it happens. Set your grades and their hourly
rates, start a counter, adjust who is in the room with `+` / `-`, and watch the dollars tick. Finished
meetings add up on the home page.

Built with [Tauri](https://tauri.app) (Rust) and React + TypeScript. All cost logic lives in Rust; the
frontend only displays what Rust reports.

## Prerequisites

- Rust (via [`rustup`](https://rustup.rs)) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/)
  for your OS (on macOS: Xcode Command Line Tools)
- Node.js and [pnpm](https://pnpm.io)

## Run

```sh
pnpm install
pnpm tauri dev      # opens the app with hot reload
pnpm tauri build    # release build; on macOS the .app and .dmg land in target/release/bundle/
```

## Release

One command cuts a release: it creates a `release/v<version>` branch off `main` with the
version bumped, runs the full test suite on it, builds Windows, Linux and macOS installers
in sequence, attaches them to a **draft** GitHub Release named `<version>`, and tags
`app-v<version>`.

```sh
pnpm release 0.2.2    # or: gh workflow run release.yml -f version=0.2.2 --ref main
```

Then open the run's draft release, check the installers, and click **Publish**.
Re-running the same version fails fast (`branch/tag already exists`) — delete the old
release, tag and `release/v<version>` branch first if you truly want to redo a version.

## Test

```sh
cargo test -p meeting-core   # domain logic, storage and service; fast, does not compile Tauri
cargo test --workspace       # also tests the Tauri commands through Tauri's mock IPC
pnpm test                    # frontend (Vitest + Testing Library)
pnpm typecheck               # TypeScript
cargo clippy --workspace --all-targets -- -D warnings
```

The JSON the frontend receives is pinned by a golden file, `src/test/fixtures/contract.json`. The Rust test
`crates/meeting-core/tests/ui_contract.rs` checks it against the real service and the frontend tests render
the real pages from it. After an intentional change to what the backend sends, regenerate it with:

```sh
UPDATE_FIXTURES=1 cargo test -p meeting-core --test ui_contract
```

## Layout

```
crates/meeting-core/   domain logic: events, cost math, state machine, storage, service (no Tauri)
src-tauri/             Tauri shell: managed state and one thin command per user action
src/                   React + TypeScript UI
openspec/              specs and design for the app
```

## How it works

- A meeting is an append-only event log (start, pause, resume, headcount change, finish) plus the grade
  rates frozen when it started. Elapsed time and cost are always recomputed from that log, so headcount
  changes over time are tracked exactly and later edits in Settings never change past meetings.
- Money is stored as integer cents and rounded once, to the nearest cent, when a total is read.
- If the app is closed while a meeting is running, it comes back paused at the meeting's last recorded
  change, so time the app was closed is never billed.

## Your data

Everything is stored locally in one JSON file, `data.json`, in the app's data directory. On macOS that is
`~/Library/Application Support/com.mangolabs.meetingcouldbeemail/data.json`. Back it up by copying it.

If the file exists but cannot be read, the app shows a banner with the reason, disables changes and never
overwrites the file, so you can repair or restore it by hand.
