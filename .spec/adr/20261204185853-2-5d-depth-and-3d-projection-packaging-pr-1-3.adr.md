---
id: adr:kinekino/20261204185853
title: 2.5D depth and 3D projection packaging PR 1-3
status: active
created: 2026-12-04T18:58:53Z
updated: 2026-12-04T18:59:29Z
rel:
  governs: [crates/kinekino-inference/src/port, crates/kinekino-inference/src/executor, crates/kinekino-player/src/domain/projection, crates/kinekino-player/src/application/projection, crates/kinekino-player/src/application/api, crates/kinekino-player/src/infrastructure/projection, crates/kinekino-host/src/runner]
  depends_on: [sot:kinekino/2-5d-3d, sot:kinekino/2d-2-5d-3d, sot:kinekino/proj, sot:kinekino/projection-bindings]
---

# 2.5D depth and 3D projection packaging PR 1-3

## Context

`sot:kinekino/2-5d-3d`(`PROJ-01`~`PROJ-15`)와 `sot:kinekino/2d-2-5d-3d`는 2.5D 깊이 추정·반전·범위·다층 평면 분할·미관측 홀 마킹(비관측 배경 임의 생성 금지), `ProjectionSpec`(행렬 convention, handedness, 축, 단위, 카메라 near/far/FOV/pose/parallax, UV 원점/비율, alpha/color space, source PTS/회전, 상대/metric 깊이 구분), 제한된 depth mesh 및 GLB + `projection.json` 번들 출력, 모델 미가용 시 수동 평면 폴백(`PROJ-15`), 완전 3D 메시·리깅 연구 게이트 비활성(`PROJ-01`)을 요구한다. `sot:kinekino/proj`와 `sot:kinekino/projection-bindings`는 M2+ 스튜디오 UI 계약을 정의하므로 PR 1-3에서는 Rust SDK/CLI/추론 경계를 먼저 완결하고 UI 바인딩은 후속 Phase 2(PR 2-4)로 유보한다.

- skill: modootoday/asset-3d-vfx/generated-3d-asset-qc | 적용: 삼각수·정점 예산 상한(MAX_PROJECTION_VERTICES), 비다양체·뒤집힌 법선(+Z 일관성)·UV 범위 [0,1]·색공간(sRGB) 수치 검사표 및 미측정 항목(외부 뷰어 round-trip) 명시적 `unverified` 표기 | 버림: 리토폴로지·시퀀스 플리커/아티스트 최종 수락 판정 절차(PR 1-3은 제한 depth mesh 생성 및 `unreviewed`/`quality_approved: false` 유지 범위)
- skill: modootoday/software-qa/test-fixture-and-mock-build | 적용: InferenceBackend/CLI API 계약 기반 결정적 `MockBackend`(16비트 회색조 depth PNG)·오류 상태(Unsupported/InvalidInput/ConsentRequired/NeedsConfirm/Budget/Cancelled/Protocol) 및 동적 픽스처 정리 테스트 설계 | 버림: 포트 점유/지연 노브·대용량 JSON 속도 최적화 측정(인프로세스 결정적 mock 경로 범위)
- skill: modootoday/image-assets/subject-cutout-alpha-matte-check | 적용: 선택 입력 마스크 PNG의 실알파/8비트 회색조 채널 검증, 극성 고정("클수록 피사체") 및 가려짐·홀 미관측 영역 분리 확인 | 버림: 3종 합성 배경(밝음/어두움/타깃) 육안 프린지/헤일로 검사 및 최종 수락 판정(M2 PR 2-4 스튜디오 GUI 소유자 검토 범위)

## Decision

1. `kinekino-inference`에 `Task::EstimateDepth`(비트 6, `InferenceCaps::all()` 포함), `DepthKind::{Relative, Metric}`, `DepthUnit::{Relative, Metric { min_meters, max_meters }}`, `InferenceRequest::EstimateDepth`, `Output::EstimateDepth`를 추가해 상대 깊이에 미터 값이 붙는 상태를 타입 수준에서 차단한다. `MockBackend`는 결정적 16비트 회색조 PNG 깊이를 생성하고, `executor/depth/`(`flat-dir` 8/8 상한 보존)의 `estimate_depth`는 `step::consent`와 `step::call_and_validate`로 PNG·해상도·회색조 8/16비트·`tRNS`/APNG 금지를 검증한 뒤에만 `CostGuard` 원장을 기록한다. `kinekino-inference-hf`의 `EstimateDepth`는 `None`/`InferenceError::Unsupported`를 반환한다.
2. `kinekino-player`의 `domain/projection/`, `application/projection/`, `infrastructure/projection/`은 로컬 RGB PNG, 선택적 마스크 PNG, 깊이 소스(`MockEstimateDepth` / `DepthPng` / `ManualPlaneOnly`)를 받아 깊이 반전·범위 클램프·다층 평면 분할·불연속 및 가려짐 홀 마킹(`hole_mask.png`, `generated_fill: false`, 스팬 삼각형 생략)을 수행하고, 외부 크레이트 없이 결정적 glTF 2.0/GLB(`scene.glb`)와 `projection.json`(`ProjectionSpec`)을 생성한다. 구조/라운드트립 검증기(`parse_and_validate_glb`)로 GLB 헤더·4바이트 정렬 청크·`bufferViews`·`POSITION` `min`/`max`·`NORMAL` 단위 길이 및 `+Z` 방향·`TEXCOORD_0` `[0,1]`·`INDICES` 및 내장 RGBA PNG 디코딩을 자동 검증한다.
3. `production.package_projection`을 `application/api/package_projection/`에 배선하고 `PlayerSdk::default()` 및 무플래그 CLI의 기본 지원 명령 3개(`version`, `capabilities`, `schema`)와 `COMMANDS.len() == 118` 불변량을 유지한다. `api/mod.rs`의 `export_registration_tests`를 `api/tests.rs`로, `kinekino-host/src/runner.rs`의 순수 PNG 디스패치를 `runner/projection.rs`로 이동해 기존 `lint-structure` allowlist 구간을 넘지 않는다. `full_3d`·리깅 요청은 `Unsupported`로 거절하고 `review_state: "unreviewed"`, `quality_approved: false`, `external_viewer_roundtrip: "unverified"`, `full_3d_research_gate: "disabled"`를 보존한다.

## Consequences

- `EstimateDepth` 포트/실행기와 `production.package_projection` SDK/CLI/GLB 패키지 파이프라인이 외부 의존성 없이 결정적으로 동작하고 glTF 2.0 구조/라운드트립 테스트로 검증된다.
- 기존 `PlayerSdk::default()` 지원 명령 3개, `COMMANDS` 118개, `lint-structure` allowlist 상한, 연구 게이트(`full_3d` 비활성), 소유자 육안 승인 원칙(`quality_approved: false`)이 모두 유지된다.
