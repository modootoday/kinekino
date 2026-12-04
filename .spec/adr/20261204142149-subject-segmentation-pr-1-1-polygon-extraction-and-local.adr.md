---
id: adr:kinekino/20261204142149
title: "Subject segmentation PR 1-1: polygon extraction and local mock CLI wiring"
status: active
created: 2026-12-04T14:21:49Z
updated: 2026-12-04T14:22:21Z
rel:
  governs: [crates/kinekino-inference/src/executor, crates/kinekino-player/src/application/api]
  depends_on: [adr:kinekino/20261108211212]
---

# Subject segmentation PR 1-1: polygon extraction and local mock CLI wiring

## Context

adr:kinekino/20261108211212는 단일 프레임 분할 executor 설계까지 정의하며, 당시 제3절(다각형 추출을 후속 조각으로 유보)과 제5절(`production.segment_subject` CLI unsupported 유지)을 두었다. PR 1-1은 로컬 PNG 입력과 명시적 `MockBackend` 범위 안에서 `segment_frame` 실행기, 디코드 가능 목 PNG, `polygon_px` 추출(`SubjectMask`, `MaskReviewState::Unreviewed`), 그리고 `production.segment_subject` SDK/CLI 계약을 함께 완결한다.

- skill: modootoday/image-assets/subject-cutout-alpha-matte-check | 적용: 응답 PNG 실제 알파/8비트 회색조 채널 검증(RGB·인덱스 거절), 마스크 극성 고정(큰 값=피사체), 0%/100% 경계값 보존 | 버림: Pillow/ImageMagick CLI 의존, 유리·연기 반투명 재추론 및 light/dark/target 합성 가장자리 육안 검토(GUI·PR 1-2 이후 범위)
- skill: modootoday/software-qa/test-fixture-and-mock-build | 적용: 계약 기반 MockBackend 디코드 가능 PNG 응답 및 실패·취소·동의·예산·프로토콜 오류 전 경로 테스트 픽스처 | 버림: HTTP 포트 점유/해제 픽스처 및 페이지네이션·레이턴시 벤치마크(인프로세스 단건 실행기 범위 밖)

## Decision

1. `kinekino-inference`의 `executor::segment_frame`은 adr:kinekino/20261108211212 제1~4·6절을 그대로 구현하되, 응답 PNG의 후속 검증(디코드, 동일 크기, 8비트 회색조 또는 알파 채널, 고정 극성)이 통과한 뒤에만 `CostGuard` 원장에 과금 기록을 남긴다. `Protocol` 실패는 1회 백엔드 호출 후 미과금·미게시로 종료한다.
2. `polygon_px` 추출을 PR 1-1에 포함한다. 전경(`alpha > 0`)이 없으면 `coverage == 0.0` 및 `polygon_px: None`을 돌려주고, 전경이 있으면 최대 4-연결 전경 성분의 외곽 픽셀 모서리 윤곽(`[0..=width_px, 0..=height_px]`, 연속 중복 제거·공선 단순화)을 추출한다. `SubjectMask.review_state`는 항상 `MaskReviewState::Unreviewed`다.
3. `production.segment_subject`의 CLI/SDK 계약을 활성화 가능하도록 배선하되, `PlayerSdk::default()`는 계속 `unsupported`(기본 지원 명령 3개 유지)로 두고 명시적으로 `SubjectSegmentationPort`가 주입된 SDK/로컬 호스트/테스트 경로에서만 `MockBackend`로 실행한다. 프로덕션 기본 CLI는 묵시적 `MockBackend` 주입 없이 로컬 PNG 경로 검증(`InvalidArgument`) 후 `Unsupported`를 반환한다.
4. 원격 URL(`http://`, `https://`, `file://`, `data:`), UNC 경로(`\\`), 상대 경로, 비-PNG 파일, 덮어쓰기(`RevisionConflict`), 유료·원격 추론 및 모델 다운로드는 계속 금지한다.

## Consequences

- `production.segment_subject`는 로컬 PNG 기반 단건 분할(`SubjectMask` `Unreviewed`)을 SDK/CLI 계약으로 검증할 수 있으며, 실제 모델 다운로드·유료 원격 추론·GUI 품질 승인은 포함하지 않는다.
- 기존 `adr:kinekino/20261108211212`의 안전 규칙(입력 바이트 최소 전달, 극성 고정, `Protocol` 미과금, `Unreviewed` 유지)은 모두 보존된다.
