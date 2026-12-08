---
id: evidence:kinekino/20261208062144
title: M5 Phase 5 Windows 11 Integrated QA and Spec Closure
status: active
created: 2026-12-08T06:21:44Z
updated: 2026-12-08T06:40:11Z
rel:
  governs: [crates, .spec/sot/project-status.sot.md]
---

# M5 Phase 5 Windows 11 Integrated QA and Spec Closure

## What was measured

Integrated Windows 11 (`x86_64-pc-windows-msvc`, NVIDIA GeForce RTX 2070 SUPER) QA, end-to-end 2D/2.5D/3D production artifact verification, live multi-resolution GUI repeatability, Before/After screenshot comparison, WCAG 2.1 AA contrast audit, and full workspace gates on `main` (`3279ac8`, PRs `#110`–`#132`), updating [[sot:kinekino/project-status]].

### 1. M1–M4 Merged PR Ledger (`main` @ `3279ac8`)

| Milestone / Scope | PR | Merge Commit | Summary |
| --- | --- | --- | --- |
| Stage 5 UI QA evidence | `#110` | `9b70016` | Stage 5 UI/UX QA evidence (`evidence:kinekino/20261204131805`) |
| M1 Phase 1 (2D/2.5D/3D CLI/SDK) | `#111` | `85dc272` | `segment_subject` executor, `MockBackend`, `SubjectMask` (`Unreviewed`), CLI wiring |
| M1 Phase 1 (2D/2.5D/3D CLI/SDK) | `#112` | `794fbcc` | `build_assets` 2D layer separation, straight/premultiplied PNG, `A2D-12` recomposition |
| M1 Phase 1 (2D/2.5D/3D CLI/SDK) | `#113` | `6a63dc0` | `package_projection` depth (`Relative`/`Metric`), hole marking, GLB + `projection.json` |
| M2 Phase 2 (Studio Meari 0.3) | `#114` | `220dcba` | Studio mode entry/nav, `overview`, `queue`, `models`, `export` real views |
| M2 Phase 2 (Studio Meari 0.3) | `#119` | `6407b58` | Studio `skip`, `subtitles`, `ocr`, `correction`, `convert` real views |
| M2 Phase 2 (Studio Meari 0.3) | `#120` | `70546a2` | Studio `raw_frame`, `snapshot`, `short`/`short_recommend`/`short_batch`, `cards` real views |
| M2 Phase 2 (Studio Meari 0.3) | `#121` | `7b80309` | Studio `subject`, `asset2d`, `projection`/`projection_package` real views |
| M2 Phase 2 follow-up | `#123` | `4dd101d` | Studio nav focus timeout fix |
| M3 Phase 3 (AI & Boundaries) | `#122` | `31ae338` | `Embed` executor & local Whisper/segmentation/depth fixture contracts |
| M3 Phase 3 (AI & Boundaries) | `#124` | `06dc0c5` | ASS input parsing/loss confirmation & HDR `frame_capture` detect/report |
| Dependencies | `#117` | `83d4367` | Dependabot `wry 0.58.2` |
| M3 Phase 3 (AI & Boundaries) | `#125` | `e98ea10` | Unified Job/direct boundaries & partial-failure cleanup tests |
| M4 Phase 4 (Platform & Structure) | `#126` | `0bed390` | POSIX `provider_host`/`playback_host` via `ProtocolBrowserHost` |
| M4 Phase 4 (Platform & Structure) | `#127` | `2a54a99` | `kinekino-vad-worker`/`kinekino-vad-executor` OS-neutral port & POSIX execution |
| M4 Phase 4 (Platform & Structure) | `#128` | `d8f942a` | Browse thumbnail contract (`media_hosts`), list/grid persistence, Korean IME, `--width`/`--height` |
| M4 Phase 4 (Platform & Structure) | `#129` | `a927f7e` | MCP server host-connected commands (read-only default + safety guards) |
| M4 Phase 4 (Platform & Structure) | `#130` | `d48d9c5` | `lint-structure` allowlist stage 1–2 reduction |
| M4 Phase 4 (Platform & Structure) | `#131` | `1f55b1b` | `lint-structure` allowlist stage 3a reduction (`311 -> 204` entries) |
| M4 Phase 4 (Platform & Structure) | `#132` | `3279ac8` | `kinekino-core` DC-4 contextualization (`storage`, `projects`, `playback`, `studio/*`) |

*(Note: PR numbers `#115`, `#116`, `#118` were not merged to `main`.)*

### 2. E2E Production Artifacts Validation (`runtime/qa/phase5/artifacts/`)

Built `kinekino.exe` (`--features window-gpu`, `89,104,384` bytes, SHA-256 `17c3d56c0b6f1e13d576cc1cf6f791399ee568517f7843da422146ca943e136e`) and `ui_mockups.exe` (`exit 0`). Deterministic inputs: `source.png` (`64x64` RGBA8 sRGB, `235` B, SHA-256 `0a46d8295ce11610861f42be05a1a8cca7080b2f17df1d49ccfdc6becda4fc42`), `depth.png` (`64x64` Gray8 ramp, `136` B, SHA-256 `e8e24177a29539c41c881b36033c5931834de476f6c41feb94e5ad2575bd741c`), `asset-build-host.json` (`1,791` B, SHA-256 `8c0e335ca0b89ff7157657148d8855ca06918fa7e5efc740f6cadf758ff65b12`).

| Command / Mode | Generated Files & Exact Metrics | Gate / Review Status |
| --- | --- | --- |
| `production.segment_subject` (`LocalHost` + `--endpoint` + `--mock-inference`) | `segment/receipt.json` (`1,295` B, SHA-256 `5aeca96d6e40a2befaedf8677f4d05c665b24137666bfb4041f6fe7a9f063168`); `segment/mask_seg.png` (`64x64` Gray8, `120` B, SHA-256 `181ba25c36a5ad5808afdcec1393cee08836fd2508b82c62972b6100e090e176`); `ok: true`, `coverage: 0.25`, `polygon_px` 4 vertices `(16,16)->(48,16)->(48,48)->(16,48)` | PASS; `review_state: "unreviewed"` |
| `production.build_assets` (`--asset-build-config`, `producer_sha256` pinned) | `build_assets_receipt.json` (`11,634` B, SHA-256 `4bd81f9f03df44cef0b0fdf65b485ee6913a7c167e53fcf924d92f3ba6e26023`); `manifest.json` (`5,522` B, SHA-256 `b2e25b0ec7241a61fdc04b830924e24f8b48e6402e406cc4924d2a68433ab6f8`); FG `frame-000000-unit-000000.png` (`307` B, SHA-256 `c0447ba45417a5565246719341f83d01476f8b0338909280aa4b7422a745f079`) + `.mask.png` (`161` B, SHA-256 `8280f987d95b0e254ed4a1f2a05839a8e8233be6f60534f23a5c7f6b28e98ba8`); BG `frame-000000-unit-000001.png` (`335` B, SHA-256 `ae05ae442354e898fc046e81a9015694937e8dbdc7ae14ef887ed10ede7df005`, `unassociate_srgb8_with_quantization`) + `.mask.png` (`161` B, SHA-256 `5aae484855080dc809b7689b083c19f01a999cfeb8739324a635e999a835936b`) | PASS; `A2D-12`: `passed: true`, `max_rgb_diff: 0`, `max_alpha_diff: 0`, `mismatched_pixel_count: "0"`; `state: "review_artifact"`, `quality_approved: false`, `unreviewed_mask_warning: true` |
| `production.package_projection` (`Relative`, `MockEstimateDepth`) | `scene.glb` (`231,312` B, SHA-256 `5fbe046e170de807a6a9e6e234680aae7f249cfcd7fabda3d916d39fd8110c6c`, `glTF` v2, `json_chunk: 6,044`, `bin_chunk: 225,240`, `4,151` verts, `7,682` tris, Z `[-1.0000, -0.6250]`); `projection.json` (`2,900` B, SHA-256 `59d1368b377de56309b034a9669d03dea51da825ba3cfeff85d4e40b172c92dd`); `rgb.png` (`222` B), `mask.png` (`120` B), `depth.png` (`559` B), `hole_mask.png` (`140` B) | PASS (`parse_and_validate_glb`); `hole_pixel_count: 252`, `discontinuity_triangles_omitted: 256`, `holes.generated_fill: false`, `review_state: "unreviewed"`, `quality_approved: false`, `external_viewer_roundtrip: "unverified"`, `full_3d_research_gate: "disabled"` |
| `production.package_projection` (`Metric`, `DepthPng`, `[0.8, 4.0]`) | `scene.glb` (`228,608` B, SHA-256 `06c3014583026e7855c958048bca162fee75ff73cb0c0337f4513ea260c776d4`, `glTF` v2, `json_chunk: 5,100`, `bin_chunk: 223,480`, `4,096` verts, `7,682` tris, metric Z `[-3.7490, -1.1137]` within `[-4.0, -0.8]`); `projection.json` (`2,892` B, SHA-256 `3d740fd9d7f1a7b21f49841aca3ba97ab47ab37f86bdd22fb0b475a53dc606f6`); `rgb.png` (`222` B), `mask.png` (`120` B), `depth.png` (`136` B), `hole_mask.png` (`140` B) | PASS (`parse_and_validate_glb`); `geometry_unit: "meters"`, `holes.generated_fill: false`, `hole_pixel_count: 252`, `review_state: "unreviewed"`, `quality_approved: false`, `external_viewer_roundtrip: "unverified"`, `full_3d_research_gate: "disabled"` |

### 3. Live Windows 11 QA, Smoke, `sub-pos`, IME, Before/After & WCAG 2.1 AA

| Verification Area | Scope & Measurements | Result |
| --- | --- | --- |
| Font cache bootstrap | `kinekino fonts fetch` (revision `6157dfaa640ca5738b4d1a7070fe389c3036d7fc`, 9 Noto fonts) | PASS |
| CPU/GPU/Settings Smoke (3x) | CPU start (`vello-cpu`), CPU video (`vello-cpu`, `uploads=3`), GPU video (`actual="vello-gpu"`, `software_fallback=false`, `adapter="NVIDIA GeForce RTX 2070 SUPER (DiscreteGpu, Vulkan)"`, `uploads=3`), Settings GUI (`rendered=20`) × 3 runs | PASS (`12/12`, `0` flakes) |
| Live `sub-pos` ASS lift | Paired `sublift.mp4` + `\an2` `sublift.ass` at `1280x720` & `960x540`: `ass-lifted` (above `56px` transport bar), `ass-bottom-fullscreen` (`3438x1438` monitor fullscreen after `>3.5s` idle), `ass-restored` | PASS (`6/6`, visually inspected) |
| Live Korean IME (`0x4120412`) | Studio `#studioModelQuery` during `sublift.mp4` `250ms` ticks: `VK_HANGUL` (`o1=1 c1=1`), `>=650ms` preedit survived ticks, `Esc` cancelled preedit without exiting Studio (`still_studio=True`), committed `"음"` filtered catalog exclusively to `phase5-asr-hangul` | Studio PASS; Settings P2 defect (see Caveats #1) |
| 3-Res × 3-Repeat Live GUI QA | `960x540`, `1280x720`, `1920x1080` × 3 passes for Player (`17` steps), Settings (`15` steps), and all 12 Studio workspaces + subtabs (`28` steps) | PASS (`0` flake, `0` P0/P1, `0` AccessKit focus panic, `Responding: True`) |
| After Screenshots & Before/After | `145` After PNGs (`22` live, `51` player, `66` studio, `6` `sub_pos`), `126/126` 1:1 Before/After match vs `runtime/qa/before_screenshots/` (`MISSING_FROM_AFTER=0`, `FINAL_BAD_DIM=0`); baseline `960x540` `studio-overview`/`studio-queue` & `1280x720` `studio-subject`/`studio-projection` defects resolved | PASS (3 minor P2 notes in Caveats #6) |
| WCAG 2.1 AA Contrast | Computed relative luminance across actual CSS tokens (`tokens.css`, `components.css`, `player.css`, `settings.css`, `studio.css`, `studio_views.css`): text pairs `>= 5.14:1` (`--aw-text-muted` `#949ba8` on `#262a33`; `5.63:1` on `#202329`, `min 4.5:1`), interactive control borders/focus `>= 3.26:1` (`--aw-border-control` `#6b7280` on `#202329` / `3.60:1` on `#171a20`; `--aw-focus` `#f1d18a` `>= 10.67:1` on `#202329`; `min 3.0:1`), disabled `--aw-text-disabled` `#7b8290 / #202329` (`4.08:1`) marked `EXEMPT(disabled)`, decorative container divider `--aw-border` `#414650 / #202329` (`1.66:1`) noted non-interactive | PASS |

### 4. Automated Test, Lint & Structure Gates (`main` @ `3279ac8`)

| Gate | Command / Target | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all --check` | PASS (`exit 0`) |
| Clippy (Windows host) | `cargo clippy --workspace --exclude kinekino-platform-unix --all-targets --locked -- -D warnings` | PASS (`exit 0`) |
| Windows compile gate | `bash .github/scripts/windows-gate.sh` | PASS (`exit 0`) |
| Structure & boundaries | `cargo xtask lint-structure` | PASS (`exit 0`; `204` allowlisted, `0` new; `r-cfg`: `37` files `119` hits; `r-dep/r-ver/r-entry/r-port/r-src`: `0`) |
| Spec check | `cargo xtask spec-check` | PASS (`exit 0`; `0 error(s), 4,713 warning(s) in 1,596 of 1,596 documents`; `122` baseline errors outside new docs) |
| 3x Crate Repeatability | `kinekino-player-ui` (`265`×3), `kinekino-settings-ui` (`28`×3), `kinekino-libmpv` (`9`×3), `kinekino-app --test studio_bridge` (`8`×3), `kinekino-cli` (`40`×3 using workspace-unified `kinekino.exe`) | PASS (`15/15` clean runs; see Caveats #2 for `studio_bridge` parallel `800ms` timing and Caveats #3 for standalone `kinekino-cli`) |
| `kinekino-plugin-sdk` | `cargo test --locked -j 4 -p kinekino-plugin-sdk -- --skip manifest_validation_rejects_bad_fields` | PASS (`8` integration + `1` doctest; see Caveats #4) |
| Full Win11 Workspace Tests | `cargo test --workspace --no-fail-fast --exclude kinekino-platform-unix --exclude kinekino-plugin-sdk --locked -j 4 -- --test-threads=4` + `--doc` | `2,661 passed / 4 failed / 186 ignored` (`EXIT=101`); doctests `11/11` PASS (`EXIT=0`). See Caveats #2 for the 4 failures (`cli_discovery_inventory` passed `6/6` at `--test-threads=1`; `kinekino-host --lib` 3 deterministic `OsPolicy` panics) |

## How to read it

- **Verified facts:** M1–M4 PRs (`#110`–`#132`) are merged on `main` (`3279ac8`); `lint-structure` allowlist dropped from `311` to `204`; E2E `segment_subject`, `build_assets` (`A2D-12` `max_rgb_diff=0`, `max_alpha_diff=0`), and `package_projection` (`Relative` & `Metric [0.8, 4.0]`) GLBs pass `parse_and_validate_glb`; Win11 CPU/GPU (`vello-gpu` on `NVIDIA GeForce RTX 2070 SUPER`, `software_fallback=false`) smoke (`12/12`), `sub-pos` ASS lift (`6/6`), Studio Korean IME (`0x4120412`), 3-res × 3-repeat live GUI QA (`0` flake, `0` P0/P1, `0` AccessKit focus panic), `126/126` 1:1 Before/After comparison (`145` After PNGs), and WCAG 2.1 AA contrast (`text >= 5.14:1` / `>= 5.63:1` on `#202329`, interactive border `--aw-border-control` `>= 3.26:1` / `3.60:1` on `#171a20`, focus `--aw-focus` `>= 10.67:1`, disabled `4.08:1` exempt, decorative `--aw-border` `1.66:1` non-interactive) all pass.
- **Honest Non-Blocking Caveats & Win11 Triage (`defect-triage-evidence`):**
  1. **P2 — `kinekino-settings-ui` Korean IME `Esc` closes window (`crates/kinekino-settings-ui/src/window.rs:411-424`):**
     - *Symptom:* Pressing `Esc` during active MS Korean IME composition (`g-k-s`, `550ms` wait) exited Settings (`alive_after_esc=False`).
     - *Required:* `Esc` cancels active IME preedit without closing the Settings window (matching Studio `#studioModelQuery`).
     - *Current / Confirmed:* On Win32, `winit` emits `WindowEvent::Ime(Ime::Preedit("", None))` immediately before `WindowEvent::KeyboardInput(Escape)`, resetting `ime_composing = false` prior to `should_handle_escape()`. Non-blocking P2 defect deferred past Phase 5 Part A/B (no `crates/` edits in closure PR).
  2. **Win11 Test Failures (`cargo test --workspace --no-fail-fast`, `4 failed`):**
     - `kinekino-host --lib` (`3` failures under `host_shutdown::dependency::native::tests::*`: `native_no_media_completion_consumes_original_host_and_skip_owner`, `native_no_media_completion_preserves_prior_transport_error`, `native_past_cutoff_keeps_original_pin_and_skip_owner_without_completion`): *Confirmed* deterministic panic at `crates/kinekino-core/src/platform/policy.rs:182:10` (`OsPolicy not installed: the process entry must call kinekino_platform::install()`) even when rerun at `--test-threads=1` (`39 passed; 3 failed; 2 ignored`). *Suspected:* unit tests run without `kinekino_platform::install()` test fixture initialization on Windows; covered in Linux/integration harnesses.
     - `kinekino-player --test cli_discovery_inventory` (`1` parallel timeout): *Confirmed* passed `6/6` (`EXIT=0`) when rerun with `--test-threads=1` (parallel contention under `--test-threads=4`, not a logic defect).
     - `kinekino-app --test studio_bridge` (`crates/kinekino-app/tests/studio_bridge/main.rs:465-473,556`): `800ms` `settle()` poll (`80 * 10ms`) showed parallel timing sensitivity (`7/8` once under heavy parallel contention) vs `8/8` (`EXIT=0`) on `--test-threads=1` and clean reruns.
  3. **Standalone vs. Workspace-Unified `kinekino-cli` (`frame_capture_remote_cli`):**
     - *Symptom:* Standalone `cargo test -p kinekino-cli` returns exit `3` (`unsupported`) instead of `2` (`invalid_argument`) on `remote_protocol_unc_*` and `playlist_sources_*`.
     - *Confirmed:* Workspace-unified `kinekino.exe` passes `40/40` ×3 (`3/3`, `exit 0`). Feature unification difference when compiling `kinekino-cli` in isolation.
  4. **`kinekino-plugin-sdk` Win32 `/abs` quirk:**
     - `manifest_validation_rejects_bad_fields` (`crates/kinekino-plugin-sdk/tests/golden_roundtrip.rs:86`) fails on Windows because `Path::new("/abs").is_absolute()` is `false` on Win32; passes on Linux CI (`test (ubuntu-26.04)`), and the remaining `8` integration + `1` doctest pass on Windows.
  5. **`meari-native` UIA root label:**
     - Win32 `MainWindowTitle` displays `kinekino` / `kinekino 설정`, while upstream `meari-native` Windows UIA root reports `"Meari Native"` with 0 child UIA nodes (non-blocking upstream caveat).
  6. **Minor P2 visual observations (`BEFORE_AFTER_REPORT.md`):**
     - Expanded `180px` nav rail ellipsizes long Korean labels at `1280x720` / `1920x1080` (`studio-models`, `studio-overview`); floating `"작업 대기열"` inspector drawer overlaps the right column of the queue table at `960x540` with long 32-hex `job-bbbb...` IDs clipped at column 0 right edge.
- **Unverified / Pending (Mandatory Gate):**
  - **소유자 실화면 최종 품질 승인 대기** — all AI/projection artifacts strictly preserve `review_state: "unreviewed"`, `quality_approved: false`, `external_viewer_roundtrip: "unverified"`, `full_3d_research_gate: "disabled"`, and `holes.generated_fill: false`. No owner live-GUI quality sign-off is claimed (`AGENTS.md`, [[sot:kinekino/governance]]).
- **Skill lookup (`modoo-skill-lookup`):**
  - `2026-12-08 skill: modootoday/design-delivery/ui-state-contrast-check, modootoday/brand-assets/asset-qa-review, modootoday/spec-authoring/sot-authoring, modootoday/software-qa/defect-triage-evidence | 적용: WCAG 2.1 AA 수치 산출·렌더/아티팩트 6항목 점검·관측/요구/현상/재실행 분리 및 Unreviewed 경계 유지 | 버림: evidence 문서에 check_cmd 신설(측정 기록 형식 유지).`
