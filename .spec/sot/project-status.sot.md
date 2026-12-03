---
id: sot:kinekino/project-status
title: kinekino 현재 상태와 우선순위
status: active
created: 2026-10-29
updated: 2026-12-03T17:24:00Z
verify: manual
---

# kinekino 현재 상태와 우선순위

## Rule

이 문서는 kinekino의 현재 상태를 한 곳에서만 적는 정본이다. 다른 문서는 상태를 복제하지 않고 이 문서를 링크한다. 기준 시점은 2026-12-03, `main` `89c9709`이다. 마일스톤 정의·완료 기준·조각별 기록은 [[plan:kinekino/20261031153240]]에, 기능 인벤토리(#)와 단계(P0~P9) 정의는 [[plan:kinekino/20261029151512]]에 있고 여기에는 상태만 적는다. 인벤토리 표의 행별 판정은 2026-10-29 시점 그대로라 현재 상태로 읽지 않는다.

- **우선순위:** 재생 핵심 → 플레이어 UI → 호스트·플러그인 경계 → 제작 기능과 구조 정리 → 마무리(로드맵 원칙). 리팩터링은 lint 예외 확대·허용치 완화·테스트 skip 없이 allowlist를 실제로 줄이는 방향으로만 한다.
- **구분:** 조각 병합, 실화면 확인, 마일스톤 닫힘은 서로 다른 판정이다. 아래에서 "완료"는 기록된 근거가 있는 것만, "미검증"은 실행 기록이 없는 것이다.

## 마일스톤 상태

|마일스톤|상태|남은 것|
|-|-|-|
|M1 재생 핵심|닫힘(2026-11-05). 실화면 보완 M1-V1~V3 완료(Linux X11)|엔진 자막 들어올림(`sub-pos`, 2026-11-16 코드·가짜 엔진 테스트) 실화면 확인|
|M2 플레이어 UI|닫힘(2026-11-08, Linux X11). 단축키·우클릭 메뉴·재생목록 패널·OSD·설정 창 제목 줄·창/트레이 아이콘|Windows·macOS 창·트레이 아이콘(플랫폼 어댑터 대기), Wayland 트레이 미확인, 버튼 `:focus-visible`, WM 최대화 동기화 실화면 확인(코드·테스트 2026-11-16)|
|M3 호스트·플러그인 경계|열림. M3-1~M3-8 조각 완료. 자격증명 저장소 제품 배선(OS 저장소 우선, 사용 불가 시 세션 저장소로 명시적 대체·보고) 완료(2026-11-16)|Windows Credential Manager·macOS Keychain 어댑터 없음(두 OS는 세션 대체로 동작), 실제 데스크톱 keyring에서 GUI 토큰 저장 확인 미실시|
|M4 제작 기능(CLI)|열림. M4-1~M4-10 조각이 각 범위 안에서 완료. Linux에서 `execution_host_cli`·리뷰 스위트·`local_host`·`jobs` 컴파일·실행 확대(#68~#71)|완료 기준과 코드 대조 판정(카드·자산·클립 프로젝트·제안·모델·카탈로그·화자·리뷰 저장소 Linux CLI 해소; 결합 호스트·카드 리뷰 내보내기·미디어 다운로드는 Windows 전용 유지, 근거와 소유자 결정은 이슈 #30). 피사체 분할은 설계만(`segment_subject` unsupported), whisper는 실측 준비만(실측은 승인 후)|
|M5 구조·플랫폼 정리|열림. M5-1~M5-8 기록. POSIX 고정 도구 실행(#48~#52), `native_playback` 포팅(#72), `M5-7` 플러그인 OS 격리 Linux/공통 후속 a~d(`SandboxPolicy`, `document/1` 프로세스 포트 이전·`entry_sha256`/디렉터리 격리/`.minisig` 검증 #86, Linux `landlock`+`seccomp` 어댑터 실강제 검증 #87) 완료. `M5-8` WebView2 프로토콜 세션(#57) 완료. POSIX 리뷰/named-pipe 호스트 이식 계획([[adr:kinekino/20261203171041]], #88) 기록|allowlist 2~4단계(보류), GPU 렌더, `M5-7` Windows AppContainer·암호화 minisign 키 신뢰 저장소, `M5-8` observer 포트 이전 및 Unix provider 연결(Windows WebView2 실기 #45 대기), POSIX `execution_host`/`review_host` 이식 구현|
|M6 마무리·배포 준비|가용 범위만 완료. 전체 미닫힘. `M6-3` Linux `.deb` 빌더·언팩 검증(`cargo xtask package-deb`, `release.yml` Linux 타깃 연결 #88) 완료|Windows 실재생·실제 GPU·DPI, macOS 실기, 서명·설치 프로그램·릴리스(보류). 아래 OS별 상태 참고|

## 게이트 상태

- **원격 CI:** `main` `89c9709`에서 Linux 필수 체크 5종(`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`) 모두 녹색. `cargo-nextest` + `cdp_engine` 직렬화 + `playpilot` 캐싱 + ARM 주간/`main` 분리(#85) 적용 후 PR당 `test (ubuntu-26.04)` 약 5.5분(2199 테스트 통과). Windows 게이트 crate 변경 PR은 `.github/workflows/windows-gate-pr.yml`이 자동 실행.
- **무인 운영 자동화:** `Settings drift` 오탐 해소(#81, #66 닫힘), `v-tags` ruleset 정의 추가(#82, 적용 대기 #83), `workflow_run` 기반 `Dependabot auto-merge`([[adr:kinekino/20261203145919]], #82), 주간 `Repository hygiene`(H5 14일 초과 미병합 브랜치 탐지 + `cargo-audit`, #85) 가동.
- **로컬 재현(2026-12-03, Ubuntu 24.04 컨테이너):** `cargo fmt --all --check`·`lint-structure`(311 위반 전부 allowlist, 신규 0, 어댑터 밖 플랫폼 cfg 41파일 136건)·`spec check`(specfold 0.5.1, 오류 0, 1589문서, baseline 오류 122) 통과. 로컬 컨테이너의 mpv 0.37 비호환(재생 테스트 14건)은 CI `ubuntu-26.04`(mpv 0.38+) 녹색으로 판정한다.
- **CLI 표면:** 호스트 없이 `kinekino capabilities`를 실행하면 120개 명령 중 8개(`version`, `capabilities`, `schema`, `subtitles.convert`·`export_range`·`from_transcript`, `production.capture_frame`·`export_snapshot`)만 supported다. 나머지는 job host·`--project-root`·`kinekino watch` 같은 호스트 맥락에서 판정된다.

## OS별 상태

- **Linux:** 주 개발·검증 OS. X11 실화면 확인 완료. Wayland는 hosted 러너(헤드리스 sway 1.11)에서 창 매핑·가장자리 드래그·리사이즈 30/30 확인. 리사이즈 지연 p50이 실행마다 39ms·235ms로 달라 원인 미규명. 실제 GPU·분수 배율·다른 컴포지터는 미확인.
- **Windows:** windows-2022 러너에서 플레이어 창 표시·바깥 리사이즈 30/30(p50 48ms, p95 70ms)·가장자리 드래그 위임 확인. libmpv DLL 폴더 탐색 결함 KB-015는 `9467dbd`에서 수정. PR별 `Windows compile gate` 자동화(#85). **재생은 미검증**(GPU 없는 러너에서 `libmpv produced no frame`). 실제 GPU·DPI 배율·WebView2 실계약(#45)·Claude Code 세션 내 guard hook 2단계(#60) 미검증.
- **macOS:** 지원 판정(ADR)만 있다. 프로세스 시작 스탬프(IPC 선행 조건)는 2026-11-16 `proc_pidinfo`로 구현했고 `aarch64-apple-darwin` clippy만 통과했다(macOS 실행 미검증). 실기 검증 없음.

## 보류(사용자 지시 전에는 손대지 않음)

릴리스·태그(`plugin-sdk-v0.1.0` 포함)·crates.io 게시, P7 실제 추론 호출·과금·실모델 실측, 미디어 다운로드, allowlist 2~4단계 추가 범위, UI 시안 작업 재개, DC-4(core 컨텍스트화·ID 이전) 구현 범위.

## 원격

`origin`은 `modootoday/kinekino`이다. 열린 이슈는 소유자 결정·설정 적용(#8, #30, #83), Windows 실기 검증(#45, #60), Windows PC 캐시 정리(#54)이다. 열린 Dependabot PR은 #75·#84(`needs-human`)이다. `main` 반영은 PR로만 한다(토픽 브랜치 → PR → Linux 필수 체크 5종 통과 후 merge commit 자동 병합, [[adr:kinekino/20261116062843]], [[adr:kinekino/20261119194255]]). `main` 규칙은 `.github/rulesets/main-protected.json`(필수 체크 `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`), 태그 규칙은 `.github/rulesets/v-tags.json`(적용 대기 #83)이다.

## 알려진 문서 불일치

- (2026-11-16 해소) README와 사이트가 MCP 서버·`kinekino settings`를 "planned"로 적던 것을 실제 범위(MCP는 기본 꺼짐·읽기 전용 기본·호스트 없이 되는 명령만 도구, partial)로 고쳤다.
- (2026-11-16 해소) 사이트 설정 페이지의 Pretendard 표기를 고정 Noto 글꼴로, 설정 페이지·Meari UI·추론 동의와 비용 보호를 실제 확인 범위(partial)로 고쳤다. 토큰을 "OS 자격증명 저장소에 둔다"던 표기도 고쳤다: 앱은 지금 `SessionCredentialStore`(세션 메모리)만 쓰고 OS 저장소 어댑터는 연결 전이다. (2026-11-16 이후) `kinekino settings`가 OS 저장소를 먼저 열고, 사용 불가일 때만 세션 저장소로 대체하며 `settings credentials`로 보고한다. 문서도 그에 맞췄다.
- 2026-11-14 이력 재작성 이전의 커밋 해시는 이 문서에서 인용하지 않는다.

## Why

상태가 여러 문서(HANDOFF, 계획, 대화)에 흩어지면 서로 어긋난다. 이 문서는 2026-10-30 이후 갱신되지 않아 M1·M2 닫힘과 원격 CI·OS 스모크 결과가 빠져 있었다. 한 문서에서만 갱신한다.

## Verification

사람이 검토한다(verify: manual). 브랜치·커밋 해시는 `git log`로, 마일스톤 근거는 [[plan:kinekino/20261031153240]]의 Record로, 게이트는 `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask lint-structure`, `cargo xtask spec-check`, `cargo test --workspace`로 다시 확인한다.

- 2026-11-16 skill: modootoday/spec-authoring/sot | 적용: 규칙·이유·검증 구조 유지, 사람 검토(`verify: manual`) 명시, 관측 사실과 미검증 분리 | 버림: `check_cmd` 신설(상태 문서는 명령으로 판정할 불변식이 아님).
