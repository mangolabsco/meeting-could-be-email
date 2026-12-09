# Design

## Context

`release.yml` was a four-job chain (windows → linux → macos-arm64 → macos-intel) triggered only by `app-v*` tag pushes, plus a `workflow_dispatch` trigger that does not work correctly by hand (`tagName` falls back to `github.ref_name`, which is the branch name on a manual run). Version `0.1.0` is written in three files: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json`. The build stages already attach bundles to a shared draft release via `tauri-apps/tauri-action`. See `proposal.md` for motivation.

## Goals / Non-Goals

**Goals:**
- One command (`gh workflow run release.yml -f version=X --ref main`, or `pnpm release X`) produces a draft release with installers for every platform, built from a branch that is verified by the full test suite first.
- The version input is the single source of truth for the release; the three files are rewritten mechanically from it.
- Reuses the existing rust-cache (`shared-key: tauri-meeting-cost`) in the new stages, so release builds are warm.

**Non-Goals:**
- Publishing the release automatically (it stays a draft; the user publishes by hand). Revisit if signing secrets are ever configured.
- Bumping the version on `main` itself, opening a merge-back PR, or maintaining a changelog.
- Retry-with-same-version semantics; re-running a version that already exists fails fast.
- Changing `build.yml`, the build order, or the bundle targets.

## Decisions

### 1. A `prepare` job computes everything downstream jobs need, via `outputs`

The prep job derives `branch: release/v<version>` and `tag: app-v<version>` from the input once, exposes them as job outputs, and pushes the release branch with the version bump. Downstream jobs read `needs.prepare.outputs.branch` instead of re-deriving.

Alternative considered: every build job bumps the version itself. Rejected: four places to keep in sync, and each build job would commit on the branch independently.

### 2. Version rewrite is a single committed change across all three files

A small `run` step does exact-string replacement of the old version with the new one in `tauri.conf.json`, `Cargo.toml`, and `package.json` (regex matched against the existing `0.1.0` pattern, so the format is preserved), then `git commit`s. The old version is read from `tauri.conf.json` at run time rather than hardcoded, so the input only needs the *new* version.

Alternative considered: `npm version` / `cargo-release` tooling. Rejected: they each manage only one file and add a dependency to the pipeline for what is three `sed`-class edits.

### 3. Validate runs on the release branch before any build

The existing test suite (`pnpm typecheck`, `pnpm test`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`) runs unchanged, gated on `needs: [prepare]`. Build jobs are gated on `needs: [validate]`, so a failing test never starts a 4-platform build. The validate job needs the Linux system libraries step (cargo test compiles the Tauri app), reusing the same `apt-get` block the build jobs have.

### 4. Build jobs check out the release branch, not `main`

Each build job sets `ref: ${{ needs.prepare.outputs.branch }}` on `actions/checkout`. Without this they would build `main`'s un-bumped code. The rust-cache shared key makes these warm from the smoke builds on `main`; a version-string-only diff does not invalidate the cache.

### 5. Tag is created in the final stage, with a bot guard

The final build job (`macos-arm64`; macOS ships arm64-only per user decision, with Windows and Linux adding arm64 alongside x64) pushes tag `app-v<version>` pointing at the release branch's commit. `tauri-action` then attaches to that existing tag rather than guessing one. A second `release.yml` trigger from this tag push is prevented by adding `if: github.actor != 'github-actions[bot]'` to the top-level jobs — the tag push event's actor is `github-actions[bot]`, so the re-run is skipped while manual and user tag pushes still work.

Alternative considered: no tag at all, draft release named by version only. Rejected: the release would not point at exact buildable source, and `tauri-action` creates tags against the default branch, which would tag the wrong commit (main, not the release branch).

Alternative considered: `github.actor != 'github-actions[bot]'` on the workflow's `on:` block. Rejected: `on:` accepts `if` only at job/step level, not on triggers.

### 6. Fail fast on reused versions

`prepare` checks `gh release view app-v<version>` and the remote tag and exits with an explicit message if either exists. No overwrite, no retry semantics — the user picks a new version or deletes the artifacts deliberately.

### 7. `pnpm release` wrapper is sugar, not logic

`"release": "gh workflow run release.yml -f version=$VERSION --ref main"` (plus opening the run page with `gh run view --web`). All real logic stays in the workflow; deleting the script loses nothing.

## Risks / Trade-offs

- [Workflow-file push requires `workflow` scope] → Already required to push the existing workflows; the SSH alias handles it.
- [A failed macOS stage leaves a draft release with only Windows/Linux bundles] → Accepted: the draft is not published, and re-running with a new version (or re-running the failed job from the Actions UI, since the branch/tag check passes only for the tag) recovers. Fail-fast in `prepare` is skipped when the tag is created by the same run's earlier attempt.
- [The version bump never lands on `main`, so the next release re-bumps from an older version] → Accepted and harmless because the input overrides whatever is in the files; `release/v*` branches are left for the user to merge or delete.
- [`cargo test --workspace` in validate needs Linux system libraries] → The apt-get step is included in validate unconditionally (it is cheap and the workflow currently only runs validate on Linux).
- [Tag created by bot still shows as a push event] → The `if` guard skips re-running but does not suppress the event; no other workflow listens to `app-v*` tags.

## Migration Plan

Push the workflow change; nothing on `main` changes until the first `gh workflow run`. The old tag-triggered path stops working (accepted in the proposal), so any in-flight `app-v*` habit must switch to the command. Rollback is `git revert` of the workflow commit.

## Open Questions

- Should the final stage also merge `release/v<version>` back to `main` (fast-forward or PR)? Deferred: the version input makes this cosmetic today; revisit if the divergence becomes confusing.
