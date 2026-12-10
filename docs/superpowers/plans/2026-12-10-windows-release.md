# Windows Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> Execution: approved in chat by the author on 2026-12-10 with "empieza la
> implementacion"; executed natively in this session.

**Goal:** Every merge to `main` automatically publishes a GitHub release with
the Flatpak bundle and a Windows NSIS installer, versioned `YY.MM.DD` with a
letter suffix only in the tag from the second merge of the day on.

**Architecture:** A `version` job computes the release version deterministically
from the first-parent git history of HEAD in the Europe/Madrid timezone and
feeds the existing Linux jobs, a new `windows-latest` job building the NSIS
installer with `neifinance-mcp.exe` as a Tauri sidecar, and a final job that
creates the GitHub release with both assets. `db_path()` gains a Windows
`%LOCALAPPDATA%` branch.

**Tech Stack:** GitHub Actions, Tauri v2 bundler (NSIS), Rust, bash, node:test

**Spec:** Approved design in chat on 2026-12-10 (no separate spec document).

## Global Constraints

- Workflow triggers only on push to `main`; keep the existing `paths-ignore`.
- Version format `YY.MM.DD` without leading zeroes; first merge of the day has
  tag `vYY.MM.DD`, second `vYY.MM.DD` + `a`, third `b`, and so on. The letter
  only lives in the tag and installer filename, never in Cargo/Tauri versions.
- No new runtime dependencies; CI-only tooling is downloaded in the runner.
- Toolchain stays inside the devcontainer locally; nothing installed on the host.

## Review Focus

- `db_path()` on Windows without `LOCALAPPDATA` falls back to the Linux-style
  home path and finally the temp dir, never panics.
- Re-running the workflow for the same commit recomputes the same tag and
  clobbers release assets instead of failing on an existing release.
- A merge near midnight in Europe/Madrid gets the Madrid calendar date in both
  the Linux and Windows jobs because both consume the single `version` job.
- The Windows installer must contain `neifinance-mcp.exe` next to the app.
- A docs-only merge to `main` must not publish a release (paths-ignore).

---

### Task 1: Windows `db_path()` in core

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (`db_path()` at line 112, tests from line 1396)
- Test: same file, `#[cfg(test)]` module

**Interfaces:**
- Produces: private `fn db_path_from(override_db, xdg_data_home, local_appdata, home) -> PathBuf`
  with precedence override → XDG → LOCALAPPDATA → `~/.local/share` → temp dir.

- [ ] Step 1: Write failing tests for `db_path_from` precedence (override wins,
  XDG second, LOCALAPPDATA third, home fallback last).
- [ ] Step 2: Run `cargo test -p neifinance-core db_path` in the devcontainer; expect compile failure (helper missing).
- [ ] Step 3: Implement `db_path_from` and rewire `db_path()` to read
  `LOCALAPPDATA` only under `cfg(windows)`.
- [ ] Step 4: Run the same test plus the full core suite; expect PASS.

### Task 2: Release version script

**Files:**
- Create: `scripts/release-version.sh`
- Test: `tests/release-version.test.mjs`

**Interfaces:**
- Produces: script printing `version=YY.M.D` and `tag=vYY.M.D[suffix]` for HEAD,
  counting first-parent commits on HEAD's Europe/Madrid calendar day
  (index 0 → no suffix, 1 → `a`, 2 → `b`, …, 26 → `z`, 27 → `aa`).

- [ ] Step 1: Write a node test that builds a temp git repo with a commit at
  `2026-12-09T23:30:00Z` (Madrid: Dec 10) expecting `v26.12.10`, then a second
  commit that day expecting `v26.12.10a`.
- [ ] Step 2: Run `node --test tests/release-version.test.mjs`; expect FAIL (script missing).
- [ ] Step 3: Implement `scripts/release-version.sh`.
- [ ] Step 4: Run the test again; expect PASS.

### Task 3: Tauri Windows bundle config

**Files:**
- Create: `src-tauri/tauri.windows.conf.json`
- Create: `src-tauri/icons/icon.ico` (generated from `icon.png`)
- Modify: `.gitignore` (`src-tauri/binaries/`)

**Interfaces:**
- Consumes: sidecar file `src-tauri/binaries/neifinance-mcp-x86_64-pc-windows-msvc.exe`
  staged by CI.
- Produces: `bundle.active: true`, `targets: ["nsis"]`,
  `externalBin: ["binaries/neifinance-mcp"]`,
  `windows.nsis.installMode: "currentUser"`, languages `["Spanish", "English"]`.

- [ ] Step 1: Generate `icon.ico` from `icon.png` with icotool.
- [ ] Step 2: Write `tauri.windows.conf.json`.
- [ ] Step 3: Validate JSON parses and the schema fields match Tauri v2 docs.

### Task 4: Workflow — trigger, version job, Windows job, release job

**Files:**
- Modify: `.github/workflows/flatpak.yml`

**Interfaces:**
- Consumes: Task 2 script outputs `version`/`tag`; Task 3 config.
- Produces: workflow `Release` triggered only by push to `main`; jobs
  `version`, `build-binaries` (unchanged), `build-flatpak` (unchanged except
  `APP_VERSION` from needs), `build-windows`, `publish-release`,
  `deploy-pages` (unchanged).

- [ ] Step 1: Restrict `on.push.branches` to `[main]`, drop `workflow_dispatch`.
- [ ] Step 2: Add the `version` job (`fetch-depth: 0`, `TZ: Europe/Madrid`).
- [ ] Step 3: Add `build-windows` (`windows-latest`, Rust stable, build MCP,
  stage sidecar, stamp version into `tauri.conf.json`, `npx @tauri-apps/cli@2
  build --bundles nsis`, upload `*-setup.exe` artifact).
- [ ] Step 4: Add `publish-release` (`contents: write`, downloads both
  artifacts, renames installer to include the tag, `gh release create` or
  `gh release upload --clobber` if it exists).
- [ ] Step 5: Parse the YAML locally to validate syntax.

### Task 5: Docs

**Files:**
- Modify: `AGENTS.md` (state, `db_path()` rule, commands)
- Modify: `docs/poc-unsloth-test.md` (only lines the change makes stale)

- [ ] Step 1: Update the DB path rule and add the release pipeline description.
- [ ] Step 2: Update any stale pipeline/db_path lines in the PoC doc.

### Task 6: Verification

- [ ] Run `./scripts/in-dev.sh 'cargo test --workspace'`.
- [ ] Run `node --test tests/`.
- [ ] Run `bash scripts/mcp-smoke.sh`.
- [ ] Commit with explicit file list (exclude pre-existing `.codebase-memory/` edits).

## Self-Review

- Spec coverage: trigger (Task 4), release with both assets (Task 4), Windows
  installer + MCP (Tasks 3–4), version scheme (Task 2), `db_path` (Task 1),
  docs (Task 5). No gaps.
- Review Focus lines map to Tasks 1, 2, 4 as noted inline.
- Types: script outputs `version`/`tag`; workflow jobs consume exactly those names.
