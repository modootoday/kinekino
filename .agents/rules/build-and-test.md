---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
  - "**/Cargo.lock"
---
# 빌드·테스트 [AGENTS.md, sot:kinekino/governance; 환경 스크립트 .github/scripts/dev-env.sh]
- 모든 변경의 공통 게이트: 실패 테스트 먼저 → `cargo fmt --all --check` → `cargo clippy --workspace --all-targets --locked -- -D warnings`(기존 경고 수 증가 금지) → `cargo test --locked` → `cargo xtask lint-structure`(신규 위반 0건) → `cargo xtask spec-check`(오류 0건). Windows 게이트 크레이트 변경 시 `bash .github/scripts/windows-gate.sh`를 추가 실행한다.
- 빌드 전 `runtime/build-cache/tmp` 디렉터리가 있어야 한다(`.cargo/config.toml`이 `TMP`/`TEMP`를 여기에 둠).
- `cargo clean` 및 공유 폰트 캐시(`kinekino fonts fetch` 결과) 삭제 금지.
- `KINEKINO_LIBMPV`·`KINEKINO_MPV`는 로컬에 설치된 libmpv·mpv(Linux 0.38+, Windows SHA-256 검증 `libmpv-2.dll`)를 가리킨다.
- Windows에서는 `%TEMP%` 임시 클론을 쓰지 말고 일반 경로(예: `D:\workspace\...`)에서 작업한다.
- **로컬 Linux 공유 빌드 부록(로컬 전용):** `.agents/local/build-env.md`(추적 안 함)가 있을 때만 공유 빌드 락(`flock`) 아래 `nice -n 10 cargo <cmd> -j 1` 규칙을 적용한다.
