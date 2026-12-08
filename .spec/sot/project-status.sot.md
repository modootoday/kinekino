---
id: sot:kinekino/project-status
title: kinekino 현재 상태와 우선순위
status: active
created: 2026-10-29
updated: 2026-12-08T14:43:01Z
verify: manual
---

# kinekino 현재 상태와 우선순위

## Rule

이 문서는 kinekino의 현재 상태를 한 곳에서만 적는 정본이다. 다른 문서는 상태를 복제하지 않고 이 문서를 링크한다. 기준 시점은 2026-12-08, `main` `127055f`(PR `#110`–`#135` 병합; M5 Phase 5 Windows 11 통합 QA 근거 [[evidence:kinekino/20261208062144]], Phase C 테스트 신뢰성 보완 및 PR `#134`·`#135` 이후 Win11 재검증 근거 [[evidence:kinekino/20261208144301]]; 이전 Stage 5 UI/UX QA 근거 [[evidence:kinekino/20261204131805]], RC-B 통합 QA 근거 [[evidence:kinekino/20261204044307]])이다. 마일스톤 정의·완료 기준·조각별 기록은 [[plan:kinekino/20261031153240]]에, 기능 인벤토리(#)와 단계(P0~P9) 정의는 [[plan:kinekino/20261029151512]]에 있고 여기에는 상태만 적는다. 인벤토리 표의 행별 판정은 2026-10-29 시점 그대로라 현재 상태로 읽지 않는다.

- **우선순위:** 재생 핵심 → 플레이어 UI → 호스트·플러그인 경계 → 제작 기능과 구조 정리 → 마무리(로드맵 원칙). 리팩터링은 lint 예외 확대·허용치 완화·테스트 skip 없이 allowlist를 실제로 줄이는 방향으로만 한다.
- **구분:** 조각 병합, 실화면 확인, 마일스톤 닫힘은 서로 다른 판정이다. 아래에서 "완료"는 기록된 근거가 있는 것만, "미검증"은 실행 기록이 없는 것이다.

## 마일스톤 상태

|마일스톤|상태|남은 것|
|-|-|-|
|M1 재생 핵심|닫힘(2026-11-05). 실화면 보완 M1-V1~V3 완료(Linux X11). 엔진 자막 들어올림(`sub-pos`) Windows 11 실기 확인(`sublift.mp4` + `\an2` `sublift.ass` 1280×720·960×540 6/6, [[evidence:kinekino/20261208062144]]) 완료|**소유자 실화면 최종 품질 승인 대기**|
|M2 플레이어 UI|닫힘(2026-11-08, Linux X11). 단축키·우클릭 메뉴·재생목록 패널·OSD·설정 창 제목 줄·창/트레이 아이콘(#94) 및 UI/UX 현대화(PR #106–#109, [[evidence:kinekino/20261204131805]]) 완료. 스튜디오 Meari 0.3 실화면 19개 워크스페이스·유스케이스 연결(PR #114·#119–#121·#123), 탐색 썸네일(`media_hosts`)·목록/격자 영속화·한글 IME·`--width`/`--height` 지원(PR #128), Phase 5 Windows 11 3해상도×3회 실기 QA 및 145장 Before/After 대조 통과([[evidence:kinekino/20261208062144]])|**소유자 실화면 최종 품질 승인 대기**. macOS 창·트레이 아이콘(플랫폼 어댑터 대기), Wayland 트레이 미확인, 비차단 후속(`meari-native` UIA 루트 라벨, `browse-list` 정적 캡처 스크롤바 썸, Settings IME `Esc` P2 `window.rs:411-424`, 960×540 대기열 드로어 겹침·긴 라벨 말줄임 P2)|
|M3 호스트·플러그인 경계|열림. M3-1~M3-8 조각, 자격증명 저장소 제품 배선·Windows Credential Manager(#91) 완료. `provider_host`·`playback_host` POSIX 연결(PR #126), VAD OS 독립 포트·POSIX 실행 경로(PR #127), MCP 호스트 연결 명령(읽기 전용 기본·안전 가드, PR #129) 완료|macOS Keychain 어댑터 없음(macOS는 세션 대체로 동작), 실제 데스크톱 GUI 토큰 저장 확인 미실시|
|M4 제작 기능(CLI)|열림. M4-1~M4-10 조각(이슈 #30) 및 Phase 1·3 제작 파이프라인 완료: `segment_subject`(#111), `build_assets` 2D 레이어·`A2D-12` 재합성(#112), `package_projection` 2.5D/3D GLB + `projection.json`(#113), `Embed`·로컬 어댑터 계약 테스트(#122), ASS 입력/손실 확인·HDR 감지/보고(#124), Job/직접 호출 경계 일관화·부분 실패 정리(#125) 완료 및 Win11 E2E 산출물·`parse_and_validate_glb` 통과([[evidence:kinekino/20261208062144]])|**소유자 실화면 최종 품질 승인 대기**(`Unreviewed` 유지, `quality_approved: false`, `external_viewer_roundtrip: "unverified"`, `full_3d_research_gate: "disabled"`). P7 실모델 실측·과금·다운로드는 소유자 승인 후|
|M5 구조·플랫폼 정리|열림. M5-1~M5-8 구현·검증, `provider_host`/`playback_host` POSIX 연결(#126), VAD OS 포트 분리·POSIX(#127), `lint-structure` allowlist 1~3a단계 축소(311→204건, #130·#131), `kinekino-core` DC-4 컨텍스트화(`storage`·`projects`·`playback`·`studio/*`, #132) 완료|잔여 allowlist(`204`건, `r-cfg` 37파일 119건) 추가 축소 및 ID 이전(보류)|
|M6 마무리·배포 준비|RC-B 사전 완료(릴리스·태그·macOS 실기 제외), Phase 5 Windows 11 통합 QA([[evidence:kinekino/20261208062144]]), Phase C 테스트 신뢰성 보완 및 PR `#134`·`#135` 이후 Win11 재검증([[evidence:kinekino/20261208144301]]) 완료. `cargo xtask package-deb`(#88), `cargo xtask package-win --check`(#102), Windows 11 실재생·CPU/GPU 스모크·3해상도×3회 실기 QA·GLB/PNG E2E·전체 워크스페이스 176스위트(2,676/0) 검증 통과|**소유자 실화면 최종 품질 승인 대기**(`Unreviewed` 유지). macOS 실기(보류), 서명·설치 프로그램·릴리스·태그(보류). 아래 OS별 상태 참고|

## 게이트 상태

- **원격 CI:** `main` `127055f`(PR `#110`–`#135`; `#133` `09f6a9a` M5 Phase 5 QA 정본 마감, `#134` `d817d20` FFmpeg 지연 탐색·Win11 데드라인 안정화, `#135` `127055f` `review_source_cli` 60s 컷오프·RAII 임시 디렉터리 정리)까지 Linux 필수 체크 5종(`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`) 모두 녹색. `cargo-nextest` + `cdp_engine` 직렬화 + `playpilot` 캐싱 + ARM 주간/`main` 분리(#85) 적용 후 PR당 `test (ubuntu-26.04)` 약 5.5분. Windows 게이트 crate 변경 PR은 `.github/workflows/windows-gate-pr.yml`이 자동 실행(`#114`–`#135` 통과).
- **무인 운영 자동화:** `Settings drift` 오탐 해소(#81, #66 닫힘), `v-tags` ruleset 적용 완료(ruleset `28679742`, #83 닫힘), `repo-hygiene` 0건, Dependabot PR #75·#84·#117 병합, 주간 `Repository hygiene` 가동.
- **로컬 실기 검증(2026-12-08, Windows 11 PC, 기준선 `3279ac8`/`#133` `09f6a9a` [[evidence:kinekino/20261208062144]] + PR `#134`·`#135` 이후 `127055f` [[evidence:kinekino/20261208144301]]):**
  - `127055f` 게이트·테스트 재검증([[evidence:kinekino/20261208144301]]): `fmt`·`clippy`·`windows-gate.sh`·`spec-check`(0 error, closure 전 `1,596`개 문서 / closure 후 `1,597`개 문서)·`lint-structure`(`204` allowlisted, 0 new; `r-cfg` 37파일 119건) 모두 통과. `kinekino-host --lib host_shutdown::dependency::native::tests`(`3/0`), `kinekino-cli` FFmpeg CLI 3스위트(`frame_capture_hdr` `1/0`, `frame_capture_remote_cli` `4/0`, `rotation_vfr_cli` `2/0`, 합 `7/0`), `cli_discovery_inventory -- --test-threads=1`(`6/0`, `105.05s`, RAII `TempDirGuard` 비패닉 자가 정리로 잔여 `0`건), `kinekino-plugin-sdk`(`9/0`, Win32 `/abs` 차이로 `manifest_validation_rejects_bad_fields` 1건 skip — Linux CI `#134`·`#135` 통과), `--doc`(`11/0`), 전체 `--workspace --no-fail-fast --exclude kinekino-platform-unix --exclude kinekino-plugin-sdk --locked -j 4 -- --test-threads=4`(`176` 스위트, `2,676 passed, 0 failed, 186 ignored`, `exit 0`; 단독 `review_source_cli.rs`가 전체 실행 중 남긴 `review-source-cli-*` 3건은 사후 `0`건으로 정리) 모두 통과.
  - `3279ac8`(`#133` `09f6a9a`) 실화면·산출물 기준선([[evidence:kinekino/20261208062144]]): E2E `segment_subject` + `build_assets`(`A2D-12` `max_rgb_diff=0`, `max_alpha_diff=0`) + `package_projection`(`Relative`·`Metric [0.8, 4.0]` `scene.glb` `parse_and_validate_glb` 통과, `Unreviewed`·`quality_approved: false`·`external_viewer_roundtrip: "unverified"`·`full_3d_research_gate: "disabled"`·`holes.generated_fill: false` 유지), CPU/GPU/Settings 스모크 3회(`12/12`, `vello-gpu` / NVIDIA GeForce RTX 2070 SUPER, `software_fallback: false`), `sub-pos` ASS 들어올림(`6/6`), 스튜디오 한글 IME(`0x4120412`), 3해상도(960×540·1280×720·1920×1080)×3회 실창 인터랙션(`0` flake, `0` P0/P1, AccessKit 패닉 `0`건), 145장 After PNG(`126/126` 1:1 Before/After 대조), WCAG 2.1 AA 대비(실제 `tokens.css` 기준 텍스트 `>=5.14:1` / `#202329` 기준 `>=5.63:1`, 컨트롤 테두리 `--aw-border-control` `>=3.26:1` / `#171a20` `3.60:1`, 포커스 `--aw-focus` `>=10.67:1`, disabled `4.08:1` 면제, 비대화형 구분선 `--aw-border` `1.66:1`) 검증 완료(**소유자 실화면 최종 품질 승인 대기**). 비차단 후속 관측: `meari-native` UIA 루트 라벨, `kinekino-settings-ui` IME `Esc` P2(`window.rs:411-424`), 960×540 대기열 드로어 겹침·긴 라벨 말줄임 P2.
- **CLI 표면:** `capabilities.rs` `COMMANDS` 정의는 **118개**(`capture_mutation` 2개 포함 `kinekino capabilities` 실출력 120개)이며, 호스트 없이 `kinekino capabilities`를 실행하면 `version`, `capabilities`, `schema`, `subtitles.{convert,export_range,from_transcript,speakers,edit_speakers}`, `production.{capture_frame,export_snapshot}` 등 10개(최소 SDK 기준 3개)만 supported다. 나머지는 job host·`--project-root`·`--asset-build-config`·`kinekino watch` 같은 호스트 맥락에서 판정된다.

## OS별 상태

- **Linux:** 주 개발·검증 OS. X11 실화면 확인 완료. Wayland는 hosted 러너(헤드리스 sway 1.11)에서 창 매핑·가장자리 드래그·리사이즈 30/30 확인. 리사이즈 지연 p50이 실행마다 39ms·235ms로 달라 원인 미규명. 실제 GPU·분수 배율·다른 컴포지터는 미확인.
- **Windows:** Windows 11 실기 검증(2026-12-04, #45·#60 닫힘, [[evidence:kinekino/20261204044307]]), Stage 5 UI/UX 실기 QA(PR #106–#109, `4d8c8af`, [[evidence:kinekino/20261204131805]]), Phase 5 통합 QA(`main` `3279ac8`, PR `#110`–`#132`, [[evidence:kinekino/20261208062144]]), Phase C 테스트 신뢰성 보완(`main` `127055f`, PR `#134`–`#135`, [[evidence:kinekino/20261208144301]]) 완료 항목: `demo_engine_webview2` 통과, `kinekino settings gui --smoke` Meari 0.3 실화면 통과, `libmpv-2.dll` 실재생(`kinekino watch --smoke --capture` `uploads: 3`, `kinekino-libmpv` 9/9 ×3, `libmpv_end` 2/2, `sub-pos` ASS 들어올림 6/6) 통과, Meari 0.3 opt-in GPU 창 합성(`--features window-gpu`, `vello-gpu` / NVIDIA GeForce RTX 2070 SUPER, #101 및 Stage 5·Phase 5 각 3회) 통과, Credential Manager(#91)·AppContainer 기본 플러그인 샌드박스(#93, #100)·Ed25519 minisign 검증(#99)·창/트레이 아이콘(#94) 실기 테스트 통과, `cargo xtask package-win --check`(#102) 통과, `playpilot guard` 2단계(#60) 통과, Phase 5 E2E 2D/2.5D/3D 산출물(`A2D-12`·GLB `parse_and_validate_glb`), 3해상도 스튜디오·플레이어·설정 실창 인터랙션·테스트·스모크 3회 플레이크 점검 0건, PR `#134`·`#135` 이후 `host_shutdown::dependency::native::tests` `3/0`·FFmpeg CLI `7/0`·`cli_discovery_inventory` `6/0`·전체 `--workspace --test-threads=4` `176`스위트 `2,676/0` 통과. **소유자 실화면 최종 품질 승인 대기**(`Unreviewed` 유지). (`kinekino-platform-unix`는 Unix 전용이며 `kinekino-plugin-sdk` `manifest_validation_rejects_bad_fields`는 `/abs` Win32 경로 판정 차이로 Windows에서 skip하고 Linux CI `#134`·`#135` `test (ubuntu-26.04)`에서 검증된다.)
- **macOS:** 지원 판정(ADR)만 있다. 프로세스 시작 스탬프(IPC 선행 조건)는 2026-11-16 `proc_pidinfo`로 구현했고 `aarch64-apple-darwin` clippy만 통과했다(macOS 실행 미검증, 보류).

## 보류(사용자 지시 전에는 손대지 않음)

릴리스·태그(`plugin-sdk-v0.1.0` 포함)·crates.io 게시, macOS 실기 검증, P7 실제 추론 호출·과금·실모델 실측, 미디어 다운로드, 잔여 allowlist(`204`건)·DC-4 ID 이전 추가 범위, UI 시안 작업 재개, **소유자 실화면 최종 품질 승인**(`Unreviewed` 해제).

## 원격

`origin`은 `modootoday/kinekino`이다. 열린 이슈는 소유자 결정(#8 로컬 작업 방식 문서 원본 제공 대기, #30 로드맵 현황)뿐이다. `#45`·`#54`·`#60`·`#83`은 모두 닫혔다. `main` 반영은 PR로만 한다(토픽 브랜치 → PR → Linux 필수 체크 5종 통과 후 merge commit 자동 병합, [[adr:kinekino/20261116062843]], [[adr:kinekino/20261119194255]]). `main` 규칙은 `.github/rulesets/main-protected.json`(필수 체크 `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`), 태그 규칙은 `.github/rulesets/v-tags.json`(ruleset `28679742` 적용 완료)이다.

## 알려진 문서 불일치

- (2026-11-16 해소) README와 사이트가 MCP 서버·`kinekino settings`를 "planned"로 적던 것을 실제 범위(MCP는 기본 꺼짐·읽기 전용 기본·호스트 없이 되는 명령만 도구, partial)로 고쳤다.
- (2026-11-16 해소) 사이트 설정 페이지의 Pretendard 표기를 고정 Noto 글꼴로, 설정 페이지·Meari UI·추론 동의와 비용 보호를 실제 확인 범위(partial)로 고쳤다. 토큰을 "OS 자격증명 저장소에 둔다"던 표기도 고쳤다: 앱은 지금 `SessionCredentialStore`(세션 메모리)만 쓰고 OS 저장소 어댑터는 연결 전이다. (2026-11-16 이후) `kinekino settings`가 OS 저장소를 먼저 열고, 사용 불가일 때만 세션 저장소로 대체하며 `settings credentials`로 보고한다. 문서도 그에 맞췄다.
- 2026-11-14 이력 재작성 이전의 커밋 해시는 이 문서에서 인용하지 않는다.

## Why

상태가 여러 문서(HANDOFF, 계획, 대화)에 흩어지면 서로 어긋난다. 이 문서는 2026-10-30 이후 갱신되지 않아 M1·M2 닫힘과 원격 CI·OS 스모크 결과가 빠져 있었다. 한 문서에서만 갱신한다.

## Verification

사람이 검토한다(verify: manual). 브랜치·커밋 해시는 `git log`로, 마일스톤 근거는 [[plan:kinekino/20261031153240]]의 Record로, 게이트는 `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask lint-structure`, `cargo xtask spec-check`, `cargo test --workspace`로 다시 확인한다.

- 2026-11-16 skill: modootoday/spec-authoring/sot | 적용: 규칙·이유·검증 구조 유지, 사람 검토(`verify: manual`) 명시, 관측 사실과 미검증 분리 | 버림: `check_cmd` 신설(상태 문서는 명령으로 판정할 불변식이 아님).
- 2026-12-04 skill: `modootoday/spec-authoring/sot-authoring` | 적용: 관측 사실(PR #106–#109·Stage 5 QA 근거)과 미검증/승인 대기(`소유자 실화면 최종 품질 승인 대기`) 구분 유지 | 버림: `check_cmd` 신설(상태 문서는 `verify: manual` 유지).
- 2026-12-08 skill: `modootoday/spec-authoring/sot-authoring`, `modootoday/software-qa/defect-triage-evidence` | 적용: M1–M5(`3279ac8`, PR `#110`–`#132`) 관측 사실·`[[evidence:kinekino/20261208062144]]` 링크·비차단 결함/테스트 갭 분리 및 `소유자 실화면 최종 품질 승인 대기`(`Unreviewed` 유지) 보존 | 버림: `check_cmd` 신설(상태 정본은 `verify: manual` 유지).
- 2026-12-08 skill: 조회 불가 (modoo-skills OAuth refresh_token revoked); local test-first-slice & modoo-skill-lookup applied | 적용: PR `#134`·`#135`(`127055f`) 이후 Win11 전체 재검증 수치 및 `[[evidence:kinekino/20261208144301]]` 링크 갱신, `Unreviewed`·`소유자 실화면 최종 품질 승인 대기` 유지 | 버림: `check_cmd` 신설(상태 정본은 `verify: manual` 유지).
