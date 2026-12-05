//! Studio Short (`CLIP`) shell & `Manual` sub-panel TSX builder.
use super::STUDIO_SHORT_PRESETS;
use super::views_rec_batch::{batch_panel, recommend_panel};

pub fn short_workspace() -> String {
    let mut preset_btns = String::new();
    for i in 0..STUDIO_SHORT_PRESETS {
        preset_btns.push_str(&format!(
            "<button id=\"studioShortPreset{i}\" className=\"aw-filter\" hidden={{props.noShortPreset{i}}} aria-pressed={{props.shortPresetSel{i}}} tabIndex={{props.shortPresetTab{i}}} onClick={{() => setstudioShortPreset{i}Count(p => p + 1)}}>{{props.shortPresetLabel{i}}}</button>\n"
        ));
    }
    let rec = recommend_panel();
    let bat = batch_panel();
    format!(
        r#"<section id="studioShortPanel" className={{props.studioShortClass}} aria-label="숏폼 제작" aria-hidden={{props.noStudioShort}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 숏폼</h1><p>단일 구간 클립 프로젝트(ClipDocument)를 편집하고 하이라이트 제안과 일괄 작업을 관리합니다.</p></header>
  <div className="aw-subtitle-tabs" role="tablist" aria-label="숏폼 작업 탭">
    <button id="studioShortTabManual" className="aw-subtitle-tab" role="tab" aria-selected={{props.shortTabManualSel}} data-state={{props.shortTabManualState}} tabIndex={{props.studioShortTab}} onClick={{() => setstudioShortTabManualCount(p => p + 1)}}><span className="aw-icon aw-icon-clip" aria-hidden="true"></span>수동</button>
    <button id="studioShortTabRecommend" className="aw-subtitle-tab" role="tab" aria-selected={{props.shortTabRecSel}} data-state={{props.shortTabRecState}} tabIndex={{props.studioShortTab}} onClick={{() => setstudioShortTabRecommendCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>AI 추천</button>
    <button id="studioShortTabBatch" className="aw-subtitle-tab" role="tab" aria-selected={{props.shortTabBatchSel}} data-state={{props.shortTabBatchState}} tabIndex={{props.studioShortTab}} onClick={{() => setstudioShortTabBatchCount(p => p + 1)}}><span className="aw-icon aw-icon-episodes" aria-hidden="true"></span>일괄</button>
  </div>
  <div className="kk-studio-stage" hidden={{props.noStudioShortMedia}}>
    <video id="studioShortVideo" className="kk-studio-video" tabIndex="-1" aria-hidden="true" hidden={{props.noStudioShortMedia}}></video>
  </div>
  <div className="kk-studio-subslot">
    <section id="studioShortManualPanel" className={{props.studioShortManualClass}} aria-label="수동 숏폼 편집" aria-hidden={{props.noStudioShortManual}}>
      <article className="kk-studio-card">
        <h2>클립 프로젝트 (clip_projects)</h2>
        <div className="kk-studio-field-row">
          <label className="kk-studio-field-label" htmlFor="studioShortProjIdInput">프로젝트 ID</label>
          <input id="studioShortProjIdInput" className="aw-text-input kk-studio-grow" type="text" placeholder="예: clip-01" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortProjIdValue}}/>
          <button id="studioShortProjInspect" className="aw-button aw-button-compact" disabled={{props.shortProjInspectDisabled}} tabIndex={{props.shortProjInspectTab}} onClick={{() => setstudioShortProjInspectCount(p => p + 1)}}>조회</button>
          <button id="studioShortProjSave" className="aw-button aw-button-outline-accent aw-button-compact" disabled={{props.shortProjSaveDisabled}} tabIndex={{props.shortProjSaveTab}} onClick={{() => setstudioShortProjSaveCount(p => p + 1)}}>개정 저장 (CAS)</button>
        </div>
        <p className="aw-muted aw-numeric">{{props.shortProjMeta}}</p>
        <div className="kk-studio-row">
          <label className="kk-studio-field-label" htmlFor="studioShortStartInput">시작 (µs)</label>
          <input id="studioShortStartInput" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortStartValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioShortEndInput">끝 (µs)</label>
          <input id="studioShortEndInput" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortEndValue}}/>
        </div>
        <div className="kk-studio-row">
          <label className="kk-studio-field-label" htmlFor="studioShortCropX">Crop L</label>
          <input id="studioShortCropX" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortCropXValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioShortCropY">Crop T</label>
          <input id="studioShortCropY" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortCropYValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioShortCropW">Crop W</label>
          <input id="studioShortCropW" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortCropWValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioShortCropH">Crop H</label>
          <input id="studioShortCropH" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} value={{props.shortCropHValue}}/>
        </div>
        <div className="kk-studio-row">
          <span className="kk-studio-field-label">출력 프리셋</span>
          <div className="aw-filter-group" role="group" aria-label="출력 프리셋">
            {preset_btns}
          </div>
          <span className="aw-muted">{{props.shortPresetSummary}}</span>
        </div>
        <div className="kk-studio-actions">
          <button id="studioShortReviewOnly" className="aw-filter" aria-pressed={{props.shortReviewOnly}} disabled={{props.noStudioShortManual}} tabIndex={{props.studioShortManualTab}} onClick={{() => setstudioShortReviewOnlyCount(p => p + 1)}}>검토용 산출물 확인 (review_artifact_only)</button>
          <button id="studioShortRenderRun" className="aw-button aw-button-primary" disabled={{props.shortRenderDisabled}} tabIndex={{props.shortRenderTab}} onClick={{() => setstudioShortRenderRunCount(p => p + 1)}}>숏폼 만들기 (Jobs)</button>
          <button id="studioShortTrackDisabled" className="aw-button aw-button-compact" disabled={{true}} tabIndex="-1" onClick={{() => setstudioShortTrackDisabledCount(p => p + 1)}}>피사체 추적 · 다중 클립 (미지원)</button>
        </div>
      </article>
      <div id="studioShortManualNotice" className={{props.shortManualNoticeClass}} role="status">
        <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
        <div className="aw-notice-content"><p className="aw-notice-title">{{props.shortManualNotice}}</p></div>
      </div>
    </section>
    {rec}
    {bat}
  </div>
</section>"#
    )
}

pub fn short_inspector() -> String {
    r#"<aside id="studioShortInspector" className="aw-inspector" aria-label="숏폼 정보" hidden={props.noStudioShortInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-clip" aria-hidden="true"></span><h2>{props.shortInspTitle}</h2></div>
    <section className="aw-inspector-section">
      <h3>연결 상태</h3>
      <dl className="aw-metadata">
        <dt>프로젝트 저장</dt><dd>{props.shortInspCapClip}</dd>
        <dt>렌더 작업</dt><dd>{props.shortInspCapRender}</dd>
        <dt>일괄 작업</dt><dd>{props.shortInspCapBatch}</dd>
        <dt>하이라이트 자동 추출</dt><dd>미지원 (highlight_recommend: false)</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>계약 제한</h3>
      <p className="aw-muted">첫 버전 숏폼은 단일 구간(60초 이하), exact_reencode MP4/H264 SDR만 지원하며 자동 업로드하지 않습니다.</p>
    </section>
  </div>
</aside>"#.to_owned()
}
