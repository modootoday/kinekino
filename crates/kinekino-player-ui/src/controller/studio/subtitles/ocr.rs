//! Studio Subtitles (`SUB`) Screen OCR controller (read-only model count; execution unsupported).
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use kinekino_core::studio::{ModelCatalogSnapshot, StudioError};

pub(super) fn refresh_models<E: Engine>(ctl: &mut Controller<E>) {
    if ctl.view.studio.subtitles.ocr.models_loaded || !ctl.studio.capabilities.models_read {
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::SubtitlesOcrModels, |port| {
        StudioReply::OcrModels(port.list_models(Some("ocr")))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_models<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ModelCatalogSnapshot, StudioError>,
) {
    ctl.view.studio.subtitles.ocr.models_loaded = true;
    match res {
        Ok(snap) => {
            ctl.view.studio.subtitles.ocr.catalog_count = snap.models.len();
            ctl.view.studio.subtitles.ocr.catalog_notice = if snap.models.is_empty() {
                "카탈로그에 등록된 OCR 모델이 없습니다 (실행 미지원).".into()
            } else {
                format!(
                    "카탈로그 OCR 모델 {}개 확인됨 (읽기 전용 · 실행 미지원).",
                    snap.models.len()
                )
            };
        }
        Err(_) => {
            ctl.view.studio.subtitles.ocr.catalog_notice =
                "OCR 모델 카탈로그를 읽지 못했습니다.".into();
        }
    }
}
