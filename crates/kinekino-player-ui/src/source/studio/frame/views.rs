//! Studio Snapshot (`FRAME`: `RawFrame` + `Crop`) workspace & inspector TSX builders.
use super::STUDIO_FRAME_CAP_ROWS;

pub fn frame_workspace() -> String {
    let mut cap_rows = String::new();
    for i in 0..STUDIO_FRAME_CAP_ROWS {
        cap_rows.push_str(&format!(
            "<div className=\"kk-studio-row\" hidden={{props.noFrameCapRow{i}}}><span>{{props.frameCapPath{i}}}</span><span className=\"aw-badge aw-numeric\">{{props.frameCapMeta{i}}}</span></div>\n"
        ));
    }
    format!(
        r#"<section id="studioFramePanel" className={{props.studioFrameClass}} aria-label="스냅샷 및 원본 프레임" aria-hidden={{props.noStudioFrame}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 스냅샷</h1><p>원본 프레임을 무손실 PNG로 캡처하고 픽셀 영역을 크롭해 새 파일로 저장합니다.</p></header>
  <div className="aw-subtitle-tabs" role="tablist" aria-label="스냅샷 작업 탭">
    <button id="studioFrameTabRaw" className="aw-subtitle-tab" role="tab" aria-selected={{props.frameTabRawSel}} data-state={{props.frameTabRawState}} tabIndex={{props.studioFrameTab}} onClick={{() => setstudioFrameTabRawCount(p => p + 1)}}><span className="aw-icon aw-icon-image" aria-hidden="true"></span>원본 프레임</button>
    <button id="studioFrameTabCrop" className="aw-subtitle-tab" role="tab" aria-selected={{props.frameTabCropSel}} data-state={{props.frameTabCropState}} tabIndex={{props.studioFrameTab}} onClick={{() => setstudioFrameTabCropCount(p => p + 1)}}><span className="aw-icon aw-icon-cards" aria-hidden="true"></span>크롭 내보내기</button>
  </div>
  <div className="kk-studio-subslot">
    <section id="studioFrameRawPanel" className={{props.studioFrameRawClass}} aria-label="원본 프레임 캡처" aria-hidden={{props.noStudioFrameRaw}}>
      <div className="kk-studio-stage">
        <video id="studioSnapshotVideo" className="kk-studio-video" tabIndex="-1" aria-hidden="true" hidden={{props.noStudioFrameMedia}}></video>
        <p className="aw-muted" hidden={{!props.noStudioFrameMedia}}>열린 미디어가 없습니다. 재생 중인 동영상이 없어도 로컬 미디어 경로로 프레임 캡처를 실행할 수 있습니다.</p>
      </div>
      <div className="kk-studio-row">
        <button id="studioFrameStepBack" className="aw-button aw-button-compact" disabled={{props.frameStepDisabled}} tabIndex={{props.frameStepTab}} onClick={{() => setstudioFrameStepBackCount(p => p + 1)}}><span className="aw-icon aw-icon-previous" aria-hidden="true"></span>이전 프레임</button>
        <button id="studioFrameLockBtn" className="aw-button aw-button-compact" disabled={{props.frameSendCropDisabled}} tabIndex={{props.frameSendCropTab}} onClick={{() => setstudioFrameLockBtnCount(p => p + 1)}}><span className="aw-icon aw-icon-lock" aria-hidden="true"></span>프레임 고정</button>
        <button id="studioFrameStepFwd" className="aw-button aw-button-compact" disabled={{props.frameStepDisabled}} tabIndex={{props.frameStepTab}} onClick={{() => setstudioFrameStepFwdCount(p => p + 1)}}><span className="aw-icon aw-icon-next" aria-hidden="true"></span>다음 프레임</button>
        <button id="studioFrameSendToCrop" className="aw-button aw-button-outline-accent aw-button-compact" disabled={{props.frameSendCropDisabled}} tabIndex={{props.frameSendCropTab}} onClick={{() => setstudioFrameSendToCropCount(p => p + 1)}}><span className="aw-icon aw-icon-copy" aria-hidden="true"></span>크롭 편집으로 보내기</button>
      </div>
      <p className="aw-muted">인접 프레임 디코더 PTS 스트립은 파일 모드에서 미제공입니다 (PTS 연결 필요 · 실시간 재생 중 프레임 단계 이동만 지원).</p>
      <article className="kk-studio-card">
        <h2>프레임 캡처 요청 (production.capture_frame)</h2>
        <div className="kk-studio-field-row">
          <label className="kk-studio-field-label" htmlFor="studioFrameCapturePts">PTS (µs)</label>
          <input id="studioFrameCapturePts" className="aw-text-input kk-studio-grow" type="text" placeholder="예: 12000000" disabled={{props.noStudioFrameRaw}} tabIndex={{props.studioFrameRawTab}} value={{props.framePtsValue}}/>
          <button id="studioFrameUseNowPts" className="aw-button aw-button-compact" disabled={{props.frameStepDisabled}} tabIndex={{props.frameStepTab}} onClick={{() => setstudioFrameUseNowPtsCount(p => p + 1)}}>현재 재생 위치</button>
        </div>
        <div className="kk-studio-field-row">
          <label className="kk-studio-field-label" htmlFor="studioFrameCaptureOut">저장 PNG 경로</label>
          <input id="studioFrameCaptureOut" className="aw-text-input kk-studio-grow" type="text" placeholder="새 .png 절대 경로 (overwrite: false)" disabled={{props.noStudioFrameRaw}} tabIndex={{props.studioFrameRawTab}} value={{props.frameOutValue}}/>
          <button id="studioFrameBrowseOut" className="aw-button aw-button-compact" disabled={{props.noStudioFrameRaw}} tabIndex={{props.studioFrameRawTab}} onClick={{() => setstudioFrameBrowseOutCount(p => p + 1)}}>저장 위치</button>
        </div>
        <div className="kk-studio-row">
          <button id="studioFrameSubInclude" className="aw-filter" aria-pressed="false" disabled={{true}} tabIndex="-1" onClick={{() => setstudioFrameSubIncludeCount(p => p + 1)}}>자막 포함 토글 (미지원 · 별도 트랙 제외)</button>
        </div>
        <div className="aw-notice aw-notice-warning" role="status" hidden={{!props.frameCollision}}>
          <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
          <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌 (overwrite: false)</p><p className="aw-notice-detail">기존 파일이 이미 존재합니다. 새 PNG 경로를 선택하세요.</p></div>
        </div>
      </article>
      <article className="kk-studio-card">
        <h3>캡처 기록</h3>
        {cap_rows}
        <p className="aw-muted" hidden={{!props.frameCapsEmpty}}>캡처된 프레임이 없습니다.</p>
      </article>
      <div id="studioFrameNotice" className={{props.frameNoticeClass}} role="status">
        <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
        <div className="aw-notice-content"><p className="aw-notice-title">{{props.frameNotice}}</p></div>
      </div>
    </section>
    <section id="studioFrameCropPanel" className={{props.studioFrameCropClass}} aria-label="스냅샷 크롭 내보내기" aria-hidden={{props.noStudioFrameCrop}}>
      <article className="kk-studio-card">
        <h2>무손실 PNG 픽셀 크롭 (production.export_snapshot)</h2>
        <div className="kk-studio-field-row">
          <label className="kk-studio-field-label" htmlFor="studioSnapSrcPath">원본 PNG</label>
          <input id="studioSnapSrcPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapSrcValue}}/>
          <button id="studioSnapBrowseSrc" className="aw-button aw-button-compact" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} onClick={{() => setstudioSnapBrowseSrcCount(p => p + 1)}}>찾아보기</button>
          <button id="studioSnapInspectSrc" className="aw-button aw-button-compact" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} onClick={{() => setstudioSnapInspectSrcCount(p => p + 1)}}>SHA 검사</button>
        </div>
        <p className="aw-muted aw-numeric">{{props.snapSrcMeta}}</p>
        <div className="kk-studio-field-row">
          <label className="kk-studio-field-label" htmlFor="studioSnapOutPath">출력 PNG</label>
          <input id="studioSnapOutPath" className="aw-text-input kk-studio-grow" type="text" placeholder="새 .png 절대 경로 (overwrite: false)" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapOutValue}}/>
          <button id="studioSnapBrowseOut" className="aw-button aw-button-compact" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} onClick={{() => setstudioSnapBrowseOutCount(p => p + 1)}}>저장 위치</button>
        </div>
        <div className="kk-studio-row">
          <label className="kk-studio-field-label" htmlFor="studioSnapCropX">X</label>
          <input id="studioSnapCropX" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapXValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioSnapCropY">Y</label>
          <input id="studioSnapCropY" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapYValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioSnapCropW">너비</label>
          <input id="studioSnapCropW" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapWValue}}/>
          <label className="kk-studio-field-label" htmlFor="studioSnapCropH">높이</label>
          <input id="studioSnapCropH" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioFrameCrop}} tabIndex={{props.studioFrameCropTab}} value={{props.snapHValue}}/>
        </div>
        <div className="kk-studio-actions">
          <button id="studioSnapPresetFull" className="aw-filter" disabled={{props.snapPresetDisabled}} tabIndex={{props.snapPresetTab}} onClick={{() => setstudioSnapPresetFullCount(p => p + 1)}}>전체</button>
          <button id="studioSnapPreset16x9" className="aw-filter" disabled={{props.snapPresetDisabled}} tabIndex={{props.snapPresetTab}} onClick={{() => setstudioSnapPreset16x9Count(p => p + 1)}}>16:9</button>
          <button id="studioSnapPreset9x16" className="aw-filter" disabled={{props.snapPresetDisabled}} tabIndex={{props.snapPresetTab}} onClick={{() => setstudioSnapPreset9x16Count(p => p + 1)}}>9:16</button>
          <button id="studioSnapExportRun" className="aw-button aw-button-primary" disabled={{props.snapExportDisabled}} tabIndex={{props.snapExportTab}} onClick={{() => setstudioSnapExportRunCount(p => p + 1)}}><span className="aw-icon aw-icon-file-output" aria-hidden="true"></span>크롭 PNG 저장</button>
        </div>
        <div className="kk-studio-actions">
          <button id="studioSnapOverlayDisabled" className="aw-button aw-button-compact" disabled={{true}} tabIndex="-1">텍스트 오버레이 · 그림자 (미지원)</button>
          <button id="studioSnapJpgDisabled" className="aw-button aw-button-compact" disabled={{true}} tabIndex="-1">JPG 내보내기 (미지원 · PNG 전용)</button>
        </div>
        <div className="aw-notice aw-notice-warning" role="status" hidden={{!props.snapCollision}}>
          <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
          <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌 (overwrite: false)</p><p className="aw-notice-detail">출력 PNG가 이미 존재합니다.</p></div>
        </div>
      </article>
      <div id="studioSnapNotice" className={{props.snapNoticeClass}} role="status">
        <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
        <div className="aw-notice-content"><p className="aw-notice-title">{{props.snapNotice}}</p><p className="aw-notice-detail">{{props.snapReceiptText}}</p></div>
      </div>
    </section>
  </div>
</section>"#
    )
}

pub fn frame_inspector() -> String {
    r#"<aside id="studioFrameInspector" className="aw-inspector" aria-label="프레임 정보" hidden={props.noStudioFrameInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-image" aria-hidden="true"></span><h2>프레임 · 스냅샷</h2></div>
    <section className="aw-inspector-section">
      <h3>최근 캡처 메타데이터</h3>
      <dl className="aw-metadata">
        <dt>해상도</dt><dd className="aw-numeric">{props.frameMetaRes}</dd>
        <dt>실측 PTS</dt><dd className="aw-numeric">{props.frameMetaPts}</dd>
        <dt>색 공간/전달</dt><dd>{props.frameMetaColor}</dd>
        <dt>자막 처리</dt><dd>{props.frameMetaSubMode}</dd>
        <dt>PNG SHA256</dt><dd>{props.frameMetaSha}</dd>
        <dt>HDR · 덮어쓰기</dt><dd>{props.frameCapHdrStatus}</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>크롭 제한 안내</h3>
      <p className="aw-muted">현재 SDK는 무손실 픽셀 크롭 PNG만 지원합니다 (metadata_preserved: false, color_managed_visual_equivalence: false).</p>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioFrameCaptureRun" className="aw-button aw-button-primary" disabled={props.frameCaptureDisabled} tabIndex={props.frameCaptureTab} onClick={() => setstudioFrameCaptureRunCount(p => p + 1)}><span className="aw-icon aw-icon-image" aria-hidden="true"></span>현재 프레임 PNG 캡처</button>
  </div>
</aside>"#.to_owned()
}
