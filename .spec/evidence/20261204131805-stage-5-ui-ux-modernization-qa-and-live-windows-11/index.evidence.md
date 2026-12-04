---
id: evidence:kinekino/20261204131805
title: Stage 5 UI/UX modernization QA and live Windows 11 verification
status: active
created: 2026-12-04T13:18:05Z
updated: 2026-12-04T13:18:27Z
rel:
  governs: [crates/kinekino-player-ui, crates/kinekino-settings-ui, crates/kinekino-player/src/presentation/web_ui/styles]
---

# Stage 5 UI/UX modernization QA and live Windows 11 verification

## What was measured

Stage 2–5 UI/UX modernization changes across PRs #106, #107, #108, and #109 (`cbad886..4d8c8af`, 34 files, `+3579/-436`, `Cargo.toml`/`Cargo.lock`/`assets/` untouched) were verified against `main` (`4d8c8afc5283b0f68e5bca7c906916c2f84578c1`) on Windows 11 (`x86_64-pc-windows-msvc`, Rust `1.99.1`, NVIDIA GeForce RTX 2070 SUPER) and GitHub Actions Linux CI (`ubuntu-26.04`).

### 1. Merged PRs & CI Checks (#106–#109)

| PR | Scope & Merge Commit | Linux Required Checks & CI |
| --- | --- | --- |
| #106 | Shared tokens (`tokens.css`, `components.css`, `viewing.css`, `shared_tokens.rs`), commit `095897f`, merge `a6a7a3c` | `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`, `site`, `Windows compile gate`, `arks / policy-gate`, `arks / lease-guard` pass |
| #107 | Player UI/UX, context menu clamp, focus/keyboard & GPU smoke (`player.css`, `menu.rs`, `window/*`, `kinekino-app`, `kinekino-libmpv`), commit `dc34602`, merge `a10ee09` | `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`, `site`, `Windows compile gate`, `arks / policy-gate`, `arks / lease-guard` pass |
| #108 | Settings UI/UX (`settings.css`, `source.rs`, `session.rs`, `window.rs`, `modernization.rs`), commit `1af2666`, merge `2a70699` | `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`, `site`, `Windows compile gate`, `arks / policy-gate`, `arks / lease-guard` pass |
| #109 | Hidden `tabIndex` gating, `960x540` context menu `bottom_safe` clamp, `window/typing` split (`fix(player-ui)`), commit `8dbef3d`, merge `4d8c8af` | `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`, `site`, `arks / policy-gate`, `arks / lease-guard` pass |

### 2. Static, Structure & Automated Test Gates (`main` @ `4d8c8af`)

| Check | Command / Target | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all --check` | Pass (exit 0) |
| Clippy (Windows host) | `cargo clippy --workspace --exclude kinekino-platform-unix --all-targets --locked -- -D warnings` | Pass (exit 0; see Caveats for `kinekino-platform-unix`) |
| Structure & boundary lint | `cargo xtask lint-structure` | Pass (exit 0; `311 total, 311 allowlisted, 0 new, 11 fixed`, `r-dep: 0`) |
| Line-count limits (`<= 600`) | `crates/kinekino-player-ui/src/window/mod.rs` (597 lines), `crates/kinekino-player-ui/src/window/typing/mod.rs` (450 lines), `crates/kinekino-platform-windows/src/window/mod.rs` (159 lines) | Pass (all `<= 600`) |
| Spec validation | `cargo xtask spec-check` | Pass (exit 0; 0 errors) |
| Crate test suites (with `libmpv-2.dll`) | `kinekino-player-ui` (193 passed across 11 binaries, 3/3 runs), `kinekino-settings-ui` (26 passed across 4 binaries, 3/3 runs), `kinekino-player` (all passed), `kinekino-libmpv` (9 passed) | Pass (3x repeatability, 0 flakes) |
| Source & asset integrity audit | Whole diff `cbad886..4d8c8af`: authentic Meari 0.3 (`meari-native`, `blitz-dom`, `winit`), zero external web frameworks, all referenced SVGs verified in `assets/design/icons/` | Pass (CLEAN) |

### 3. Smoke Captures, 3x Repeatability & Live Windows 11 QA

| Check | Scope & Measurements | Result |
| --- | --- | --- |
| Player CPU smoke (3x) | `kinekino watch <smoke-clip> --renderer cpu --smoke --capture` | Pass 3/3 (`actual: "vello-cpu"`, `frames: 2`, `uploads: 3`, `remounts: 0`, `software_fallback: false`, `ok: true`) |
| Player GPU smoke (3x) | `--features window-gpu`, `kinekino watch <smoke-clip> --renderer gpu --smoke --capture` | Pass 3/3 (`actual: "vello-gpu"`, `adapter: "NVIDIA GeForce RTX 2070 SUPER (DiscreteGpu, Vulkan)"`, `frames: 2`, `uploads: 3`, `remounts: 0`, `software_fallback: false`, `ok: true`) |
| Settings GUI smoke (3x) | `kinekino settings gui --smoke --capture` | Pass 3/3 (`ok: true`, `rendered: 20`, validation banner shown on invalid `budget.confirm_ratio`) |
| Before/After 1:1 visual audit | 66 After PNGs (`ui_mockups` 17 screens + 3 smoke + 46 live captures) compared 1:1 against Before captures | Pass (0 P0/P1 defects; Stage 5 prior P0 `Tab 4` AccessKit panic and P1 `960x540` context menu seekbar overlap verified resolved) |
| Live Win11 multi-resolution & interaction (3x) | `960x540`, `1280x720`, `1920x1080`, Maximize (`3456x1408`) / Restore, Fullscreen (`F`, `3440x1440`); CPU & GPU `watch` (`Tab`/`Shift+Tab` 1..15, `Space`, `←/→`, `↑/↓`, `C/X/Z`, `Shift+F10`, `Ctrl+O`, `Esc`) and `settings gui` (grouped sections, sticky footer, checkbox & choice pill toggles, `Tab`/`Shift+Tab`, `Esc`) | Pass 3/3 runs (`Responding: True`, 0 panics, 0 flakes) |
| WCAG 2.1 AA contrast audit | Computed luminance contrast from `crates/kinekino-player/src/presentation/web_ui/styles/tokens.css`: text `>= 5.14:1` (`text` 12.37:1–18.08:1, `text-secondary` 8.56:1–10.27:1, `text-muted` 5.14:1–6.65:1, `on-accent`/`accent` 9.96:1, `danger-text` 8.29:1, `info-text` 6.71:1); UI controls & focus `>= 3.26:1` (`focus` `#f1d18a` 9.74:1–11.68:1, `border-control` `#6b7280` 3.26:1–3.57:1, `accent` on `chrome` 9.67:1) | Pass |

## How to read it

- **Verified facts:** PRs #106–#109 passed all Linux CI required checks (`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`), Windows compile gates (#106–#108), local static/structural gates, 3x repeatability across smoke/tests/live Windows 11 interactive checks, 1:1 Before/After comparison across 66 After PNGs (17 `ui_mockups` + 3 smoke + 46 live), WCAG 2.1 AA contrast thresholds, and whole-project diff integrity (`cbad886..4d8c8af`) with 0 P0/P1 defects and 0 flakes.
- **Non-blocking caveats:**
  1. `meari-native` UIA root label: Win32 `MainWindowTitle` displays `kinekino` / `smoke-test — kinekino` / `kinekino 설정`, while upstream `meari-native` Windows UIA root still reports `"Meari Native"` with 0 child UIA nodes (non-blocking upstream caveat).
  2. `browse-list` static overlay scrollbar: interactive list scrolling works; static Blitz capture omits the overlay scrollbar thumb (minor P2).
  3. CLI `--width`/`--height` flags absent: multi-resolution live checks (`960x540`, `1280x720`, `1920x1080`) resize the window via Win32 window sizing instead of CLI flags (minor P2).
  4. Windows path/platform test quirks outside UI scope: `kinekino-platform-unix` is Unix-only (excluded on Windows host `clippy --workspace`), and `kinekino-plugin-sdk` `manifest_validation_rejects_bad_fields` (`crates/kinekino-plugin-sdk/tests/golden_roundtrip.rs:62`) fails on Windows because `Path::new("/abs").is_absolute()` is `false` on Windows. Neither crate was modified in PRs #106–#109, and both are covered on Linux CI (`lint`, `test (ubuntu-26.04)`).
- **Unverified / Pending:** **소유자 실화면 최종 품질 승인 대기** — per `AGENTS.md` and [[sot:kinekino/governance]], automated checks, smoke captures, and agent-operated live QA do not substitute for owner live-GUI visual quality approval.
- **Skill lookup:** `modootoday/spec-authoring/sot-authoring` | 적용: 관측 사실·미검증·보류 경계 분리 및 검증 명령 명시 | 버림: `evidence` 문서에 `check_cmd` 신규 추가(증거 번들 형식 유지).
