---
id: adr:kinekino/20261203171041
title: POSIX porting plan for review host IPC and named-pipe hosts
status: active
created: 2026-12-03T17:10:41Z
updated: 2026-12-03T17:12:59Z
rel:
  governs: [crates/kinekino-host/src]
  depends_on: [adr:kinekino/20261109021423, adr:kinekino/20261116151137]
---

# POSIX porting plan for review host IPC and named-pipe hosts

## Context

Following `adr:kinekino/20261109021423` (M5-4), `adr:kinekino/20261116151137` (pinned tool execution on POSIX), and PRs #47, #68–#72:

- `kinekino-player::assembly::review_playback` and `assembly::native_playback` already compile and pass unit tests on every target.
- `local_host` and `jobs` already run on Linux over the OS-neutral `kinekino_core::platform::ipc` port (Unix domain sockets on POSIX, named pipes on Windows).
- Inside `crates/kinekino-host/src/`, five host modes remain `#[cfg(windows)]`:
  1. `execution_host.rs` and `review_host.rs`: depend on `kinekino-player`'s named-pipe transport options and Windows-specific startup/shutdown wiring (`host_shutdown/dependency.rs`), not on Win32 GUI surfaces.
  2. `playback_host.rs` and `provider_host.rs`: depend on `BrowserProviderPort` (blocked on `adr:kinekino/20261109071720` WebView2 contract run on Windows #45).
  3. `native_host.rs`: depends on Win32 native GUI surfaces and stays Windows-only (`adr:kinekino/20261109021423`).

Issue #30 lists POSIX porting of review host IPC and the named-pipe host as larger follow-ups that each require an ADR before code slices begin.

## Decision

1. **Transport abstraction first (named-pipe host → `OsPolicy::ipc()`).**
   - Every host transport in `kinekino-host` (`execution_host`, `review_host`, `job_host`) binds through `kinekino_core::platform::ipc::LocalIpc` rather than Windows named-pipe handles directly.
   - Endpoint naming stays platform-neutral via `LocalIpc::endpoint_name` (Unix domain socket under `XDG_RUNTIME_DIR` or per-user runtime dir with `0600` permissions on POSIX; `\\.\pipe\...` on Windows).
   - `host_shutdown/dependency.rs` replaces Win32 handle checks with `OsPolicy::process()` peer/owner liveness probes.
2. **Review host IPC port sequence.**
   - Slice 1: Extract OS-neutral `TransportOptions` in `review_host/settings.rs` so `review_playback::start_transport` accepts `LocalIpc` endpoints on both Windows and Unix.
   - Slice 2: Ungate `execution_host` and `review_host` in `crates/kinekino-host/src/lib.rs` and `runner.rs` with Linux integration tests verifying ready-record emission, stdio JSON-line control, and clean `IncompleteTimelineCleanup` teardown.
   - Slice 3: Keep `playback_host` and `provider_host` gated until `adr:kinekino/20261109071720` completes the Windows WebView2 contract run (#45) and moves browser provider observers behind `ProtocolSession`.
3. **Never ungate without real tests on both platforms.**
   - Every ungated host mode must pass Linux CI (`test (ubuntu-26.04)`) and Windows compile gate (`windows-gate-pr.yml`) before merge, with real Windows execution tracked under `needs-windows-run`.

## Alternatives rejected

| Alternative | Why not |
|---|---|
| Duplicate `review_host` into a separate `review_host_unix.rs` | Forks shutdown and cleanup invariants (`IncompleteTimelineCleanup`) across OSes. |
| Ungate `playback_host` / `provider_host` alongside `review_host` | Violates `adr:kinekino/20261109071720` decision 5; no Unix browser provider implementation exists yet. |

## Consequences

- `execution_host` and `review_host` have a clear, test-first, slice-by-slice POSIX porting path without touching Win32 GUI hosts (`native_host`) or violating `adr:kinekino/20261109071720`.
- `kinekino-host` will lose two of its five remaining `#[cfg(windows)]` module gates once Slices 1–2 land.

## Reversal conditions

- Reconsider if `review_host` requires Win32-only media handle sharing semantics that cannot be expressed through `OsPolicy::fs()` / `OsPolicy::ipc()`.

## Record

- 2026-12-04: Slices 1–2 done (#98). Ungated `frame_tools::configured`, `execution_host`, and `review_host` in `kinekino-host` on POSIX over the OS-neutral `LocalIpc` transport and added cross-OS CLI integration tests in `crates/kinekino-cli/tests/job_host_cli.rs` (`--serve-execution` ready/RPC/stdin-EOF + structured `--serve-execution`/`--serve-review` error handling). Passed Linux CI (`test (ubuntu-26.04)`) and Windows compile gate.

