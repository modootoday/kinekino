---
id: sot:kinekino/project-status
title: kinekino 현재 상태와 우선순위
status: active
created: 2026-10-29
updated: 2026-12-04T13:19:24Z
verify: manual
---

# kinekino 현재 상태와 우선순위

## Rule

이 문서는 kinekino의 현재 상태를 한 곳에서만 적는 정본이다. 다른 문서는 상태를 복제하지 않고 이 문서를 링크한다. 기준 시점은 2026-12-04, `main` `4d8c8af`(PR #106–#109 병합, Stage 5 UI/UX QA 근거 [[evidence:kinekino/20261204131805]]; 이전 RC-B 통합 QA 근거 [[evidence:kinekino/20261204044307]])이다. 마일스톤 정의·완료 기준·조각별 기록은 [[plan:kinekino/20261031153240]]에, 기능 인벤토리(#)와 단계(P0~P9) 정의는 [[plan:kinekino/20261029151512]]에 있고 여기에는 상태만 적는다. 인벤토리 표의 행별 판정은 2026-10-29 시점 그대로라 현재 상태로 읽지 않는다.

- **우선순위:** 재생 핵심 → 플레이어 UI → 호스트·플러그인 경계 → 제작 기능과 구조 정리 → 마무리(로드맵 원칙). 리팩터링은 lint 예외 확대·허용치 완화·테스트 skip 없이 allowlist를 실제로 줄이는 방향으로만 한다.
- **구분:** 조각 병합, 실화면 확인, 마일스톤 닫힘은 서로 다른 판정이다. 아래에서 "완료"는 기록된 근거가 있는 것만, "미검증"은 실행 기록이 없는 것이다.

## 마일스톤 상태

|마일스톤|상태|남은 것|
|-|-|-|
|M1 재생 핵심|닫힘(2026-11-05). 실화면 보완 M1-V1~V3 완료(Linux X11)|엔진 자막 들어올림(`sub-pos`, 2026-11-16 코드·가짜 엔진 테스트) 실화면 확인|
|M2 플레이어 UI|닫힘(2026-11-08, Linux X11). 단축키·우클릭 메뉴·재생목록 패널·OSD·설정 창 제목 줄·창/트레이 아이콘(Linux X11, Windows `WM_SETICON`+`Shell_NotifyIconW` #94 실기 검증 완료). UI/UX 현대화 PR #106(공통 토큰·포커스·뷰잉 스타일), PR #107(플레이어 UI/UX·컨텍스트 메뉴 클램프·포커스·GPU 스모크), PR #108(설정 창 UI/UX·체크박스·선택 칩·유효성 배너·포커스), PR #109(숨겨진 `tabIndex` 게이팅·`960x540` 컨텍스트 메뉴 클램프) `main` 병합 및 Stage 5 자동·Windows 11 실기 QA 통과([[evidence:kinekino/20261204131805]])|**소유자 실화면 최종 품질 승인 대기**. macOS 창·트레이 아이콘(플랫폼 어댑터 대기), Wayland 트레이 미확인, 비차단 후속(`meari-native` UIA 루트 라벨, `browse-list` 정적 캡처 스크롤바 썸, CLI `--width`/`--height` 미지원)|
|M3 호스트·플러그인 경계|열림. M3-1~M3-8 조각 완료. 자격증명 저장소 제품 배선(OS 저장소 우선, 사용 불가 시 세션 저장소로 명시적 대체·보고) 및 Windows Credential Manager 어댑터(#91, `kinekino settings credentials` `backing: os` 실기 확인) 완료|macOS Keychain 어댑터 없음(macOS는 세션 대체로 동작), 실제 데스크톱 GUI 토큰 저장 확인 미실시|
|M4 제작 기능(CLI)|열림. M4-1~M4-10 조각이 각 범위 안에서 완료. Linux에서 `execution_host_cli`·리뷰 스위트·`local_host`·`jobs` 컴파일·실행 확대(#68~#71)|완료 기준과 코드 대조 판정(카드·자산·클립 프로젝트·제안·모델·카탈로그·화자·리뷰 저장소 Linux CLI 해소; 결합 호스트·카드 리뷰 내보내기·미디어 다운로드는 Windows 전용 유지, 근거와 소유자 결정은 이슈 #30). 피사체 분할은 설계만(`segment_subject` unsupported), whisper는 실측 준비만(실측은 승인 후)|
|M5 구조·플랫폼 정리|열림. M5-1~M5-8 구현·검증. POSIX 고정 도구 실행(#48~#52), `native_playback` 포팅(#72), POSIX `execution_host`/`review_host` 언게이트(#98, [[adr:kinekino/20261203171041]]), `M5-6` Meari 0.3 opt-in GPU 창 합성(`--features window-gpu`, `--renderer cpu|gpu|gpu-allow-software`, Windows 11 RTX 2070 SUPER `vello-gpu` 실기 검증 #101, [[adr:kinekino/20261109041206]]), `M5-7` 플러그인 OS 격리 Linux `landlock`+`seccomp`(#86, #87) 및 Windows AppContainer(#93), Ed25519 minisign 암호화 서명·신뢰 키 저장소(#99), `PluginWorker`/`DocumentPlugin` 기본 샌드박스 배선·`plugins list` 보고(#100, [[adr:kinekino/20261109051610]]), `M5-8` WebView2 프로토콜 세션(#57, #45), OS 중립 `BrowserProtocolSession`/`ProtocolSessionObserver`(#92), `BrowserSessionPort`/`CdpSessionFactory`/`ProtocolBrowserHost`(#103, [[adr:kinekino/20261109071720]]) 완료|allowlist 2~4단계(보류), `provider_host`/`playback_host` POSIX 연결 후속|
|M6 마무리·배포 준비|RC-B 사전 완료(릴리스·태그·macOS 실기 제외). `M6-3` Linux `.deb` 빌더·언팩 검증(`cargo xtask package-deb`, #88) 및 휴대용 Windows ZIP 빌더·언팩 검증(`cargo xtask package-win --check`, #102, [[adr:kinekino/20261109101726]]) 완료. Windows 11 실재생(`libmpv-2.dll`, `kinekino watch --smoke --capture`, `kinekino-libmpv` 8/8, `libmpv_end` 2/2, #45 닫힘) 완료. 통합 QA 근거 [[evidence:kinekino/20261204044307]]|macOS 실기(보류), 서명·설치 프로그램·릴리스·태그(보류). 아래 OS별 상태 참고|

## 게이트 상태

- **원격 CI:** `main` `4d8c8af`(PR #106–#109)까지 Linux 필수 체크 5종(`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`) 모두 녹색. `cargo-nextest` + `cdp_engine` 직렬화 + `playpilot` 캐싱 + ARM 주간/`main` 분리(#85) 적용 후 PR당 `test (ubuntu-26.04)` 약 5.5분. Windows 게이트 crate 변경 PR은 `.github/workflows/windows-gate-pr.yml`이 자동 실행(`#106`–`#108` 통과).
- **무인 운영 자동화:** `Settings drift` 오탐 해소(#81, #66 닫힘), `v-tags` ruleset 적용 완료(ruleset `28679742`, #83 닫힘), H5 14일 초과 미병합 원격 브랜치 3건 삭제(`repo-hygiene` 0건), Dependabot PR #75·#84 병합, 주간 `Repository hygiene` 가동.
- **로컬 실기 검증(2026-12-04, Windows 11 PC):** `kinekino fonts fetch`(Noto 9개 파일), `demo_engine_webview2`(`protocol-session Pass`, `child-session Pass`), `kinekino settings gui --smoke`(Meari 0.3, 74 KB BMP), `kinekino settings credentials`(`{"backing":"os","persistent":true}`), `playpilot guard` 2단계(고정 커밋 `e80e7a2`, Git Bash + 새 Claude Code 세션 차단 확인, #60 닫힘), Windows 결함 수정(#90: `VerbatimDisk` 경로·README CRLF) 및 Windows 어댑터 3종(#91, #93, #94) + OS 중립 observer(#92) 모두 통과. `#54` 캐시·미사용 `gnu` 툴체인 정리 완료(#54 닫힘). Stage 5 UI/UX QA(`4d8c8af`, PR #106–#109, [[evidence:kinekino/20261204131805]]): CPU/GPU `watch --smoke --capture`(`uploads: 3`) 및 `settings gui --smoke --capture`(`rendered: 20`) 3회 통과, 3해상도(960×540·1280×720·1920×1080) 실창 인터랙션 3회 반복 플레이크 0건, Before/After 66장 1:1 대조 P0/P1 결함 0건, WCAG 2.1 AA 대비 충족(**소유자 실화면 최종 품질 승인 대기**).
- **CLI 표면:** 호스트 없이 `kinekino capabilities`를 실행하면 120개 명령 중 8개(`version`, `capabilities`, `schema`, `subtitles.convert`·`export_range`·`from_transcript`, `production.capture_frame`·`export_snapshot`)만 supported다. 나머지는 job host·`--project-root`·`kinekino watch` 같은 호스트 맥락에서 판정된다.

## OS별 상태

- **Linux:** 주 개발·검증 OS. X11 실화면 확인 완료. Wayland는 hosted 러너(헤드리스 sway 1.11)에서 창 매핑·가장자리 드래그·리사이즈 30/30 확인. 리사이즈 지연 p50이 실행마다 39ms·235ms로 달라 원인 미규명. 실제 GPU·분수 배율·다른 컴포지터는 미확인.
- **Windows:** Windows 11 실기 검증(2026-12-04, #45·#60 닫힘, [[evidence:kinekino/20261204044307]]) 및 Stage 5 UI/UX 실기 QA(PR #106–#109, `4d8c8af`, [[evidence:kinekino/20261204131805]]) 완료 항목: `demo_engine_webview2` 통과, `kinekino settings gui --smoke` Meari 0.3 실화면 통과, `libmpv-2.dll` 실재생(`kinekino watch --smoke --capture` `uploads: 3`, `kinekino-libmpv` 9/9, `libmpv_end` 2/2) 통과, Meari 0.3 opt-in GPU 창 합성(`--features window-gpu`, `vello-gpu` / NVIDIA GeForce RTX 2070 SUPER, #101 및 Stage 5 3회) 통과, Credential Manager(#91)·AppContainer 기본 플러그인 샌드박스(#93, #100)·Ed25519 minisign 검증(#99)·창/트레이 아이콘(#94) 실기 테스트 통과, `cargo xtask package-win --check`(#102) 통과, `playpilot guard` 2단계(#60) 통과, Stage 5 3해상도 실창 인터랙션·테스트·스모크 3회 플레이크 점검 0건. **소유자 실화면 최종 품질 승인 대기**. (`kinekino-platform-unix`는 Unix 전용이며 `kinekino-plugin-sdk` `manifest_validation_rejects_bad_fields`는 `/abs` 경로 판정 차이로 Linux CI에서 검증된다.)
- **macOS:** 지원 판정(ADR)만 있다. 프로세스 시작 스탬프(IPC 선행 조건)는 2026-11-16 `proc_pidinfo`로 구현했고 `aarch64-apple-darwin` clippy만 통과했다(macOS 실행 미검증, 보류).

## 보류(사용자 지시 전에는 손대지 않음)

릴리스·태그(`plugin-sdk-v0.1.0` 포함)·crates.io 게시, macOS 실기 검증, P7 실제 추론 호출·과금·실모델 실측, 미디어 다운로드, allowlist 2~4단계 추가 범위, UI 시안 작업 재개, DC-4(core 컨텍스트화·ID 이전) 구현 범위.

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
