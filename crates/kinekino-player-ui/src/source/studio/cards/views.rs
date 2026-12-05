//! Studio Cards (`CARD`) workspace & inspector TSX builders.
use super::{STUDIO_CARDS_ITEMS, STUDIO_CARDS_PROP_ROWS};

pub fn cards_workspace() -> String {
    let mut prop_rows = String::new();
    for i in 0..STUDIO_CARDS_PROP_ROWS {
        prop_rows.push_str(&format!(
            "<button id=\"studioCardsPropRow{i}\" className=\"kk-studio-item\" hidden={{props.noCardsPropRow{i}}} aria-selected={{props.cardsPropRowSel{i}}} tabIndex={{props.cardsPropRowTab{i}}} onClick={{() => setstudioCardsPropRow{i}Count(p => p + 1)}}><span><strong>{{props.cardsPropRowTitle{i}}}</strong></span><span className=\"aw-badge\">{{props.cardsPropRowMeta{i}}}</span></button>\n"
        ));
    }
    let mut deck_items = String::new();
    for i in 0..STUDIO_CARDS_ITEMS {
        deck_items.push_str(&format!(
            "<button id=\"studioCardsItem{i}\" className=\"kk-studio-item\" hidden={{props.noCardsItem{i}}} aria-selected={{props.cardsItemSel{i}}} tabIndex={{props.cardsItemTab{i}}} onClick={{() => setstudioCardsItem{i}Count(p => p + 1)}}><span>{{props.cardsItemTitle{i}}}</span><span className=\"aw-badge\">{{props.cardsItemRole{i}}}</span></button>\n"
        ));
    }
    format!(
        r#"<section id="studioCardsPanel" className={{props.studioCardsClass}} aria-label="카드뉴스 제작" aria-hidden={{props.noStudioCards}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 카드뉴스</h1><p>카드 제안과 CardDocument를 편집하고 검토용 PNG 산출물을 생성합니다.</p></header>
  <div className="kk-studio-row">
    <button id="studioCardsPropRefresh" className="aw-button aw-button-compact" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} onClick={{() => setstudioCardsPropRefreshCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>제안 새로고침</button>
    <button id="studioCardsAdd" className="aw-button aw-button-compact" disabled={{props.cardsAddDisabled}} tabIndex={{props.cardsAddTab}} onClick={{() => setstudioCardsAddCount(p => p + 1)}}><span className="aw-icon aw-icon-plus" aria-hidden="true"></span>추가</button>
    <button id="studioCardsDuplicate" className="aw-button aw-button-compact" disabled={{props.cardsEditDisabled}} tabIndex={{props.cardsEditTab}} onClick={{() => setstudioCardsDuplicateCount(p => p + 1)}}><span className="aw-icon aw-icon-copy" aria-hidden="true"></span>복제</button>
    <button id="studioCardsDelete" className="aw-button aw-button-compact" disabled={{props.cardsEditDisabled}} tabIndex={{props.cardsEditTab}} onClick={{() => setstudioCardsDeleteCount(p => p + 1)}}><span className="aw-icon aw-icon-delete" aria-hidden="true"></span>삭제</button>
    <button id="studioCardsUndo" className="aw-button aw-button-compact" disabled={{props.cardsUndoDisabled}} tabIndex={{props.cardsUndoTab}} onClick={{() => setstudioCardsUndoCount(p => p + 1)}}><span className="aw-icon aw-icon-undo" aria-hidden="true"></span>되돌리기</button>
    <span id="studioCardsCounter" className="aw-badge aw-numeric">{{props.cardsCounter}}</span>
    <span className="aw-badge">{{props.cardsReviewBadge}}</span>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h2>카드 제안 · 목록</h2>
      <div className="kk-studio-list" role="listbox" aria-label="카드 제안">
        {prop_rows}
        <p className="aw-muted" hidden={{!props.cardsPropEmpty}}>표시할 카드 제안이 없습니다.</p>
      </div>
      <h3>카드 덱</h3>
      <div className="kk-studio-list" role="listbox" aria-label="카드 덱">
        {deck_items}
        <p className="aw-muted" hidden={{!props.cardsDeckEmpty}}>비어 있는 덱입니다. 제안을 불러오거나 추가하세요.</p>
      </div>
    </article>
    <article className="kk-studio-card">
      <h2>카드 미리보기</h2>
      <div id="studioCardsCanvasPreview" className="kk-studio-card-canvas">
        <p className="kk-studio-card-front">{{props.cardsPreviewFront}}</p>
        <p className="kk-studio-card-back">{{props.cardsPreviewBack}}</p>
        <span className="aw-muted">{{props.cardsPreviewRefs}}</span>
      </div>
      <label className="kk-studio-field-label" htmlFor="studioCardsFrontInput">앞면 제목</label>
      <textarea id="studioCardsFrontInput" className="aw-text-input" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} value={{props.cardsFrontValue}}></textarea>
      <label className="kk-studio-field-label" htmlFor="studioCardsBackInput">뒷면 본문</label>
      <textarea id="studioCardsBackInput" className="aw-text-input aw-draft-input" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} value={{props.cardsBackValue}}></textarea>
      <div className="kk-studio-actions">
        <button id="studioCardsSaveProposal" className="aw-button aw-button-outline-accent" disabled={{props.cardsPropSaveDisabled}} tabIndex={{props.cardsPropSaveTab}} onClick={{() => setstudioCardsSaveProposalCount(p => p + 1)}}>제안 초안 저장 (CAS)</button>
        <button id="studioCardsAcceptProposal" className="aw-button aw-button-primary" disabled={{props.cardsPropAcceptDisabled}} tabIndex={{props.cardsPropAcceptTab}} onClick={{() => setstudioCardsAcceptProposalCount(p => p + 1)}}>제안 수락 (수동)</button>
      </div>
    </article>
  </div>
  <article className="kk-studio-card">
    <h2>카드 프로젝트 · 검토 PNG 내보내기 (overwrite: false)</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioCardsProjIdInput">프로젝트 ID</label>
      <input id="studioCardsProjIdInput" className="aw-text-input kk-studio-grow" type="text" placeholder="예: card-proj-01" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} value={{props.cardsProjIdValue}}/>
      <button id="studioCardsProjInspect" className="aw-button aw-button-compact" disabled={{props.cardsProjInspectDisabled}} tabIndex={{props.cardsProjInspectTab}} onClick={{() => setstudioCardsProjInspectCount(p => p + 1)}}>조회</button>
      <button id="studioCardsProjSave" className="aw-button aw-button-outline-accent aw-button-compact" disabled={{props.cardsProjSaveDisabled}} tabIndex={{props.cardsProjSaveTab}} onClick={{() => setstudioCardsProjSaveCount(p => p + 1)}}>프로젝트 저장 (CAS)</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioCardsFramePath">프레임 PNG</label>
      <input id="studioCardsFramePath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} value={{props.cardsFramePathValue}}/>
      <button id="studioCardsBrowseFrame" className="aw-button aw-button-compact" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} onClick={{() => setstudioCardsBrowseFrameCount(p => p + 1)}}>찾아보기</button>
      <button id="studioCardsInspectFrame" className="aw-button aw-button-compact" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} onClick={{() => setstudioCardsInspectFrameCount(p => p + 1)}}>SHA 검사</button>
    </div>
    <p className="aw-muted aw-numeric">{{props.cardsFrameMeta}}</p>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioCardsOutPath">출력 경로</label>
      <input id="studioCardsOutPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 검토 PNG 또는 번들 디렉터리" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} value={{props.cardsOutPathValue}}/>
      <button id="studioCardsBrowseOut" className="aw-button aw-button-compact" disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} onClick={{() => setstudioCardsBrowseOutCount(p => p + 1)}}>저장 위치</button>
    </div>
    <div className="kk-studio-actions">
      <button id="studioCardsReviewOnly" className="aw-filter" aria-pressed={{props.cardsReviewOnly}} disabled={{props.noStudioCards}} tabIndex={{props.studioCardsTab}} onClick={{() => setstudioCardsReviewOnlyCount(p => p + 1)}}>검토용 미승인 산출물 확인 (review_artifact_only)</button>
      <button id="studioCardsExportPng" className="aw-button aw-button-primary" disabled={{props.cardsExportPngDisabled}} tabIndex={{props.cardsExportPngTab}} onClick={{() => setstudioCardsExportPngCount(p => p + 1)}}>단일 검토 PNG 내보내기</button>
      <button id="studioCardsExportBundle" className="aw-button aw-button-outline-accent" disabled={{props.cardsExportBundleDisabled}} tabIndex={{props.cardsExportBundleTab}} onClick={{() => setstudioCardsExportBundleCount(p => p + 1)}}>전체 카드 번들 (Jobs)</button>
    </div>
  </article>
  <div id="studioCardsNotice" className={{props.cardsNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.cardsNotice}}</p><p className="aw-notice-detail">{{props.cardsReceiptText}}</p></div>
  </div>
</section>"#
    )
}

pub fn cards_inspector() -> String {
    r#"<aside id="studioCardsInspector" className="aw-inspector" aria-label="카드 설정 정보" hidden={props.noStudioCardsInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-cards" aria-hidden="true"></span><h2>카드뉴스</h2></div>
    <section className="aw-inspector-section">
      <h3>연결 · 승인 상태</h3>
      <dl className="aw-metadata">
        <dt>프로젝트 저장</dt><dd>{props.cardsCapProj}</dd>
        <dt>단일 검토 PNG</dt><dd>{props.cardsCapReviewPng}</dd>
        <dt>번들 내보내기</dt><dd>{props.cardsCapBundle}</dd>
        <dt>품질/템플릿 승인</dt><dd>false (review_artifact_only)</dd>
        <dt>플랫폼 규정 검증</dt><dd>platform_requirements_verified: false</dd>
        <dt>덮어쓰기</dt><dd>false</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>템플릿 · 글꼴 계약</h3>
      <p className="aw-muted">CardTemplate 고정 레이아웃과 공통 Pretendard/Noto 글꼴만 사용하며 원문 텍스트를 임의로 말줄임표 처리하지 않습니다.</p>
    </section>
  </div>
</aside>"#.to_owned()
}
