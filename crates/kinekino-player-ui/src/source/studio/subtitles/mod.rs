//! Studio Subtitles (`SUB`) view model, TSX composition, and prop builders.
pub mod props;
pub mod views_corr_conv;
pub mod views_speech_ocr;

use kinekino_core::studio::{
    ConvertSubtitlesPreview, ConvertSubtitlesReceipt, CorrectionProposalDetail,
    CorrectionProposalRow, ExportAcceptedSubtitlesReceipt, SpeakerPolicyKind, SubtitleFormatKind,
    SubtitleLossItem, SubtitleTab, TranscriptToSubtitlesReceipt,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechView {
    pub input_path: String,
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub max_chars: String,
    pub min_secs: String,
    pub max_secs: String,
    pub allow_loss: bool,
    pub collision: bool,
    pub losses: Vec<SubtitleLossItem>,
    pub receipt: Option<TranscriptToSubtitlesReceipt>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for SpeechView {
    fn default() -> Self {
        Self {
            input_path: String::new(),
            output_path: String::new(),
            output_format: SubtitleFormatKind::Srt,
            max_chars: "42".into(),
            min_secs: "0.7".into(),
            max_secs: "6.0".into(),
            allow_loss: false,
            collision: false,
            losses: Vec::new(),
            receipt: None,
            notice: "음성 인식(ASR)은 현재 미지원입니다. 트랜스크립트 JSON으로 자막을 생성할 수 있습니다."
                .into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrView {
    pub models_loaded: bool,
    pub catalog_count: usize,
    pub catalog_notice: String,
}

impl Default for OcrView {
    fn default() -> Self {
        Self {
            models_loaded: false,
            catalog_count: 0,
            catalog_notice:
                "화면 OCR 백엔드는 현재 미지원입니다 (capabilities.subtitles.ocr = unsupported)."
                    .into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionView {
    pub loaded: bool,
    pub rows: Vec<CorrectionProposalRow>,
    pub selected_row: Option<usize>,
    pub detail: Option<CorrectionProposalDetail>,
    pub selected_item: Option<usize>,
    pub draft_input: String,
    pub export_path: String,
    pub export_format: SubtitleFormatKind,
    pub export_allow_loss: bool,
    pub export_collision: bool,
    pub export_losses: Vec<SubtitleLossItem>,
    pub export_receipt: Option<ExportAcceptedSubtitlesReceipt>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for CorrectionView {
    fn default() -> Self {
        Self {
            loaded: false,
            rows: Vec::new(),
            selected_row: None,
            detail: None,
            selected_item: None,
            draft_input: String::new(),
            export_path: String::new(),
            export_format: SubtitleFormatKind::Srt,
            export_allow_loss: false,
            export_collision: false,
            export_losses: Vec::new(),
            export_receipt: None,
            notice: "교정 제안 목록을 새로고침하여 검토하세요 (자동 채택 없음 · Unreviewed 유지)."
                .into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertView {
    pub input_path: String,
    pub output_path: String,
    pub input_format: SubtitleFormatKind,
    pub output_format: SubtitleFormatKind,
    pub speaker_policy: SpeakerPolicyKind,
    pub range_in: String,
    pub range_out: String,
    pub allow_loss: bool,
    pub collision: bool,
    pub preview: Option<ConvertSubtitlesPreview>,
    pub losses: Vec<SubtitleLossItem>,
    pub receipt: Option<ConvertSubtitlesReceipt>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for ConvertView {
    fn default() -> Self {
        Self {
            input_path: String::new(),
            output_path: String::new(),
            input_format: SubtitleFormatKind::Srt,
            output_format: SubtitleFormatKind::Vtt,
            speaker_policy: SpeakerPolicyKind::Omit,
            range_in: String::new(),
            range_out: String::new(),
            allow_loss: false,
            collision: false,
            preview: None,
            losses: Vec::new(),
            receipt: None,
            notice: "입력 자막 파일과 새 출력 경로를 지정한 뒤 미리보기를 확인하세요.".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudioSubtitlesView {
    pub tab: SubtitleTab,
    pub live_cue: String,
    pub speech: SpeechView,
    pub ocr: OcrView,
    pub correction: CorrectionView,
    pub convert: ConvertView,
}

pub fn prop_types() -> String {
    props::prop_types()
}

pub fn insert_props(
    view: &crate::source::View,
    active: bool,
    insp_active: bool,
    out: &mut std::collections::BTreeMap<String, crate::source::Prop>,
) {
    props::insert_props(view, active, insp_active, out);
}

pub fn subtitles_workspace() -> String {
    let speech = views_speech_ocr::speech_panel();
    let ocr = views_speech_ocr::ocr_panel();
    let corr = views_corr_conv::correction_panel();
    let conv = views_corr_conv::convert_panel();
    format!(
        r#"<section id="studioSubtitlesPanel" className={{props.studioSubtitlesClass}} aria-label="자막 작업" aria-hidden={{props.noStudioSubtitles}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 자막</h1><p>트랜스크립트 변환, 화면 OCR 상태, 교정 제안 검토, 자막 형식 변환을 수행합니다.</p></header>
  <div className="aw-subtitle-tabs" role="tablist" aria-label="자막 작업 탭">
    <button id="studioSubTabSpeech" className="aw-subtitle-tab" role="tab" aria-selected={{props.subTabSpeechSel}} data-state={{props.subTabSpeechState}} tabIndex={{props.studioSubtitlesTab}} onClick={{() => setstudioSubTabSpeechCount(p => p + 1)}}><span className="aw-icon aw-icon-microphone" aria-hidden="true"></span>음성 인식</button>
    <button id="studioSubTabOcr" className="aw-subtitle-tab" role="tab" aria-selected={{props.subTabOcrSel}} data-state={{props.subTabOcrState}} tabIndex={{props.studioSubtitlesTab}} onClick={{() => setstudioSubTabOcrCount(p => p + 1)}}><span className="aw-icon aw-icon-scan-text" aria-hidden="true"></span>화면 OCR</button>
    <button id="studioSubTabCorrection" className="aw-subtitle-tab" role="tab" aria-selected={{props.subTabCorrSel}} data-state={{props.subTabCorrState}} tabIndex={{props.studioSubtitlesTab}} onClick={{() => setstudioSubTabCorrectionCount(p => p + 1)}}><span className="aw-icon aw-icon-text-document" aria-hidden="true"></span>교정</button>
    <button id="studioSubTabConvert" className="aw-subtitle-tab" role="tab" aria-selected={{props.subTabConvSel}} data-state={{props.subTabConvState}} tabIndex={{props.studioSubtitlesTab}} onClick={{() => setstudioSubTabConvertCount(p => p + 1)}}><span className="aw-icon aw-icon-subtitles" aria-hidden="true"></span>변환</button>
  </div>
  <div className="kk-studio-stage">
    <video id="studioSubtitlesVideo" className="kk-studio-video" tabIndex="-1" aria-hidden="true" hidden={{props.noStudioSubMedia}}></video>
    <p className="aw-muted" hidden={{!props.noStudioSubMedia}}>열린 미디어가 없습니다. 자막 파일·제안 작업은 미디어 없이도 실행할 수 있습니다.</p>
    <p className="aw-notice-detail" hidden={{props.noStudioSubLiveCue}}>현재 재생 자막: {{props.studioSubLiveCue}}</p>
  </div>
  <div className="kk-studio-subslot">
    {speech}
    {ocr}
    {corr}
    {conv}
  </div>
</section>"#
    )
}

pub fn subtitles_inspector() -> String {
    r#"<aside id="studioSubtitlesInspector" className="aw-inspector" aria-label="자막 작업 상세" hidden={props.noStudioSubInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-subtitles" aria-hidden="true"></span><h2>{props.subInspTitle}</h2></div>
    <section className="aw-inspector-section">
      <h3>연결 상태</h3>
      <dl className="aw-metadata">
        <dt>현재 탭</dt><dd>{props.subInspTitle}</dd>
        <dt>자막 변환</dt><dd>{props.subInspCapConvert}</dd>
        <dt>ASS 입력</dt><dd>{props.subInspCapAssIn}</dd>
        <dt>음성 인식(ASR)</dt><dd>{props.subInspCapAsr}</dd>
        <dt>화면 OCR</dt><dd>{props.subInspCapOcr}</dd>
        <dt>교정 제안</dt><dd>{props.subInspCapProposals}</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>검토 · 출력 요약</h3>
      <dl className="aw-metadata">
        <dt>선택 제안</dt><dd>{props.corrSelProposalMeta}</dd>
        <dt>검토 상태</dt><dd>{props.corrReviewBadge}</dd>
        <dt>자동 반영</dt><dd>false (수동 수락 필수)</dd>
      </dl>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <p className="aw-muted">모든 AI/제안 결과는 소유자 확인 전까지 Unreviewed 상태를 유지하며, 모든 내보내기는 기존 파일을 덮어쓰지 않습니다 (overwrite: false).</p>
  </div>
</aside>"#.to_owned()
}
