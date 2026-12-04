---
id: adr:kinekino/20261204163109
title: "2D asset pipeline PR 1-2: direct build_assets, ObservedVideo, Reference review, and A2D-12 recomposition"
status: active
created: 2026-12-04T16:31:09Z
updated: 2026-12-04T18:02:34Z
rel:
  governs: [crates/kinekino-player/src/application/api, crates/kinekino-player/src/infrastructure/asset_build_jobs, crates/kinekino-player/src/infrastructure/asset_raster]
  depends_on: [sot:kinekino/2d, sot:kinekino/asset-projects, sot:kinekino/jobs-2-2]
---

# 2D asset pipeline PR 1-2: direct build_assets, ObservedVideo, Reference review, and A2D-12 recomposition

## Context

`sot:kinekino/2d`(`A2D-01`~`A2D-14`)와 `sot:kinekino/2d-2`는 2D 레이어 분리, threshold(0~1)/feather, pivot/trim offset, sRGB straight/premultiplied, PTS 시퀀스, 원본 재합성 검증(`A2D-12`), 선택적 출력(`A2D-13`), 검토 상태 게이트(`A2D-14`)를 요구한다. 기존 `sot:kinekino/jobs-2-2` 및 `sot:kinekino/asset-projects` 초기 단계는 `ObservedVideo`, `AssetMaskReview::Reference`, 직접 `production.build_assets` RPC를 `Unsupported`로 유보했으나, PR 1-2는 이를 안전 경계 안에서 완결한다.

- skill: modootoday/image-assets/subject-cutout-alpha-matte-check | 적용: A2D-10/A2D-12 재합성 검증 시 알파 채널 범위(0..255)·배경 합성 프린지/헤일로/구워진 체커보드 부재·시퀀스 프레임 수/순서/극성 일관성 측정 기준 적용 | 버림: Pillow/ImageMagick CLI 및 수동 시각 판정(프로젝트 Rust 단일 경로 및 소유자 GUI 승인 규칙 준수)
- skill: modootoday/software-qa/test-fixture-and-mock-build | 적용: API/CLI 스키마·오류 상태(InvalidArgument/NeedsInput/SourceExpired/RevisionConflict/Unsupported) 매트릭스 및 결정적 임시 픽스처 생성/해제(Drop 정리)·속도/어설션 무결성 원칙 적용 | 버림: 실측 전 런타임 추정·네트워크 포트/실서비스 가정(로컬 순수 Rust/파일 파이프라인 범위)

## Decision

1. `A2D-12` 재합성 검증(`asset_raster::recompose`)은 원본 `RGBA8`과 `AssetTransform`·전경/배경 출력을 합성 premultiplied sRGB8 + alpha 공간에서 비교한다(비-1x 배율은 원본 크롭을 linear-light associated Lanczos3 순방향 보간으로 목표 해상도로 리샘플링해 레이어별 `max_rgb_diff <= 2`, `max_alpha_diff <= 1`로 검증). 오차 허용치(`max_rgb_diff <= 2`, `max_alpha_diff <= 1`) 초과나 1px 정렬 오차·극성 반전 시 `passed == false`를 기록하고 `AssetBundleOutputBuilder::finish`에서 `ErrorCode::EngineFailed`로 실패시킨다.
2. `ObservedVideo`와 `AssetMaskReview::Reference`는 `FixedAssetInputs` 카탈로그(`observed_frames`, `reviews`) 및 `AssetBuildHostConfig`의 선택적 `#[serde(default)]` 필드로 명시 구성된 경우에만 승인한다. 미구성 카탈로그나 `StaticPng`-전용 카탈로그에 대한 `ObservedVideo` 요청은 `ErrorCode::Unsupported`를 유지하고, 비사용 가능(`usable: false`) 검토 참조는 `NeedsInput`, 핀/해시 불일치는 `SourceExpired`로 구분한다. `quality_approved`와 `colorimetry_verified`는 항상 `false`로 유지한다.
3. 직접 `production.build_assets` SDK/CLI 계약을 배선하되 기존 불변량을 보존한다: `PlayerSdk::default()`는 기본 지원 명령 3개(`version`, `capabilities`, `schema`)를 유지하고, `--asset-project-root` 단독 구성 시 `asset_projects`의 `build_assets_supported`는 `false`를 유지하며, `--serve-jobs` 호스트의 직접 `production.build_assets`는 `Unsupported`를 유지한다. 로컬 CLI는 `--asset-build-config <ABS_JSON> --asset-build-config-sha256 <SHA256>`(`--endpoint`/`--asset-project-root`와 상호 배타)로 `DirectAssetBuilder`(`AssetBuildPort`)를 주입하고, `timeout_ms`/`idempotency_key`/`expected_revision`은 `Unsupported`, 덮어쓰기는 `RevisionConflict`로 거절한다.

## Consequences

- `production.build_assets`는 SDK, `LocalHost`/`EndpointClient`, 로컬 CLI에서 `ObservedVideo` 시퀀스(`SourceVideoClock`, `i64` PTS, `PreserveGap`)와 `AssetMaskReview::Reference`/`UnreviewedAcknowledged`, `A2D-12` 재합성 검증, `sequence`·`recomposition` manifest 요약을 결정적으로 실행·검증할 수 있다.
- 기존 `PlayerSdk::default()` 지원 명령 수(3), `COMMANDS` 개수(118), `asset_projects` 단독 스키마 계약, `--serve-jobs` 작업 경계, `quality_approved: false` 원칙은 모두 깨지지 않는다.
