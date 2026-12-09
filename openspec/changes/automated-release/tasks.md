# Tasks

## 1. Prepare stage

- [x] 1.1 Add `version` as a required `workflow_dispatch` input on `release.yml`, add a `prepare` job that derives `branch` (`release/v<version>`) and `tag` (`app-v<version>`) as job outputs, and verify `gh workflow run release.yml -f version=0.2.0` is accepted by `gh` (dry check with `--dry-run` if available, else local `actionlint`/YAML parse)
- [x] 1.2 In `prepare`, read the current version from `src-tauri/tauri.conf.json` and fail fast with a clear message when the `app-v<version>` tag or the `release/v<version>` branch already exists on the remote; verify the check runs on a fresh run and refuses a deliberately reused version
- [x] 1.3 In `prepare`, rewrite the version in all three files with one commit, push `release/v<version>`, and verify by inspecting the pushed branch (`git ls-remote`, then viewing the commit diff shows all three files changed and nothing else)

## 2. Validate stage

- [x] 2.1 Add a `validate` job gated on `needs: [prepare]` that checks out the release branch and runs `pnpm typecheck`, `pnpm test`, `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`, including the Linux system-libraries step; verify it runs and passes on the release branch (watch the first real run)
- [x] 2.2 Gate the four build jobs on `needs: [validate]` and point their `actions/checkout` at the release branch; verify by deliberately breaking a test on the branch (throwaway commit) that no build job starts, then removing the breakage

## 3. Build stages and tagging

- [x] 3.1 Replace every `tagName` / `releaseName` use of `github.ref_name` in the four build jobs with values derived from the `version` input (`tagName: app-v<version>`, `releaseName: <version>`), and verify the draft release is created with the right name once the first full run reaches its first build job
- [x] 3.2 In the final `macos-arm64` job, push tag `app-v<version>` pointing at the release branch head before `tauri-action` runs, and add `if: github.actor != 'github-actions[bot]'` to each top-level job so the tag-push event does not re-trigger the workflow; verify by reading the run list after a release (exactly one workflow run per release, not two)

## 4. Local wrapper

- [x] 4.1 Add a `release` npm script that wraps `gh workflow run release.yml -f version=<version> --ref main` and opens the run page; verify `pnpm release 0.2.0` starts a run from this machine

## 5. End-to-end verification

- [x] 5.1 Run the full pipeline for a real version end to end (`pnpm release <version>`), verify each of: the release branch exists with the bumped version, the draft release has installers for the configured targets, the tag points at the release branch commit, and only one workflow run exists
  - Fully verified for 0.2.10 (12 assets on draft `app-v0.2.10`): Windows x64 + arm64 (exe, msi), Linux amd64 + arm64 (AppImage, deb, rpm), macOS arm64 (.app tar.gz, .dmg); tag `app-v0.2.10` points at the release-branch commit; one workflow_dispatch run per version, no tag re-fire.
  - Scope note: the user dropped macOS Intel and added Windows/Linux arm64 mid-implementation, so the final matrix is macOS arm64 only. Three real bugs were found and fixed through these runs: the Ubuntu arm64 runner's stale apt index (dbus 404), tauri treating a merely-present APPLE_* env var as a signing request (fixed by splitting the macOS build into signed/unsigned steps), and tagging the dispatch SHA instead of the release-branch HEAD.
- [x] 5.2 Update `README.md` with the one-command release flow and the draft-publish step; verify the documented commands run exactly as written

## Workflow follow-up

- Archive the change once implementation is complete and verified.
