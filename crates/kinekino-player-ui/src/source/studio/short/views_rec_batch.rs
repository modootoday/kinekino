//! Studio Short (`CLIP`) `Recommend` and `Batch` sub-panel TSX builders.
use super::{STUDIO_SHORT_BATCH_ROWS, STUDIO_SHORT_REC_ITEMS, STUDIO_SHORT_REC_ROWS};

pub fn recommend_panel() -> String {
    let mut rows = String::new();
    for i in 0..STUDIO_SHORT_REC_ROWS {
        rows.push_str(&format!(
            "<button id=\"studioShortRecRow{i}\" className=\"kk-studio-item\" hidden={{props.noShortRecRow{i}}} aria-selected={{props.shortRecRowSel{i}}} tabIndex={{props.shortRecRowTab{i}}} onClick={{() => setstudioShortRecRow{i}Count(p => p + 1)}}><span><strong>{{props.shortRecRowTitle{i}}}</strong></span><span className=\"aw-badge\">{{props.shortRecRowMeta{i}}}</span></button>\n"
        ));
    }
    let mut items = String::new();
    for i in 0..STUDIO_SHORT_REC_ITEMS {
        items.push_str(&format!(
            "<button id=\"studioShortRecItem{i}\" className=\"aw-clip-recommendation\" hidden={{props.noShortRecItem{i}}} data-preview-selected={{props.shortRecItemSel{i}}} tabIndex={{props.shortRecItemTab{i}}} onClick={{() => setstudioShortRecItem{i}Count(p => p + 1)}}><span className=\"aw-badge\">후보</span><span className=\"aw-clip-recommendation-details\"><strong>{{props.shortRecItemTitle{i}}}</strong><span className=\"aw-clip-recommendation-time\">{{props.shortRecItemRange{i}}}</span></span><span className=\"aw-clip-recommendation-evidence-text\">근거 큐: {{props.shortRecItemRefs{i}}}</span></button>\n"
        ));
    }
    format!(
        r#"<section id="studioShortRecPanel" className={{props.studioShortRecClass}} aria-label="하이라이트 추천 제안" aria-hidden={{props.noStudioShortRec}}>
  <div className="kk-studio-row">
    <button id="studioShortRecRefresh" className="aw-button aw-button-compact" disabled={{props.noStudioShortRec}} tabIndex={{props.studioShortRecTab}} onClick={{() => setstudioShortRecRefreshCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>제안 새로고침</button>
    <button id="studioShortRecRegenDisabled" className="aw-button aw-button-compact" disabled={{true}} tabIndex="-1" onClick={{() => setstudioShortRecRegenDisabledCount(p => p + 1)}}>다시 추천 (미지원)</button>
    <span className="aw-badge">{{props.shortRecReviewBadge}}</span>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h2>하이라이트 제안 목록 (proposals)</h2>
      <div className="kk-studio-list" role="listbox" aria-label="하이라이트 제안">
        {rows}
        <p className="aw-muted" hidden={{!props.shortRecEmpty}}>표시할 하이라이트 제안이 없습니다.</p>
      </div>
    </article>
    <article className="kk-studio-card">
      <h2>후보 장면 (근거 큐 기반)</h2>
      <div className="kk-studio-list" role="listbox" aria-label="후보 목록">
        {items}
        <p className="aw-muted" hidden={{!props.shortRecItemsEmpty}}>제안을 선택하면 후보가 표시됩니다.</p>
      </div>
    </article>
  </div>
  <article className="kk-studio-card">
    <label className="kk-studio-field-label" htmlFor="studioShortHighlightTitle">후보 제목 편집 (CAS expected_revision 검증)</label>
    <textarea id="studioShortHighlightTitle" className="aw-text-input aw-draft-input" disabled={{props.noStudioShortRec}} tabIndex={{props.studioShortRecTab}} value={{props.shortHighlightTitleValue}}></textarea>
    <div className="kk-studio-actions">
      <button id="studioShortRecSaveDraft" className="aw-button aw-button-outline-accent" disabled={{props.shortRecSaveDisabled}} tabIndex={{props.shortRecSaveTab}} onClick={{() => setstudioShortRecSaveDraftCount(p => p + 1)}}>초안 저장 (CAS)</button>
      <button id="studioShortRecAccept" className="aw-button aw-button-primary" disabled={{props.shortRecAcceptDisabled}} tabIndex={{props.shortRecAcceptTab}} onClick={{() => setstudioShortRecAcceptCount(p => p + 1)}}>제안 수락 (수동)</button>
      <button id="studioShortRecApply" className="aw-button" disabled={{props.shortRecApplyDisabled}} tabIndex={{props.shortRecApplyTab}} onClick={{() => setstudioShortRecApplyCount(p => p + 1)}}>선택 구간 수동 편집에 복사</button>
    </div>
  </article>
  <div id="studioShortRecNotice" className={{props.shortRecNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.shortRecNotice}}</p></div>
  </div>
</section>"#
    )
}

pub fn batch_panel() -> String {
    let mut rows = String::new();
    for i in 0..STUDIO_SHORT_BATCH_ROWS {
        rows.push_str(&format!(
            "<div id=\"studioShortBatchRow{i}\" className=\"aw-job-row\" role=\"row\" hidden={{props.noShortBatchRow{i}}}><span className=\"aw-job-cell\">{{props.shortBatchItemId{i}}}</span><span className=\"aw-job-cell\">{{props.shortBatchOp{i}}}</span><span className=\"aw-badge\">{{props.shortBatchState{i}}}</span><span className=\"aw-job-cell\">{{props.shortBatchErr{i}}}</span></div>\n"
        ));
    }
    format!(
        r#"<section id="studioShortBatchPanel" className={{props.studioShortBatchClass}} aria-label="일괄 작업" aria-hidden={{props.noStudioShortBatch}}>
  <article className="kk-studio-card">
    <h2>일괄 작업 관리 (job_batches)</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioShortBatchIdInput">배치 ID</label>
      <input id="studioShortBatchIdInput" className="aw-text-input kk-studio-grow" type="text" placeholder="예: batch-01" disabled={{props.noStudioShortBatch}} tabIndex={{props.studioShortBatchTab}} value={{props.shortBatchIdValue}}/>
      <button id="studioShortBatchInspect" className="aw-button aw-button-compact" disabled={{props.shortBatchInspectDisabled}} tabIndex={{props.shortBatchInspectTab}} onClick={{() => setstudioShortBatchInspectCount(p => p + 1)}}>조회</button>
    </div>
    <p className="aw-muted aw-numeric">{{props.shortBatchSummary}}</p>
    <div className="kk-studio-actions">
      <button id="studioShortBatchSubmit" className="aw-button aw-button-primary" disabled={{props.shortBatchMutateDisabled}} tabIndex={{props.shortBatchMutateTab}} onClick={{() => setstudioShortBatchSubmitCount(p => p + 1)}}>배치 제출</button>
      <button id="studioShortBatchRefresh" className="aw-button" disabled={{props.shortBatchMutateDisabled}} tabIndex={{props.shortBatchMutateTab}} onClick={{() => setstudioShortBatchRefreshCount(p => p + 1)}}>상태 새로고침</button>
      <button id="studioShortBatchRetry" className="aw-button aw-button-outline-accent" disabled={{props.shortBatchMutateDisabled}} tabIndex={{props.shortBatchMutateTab}} onClick={{() => setstudioShortBatchRetryCount(p => p + 1)}}>실패 항목 재시도</button>
    </div>
  </article>
  <div className="aw-job-table" role="table" aria-label="배치 항목 목록">
    <div className="aw-job-table-head" role="row"><span role="columnheader">항목</span><span role="columnheader">작업</span><span role="columnheader">상태</span><span role="columnheader">오류</span></div>
    <div>{rows}</div>
    <p className="aw-muted" hidden={{!props.shortBatchEmpty}}>로드된 배치 항목이 없습니다 (회차 자동 스캔·점수 기준 선택·예상 시간 미지원).</p>
  </div>
  <div id="studioShortBatchNotice" className={{props.shortBatchNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.shortBatchNotice}}</p></div>
  </div>
</section>"#
    )
}
