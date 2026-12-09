# Proposal

## Why

Releasing currently requires three manual steps done in the right order — bump the version, tag, push — and the tag-based release workflow cannot be triggered from `main` at all (a manual dispatch names the release after the branch). One command that goes from "I want a 0.2.0" to "draft release with installers for every platform" removes the manual bookkeeping and the chance of tagging the wrong commit.

## What Changes

- New `prepare` stage in `.github/workflows/release.yml`, triggered by `workflow_dispatch` with a required `version` input: creates branch `release/v<version>` from `main`, rewrites the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json` in one commit, pushes the branch, and fails fast if the tag `app-v<version>` or the branch already exists.
- New `validate` stage: runs the existing test suite (`pnpm typecheck`, `pnpm test`, `cargo test --workspace`, `cargo clippy -D warnings`) on the release branch before any build starts.
- Build stages (Windows x64 + arm64, Linux amd64 + arm64, macOS arm64) now run against the release branch, with `tagName`/`releaseName` derived from the `version` input instead of `github.ref_name`, and each attaches its bundles to a shared draft release.
- Tag `app-v<version>` is created against the release branch's commit in the final macOS stage, guarded so the tag-push event does not re-trigger the workflow (`github.actor != 'github-actions[bot]'` condition).
- Optional local wrapper: `pnpm release <version>` npm script that invokes `gh workflow run release.yml -f version=<version> --ref main` and opens the run page.
- **BREAKING** (workflow behavior only): `workflow_dispatch` now requires a `version` input; pushing `app-v*` tags manually no longer triggers a release build.

## Capabilities

### New Capabilities

(none — this change touches only GitHub Actions configuration, which is build/CI tooling rather than application behavior; the change sets `skip_specs: true`.)

### Modified Capabilities

(none, for the same reason.)

## Impact

- `.github/workflows/release.yml`: restructured from 4 sequential build jobs to a 7-job chain (prepare → validate → windows + windows-arm64 → linux + linux-arm64 → macos-arm64); `github.ref_name` uses replaced with version-input derivation.
- `.github/workflows/build.yml`: unchanged.
- `package.json`: adds a `release` npm script (wrapper only).
- No application code, specs, or data files change. Releases remain draft until published by hand.
