# Dayflow

Native Windows desktop CalDAV calendar client written in Rust. The owner runs a
personal CalDAV server (likely Radicale) shared with iPhone and other devices;
Dayflow reads and updates that calendar from a PC with a polished UI.

## Workflow

- The repo is the single source of truth. Record decisions in files
  (`docs/`, `PRPs/`), not only in chat. Commit before handing off.
- Product scope lives in `docs/PRD.md`; architecture and UI decisions in
  `docs/DESIGN.md` (UI follows GitHub Primer, screen brief in
  `docs/design-brief.md`); the PRD split into engineering features (IDs like
  `ICS-3`, deps, milestones) in `docs/FEATURES.md`.
- Every feature starts as a plan in `PRPs/<feature>.md` (see `PRPs/README.md`),
  written from PRD + DESIGN and reviewed by the owner **before** implementation.
- Deliver work as PRs for owner review. Talk to the owner in Vietnamese,
  concisely; code, comments and commit messages are in English.
- Apply skills automatically at each step: `engineering:architecture` for
  decisions/ADRs, `engineering:testing-strategy` when planning tests,
  `engineering:debug` for build/runtime errors, `engineering:code-review`
  before every commit/PR, `engineering:documentation` for README/docs.

## Stack

- Rust stable, edition 2024, Cargo workspace.
- GUI: [iced](https://iced.rs) 0.14 (Elm architecture, wgpu rendering). Why: `docs/DESIGN.md`.
- HTTP: `reqwest` with rustls. Async runtime: tokio (via iced's `tokio` feature).
- Config: TOML via `serde` in the per-user config dir (`directories`).

## Layout

```
crates/
  dayflow-core/    domain model (Calendar, Event, Todo) + AppConfig + pure logic (recur, layout, plan, notify). No IO beyond config file.
  dayflow-ical/    lossless iCalendar tree (byte-identical round trip) + mapping to core model + patch writer (edit.rs), new_event/duplicate (create.rs), VTIMEZONE.
  dayflow-caldav/  CalDAV client (PROPFIND/REPORT, PUT/DELETE with If-Match; calendar move = PUT + DELETE, save flow). Depends on core + ical.
  dayflow-app/     iced desktop app, binary `dayflow`. app.rs = state/update (app/edit.rs = form/dialog flow, app/settings.rs = Settings dialog), write_driver.rs = every write, autostart.rs = Run registry entry, startup.rs + splash_win.rs = startup splash, ui/ = views, ui/form/ = event form, ui/kit/ = Primer UI kit.
installer/         Inno Setup script (OPS-4); scripts/build-installer.ps1, test-installer.ps1.
docs/              PRD.md, DESIGN.md, FEATURES.md, to-do.md, images/
PRPs/              feature plans
```

Keep the dependency direction `app -> caldav -> ical -> core`. `ical` is only a dev-dependency of `app`; writes are prepared in `caldav` (PRP `safe-write`). UI code never talks
HTTP directly; network calls go through `dayflow-caldav` and run as `iced::Task`s.

## Commands

```sh
cargo run                                   # run the app (debug)
cargo test --workspace                      # all tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo build --release -p dayflow-app        # target/release/dayflow.exe
cargo deny check licenses                   # dependency license allowlist (deny.toml)
git tag v0.2.0 && git push origin v0.2.0    # publish a release (see docs/RELEASING.md)
```

CI (`.github/workflows/ci.yml`) runs fmt on Linux and clippy/test/release build
on `windows-latest`, uploading `dayflow.exe` and the installer (smoke-tested) as artifacts, and `cargo deny
check licenses` on Linux. A `changes` job (dorny/paths-filter) skips all other jobs
when a PR/push only touches `docs/`, `PRPs/` or `*.md` (except the design
`tokens.json` a kit test reads); skipped jobs count as passing. Pushing a tag `v*` runs `release.yml` (GitHub Release
with installer + zip + checksum); runbook in `docs/RELEASING.md`.

Radicale integration tests (`dayflow-caldav/tests/radicale.rs`, all `#[ignore]`):

```sh
eval "$(scripts/radicale-test.sh start)"    # installs Radicale 3.9.3 in a venv, seeds fixtures
cargo test -p dayflow-caldav --test radicale -- --ignored --nocapture --test-threads=1
scripts/radicale-test.sh stop
```

Edit one event on a scratch calendar (`--dry-run` prints the changed lines): `DAYFLOW_PASSWORD=... cargo run -p dayflow-caldav --example edit -- <url> <user> <href> --summary ... [--dry-run]`.

Probe a real server (never commit its URL): `DAYFLOW_PASSWORD=... cargo run -p
dayflow-caldav --example probe -- <url> <user> [--watch <seconds>]`.

Running the app on Linux (dev only) needs `libxkbcommon-x11-0`; headless
screenshots work with `Xvfb :99` + `DISPLAY=:99` (focus the window with
`xdotool windowfocus` before sending keys; config lives in `~/.config/dayflow/`,
set `[ui] timezone` to see events in the right zone; `DAYFLOW_PASSWORD` in debug; `DAYFLOW_FAKE_TRAY=1` in debug pretends there is a tray so closing the window hides to the tray, with `[notify] close_behavior = "background"`). UI kit gallery (debug only):
`cargo run -- --gallery` (`DAYFLOW_GALLERY_DARK=1`, `_DIALOG=1`, `_MENU=1`).

## Conventions

- No secrets in the repo. Server URL/username go in the user config file;
  the password goes to Windows Credential Manager (planned, `keyring` crate).
  `Credentials` must never print the password (`Debug` is redacted).
- Errors: `thiserror` in library crates, `anyhow` only in the binary.
- No `unwrap()`/`expect()` on IO or network results; `expect` is fine for
  invariants with a message.
- New behaviour comes with unit tests; CalDAV code is tested against a local
  Radicale (`pip install radicale`).
- Colors, type sizes, borders, shadows and control metrics live **only** in
  `crates/dayflow-app/src/ui/kit/` (Primer tokens, ADR D6). Views compose kit
  components; no `color!` or control px values outside `kit/`. Token values are
  generated: `python3 scripts/gen-kit-tokens.py`.
- Keyboard focus is app-owned (`kit::focus::FocusChain`): each screen lists its
  Tab order and routes Tab/Enter/Esc; components take a `focused` flag.

## Status

- 2026-12-05: codebase skeleton. Window with sidebar + navigable month grid,
  config load/save, CalDAV client shell (no requests yet).
- 2026-12-06: `dayflow-ical` (PRP `ics-lossless`): lossless parser/writer,
  `EventResource` model in core, ICS -> domain mapping, fixtures in
  `crates/dayflow-ical/tests/fixtures/` (hand-made, anonymised; never commit real `.ics`).
  Decision D5: own parser, not the `icalendar` crate. Not wired to CalDAV yet.
- 2026-12-06: `caldav-read` done (PRP `caldav-read`, PR #12): discovery,
  `fetch_events`, pure `SyncState` refresh logic, `probe` example, Radicale
  tests + CI job, `secrets.rs` (Credential Manager), file logging. No UI; not
  wired into `app.rs` (that is `week-view`).
- 2026-12-06: Design v1 export is in `docs/design/v1/` (tokens in
  `ds/primer/tokens.json`, component styles in `dayflow.css`).
- 2026-12-06: PRP `ui-kit` implemented (KIT-1..8): `ui/kit/` with light/dark
  tokens, calendar colors (AA-guaranteed tint), fonts, Octicons, controls,
  Dialog/Popover/Select/Tooltip/Notice, `FocusChain`, dev gallery. Skeleton moved
  to the kit; `ui/style.rs` removed. Pending owner check on Windows: S1 font
  weight/digits, 125-150% scale, keyboard-only pass (see PRP).
- 2026-12-07: PRPs `week-view`, `safe-write`, `event-form`,
  `planning-interactions`, `plan-mode` drafted (owner review pending; open
  questions listed at the end of each PRP).
- 2026-12-07: PRP `release` approved (OPS-5: tag `v*` -> GitHub Release with zip).
- 2026-12-07: PRP `release` implemented (OPS-5): `release.yml`, static CRT, cargo-deny/about, `docs/RELEASING.md`. Pending: trial tag `v0.1.0-rc.1` by owner.
- 2026-12-07: bug DE001 (#20, garbled button labels on Windows 11) fixed (PR #21,
  `docs/bugs/DE001.md`): weight 500 on Segoe UI Variable renders wrong glyphs, so
  `typography::safe_weight` snaps that family to 400/600. Pending owner check on Windows. Bug reports live in `docs/bugs/DE<nnn>.md`.
- 2026-12-07: PRP `week-view` implemented (M2, read-only): `core::recur` (rrule on
  wall-clock), `core::layout`, `UiState` in config, Setup screen, sync driver,
  sidebar/header, canvas week+day grid with travel strips, popover, status banners.
  Pending owner check on Windows (see PRP "Kết quả triển khai"; spike S3 timezone name).
  Merged as PR #22; small open follow-ups N1/N2 (`+N` at max height, grid lines
  through chips) are listed in the PRP.
- 2026-12-07: PRP `safe-write` re-checked against the week-view code (section
  "Cập nhật sau week-view", U1-U9; new question Q5).
- 2026-12-07: PRP `safe-write` approved (Q1-Q5 defaults).
- 2026-12-07: PRP `safe-write` implemented (M3 data layer, no UI): `core::change`
  (EventChange/diff/conflict_rows), `core::pending` (PendingWrites, WriteQueue),
  `ical::edit` (lossless patch, REC-2/3), `ical::create` (new_event/duplicate),
  `ical::vtimezone`, `caldav::write`/`save` (If-Match everywhere, `412` ->
  Conflict, `403` -> Forbidden not Auth), `SyncState::upsert/remove` + tombstones,
  example `edit`, 12 Radicale write tests, ADR D7. Finding: Radicale 3.9.3 ignores
  `If-Match` on `MOVE`; DE010: moves are now PUT + DELETE, no MOVE. Pending owner: manual
  checklist on a scratch calendar, spike S3 (Windows zone name), `DAYFLOW_REAL_ICS` run.
- 2026-12-07: PRP `event-form` re-checked against the safe-write code (section
  "Cập nhật sau safe-write", V1-V17), then approved (Q1-Q10 defaults; TRV-2 moved into it).
- 2026-12-07: PRP `event-form` implemented (M3 UI): create/edit form (`ui/form/`:
  date/time/travel fields, validation, keyboard), `write_driver.rs` (prepare/save,
  optimistic overlay, Edit then Move, conflict/failure reactions), dialogs
  (delete, discard, conflict compare table), popover Sửa/Xoá, header "Tạo",
  OPS-3 (exe icon + version, `scripts/gen-app-icon.sh`). Pending owner check on Windows
  (checklist in the PR / PRP "Thủ công").
- Headless screenshots: install `mesa-vulkan-drivers` and run with
  `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json` (wgpu on lavapipe);
  the tiny-skia fallback draws tall dialogs' shadows over their content.
- 2026-12-08: PRP `planning-interactions` implemented (M4): `ui/grid/interaction.rs`
  (pure gesture machine, state in `MainState.gesture`), drag move/resize/copy
  (`Alt` or `Ctrl`), click-drag and double-click to create, auto-scroll, `Ctrl+D`,
  `Delete`/`N`/`Enter`/`Esc`, Tab walks events (`FocusStop::Grid`), TRV-3
  `layout::travel_conflicts`, `app/drag.rs`. Drag writes are `Origin::Quick`
  (optimistic, notice on failure); an event being saved cannot be dragged (Q6).
  Pending owner check on Windows (Alt menu, spike S2).
- 2026-12-08: PRP `plan-mode` implemented (M5, PLAN-1..4): `core::plan`
  (`plan_today` 04:00 cutoff, `day_summary`, reminder), `Cols::plan` (fixed
  read-only "Hôm nay" column + own time column), `app/plan.rs` + `ui/plan.rs`
  (key `P`, `1`/`3`, `[`, `Esc`; drag today -> tomorrow copies; `[plan] reminder`
  banner). Pending owner check on Windows (PRP "Thủ công").
- 2026-12-08: roadmap update: P1-NOTIF dropped (Apple Calendar already notifies),
  OPS-4 (installer) before P1-DARK, new UI-9 custom title bar (later, no PRP).
  Small unplanned items live in `docs/to-do.md`.
- 2026-12-08: PRP `installer` (OPS-4) drafted: Inno Setup 7, per-user, autostart via
  `HKCU\...\Run` + `--minimized`, ask before removing data on uninstall. Approved 2026-12-09 (Q1-Q11 defaults).
- 2026-12-09: PRP `installer` implemented (OPS-4, ADR D8): `installer/dayflow.iss`
  (per-user, Start menu, autostart task, uninstall step with a checkbox to remove data), `cli.rs`
  (`--minimized`, `--forget-credentials`), build + smoke test scripts in CI and
  release. Owner checked on Windows 2026-12-09: OK.
- 2026-12-09: PRP `dark-mode` approved (Q1-Q7 defaults) and implemented (P1-DARK): `[ui] theme` = system|light|dark (default follows Windows via `iced::system::theme_changes`), hot switch (grid `canvas::Cache` cleared), sidebar menu "Giao diện" with keyboard, dark calendar bar lifted to 3:1. Pending owner check on Windows (spike S1 system mode, S2 title bar when theme differs from Windows).
- 2026-12-10: PRP `titlebar` (UI-9, ADR D9) approved (Q1-Q5 defaults) and implemented: borderless window (`decorations: false`, `min_size` 960x640), caption buttons + drag/resize in `ui/kit/window_controls.rs`, header folds by width (`shell::header_layout`), F5 refresh. Pending owner spike on Windows 11 (shadow/corners, Aero Snap, autostart `--minimized`; PRP "Spike").
- 2026-12-10: defects DE002-DE006 fixed (`docs/bugs/DE002-DE006.md`): reminder wording with travel, Lucide car icon (popover + travel strip), grid hour height fills a tall window (`Cols.hour`, `responsive`), dialogs/popover capped to the window with fixed buttons. Pending owner check on Windows.
- 2026-12-11: PRP `sidebar-resize` (UI-10) approved (Q1-Q7 defaults) and implemented: drag the sidebar edge (200-360px, default 240, grid keeps >=600px), double-click resets, `[ui] sidebar_width` saved on release; `app/sidebar.rs` (pure clamp), `shell::with_sidebar`, `Dayflow::header_width` feeds `header_layout`. Pending owner check on Windows.
- 2026-12-13: UI-11 Settings implemented (PRP `settings`, ADR D11, design v3): `Ctrl+,`/gear opens a dialog (`app/settings.rs`, `ui/settings.rs`; kit `toggle`, `nav_list`, `dialog::split_dialog_layer`, `select::combo`); apply-at-once theme, timezone (hot), Plan reminder, autostart (`autostart.rs`, registry `HKCU\...\Run`, `winreg`), account (edit / forget password). Pending owner E2E check on Windows (PRP "Thủ công").
- 2026-12-13: P1-NOTIF reopened by owner, PRP `notifications` approved (Q1-Q11 defaults, ADR D10) and implemented (PR #48): `core::notify` (due alarms), `[notify]` config, `app/notify.rs` (15s tick, own fetch of upcoming events, `notify-state.tsv` dedupe, catch-up after sleep), `notify_win.rs` toast + `tray_win.rs` tray (Windows only, typechecked on `x86_64-pc-windows-msvc`), close dialog (`close_behavior`), AUMID `VN.Dayflow` registered at run time. The app is an `iced::daemon`: hiding to the tray closed the window (dropped the renderer); since OPS-7 it only hides it (instant reopen). Single instance: a second launch wakes the first (file lock + loopback port, `single_instance.rs`) and exits. Pending owner check on Windows (PRP spikes S1/S2/S4/S5).
- 2026-12-13: window bounds remembered (to-do, no PRP): `[ui.window]` (x, y, width, height, maximized) written 1s after the last move/resize/maximize; restored in `main::window_settings` via `app/window_state.rs` (pure `restore`/`capture`; monitors from `display-info`, Windows only). Off-screen/unplugged monitor -> centred; maximized keeps the earlier normal rectangle; minimized sentinels ignored. Pending owner check on Windows (second monitor, DPI 125-150%, `--minimized`).
- 2026-12-15: UI-12 mini month in the sidebar (PRP `mini-month`, design v4): `app/mini_month.rs` + `ui/kit/mini_month.rs`; click a day = anchor (via `after_navigation`, no extra fetch), arrows only move the cursor, collapse saved in `[ui] mini_month_collapsed`, faded in Plan mode; `month_grid`/`shift_*` moved to `core::view`; Lịch list is scrollable. Pending owner check on Windows.
- 2026-12-15: Settings "Thông báo nhắc nhở" toggle is live (`[notify] enabled`, applies at once: tick subscription follows the flag, tray icon created/removed). Pending owner check on Windows.
- 2026-12-16: Settings > Khởi động: "Khởi động thu nhỏ" toggle (sub-option of autostart; registry command with/without `--minimized`). `--minimized` with a tray icon starts with no window (tray click opens one); without tray it minimizes to the taskbar. Pending owner check on Windows.
- 2026-12-16: PRP `performance` (OPS-6, ADR D12) approved (Q1-Q5 defaults) and implemented: `recur::fast_forward` (daily/weekly series no longer walk from DTSTART: rebuild 26 ms -> 0.3 ms for 40 old series), library logs at WARN, `rebuild`/`fetched events` debug timings, fetch prefetches 8 days each side (`PREFETCH_DAYS`), partial sync results don't rebuild, notify reads a precomputed `alarm_schedule` and checks every minute + a timer at the next alarm (no 15 s tick, `Message::NotifyTimer(id)`), refetches on ctag change (30 min max), `WGPU_POWER_PREF=low` set at the top of `main` (the only `unsafe`; workspace lint is `deny`). Perf probe: `cargo run --release -p dayflow-ical --example perf -- 2000 40 2016`. Pending owner check on Windows (PRP "Thủ công").
- 2026-12-16: PRP `memory` (OPS-7, ADR D13) approved and implemented: wgpu built with DX12 only on Windows (iced `wgpu-bare` + `wgpu` features per target; owner spike: 126 -> ~96 MB), the tray now only *hides* the window (closing it made the tray click take ~1 s to rebuild the renderer; autostart opens it hidden), `memory.rs` background mode 3 s after it hides (memory priority low, EcoQoS, one `EmptyWorkingSet`; second allowed `unsafe`), working set/private bytes in the log. CPU renderer (tiny-skia) rejected by owner (laggy at 4K 150%). Pending owner check on Windows (PRP "Thủ công").
- 2026-12-17: PRP `splash` (OPS-8, ADR D14, design v5) implemented: `splash_win.rs` (Win32/GDI popup on its own thread, pre-rendered PNG per theme and DPI from `ui/kit/splash.rs`, DWM corners/shadow/border) shown in `run_app` before iced (not with `--minimized`), closed by `Message::StartupFrame` (`window::frames()` while it is open), 15 s safety close; `startup.rs` logs `startup:` timings. Third allowed `unsafe`. Pending owner check on Windows (PRP "Kết quả triển khai").
- 2026-12-17: reminders/todos became feature group TODO (PRD R10, P1). PRP `todos` (ADR D15 proposed: `TodoResource` beside `EventResource`) and `docs/design-brief-todos.md` drafted and approved (Q1-Q10 answered on PR #62: UI name "Tác vụ", completed hidden by default, no recurring todos, design waits for v6). Implemented 2026-12-18 (design v6): `core::todo`, `ical::todo`, `caldav::save_todo`, `app/todo.rs`, `ui/todo_form.rs`, task rows in the grid, split "Tạo" button, sidebar "Tác vụ". Pending owner check on Windows/iPhone; toast for task alarms (Q8), grouping of 3+ tasks and drag into the all-day strip are not done (PRP "Kết quả triển khai").
- Next: owner checks on Windows.
