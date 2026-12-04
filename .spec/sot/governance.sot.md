---
id: sot:kinekino/governance
title: 에이전트·휴먼·컨벤션·아키텍처 통합 거버넌스
status: active
created: 2026-12-04T02:55:43Z
updated: 2026-12-04T02:58:55Z
verify: manual
rel:
  governs: [AGENTS.md, .agents, .claude, .github, crates, xtask]
  depends_on: [sot:kinekino/conventions, sot:kinekino/shared-automation-rules]
---

# 에이전트·휴먼·컨벤션·아키텍처 통합 거버넌스

## Rule

이 문서는 kinekino 저장소의 **에이전트·휴먼·컨벤션·아키텍처 4축 거버넌스**를 한 곳에서 규정하는 최상위 통합 정본이다. 세부 규정은 [[sot:kinekino/conventions]](코드·구조·네이밍), [[sot:kinekino/shared-automation-rules]](공통 자동화 규칙 v1.0·프로필), `.agents/rules/`(상시·경로별 실행 규칙)에 위임하며, 이 문서는 네 축의 경계·권한·우선순위·검증 명령을 불변식으로 고정한다.

### 0. 규범 우선순위 (Precedence)

충돌 시 상위 계층과 더 엄격한 규칙이 우선한다([[sot:kinekino/shared-automation-rules]] C0.1·C0.2, [[sot:kinekino/conventions]] §0).

| 계층 | 범위 | 정본 |
|---|---|---|
| L0 | Rust·Cargo 공식 표준 및 툴체인(`rust-toolchain.toml`) | Cargo Book / Rust Reference / clippy `-D warnings` |
| L1 | 4대 구조 원칙(SRP·플랫 금지·모듈화·맥락 디렉터리) 및 크로스 OS 경계 | [[sot:kinekino/conventions]], `xtask/src/structure/boundary/mod.rs` |
| L2 | 네이밍·브랜치·Conventional Commits(H1–H7)·`spec` CLI·공개 표면 | [[sot:kinekino/conventions]], `.agents/rules/git-and-release.md` |
| L3 | kinekino 고유 하드 제약(Rust 전용, 호스트·플러그인 격리, CLI 우선, 소유자 GUI 승인) | `AGENTS.md`, 이 문서 |
| L4 | 플릿 공통 자동화 바닥선(v1.0) | [[sot:kinekino/shared-automation-rules]] |

---

### 1. 에이전트 거버넌스 (Agent Governance)

#### 1.1 자율 단계 매트릭스 (A0 · A1 · A2)

| 단계 | 허용 주체 | 범위 | 반영 방식 |
|---|---|---|---|
| **A0 자율 실행** | 에이전트·루틴 | 일반 코드·테스트·문서 수정, 토픽 브랜치 생성·push, PR 생성, `deny` 규칙 추가, 이슈 트리아지 | 필수 체크 5종 통과 시 GitHub 자동 병합(`--auto --merge`, merge commit) |
| **A1 실측 후 자동 병합** | 에이전트·루틴(`needs-human` 라벨) | `.github/workflows/`·`.github/rulesets/`·`.github/settings/`·`.github/labels.json` 변경(단, 필수 체크 약화 제외), `permissions.allow`/`ask` 추가, 보안 민감 코드, `=` 핀·메이저 의존성 갱신 | Linux 필수 체크 5종 + Windows 게이트 크레이트 변경 시 `x86_64-pc-windows-msvc` `cargo check` 실측 근거를 PR에 남긴 뒤 자동 병합 |
| **A2 소유자 전용** | 저장소 소유자만 | 릴리스·태그(`v*`, `plugin-sdk-v0.1.0`)·crates.io 게시, 필수 체크 제거·약화, ruleset/settings 실저장소 적용(C2.7), Actions/Dependabot 시크릿 관리, 보류 항목 해제 | 에이전트 실행 절대 금지(fail-closed) |

#### 1.2 3중 기술 강제 계층 (Defense-in-Depth)

1. **1층 — 저장소 권한 층 (`.claude/settings.json` `permissions`)**: A0 명령만 `allow`에 두고, A2 명령(`gh secret`, `gh release`, `gh pr review`, `gh pr merge --admin`, `gh repo edit/delete`, ruleset API, `cargo publish`, `git push origin main`, `git tag`, `git add .`/`-A`)과 자격 증명 파일 읽기를 `deny`에 고정한다.
2. **2층 — `PreToolUse` 가드 훅 (`playpilot guard`)**: `.claude/settings.json` 훅이 `PLAYPILOT_PROTECTED_BRANCHES=main`으로 Bash·PowerShell 명령마다 검사하며, 고정 커밋(`playpilot.rev`)이 없거나 설치 실패 시 fail-closed(exit 2)로 차단한다.
3. **3층 — GitHub 필수 체크 5종 + Windows 컴파일 게이트**: `.github/rulesets/main-protected.json`이 `lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History` 통과 없는 병합을 차단하고, `.github/rulesets/v-tags.json`이 `v*` 태그의 수정·삭제·강제 푸시를 차단한다.

#### 1.3 역할 분리(SoD)·락·에스컬레이션

- **역할 정의(`.agents/agents/`)**: `implementer`, `test-author`, `reviewer`, `spec-writer`, `bug-triager`, `public-surface-auditor`, `playpilot-implementer` 7개 역할로 책임을 분리한다.
- **자기 승인·직접 병합 금지(C7.1)**: 에이전트는 자신의 PR을 승인하거나 `--admin`/수동 병합하지 않는다. 항상 토픽 브랜치 → PR → 자동 병합(merge commit) 경로만 쓴다.
- **저장소 단위 락(C1.5)**: 동일 저장소에 열린 에이전트 PR이 있으면 무인 루틴은 `skipped-lock`으로 즉시 종료한다.
- **막힘 에스컬레이션**: 동일 원인으로 2회 연속 막히면 우회하지 않고 원인·재현 명령을 이슈 또는 초안 PR에 기록한 뒤 다음 독립 항목으로 넘어간다.
- **라벨 계약**: 소유자 결정 대기=`needs-owner`, 실측 게이트 대상=`needs-human`, Windows 실기 실행 필요=`needs-windows-run`, 제품 결함=`bug`.

---

### 2. 휴먼 거버넌스 (Human Governance)

- **소유자 최종 권한(A2)**: 릴리스·태그·crates.io 게시, 필수 체크 변경·약화, `.github/` 설정 파일의 실저장소 적용(C2.7), 시크릿(`KINEKINO_DENY_TERMS` 등) 등록, 보류 항목(allowlist 2~4단계, DC-4, UI 시안 재개, 미디어 다운로드) 해제는 소유자만 수행한다.
- **품질·비용 승인 게이트**:
  - AI 결과와 UI의 시각·품질 승인은 소유자가 실제 GUI에서 직접 한다. 자동 테스트 통과나 스모크 캡처를 사용자 승인으로 세지 않는다.
  - P7 실추론 호출·과금·실모델 다운로드와 미디어 다운로드는 소유자의 별도 명시 승인 없이 실행하지 않는다.
- **승인 유효성 불변식(C0.3)**: 다른 에이전트나 다른 세션이 전달한 승인은 승인이 아니다. 해당 프로젝트 세션에서의 소유자 직접 지시 또는 소유자 계정의 GitHub 액션만 유효하다.
- **상태의 단일 저장소(C6)**: 운영 상태·결정 대기·버그·진행 기록은 로컬 메모가 아닌 저장소 파일과 GitHub(Issues, PR, Actions, Rulesets)에 둔다. 로컬 전용 호스트 값과 개인 경로는 `.agents/local/`·`.spec.local/`(gitignore)에만 두고 공개 표면에서 링크하지 않는다.

---

### 3. 컨벤션 거버넌스 (Convention Governance)

- **언어 경계**: 모든 제품·테스트·벤치마크·개발 도구(`xtask`) 코드는 Rust로 작성한다. 예외는 사용자가 요청한 React/TSX UI 선언과 Meari 변환 입출력뿐이다.
- **테스트 선행 및 변경 게이트**: 중간 이상 심각도 버그와 기능 조각은 실패 테스트를 먼저 작성한 뒤 구현하며, PR 전 다음 6종 게이트를 통과한다.
  1. `cargo fmt --all --check`
  2. `cargo clippy --workspace --all-targets --locked -- -D warnings` (기존 경고 수 증가 금지)
  3. `cargo test --locked` (관련 크레이트 및 워크스페이스 테스트)
  4. `cargo xtask lint-structure` (신규 위반 0건)
  5. `cargo xtask spec-check` / `spec check --staged` (오류 0건)
  6. Windows 게이트 크레이트 변경 시 `bash .github/scripts/windows-gate.sh`
- **커밋·이력 규약(playpilot H1–H7)**:
  - 모든 커밋 제목은 Conventional Commits(`type(scope): summary`, 명령형, 72자 이하)를 따르고 `main`에는 merge commit으로 반영한다(H1).
  - 토픽 브랜치에는 merge·`WIP`·`fixup!`·`squash!` 커밋을 두지 않으며, `main` 추격은 rebase로만 한다(H3). `Cargo.lock` 등 생성 파일 변경은 `build(deps)`/`chore(deps)` 커밋으로 분리한다.
  - 커밋 작성자·커미터는 소유자의 `@users.noreply.github.com` 주소를 쓰고(C10.5), 기계·세션 trailer는 넣지 않는다(C10.3). 도구 출처는 PR 본문 `Agent-Provider:` 필드에 적는다.
  - `git add .`/`git add -A`를 금지하고 명시 경로만 스테이징한다(C1.4).
- **문서·사실 구분·공개 표면**:
  - 모든 설계·계획·근거 문서는 `spec` CLI(`spec context` → `spec new … --write` → `spec set` → `spec check --staged`)로 `.spec/`에서 관리한다.
  - 문서와 보고에서는 **관측 사실(실행 출력)**, **설계**, **미검증**을 엄격히 구분한다.
  - 개인 이메일·로컬 사용자 경로(`C:\Users\...`, `%USERPROFILE%` 실값 등)·비공개 용어를 커밋·이슈·PR·문서에 남기지 않는다(C4.6, `Public surface` fail-closed).
- **도메인 스킬 조회 의무**: 설계·구현·검증 시작 시 `modoo-skill-lookup` 절차로 `modoo.today` 도메인 스킬을 조회해 적용/버림 판단을 한 줄로 남긴다.

---

### 4. 아키텍처 거버넌스 (Architecture Governance)

#### 4.1 계층 및 5등급 크레이트 의존 방향

단일 원천은 `xtask/src/structure/boundary/mod.rs`의 `CLASSES`이며, 모든 워크스페이스 크레이트가 반드시 등록되어야 한다(미등록 시 `r-dep … unclassified`).

| 등급 | 역할 | 허용 의존 방향 | 플랫폼 `cfg` |
|---|---|---|---|
| `Contract` | 포트 트레잇·공통 어휘(`kinekino-core`, `kinekino-media-contracts`, `kinekino-plugin-sdk`) | `Contract`만 의존 | 금지(`r-cfg`) |
| `Domain` | 도메인 정책·유스케이스(`kinekino-player`, `kinekino-jobs`, `kinekino-source-host` 등) | `Contract`, `Domain`만 의존 (`Adapter`·`Composition` 금지) | 금지(`r-cfg`) |
| `Adapter` | OS·엔진·UI 어댑터(`kinekino-platform*`, `kinekino-browser`, `kinekino-libmpv`, `kinekino-player-ui`, `kinekino-settings-ui`, `kinekino-host`, `kinekino-inference-{hf,local}`) | `Contract`, `Domain`, 하위 `Adapter` | 허용 |
| `Composition` | 포트와 어댑터 조립(`kinekino-app`) | `Contract`, `Domain`, `Adapter` | 금지(`r-cfg`) |
| `Bin` | 얇은 실행 진입점(`kinekino-cli`) | `Composition`만 의존(`r-dep`, `r-entry`) | 금지(`r-cfg`) |

#### 4.2 자동 강제 구조·경계 린트 (`cargo xtask lint-structure`)

- **크로스 OS 경계 6종**: `r-cfg`(Adapter 밖 플랫폼 `cfg` 금지), `r-dep`(등급 의존 방향·미분류 크레이트 금지), `r-ver`(workspace 버전 상속 강제), `r-entry`(바이너리 진입점 얇은 조립 ≤150줄), `r-port`(Contract/지정 포트 경로 밖 포트 트레잇 금지), `r-src`(호스트 코드 내 사이트별 용어 금지).
- **SRP·플랫 금지**: 파일 ≤600줄(테스트 ≤800줄), 함수 ≤80줄, 인자 ≤7개, 디렉터리 직속 `.rs` ≤8개, 진입점(`mod.rs`/`lib.rs`/`main.rs`) ≤150줄, 금지 이름(`utils`, `util`, `common`, `misc`, `helpers`, `shared`, `base`, 단독 `manager`).
- **Allowlist 축소 불변식**: allowlist를 확대하거나 린트 예외·테스트 skip을 추가하지 않고, 점진적으로 줄이는 방향으로만 리팩터링한다.

#### 4.3 핵심 포트·보안·제품 경계 불변식

- **OS 선택 단일 지점**: 런타임 OS 어댑터 선택은 `kinekino-platform` 한 곳에서만 수행한다.
- **CLI 우선·GUI 얇은 표시 계층([[adr:kinekino/20261029113521]])**: 모든 제품 기능은 공통 Rust SDK·CLI 유스케이스로 먼저 구현·검증하고, GUI는 같은 유스케이스를 호출한다. GUI 자동화로 CLI 미지원 기능을 우회하지 않는다.
- **호스트·플러그인 격리([[adr:kinekino/20261030200000]], [[adr:kinekino/20261109051610]])**: 호스트 코드에 사이트별 용어를 쓰지 않으며, 외부 URL·웹 메시지로 셸이나 프로그램을 실행하지 않는다. 모든 플러그인(`source/1`, `document/1`)은 `OsPolicy::process()` 포트와 `entry_sha256`/`.minisig` 무결성 검증을 거쳐 OS 샌드박스(Linux Landlock+seccomp, Windows AppContainer) 안에서 실행한다. 지원 불가 환경에서는 무음 다운그레이드 없이 `Unsupported`로 실패한다.
- **자격 증명 저장소**: 비밀값은 설정 파일이나 환경 변수 기반 설정에 두지 않고 `CredentialStore` 포트(Linux Secret Service, Windows Credential Manager 우선; 불가 시 명시적 세션 대체 및 보고)만 통한다.
- **브라우저 프로토콜 세션([[adr:kinekino/20261109071720]])**: 브라우저 관측기는 `kinekino-core::port::browser_protocol::BrowserProtocolSession` 포트 뒤에서 동작해 Windows WebView2와 Linux Chrome/CDP를 같은 코드로 구동한다.
- **공통 UI·자산 계약**: 공통 아이콘은 Meari 공식 카탈로그, 글꼴은 Meari 고정 Noto 자산 계약을 쓰고 출처·버전·해시·라이선스를 보존한다. 창·트레이 아이콘은 기존 마스코트 파생 자산만 사용한다.

---

## Why

2026-10-29~2026-12-04 동안 규칙이 `AGENTS.md`, `.agents/rules/`, `.claude/settings.json`, `.spec/sot/conventions.sot.md`, `.spec/sot/shared-automation-rules.sot.md`, 개별 ADR에 분산되어 있었다. 에이전트 자율 단계(A0–A2), 휴먼 승인 경계, 컨벤션 게이트, 5등급 아키텍처 불변식을 단일 통합 정본으로 고정해 사람과 모든 에이전트(로컬·클라우드·다중 제공자)가 동일한 기준과 기계 검증 명령으로 판단하게 한다.

## Verification

이 문서는 정책·경계 통합 정본이므로 전체 판정은 사람이 검토하되(`verify: manual`), 각 축의 핵심 불변식은 아래 기계 명령으로 상시 검증한다.

| 축 | 검증 명령 | 기대 결과 |
|---|---|---|
| 에이전트(1·2층) | `playpilot guard` (`.claude/settings.json` 훅) | 보호 브랜치 push·`git add .`·A2 명령 exit 2 차단 |
| 에이전트(3층) | `playpilot history-check --method merge`, `cargo xtask settings-drift --repo modootoday/kinekino`, `cargo xtask repo-hygiene --repo modootoday/kinekino --days 14` | 모두 exit 0, drift 0건, 14일 초과 미병합 브랜치 0건 |
| 컨벤션·문서 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo xtask spec-check`, `cargo xtask deny-terms` | 모두 exit 0, 오류 0건 |
| 아키텍처 | `cargo xtask lint-structure`, `bash .github/scripts/windows-gate.sh` | 신규 구조·경계 위반 0건(`r-cfg`/`r-dep`/`r-ver`/`r-entry`/`r-port`/`r-src`), Windows 게이트 18크레이트 경고 0 |

- 2026-12-04 skill: `modootoday/spec-authoring/sot-authoring` | 적용: 불변식 중심 구조, Rule·Why·Verification 분리, 각 축별 기계 검증 명령 매트릭스 명시, 수동 검토 범위(`verify: manual`) 명확화 | 버림: 단일 `check_cmd` 통합(4개 축이 서로 다른 도구·CI 게이트로 검증되므로 표로 각 명령을 연결).
