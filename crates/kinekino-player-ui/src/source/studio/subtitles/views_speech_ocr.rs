//! Studio Subtitles (`SUB`) `Speech` & `Ocr` sub-panel TSX builders.

pub fn speech_panel() -> String {
    r#"<section id="studioSpeechPanel" className={props.studioSpeechClass} aria-label="음성 인식 및 트랜스크립트" aria-hidden={props.noStudioSpeech}>
  <div className="aw-cue-edit-toolbar">
    <div className="aw-cue-edit-group" role="group" aria-label="음성 인식 및 트랙">
      <button id="studioSpeechTranscribe" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" onClick={() => setstudioSpeechTranscribeCount(p => p + 1)}><span className="aw-icon aw-icon-microphone" aria-hidden="true"></span>음성 인식 시작 (미지원)</button>
      <button id="studioSpeechCycleSub" className="aw-button aw-button-compact" disabled={props.speechCycleDisabled} tabIndex={props.speechCycleTab} onClick={() => setstudioSpeechCycleSubCount(p => p + 1)}><span className="aw-icon aw-icon-subtitles" aria-hidden="true"></span>재생 자막 트랙 전환</button>
    </div>
    <span className="aw-cue-edit-divider" aria-hidden="true"></span>
    <div className="aw-cue-edit-group" role="group" aria-label="큐 편집 도구 (미지원)">
      <button id="studioSpeechSplit" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechSplitCount(p => p + 1)}><span className="aw-icon aw-icon-cue-split" aria-hidden="true"></span>분할</button>
      <button id="studioSpeechMerge" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechMergeCount(p => p + 1)}><span className="aw-icon aw-icon-cue-merge" aria-hidden="true"></span>병합</button>
      <button id="studioSpeechAdd" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechAddCount(p => p + 1)}><span className="aw-icon aw-icon-cue-add" aria-hidden="true"></span>추가</button>
      <button id="studioSpeechDelete" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechDeleteCount(p => p + 1)}><span className="aw-icon aw-icon-cue-delete" aria-hidden="true"></span>삭제</button>
      <button id="studioSpeechUndo" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechUndoCount(p => p + 1)}><span className="aw-icon aw-icon-cue-undo" aria-hidden="true"></span>되돌리기</button>
      <button id="studioSpeechRedo" className="aw-button aw-button-compact" disabled={true} tabIndex="-1" title="cue 편집 이력 명령 미지원" onClick={() => setstudioSpeechRedoCount(p => p + 1)}><span className="aw-icon aw-icon-cue-redo" aria-hidden="true"></span>다시 실행</button>
    </div>
  </div>
  <article className="kk-studio-card">
    <h2>트랜스크립트 JSON → 자막 생성 (subtitles.from_transcript)</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioSpeechTranscriptIn">입력 JSON</label>
      <input id="studioSpeechTranscriptIn" className="aw-text-input kk-studio-grow" type="text" placeholder="chunks[{start,end,text}] JSON 경로" disabled={props.noStudioSpeech} tabIndex={props.studioSpeechTab} value={props.speechInputValue}/>
      <button id="studioSpeechBrowseIn" className="aw-button aw-button-compact" tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechBrowseInCount(p => p + 1)}>찾아보기</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioSpeechOutPath">출력 경로</label>
      <input id="studioSpeechOutPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 자막 파일 절대 경로" disabled={props.noStudioSpeech} tabIndex={props.studioSpeechTab} value={props.speechOutputValue}/>
      <button id="studioSpeechBrowseOut" className="aw-button aw-button-compact" tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechBrowseOutCount(p => p + 1)}>저장 위치</button>
    </div>
    <div className="kk-studio-row">
      <span className="kk-studio-field-label">출력 형식</span>
      <div className="aw-filter-group" role="group" aria-label="트랜스크립트 출력 형식">
        <button id="studioSpeechFmtSrt" className="aw-filter" aria-pressed={props.speechFmtSrt} tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechFmtSrtCount(p => p + 1)}>SRT</button>
        <button id="studioSpeechFmtVtt" className="aw-filter" aria-pressed={props.speechFmtVtt} tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechFmtVttCount(p => p + 1)}>WebVTT</button>
        <button id="studioSpeechFmtAss" className="aw-filter" aria-pressed={props.speechFmtAss} tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechFmtAssCount(p => p + 1)}>ASS</button>
      </div>
    </div>
    <div className="kk-studio-row">
      <label className="kk-studio-field-label" htmlFor="studioSpeechMaxChars">줄 글자 수</label>
      <input id="studioSpeechMaxChars" className="aw-text-input" type="text" disabled={props.noStudioSpeech} tabIndex={props.studioSpeechTab} value={props.speechMaxCharsValue}/>
      <label className="kk-studio-field-label" htmlFor="studioSpeechMinSecs">최소 초</label>
      <input id="studioSpeechMinSecs" className="aw-text-input" type="text" disabled={props.noStudioSpeech} tabIndex={props.studioSpeechTab} value={props.speechMinSecsValue}/>
      <label className="kk-studio-field-label" htmlFor="studioSpeechMaxSecs">최대 초</label>
      <input id="studioSpeechMaxSecs" className="aw-text-input" type="text" disabled={props.noStudioSpeech} tabIndex={props.studioSpeechTab} value={props.speechMaxSecsValue}/>
    </div>
    <div className="kk-studio-actions">
      <button id="studioSpeechAllowLoss" className="aw-filter" aria-pressed={props.speechAllowLoss} tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechAllowLossCount(p => p + 1)}>손실 확인 후 진행 (allow_loss)</button>
      <button id="studioSpeechRun" className="aw-button aw-button-primary" tabIndex={props.studioSpeechTab} onClick={() => setstudioSpeechRunCount(p => p + 1)}>트랜스크립트로 자막 생성</button>
    </div>
  </article>
  <div className="aw-loss-notice" role="status" hidden={props.noSpeechLosses}>
    <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
    <div><h3>변환 손실 확인 필요</h3><p className="aw-notice-detail">{props.speechLossesText}</p></div>
  </div>
  <div id="studioSpeechNotice" className={props.speechNoticeClass} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{props.speechNotice}</p><p className="aw-notice-detail">{props.speechReceiptText}</p></div>
  </div>
</section>"#.to_owned()
}

pub fn ocr_panel() -> String {
    r#"<section id="studioOcrPanel" className={props.studioOcrClass} aria-label="화면 OCR" aria-hidden={props.noStudioOcr}>
  <div id="studioOcrNotice" className="aw-notice aw-notice-info" role="status">
    <span className="aw-icon aw-icon-scan-text" aria-hidden="true"></span>
    <div className="aw-notice-content">
      <p className="aw-notice-title">화면 OCR 실행 미지원 (subtitles.ocr: unsupported)</p>
      <p className="aw-notice-detail">{props.ocrCatalogNotice}</p>
    </div>
  </div>
  <div className="aw-notice aw-notice-warning" role="note">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content">
      <p className="aw-notice-title">읽기 전용 텍스트 추출 안내</p>
      <p className="aw-notice-detail">화면 OCR은 읽기 기능이며 영상 픽셀의 글자를 제거하지 않습니다.</p>
    </div>
  </div>
  <div className="kk-studio-actions">
    <button id="studioOcrStart" className="aw-button aw-button-primary" disabled={true} tabIndex="-1" onClick={() => setstudioOcrStartCount(p => p + 1)}><span className="aw-icon aw-icon-scan-text" aria-hidden="true"></span>OCR 시작 (미지원)</button>
  </div>
  <div className="kk-studio-card">
    <h2>감지된 글자</h2>
    <p className="aw-muted">OCR 백엔드가 연결되지 않아 추출된 행이나 신뢰도 점수가 없습니다.</p>
  </div>
</section>"#.to_owned()
}
