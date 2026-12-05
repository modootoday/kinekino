//! Studio Subtitles (`SUB`) `Correction` & `Convert` sub-panel TSX builders.
use super::super::{STUDIO_CORR_ITEMS, STUDIO_CORR_ROWS};

pub fn correction_panel() -> String {
    let mut rows = String::new();
    for i in 0..STUDIO_CORR_ROWS {
        rows.push_str(&format!(
            "<button id=\"studioCorrRow{i}\" className=\"kk-studio-item\" hidden={{props.noCorrRow{i}}} aria-selected={{props.corrRowSel{i}}} tabIndex={{props.corrRowTab{i}}} onClick={{() => setstudioCorrRow{i}Count(p => p + 1)}}><span><strong>{{props.corrRowTitle{i}}}</strong></span><span className=\"aw-badge\">{{props.corrRowMeta{i}}}</span></button>\n"
        ));
    }
    let mut items = String::new();
    for i in 0..STUDIO_CORR_ITEMS {
        items.push_str(&format!(
            "<button id=\"studioCorrItem{i}\" className=\"kk-studio-item\" hidden={{props.noCorrItem{i}}} aria-selected={{props.corrItemSel{i}}} tabIndex={{props.corrItemTab{i}}} onClick={{() => setstudioCorrItem{i}Count(p => p + 1)}}><span>{{props.corrItemId{i}}}</span><span className=\"aw-muted\">{{props.corrItemText{i}}}</span></button>\n"
        ));
    }
    format!(
        r#"<section id="studioCorrPanel" className={{props.studioCorrClass}} aria-label="자막 교정 제안" aria-hidden={{props.noStudioCorr}}>
  <div className="kk-studio-row">
    <button id="studioCorrRefresh" className="aw-button aw-button-compact" tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrRefreshCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>제안 새로고침</button>
    <span className="aw-badge">{{props.corrReviewBadge}}</span>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h2>교정 제안 목록</h2>
      <div className="kk-studio-list" role="listbox" aria-label="교정 제안">
        {rows}
        <p className="aw-muted" hidden={{!props.corrEmpty}}>표시할 교정 제안이 없습니다.</p>
      </div>
    </article>
    <article className="kk-studio-card">
      <h2>큐 항목</h2>
      <div className="kk-studio-list" role="listbox" aria-label="제안 큐 목록">
        {items}
        <p className="aw-muted" hidden={{!props.corrItemsEmpty}}>제안을 선택하면 큐가 표시됩니다.</p>
      </div>
    </article>
  </div>
  <div className="aw-text-comparison">
    <dl>
      <dt>원문</dt><dd>{{props.corrSrcText}}</dd>
      <dt>교정 초안</dt><dd>{{props.corrDraftPreview}}</dd>
      <dt>문자 차이</dt><dd className="aw-comparison-state">{{props.corrDiffSummary}}</dd>
    </dl>
  </div>
  <article className="kk-studio-card">
    <label className="kk-studio-field-label" htmlFor="studioCorrDraftInput">초안 직접 편집 (CAS expected_revision 검증)</label>
    <textarea id="studioCorrDraftInput" className="aw-text-input aw-draft-input" disabled={{props.noStudioCorr}} tabIndex={{props.studioCorrTab}} value={{props.corrDraftValue}}></textarea>
    <div className="kk-studio-actions">
      <button id="studioCorrSaveDraft" className="aw-button aw-button-outline-accent" disabled={{props.corrSaveDisabled}} tabIndex={{props.corrSaveTab}} onClick={{() => setstudioCorrSaveDraftCount(p => p + 1)}}>초안 개정 저장</button>
      <button id="studioCorrRevertItem" className="aw-button" disabled={{props.corrSaveDisabled}} tabIndex={{props.corrSaveTab}} onClick={{() => setstudioCorrRevertItemCount(p => p + 1)}}>원문으로 되돌리기</button>
      <button id="studioCorrAccept" className="aw-button aw-button-primary" disabled={{props.corrAcceptDisabled}} tabIndex={{props.corrAcceptTab}} onClick={{() => setstudioCorrAcceptCount(p => p + 1)}}>제안 수락 (수동)</button>
    </div>
  </article>
  <article className="kk-studio-card">
    <h2>수락된 자막 내보내기 (proposals.export_subtitles · overwrite: false)</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioCorrExportPath">출력 경로</label>
      <input id="studioCorrExportPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 자막 파일 절대 경로" disabled={{props.noStudioCorr}} tabIndex={{props.studioCorrTab}} value={{props.corrExportPathValue}}/>
      <button id="studioCorrBrowseExport" className="aw-button aw-button-compact" tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrBrowseExportCount(p => p + 1)}}>찾아보기</button>
    </div>
    <div className="kk-studio-row">
      <div className="aw-filter-group" role="group" aria-label="수락 자막 출력 형식">
        <button id="studioCorrExportSrt" className="aw-filter" aria-pressed={{props.corrExportSrt}} tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrExportSrtCount(p => p + 1)}}>SRT</button>
        <button id="studioCorrExportVtt" className="aw-filter" aria-pressed={{props.corrExportVtt}} tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrExportVttCount(p => p + 1)}}>WebVTT</button>
        <button id="studioCorrExportAss" className="aw-filter" aria-pressed={{props.corrExportAss}} tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrExportAssCount(p => p + 1)}}>ASS</button>
      </div>
      <button id="studioCorrAllowLoss" className="aw-filter" aria-pressed={{props.corrAllowLoss}} tabIndex={{props.studioCorrTab}} onClick={{() => setstudioCorrAllowLossCount(p => p + 1)}}>allow_loss</button>
      <button id="studioCorrExportRun" className="aw-button aw-button-primary" disabled={{props.corrExportDisabled}} tabIndex={{props.corrExportTab}} onClick={{() => setstudioCorrExportRunCount(p => p + 1)}}>수락 자막 내보내기</button>
    </div>
    <div className="aw-notice aw-notice-warning" role="status" hidden={{!props.corrExportCollision}}>
      <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
      <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌</p><p className="aw-notice-detail">같은 경로에 파일이 이미 존재합니다 (overwrite: false).</p></div>
    </div>
    <div id="studioCorrLossNotice" className="aw-loss-notice" role="status" hidden={{props.noCorrExportLosses}}>
      <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
      <div><h3>내보내기 손실 검토</h3><p className="aw-notice-detail">{{props.corrExportLosses}}</p></div>
    </div>
  </article>
  <div id="studioCorrNotice" className={{props.corrNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.corrNotice}}</p><p className="aw-notice-detail">{{props.corrReceiptText}}</p></div>
  </div>
</section>"#
    )
}

pub fn convert_panel() -> String {
    r#"<section id="studioConvPanel" className={props.studioConvClass} aria-label="자막 변환" aria-hidden={props.noStudioConv}>
  <article className="kk-studio-card">
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioConvInputPath">입력 파일</label>
      <input id="studioConvInputPath" className="aw-text-input kk-studio-grow" type="text" placeholder="UTF-8 SRT / WebVTT / ASS 경로" disabled={props.noStudioConv} tabIndex={props.studioConvTab} value={props.convInputValue}/>
      <button id="studioConvBrowseIn" className="aw-button aw-button-compact" tabIndex={props.studioConvTab} onClick={() => setstudioConvBrowseInCount(p => p + 1)}>찾아보기</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioConvOutputPath">저장 경로</label>
      <input id="studioConvOutputPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 출력 파일 경로 (덮어쓰기 불가)" disabled={props.noStudioConv} tabIndex={props.studioConvTab} value={props.convOutputValue}/>
      <button id="studioConvBrowseOut" className="aw-button aw-button-compact" tabIndex={props.studioConvTab} onClick={() => setstudioConvBrowseOutCount(p => p + 1)}>저장 위치</button>
    </div>
    <div className="kk-studio-row">
      <span className="kk-studio-field-label">입력 형식</span>
      <div className="aw-filter-group" role="group" aria-label="입력 자막 형식">
        <button id="studioConvInSrt" className="aw-filter" aria-pressed={props.convInSrt} tabIndex={props.studioConvTab} onClick={() => setstudioConvInSrtCount(p => p + 1)}>SRT</button>
        <button id="studioConvInVtt" className="aw-filter" aria-pressed={props.convInVtt} tabIndex={props.studioConvTab} onClick={() => setstudioConvInVttCount(p => p + 1)}>WebVTT</button>
        <button id="studioConvInAss" className="aw-filter" aria-pressed={props.convInAss} disabled={props.convInAssDisabled} tabIndex={props.convInAssTab} onClick={() => setstudioConvInAssCount(p => p + 1)}>ASS</button>
      </div>
      <span className="kk-studio-field-label">출력 형식</span>
      <div className="aw-filter-group" role="group" aria-label="출력 자막 형식">
        <button id="studioConvOutSrt" className="aw-filter" aria-pressed={props.convOutSrt} tabIndex={props.studioConvTab} onClick={() => setstudioConvOutSrtCount(p => p + 1)}>SRT</button>
        <button id="studioConvOutVtt" className="aw-filter" aria-pressed={props.convOutVtt} tabIndex={props.studioConvTab} onClick={() => setstudioConvOutVttCount(p => p + 1)}>WebVTT</button>
        <button id="studioConvOutAss" className="aw-filter" aria-pressed={props.convOutAss} tabIndex={props.studioConvTab} onClick={() => setstudioConvOutAssCount(p => p + 1)}>ASS</button>
      </div>
    </div>
    <div className="kk-studio-row">
      <span className="kk-studio-field-label">화자 정책</span>
      <div className="aw-filter-group" role="group" aria-label="화자 정책">
        <button id="studioConvSpeakerOmit" className="aw-filter" aria-pressed={props.convSpeakerOmit} tabIndex={props.studioConvTab} onClick={() => setstudioConvSpeakerOmitCount(p => p + 1)}>생략 (omit)</button>
        <button id="studioConvSpeakerPrefix" className="aw-filter" aria-pressed={props.convSpeakerPrefix} tabIndex={props.studioConvTab} onClick={() => setstudioConvSpeakerPrefixCount(p => p + 1)}>접두어 (prefix)</button>
      </div>
      <label className="kk-studio-field-label" htmlFor="studioConvRangeIn">구간 시작</label>
      <input id="studioConvRangeIn" className="aw-text-input" type="text" placeholder="선택 (예: 0:10)" disabled={props.noStudioConv} tabIndex={props.studioConvTab} value={props.convRangeInValue}/>
      <label className="kk-studio-field-label" htmlFor="studioConvRangeOut">구간 끝</label>
      <input id="studioConvRangeOut" className="aw-text-input" type="text" placeholder="선택 (예: 1:00)" disabled={props.noStudioConv} tabIndex={props.studioConvTab} value={props.convRangeOutValue}/>
    </div>
    <div className="kk-studio-actions">
      <button id="studioConvPreviewBtn" className="aw-button aw-button-outline-accent" tabIndex={props.studioConvTab} onClick={() => setstudioConvPreviewBtnCount(p => p + 1)}>미리보기 (쓰기 없음)</button>
      <button id="studioConvAllowLoss" className="aw-filter" aria-pressed={props.convAllowLoss} tabIndex={props.studioConvTab} onClick={() => setstudioConvAllowLossCount(p => p + 1)}>손실 확인 후 변환 (allow_loss)</button>
      <button id="studioConvRun" className="aw-button aw-button-primary" disabled={props.convRunDisabled} tabIndex={props.convRunTab} onClick={() => setstudioConvRunCount(p => p + 1)}>새 파일로 변환</button>
    </div>
  </article>
  <div id="studioConvCollision" className="aw-notice aw-notice-warning" role="status" hidden={!props.convCollision}>
    <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌</p><p className="aw-notice-detail">같은 경로에 파일이 이미 존재합니다 (overwrite: false).</p></div>
  </div>
  <div id="studioConvLossNotice" className="aw-loss-notice" role="status" hidden={!props.convHasLosses}>
    <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
    <div><h3>변환 손실 검토</h3><p className="aw-notice-detail">{props.convLossesText}</p></div>
  </div>
  <div className="aw-conversion-comparison">
    <div className="aw-syntax-panel"><div className="aw-syntax-content"><p><strong>원본 미리보기 (UTF-8)</strong></p><pre className="aw-syntax-source">{props.convSourcePreview}</pre></div></div>
    <div className="aw-syntax-panel"><div className="aw-syntax-content"><p><strong>변환 미리보기</strong></p><pre className="aw-syntax-source">{props.convTargetPreview}</pre></div></div>
  </div>
  <div id="studioConvNotice" className={props.convNoticeClass} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{props.convNotice}</p></div>
  </div>
</section>"#.to_owned()
}
