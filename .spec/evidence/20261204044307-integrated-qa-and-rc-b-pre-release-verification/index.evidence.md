---
id: evidence:kinekino/20261204044307
title: Integrated QA and RC-B pre-release verification
status: active
created: 2026-12-04T04:43:07Z
updated: 2026-12-04T04:43:07Z
---

# Integrated QA and RC-B pre-release verification

## What was measured

Integrated verification executed on Windows 11 (`x86_64-pc-windows-msvc`, Rust `1.99.1`, NVIDIA GeForce RTX 2070 SUPER) and GitHub Actions Linux CI (`ubuntu-26.04`) across Phase A–F changes (PRs #98–#103) against `main` `6826943`:

| Check | Command / Target | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all --check` | Pass (exit 0) |
| Structure & boundary lint | `cargo xtask lint-structure` | Pass (exit 0; 0 new violations, `r-dep: 0`, `r-ver: 0`, `r-entry: 0`, `r-port: 0`, `r-src: 0`) |
| Spec validation | `cargo xtask spec-check` | Pass (exit 0; 0 errors in 1590+ docs) |
| Repository settings drift | `cargo xtask settings-drift --repo modootoday/kinekino` | Pass (exit 0; `live settings match the files`) |
| Repository hygiene | `cargo xtask repo-hygiene --repo modootoday/kinekino --days 14` | Pass (exit 0; 0 stale remote branches) |
| Windows compile gate | `bash .github/scripts/windows-gate.sh` (18 crates) | Pass (exit 0) |
| `libmpv` contract | `cargo test --locked -p kinekino-libmpv` (pinned `libmpv-2.dll`, SHA-256 `273c079b...8586738938452`) | Pass (8/8) |
| Player `libmpv` E2E | `cargo test --locked -p kinekino-player-ui --test libmpv_end` | Pass (2/2) |
| Windows WebView2 protocol contract | `cargo run --locked -p kinekino-browser --features webview2 --example demo_engine_webview2` | Pass (exit 0; `protocol-session Pass`, `child-session Pass`, 0 Fail) |
| Windows Credential Manager | `kinekino settings credentials` | Pass (`{"backing":"os","persistent":true}`) |
| Settings GUI smoke | `kinekino settings gui --smoke` | Pass (exit 0; Meari 0.3) |
| Player CPU vs GPU window compositing | `kinekino watch <clip> --smoke --renderer cpu|gpu` (`--features window-gpu`) | Pass: CPU `actual: "vello-cpu"`, `uploads: 2`, 805 ms; GPU `actual: "vello-gpu"`, `adapter: "NVIDIA GeForce RTX 2070 SUPER (DiscreteGpu, Vulkan)"`, `software_fallback: false`, `frames: 2`, 6246 ms; default build `--renderer gpu` exits 1 pointing to `--renderer cpu` |
| Portable Windows ZIP packager | `cargo xtask package-win --bin-dir <target> --out-dir <tmp> --check` | Pass (exit 0; built ZIP + `.sha256`, verified central directory against `package-payload.txt`, unpacked, ran `kinekino.exe plugins list`) |
| 3x flake hunt | 3 consecutive runs of `kinekino-source-host` (10), `kinekino-player-ui --lib` (29), `kinekino-platform-windows`, `kinekino-app` (`plugins_e2e` 2 + `plugin_worker_contract` 7 inside real Windows 11 AppContainer), `kinekino-cli` (`job_host_cli` 4 incl. `--serve-execution`/`--serve-review`) | Pass (3/3 runs, 0 flakes) |

## How to read it

- **Verified:** All Linux CI required checks (`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`), Windows compile gate, and Windows 11 real-hardware playback (`libmpv`), WebView2 protocol session, Credential Manager, AppContainer plugin sandboxing, Ed25519 minisign verification, discrete GPU Meari 0.3 compositing, POSIX `execution_host`/`review_host` ungating, OS-neutral `ProtocolBrowserHost`/`CdpSessionFactory`, and portable Windows ZIP packaging (`package-win --check`).
- **Out of scope / deferred (owner-gated):** macOS real-machine verification, release tags (`v*`, `plugin-sdk-v0.1.0`), crates.io publication, P7 live inference/model downloads, media downloads, allowlist stages 2–4, DC-4, UI mockup regeneration, and final human GUI/AI quality sign-off.
- **Skill lookup records:** Phase A/B/C/D/E `modoo-skill-lookup` queries returned no directly matching Rust systems/host/sandbox/GPU/xtask packaging skills (`skill: 없음`).
