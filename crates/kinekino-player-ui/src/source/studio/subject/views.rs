//! Studio Subject (`OBJ`) workspace & inspector TSX builders.
pub fn subject_workspace() -> String {
    r#"<section id="studioSubjectPanel" className={props.studioSubjectClass} aria-label="피사체 분할" aria-hidden={props.noStudioSubject}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 피사체 분할</h1><p>단일 프레임 PNG에서 피사체 마스크를 생성하고 점·브러시 스트로크로 보정합니다 (다중 프레임 추적 미지원).</p></header>
  <div className="kk-studio-row">
    <div className="aw-filter-group" role="group" aria-label="보기 모드">
      <button id="studioSubjectViewOriginal" className="aw-filter" aria-pressed={props.subjViewOrig} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectViewOriginalCount(p => p + 1)}>원본</button>
      <button id="studioSubjectViewMask" className="aw-filter" aria-pressed={props.subjViewMask} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectViewMaskCount(p => p + 1)}>마스크</button>
      <button id="studioSubjectViewComposite" className="aw-filter" aria-pressed={props.subjViewComp} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectViewCompositeCount(p => p + 1)}>합성</button>
    </div>
    <button id="studioSubjectOutlineToggle" className="aw-filter" aria-pressed={props.subjOutlineOn} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectOutlineToggleCount(p => p + 1)}><span className="aw-icon aw-icon-eye" aria-hidden="true"></span>외곽선</button>
    <button id="studioSubjectRecompute" className="aw-button aw-button-compact" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectRecomputeCount(p => p + 1)}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>미리보기 갱신</button>
    <button id="studioSubjectZoomReset" className="aw-button aw-button-compact aw-numeric" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectZoomResetCount(p => p + 1)}>{props.subjZoomText}</button>
    <span className="aw-badge aw-badge-warning">{props.subjReviewBadge}</span>
  </div>
  <div className="kk-canvas-split">
    <div className="kk-tool-rail" role="toolbar" aria-label="피사체 보정 도구">
      <button id="studioSubjectToolPointer" className="kk-tool-btn" aria-label="선택 포인터" aria-pressed={props.subjToolPointer} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolPointerCount(p => p + 1)}><span className="aw-icon aw-icon-selection-pointer" aria-hidden="true"></span></button>
      <button id="studioSubjectToolInclude" className="kk-tool-btn" aria-label="포함 점" aria-pressed={props.subjToolInclude} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolIncludeCount(p => p + 1)}><span className="aw-icon aw-icon-plus" aria-hidden="true"></span></button>
      <button id="studioSubjectToolExclude" className="kk-tool-btn" aria-label="제외 점" aria-pressed={props.subjToolExclude} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolExcludeCount(p => p + 1)}><span className="aw-icon aw-icon-mask-exclude" aria-hidden="true"></span></button>
      <button id="studioSubjectToolBrushAdd" className="kk-tool-btn" aria-label="브러시 추가" aria-pressed={props.subjToolBrushAdd} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolBrushAddCount(p => p + 1)}><span className="aw-icon aw-icon-brush-add" aria-hidden="true"></span></button>
      <button id="studioSubjectToolEraser" className="kk-tool-btn" aria-label="브러시 지우개" aria-pressed={props.subjToolEraser} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolEraserCount(p => p + 1)}><span className="aw-icon aw-icon-eraser" aria-hidden="true"></span></button>
      <button id="studioSubjectToolPan" className="kk-tool-btn" aria-label="화면 이동" aria-pressed={props.subjToolPan} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolPanCount(p => p + 1)}><span className="aw-icon aw-icon-hand" aria-hidden="true"></span></button>
      <button id="studioSubjectToolZoom" className="kk-tool-btn" aria-label="확대" aria-pressed={props.subjToolZoom} disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectToolZoomCount(p => p + 1)}><span className="aw-icon aw-icon-zoom-in" aria-hidden="true"></span></button>
    </div>
    <div className="kk-studio-stage kk-checkerboard kk-studio-grow">
      <video id="studioSubjectCanvas" className="kk-studio-canvas-media" tabIndex="-1" aria-hidden="true" hidden={!props.subjHasCanvas}></video>
      <p className="aw-muted" hidden={props.subjHasCanvas}>미리보기 이미지가 없습니다. 원본 PNG를 지정하거나 분할을 실행하세요.</p>
    </div>
  </div>
  <article className="kk-studio-card">
    <h2>입력 · 좌표 보정</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioSubjectSrcPath">원본 PNG</label>
      <input id="studioSubjectSrcPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjSrcValue}/>
      <button id="studioSubjectBrowseSrc" className="aw-button aw-button-compact" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectBrowseSrcCount(p => p + 1)}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>찾아보기</button>
      <button id="studioSubjectInspectSrc" className="aw-button aw-button-compact" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectInspectSrcCount(p => p + 1)}>검사</button>
      <button id="studioSubjectCaptureCurrent" className="aw-button aw-button-compact" disabled={props.subjCaptureDisabled} tabIndex={props.subjCaptureTab} onClick={() => setstudioSubjectCaptureCurrentCount(p => p + 1)}>현재 프레임 캡처 사용</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioSubjectMaskOutPath">출력 마스크</label>
      <input id="studioSubjectMaskOutPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 .png 절대 경로 (overwrite: false)" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjMaskOutValue}/>
      <button id="studioSubjectBrowseMaskOut" className="aw-button aw-button-compact" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectBrowseMaskOutCount(p => p + 1)}>저장 위치</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioSubjectModelInput">모델 ID</label>
      <input id="studioSubjectModelInput" className="aw-text-input kk-studio-grow" type="text" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjModelValue}/>
    </div>
    <div className="kk-studio-row">
      <label className="kk-studio-field-label" htmlFor="studioSubjectPointX">X</label>
      <input id="studioSubjectPointX" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjPointXValue}/>
      <label className="kk-studio-field-label" htmlFor="studioSubjectPointY">Y</label>
      <input id="studioSubjectPointY" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjPointYValue}/>
      <label className="kk-studio-field-label" htmlFor="studioSubjectBrushRadius">반경</label>
      <input id="studioSubjectBrushRadius" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} value={props.subjBrushRadiusValue}/>
      <button id="studioSubjectAddPoint" className="aw-button aw-button-compact" disabled={props.noStudioSubject} tabIndex={props.studioSubjectTab} onClick={() => setstudioSubjectAddPointCount(p => p + 1)}>좌표 적용</button>
      <button id="studioSubjectUndo" className="aw-button aw-button-compact" disabled={props.subjUndoDisabled} tabIndex={props.subjUndoTab} onClick={() => setstudioSubjectUndoCount(p => p + 1)}><span className="aw-icon aw-icon-undo" aria-hidden="true"></span>되돌리기</button>
      <button id="studioSubjectClearStrokes" className="aw-button aw-button-compact" disabled={props.subjUndoDisabled} tabIndex={props.subjUndoTab} onClick={() => setstudioSubjectClearStrokesCount(p => p + 1)}>초기화</button>
    </div>
    <div className="aw-notice aw-notice-warning" role="status" hidden={!props.subjCollision}>
      <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
      <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌 (overwrite: false)</p><p className="aw-notice-detail">대상 마스크 파일이 이미 존재합니다. 새 경로를 지정하세요.</p></div>
    </div>
  </article>
  <div id="studioSubjectNotice" className={props.subjNoticeClass} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{props.subjNotice}</p></div>
  </div>
</section>"#.to_owned()
}

pub fn subject_inspector() -> String {
    r#"<aside id="studioSubjectInspector" className="aw-inspector" aria-label="피사체 분할 설정" hidden={props.noStudioSubjectInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-subject" aria-hidden="true"></span><h2>피사체 마스크</h2></div>
    <section className="aw-inspector-section">
      <h3>SubjectMask (사실 지표)</h3>
      <dl className="aw-metadata">
        <dt>track_id</dt><dd>{props.subjTrackId}</dd>
        <dt>피복률 (coverage)</dt><dd className="aw-numeric">{props.subjCoverageText}</dd>
        <dt>다각형</dt><dd className="aw-numeric">{props.subjPolygonText}</dd>
        <dt>경계 상자</dt><dd className="aw-numeric">{props.subjBoundsText}</dd>
        <dt>검토 상태</dt><dd>{props.subjReviewBadge}</dd>
        <dt>백엔드 · 비용</dt><dd>{props.subjBackendMeta}</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>모델 · 동의 · 연결 상태</h3>
      <div className="kk-studio-actions">
        <button id="studioSubjectConfirm" className="aw-filter" aria-pressed={props.subjConfirmPressed} disabled={props.noStudioSubjectInspector} tabIndex={props.studioSubjectInspTab} onClick={() => setstudioSubjectConfirmCount(p => p + 1)}>실행 동의 (confirmed)</button>
        <button id="studioSubjectTrackDisabled" className="aw-button aw-button-compact" disabled={true} tabIndex="-1">다중 프레임 추적 (미지원 · 단일 프레임 전용)</button>
      </div>
      <dl className="aw-metadata">
        <dt>피사체 분할</dt><dd>{props.subjCapSeg}</dd>
        <dt>마스크 보정</dt><dd>{props.subjCapRefine}</dd>
      </dl>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioSubjectSaveMask" className="aw-button aw-button-outline-accent" disabled={props.subjSaveMaskDisabled} tabIndex={props.subjSaveMaskTab} onClick={() => setstudioSubjectSaveMaskCount(p => p + 1)}>보정 마스크 저장</button>
    <button id="studioSubjectRun" className="aw-button aw-button-primary" disabled={props.subjRunDisabled} tabIndex={props.subjRunTab} onClick={() => setstudioSubjectRunCount(p => p + 1)}><span className="aw-icon aw-icon-play" aria-hidden="true"></span>분할 실행</button>
    <button id="studioSubjectCancel" className="aw-button" disabled={props.subjCancelDisabled} tabIndex={props.subjCancelTab} onClick={() => setstudioSubjectCancelCount(p => p + 1)}>취소</button>
  </div>
</aside>"#.to_owned()
}
