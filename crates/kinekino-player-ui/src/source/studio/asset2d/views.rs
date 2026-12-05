//! Studio Asset2d (`A2D`) workspace & inspector TSX builders.
use super::STUDIO_ASSET2D_LAYERS;

pub fn asset2d_workspace() -> String {
    let mut layer_rows = String::new();
    for i in 0..STUDIO_ASSET2D_LAYERS {
        layer_rows.push_str(&format!(
            "<div className=\"kk-studio-layer-row\" hidden={{props.noA2dLayer{i}}}>\n  <button id=\"studioAsset2dLayerVis{i}\" className=\"kk-tool-btn\" aria-label=\"레이어 표시 전환\" aria-pressed={{props.a2dLayerVisPressed{i}}} disabled={{props.noStudioAsset2d}} tabIndex={{props.a2dLayerTab{i}}} onClick={{() => setstudioAsset2dLayerVis{i}Count(p => p + 1)}}><span className={{props.a2dLayerVisIcon{i}}} aria-hidden=\"true\"></span></button>\n  <button id=\"studioAsset2dLayerRow{i}\" className=\"kk-studio-item kk-studio-grow\" aria-selected={{props.a2dLayerSel{i}}} disabled={{props.noStudioAsset2d}} tabIndex={{props.a2dLayerTab{i}}} onClick={{() => setstudioAsset2dLayerRow{i}Count(p => p + 1)}}><span><strong>{{props.a2dLayerName{i}}}</strong></span><span className=\"aw-badge\">{{props.a2dLayerKind{i}}}</span></button>\n  <button id=\"studioAsset2dLayerLock{i}\" className=\"kk-tool-btn\" aria-label=\"레이어 잠금 전환\" aria-pressed={{props.a2dLayerLockPressed{i}}} disabled={{props.noStudioAsset2d}} tabIndex={{props.a2dLayerTab{i}}} onClick={{() => setstudioAsset2dLayerLock{i}Count(p => p + 1)}}><span className={{props.a2dLayerLockIcon{i}}} aria-hidden=\"true\"></span></button>\n</div>\n"
        ));
    }
    format!(
        r#"<section id="studioAsset2dPanel" className={{props.studioAsset2dClass}} aria-label="2D 에셋 추출" aria-hidden={{props.noStudioAsset2d}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 2D 에셋</h1><p>피사체 마스크로 sRGB 알파 레이어를 분리하고 재합성(A2D-12) 무결성을 검증합니다.</p></header>
  <div className="kk-studio-row">
    <div className="aw-filter-group" role="group" aria-label="보기 모드">
      <button id="studioAsset2dViewOriginal" className="aw-filter" aria-pressed={{props.a2dViewOrig}} disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dViewOriginalCount(p => p + 1)}}>원본</button>
      <button id="studioAsset2dViewAlpha" className="aw-filter" aria-pressed={{props.a2dViewAlpha}} disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dViewAlphaCount(p => p + 1)}}>알파</button>
      <button id="studioAsset2dViewComposite" className="aw-filter" aria-pressed={{props.a2dViewComp}} disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dViewCompositeCount(p => p + 1)}}>합성</button>
    </div>
    <button id="studioAsset2dZoomOut" className="aw-button aw-button-compact" aria-label="축소" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dZoomOutCount(p => p + 1)}}><span className="aw-icon aw-icon-minus" aria-hidden="true"></span></button>
    <button id="studioAsset2dZoomReset" className="aw-button aw-button-compact aw-numeric" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dZoomResetCount(p => p + 1)}}>{{props.a2dZoomText}}</button>
    <button id="studioAsset2dZoomIn" className="aw-button aw-button-compact" aria-label="확대" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dZoomInCount(p => p + 1)}}><span className="aw-icon aw-icon-plus" aria-hidden="true"></span></button>
    <button id="studioAsset2dToolHand" className="kk-tool-btn" aria-label="화면 이동" aria-pressed={{props.a2dHandOn}} disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dToolHandCount(p => p + 1)}}><span className="aw-icon aw-icon-hand" aria-hidden="true"></span></button>
    <span className="aw-badge">sRGB 고정</span>
  </div>
  <div className="kk-studio-stage kk-checkerboard">
    <video id="studioAsset2dCanvas" className="kk-studio-canvas-media" tabIndex="-1" aria-hidden="true" hidden={{!props.a2dHasCanvas}}></video>
    <p className="aw-muted" hidden={{props.a2dHasCanvas}}>미리보기 이미지가 없습니다. 원본 PNG와 마스크 PNG를 지정하세요.</p>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <div className="kk-studio-row">
        <h2 className="kk-studio-grow">레이어 목록</h2>
        <button id="studioAsset2dLayerUp" className="aw-button aw-button-compact" disabled={{props.a2dLayerUpDisabled}} tabIndex={{props.a2dLayerUpTab}} onClick={{() => setstudioAsset2dLayerUpCount(p => p + 1)}}>위로</button>
        <button id="studioAsset2dLayerDown" className="aw-button aw-button-compact" disabled={{props.a2dLayerDownDisabled}} tabIndex={{props.a2dLayerDownTab}} onClick={{() => setstudioAsset2dLayerDownCount(p => p + 1)}}>아래로</button>
      </div>
      <div className="kk-studio-list" role="listbox" aria-label="2D 레이어">{layer_rows}</div>
    </article>
    <article className="kk-studio-card">
      <h2>소스 · 프로젝트 (CAS)</h2>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioAsset2dSrcPath">원본 PNG</label>
        <input id="studioAsset2dSrcPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} value={{props.a2dSrcValue}}/>
        <button id="studioAsset2dBrowseSrc" className="aw-button aw-button-compact" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dBrowseSrcCount(p => p + 1)}}>찾아보기</button>
      </div>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioAsset2dMaskPath">마스크 PNG</label>
        <input id="studioAsset2dMaskPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} value={{props.a2dMaskValue}}/>
        <button id="studioAsset2dBrowseMask" className="aw-button aw-button-compact" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dBrowseMaskCount(p => p + 1)}}>찾아보기</button>
      </div>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioAsset2dPanX">이동 X</label>
        <input id="studioAsset2dPanX" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} value={{props.a2dPanXValue}}/>
        <label className="kk-studio-field-label" htmlFor="studioAsset2dPanY">이동 Y</label>
        <input id="studioAsset2dPanY" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} value={{props.a2dPanYValue}}/>
        <button id="studioAsset2dPreviewBtn" className="aw-button aw-button-primary aw-button-compact" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} onClick={{() => setstudioAsset2dPreviewBtnCount(p => p + 1)}}>미리보기 갱신</button>
      </div>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioAsset2dThreshold">임계값</label>
        <input id="studioAsset2dThreshold" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.a2dLayerEditDisabled}} tabIndex={{props.a2dLayerEditTab}} value={{props.a2dThresholdValue}}/>
        <label className="kk-studio-field-label" htmlFor="studioAsset2dFeather">페더</label>
        <input id="studioAsset2dFeather" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.a2dLayerEditDisabled}} tabIndex={{props.a2dLayerEditTab}} value={{props.a2dFeatherValue}}/>
        <label className="kk-studio-field-label" htmlFor="studioAsset2dPivotX">기준 X</label>
        <input id="studioAsset2dPivotX" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.a2dLayerEditDisabled}} tabIndex={{props.a2dLayerEditTab}} value={{props.a2dPivotXValue}}/>
        <label className="kk-studio-field-label" htmlFor="studioAsset2dPivotY">기준 Y</label>
        <input id="studioAsset2dPivotY" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.a2dLayerEditDisabled}} tabIndex={{props.a2dLayerEditTab}} value={{props.a2dPivotYValue}}/>
      </div>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioAsset2dProjIdInput">프로젝트 ID</label>
        <input id="studioAsset2dProjIdInput" className="aw-text-input kk-studio-grow" type="text" placeholder="예: asset-doc-1" disabled={{props.noStudioAsset2d}} tabIndex={{props.studioAsset2dTab}} value={{props.a2dProjIdValue}}/>
        <button id="studioAsset2dProjInspect" className="aw-button aw-button-compact" disabled={{props.a2dProjDisabled}} tabIndex={{props.a2dProjTab}} onClick={{() => setstudioAsset2dProjInspectCount(p => p + 1)}}>조회</button>
        <button id="studioAsset2dProjSave" className="aw-button aw-button-outline-accent aw-button-compact" disabled={{props.a2dProjDisabled}} tabIndex={{props.a2dProjTab}} onClick={{() => setstudioAsset2dProjSaveCount(p => p + 1)}}>저장 (CAS)</button>
      </div>
    </article>
  </div>
  <div id="studioAsset2dNotice" className={{props.a2dNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.a2dNotice}}</p><p className="aw-notice-detail">{{props.a2dReceiptText}}</p></div>
  </div>
</section>"#
    )
}

pub fn asset2d_inspector() -> String {
    r#"<aside id="studioAsset2dInspector" className="aw-inspector" aria-label="2D 에셋 추출 설정" hidden={props.noStudioAsset2dInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-layers" aria-hidden="true"></span><h2>추출 · 빌드 설정</h2></div>
    <section className="aw-inspector-section">
      <h3>경계 · 알파 (선택 레이어)</h3>
      <div className="aw-filter-group" role="group" aria-label="알파 모드">
        <button id="studioAsset2dAlphaStraight" className="aw-filter" aria-pressed={props.a2dAlphaStraight} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dAlphaStraightCount(p => p + 1)}>Straight</button>
        <button id="studioAsset2dAlphaPremultiplied" className="aw-filter" aria-pressed={props.a2dAlphaPremul} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dAlphaPremultipliedCount(p => p + 1)}>Premultiplied</button>
      </div>
      <p className="aw-muted">색 공간: sRGB (고정 · colorimetry_verified: false)</p>
    </section>
    <section className="aw-inspector-section">
      <h3>기준점 · 트림 (AssetGeometry)</h3>
      <div className="aw-filter-group" role="group" aria-label="기준점 프리셋">
        <button id="studioAsset2dPivotCenter" className="aw-filter" aria-pressed={props.a2dPivotCenter} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dPivotCenterCount(p => p + 1)}>중앙</button>
        <button id="studioAsset2dPivotBottom" className="aw-filter" aria-pressed={props.a2dPivotBottom} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dPivotBottomCount(p => p + 1)}>하단</button>
        <button id="studioAsset2dPivotCustom" className="aw-filter" aria-pressed={props.a2dPivotCustom} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dPivotCustomCount(p => p + 1)}>직접 지정</button>
      </div>
      <div className="kk-studio-actions">
        <button id="studioAsset2dTrimToggle" className="aw-filter" aria-pressed={props.a2dTrimOn} disabled={props.a2dInspEditDisabled} tabIndex={props.a2dInspEditTab} onClick={() => setstudioAsset2dTrimToggleCount(p => p + 1)}>투명 여백 트림 (trim)</button>
      </div>
      <p className="aw-muted aw-numeric">{props.a2dGeometryText}</p>
      <p className="aw-muted aw-numeric">{props.a2dRecompText}</p>
    </section>
    <section className="aw-inspector-section">
      <h3>출력 · 누락 프레임 정책</h3>
      <div className="kk-studio-actions">
        <button id="studioAsset2dOutRgba" className="aw-filter" aria-pressed={props.a2dOutRgba} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dOutRgbaCount(p => p + 1)}>rgba.png</button>
        <button id="studioAsset2dOutMask" className="aw-filter" aria-pressed={props.a2dOutMask} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dOutMaskCount(p => p + 1)}>mask.png</button>
        <button id="studioAsset2dOutManifest" className="aw-filter" aria-pressed={props.a2dOutManifest} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dOutManifestCount(p => p + 1)}>manifest.json</button>
      </div>
      <div className="kk-studio-actions">
        <button id="studioAsset2dMissingFail" className="aw-filter" aria-pressed={props.a2dMissingFail} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dMissingFailCount(p => p + 1)}>누락 시 거부</button>
        <button id="studioAsset2dMissingSkip" className="aw-filter" aria-pressed={props.a2dMissingSkip} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dMissingSkipCount(p => p + 1)}>누락 건너뛰기</button>
        <button id="studioAsset2dAckUnreviewed" className="aw-filter" aria-pressed={props.a2dAckUnreviewed} disabled={props.noStudioAsset2dInspector} tabIndex={props.studioAsset2dInspTab} onClick={() => setstudioAsset2dAckUnreviewedCount(p => p + 1)}>미검토 마스크 확인</button>
      </div>
      <dl className="aw-metadata">
        <dt>프로젝트</dt><dd>{props.a2dCapProj}</dd>
        <dt>빌드</dt><dd>{props.a2dCapBuild}</dd>
      </dl>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioAsset2dBuildDirect" className="aw-button aw-button-primary" disabled={props.a2dBuildDirectDisabled} tabIndex={props.a2dBuildDirectTab} onClick={() => setstudioAsset2dBuildDirectCount(p => p + 1)}>직접 빌드</button>
    <button id="studioAsset2dBuildJob" className="aw-button aw-button-outline-accent" disabled={props.a2dBuildJobDisabled} tabIndex={props.a2dBuildJobTab} onClick={() => setstudioAsset2dBuildJobCount(p => p + 1)}>빌드 작업 등록</button>
  </div>
</aside>"#.to_owned()
}
