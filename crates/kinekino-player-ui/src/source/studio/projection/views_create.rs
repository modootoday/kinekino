//! Studio Projection (`PROJ`) `Create` sub-tab TSX builder.
pub fn create_panel() -> String {
    r#"<section id="studioProjCreatePanel" className={props.studioProjCreateClass} aria-label="투영 만들기" aria-hidden={props.noStudioProjCreate}>
  <div className="kk-studio-row">
    <div className="aw-filter-group" role="group" aria-label="투영 보기 모드">
      <button id="studioProjViewRgb" className="aw-filter" aria-pressed={props.projViewRgb} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjViewRgbCount(p => p + 1)}>RGB</button>
      <button id="studioProjViewDepth" className="aw-filter" aria-pressed={props.projViewDepth} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjViewDepthCount(p => p + 1)}>깊이</button>
      <button id="studioProjViewLayers" className="aw-filter" aria-pressed={props.projViewLayers} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjViewLayersCount(p => p + 1)}>레이어</button>
      <button id="studioProjViewProjection" className="aw-filter" aria-pressed={props.projViewProj} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjViewProjectionCount(p => p + 1)}>투영</button>
    </div>
    <button id="studioProjHoleHatchToggle" className="aw-filter" aria-pressed={props.projHoleHatchOn} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjHoleHatchToggleCount(p => p + 1)}>홀 해치 표시</button>
    <button id="studioProjPreviewBtn" className="aw-button aw-button-primary aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjPreviewBtnCount(p => p + 1)}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>미리보기</button>
  </div>
  <div className="kk-studio-stage">
    <video id="studioProjectionCanvas" className="kk-studio-canvas-media" tabIndex="-1" aria-hidden="true" hidden={!props.projHasCanvas}></video>
    <p className="aw-muted" hidden={props.projHasCanvas}>미리보기가 없습니다. RGB PNG를 지정하고 미리보기를 실행하세요.</p>
  </div>
  <div className="kk-studio-row">
    <span className="kk-hole-hatch aw-numeric">{props.projHoleStats}</span>
    <span className="aw-muted">관측 외 영역 임의 생성 금지 (generated_fill: false)</span>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h2>소스 · 깊이 입력</h2>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioProjRgbPath">RGB PNG</label>
        <input id="studioProjRgbPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 .png 경로" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projRgbValue}/>
        <button id="studioProjBrowseRgb" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjBrowseRgbCount(p => p + 1)}>찾아보기</button>
      </div>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioProjMaskPath">마스크 PNG</label>
        <input id="studioProjMaskPath" className="aw-text-input kk-studio-grow" type="text" placeholder="선택 .png 경로" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projMaskValue}/>
        <button id="studioProjBrowseMask" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjBrowseMaskCount(p => p + 1)}>찾아보기</button>
      </div>
      <div className="aw-filter-group" role="group" aria-label="깊이 소스">
        <button id="studioProjSourceManual" className="aw-filter" aria-pressed={props.projSourceManual} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjSourceManualCount(p => p + 1)}>수동 평면</button>
        <button id="studioProjSourcePng" className="aw-filter" aria-pressed={props.projSourcePng} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjSourcePngCount(p => p + 1)}>Depth PNG</button>
        <button id="studioProjSourceMock" className="aw-filter" aria-pressed={props.projSourceMock} disabled={props.projMockDisabled} tabIndex={props.projMockTab} onClick={() => setstudioProjSourceMockCount(p => p + 1)}>Mock 깊이 추정</button>
      </div>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioProjDepthPngPath">Depth PNG</label>
        <input id="studioProjDepthPngPath" className="aw-text-input kk-studio-grow" type="text" placeholder="16-bit/8-bit 깊이 PNG" disabled={props.projDepthPngDisabled} tabIndex={props.projDepthPngTab} value={props.projDepthPngValue}/>
        <button id="studioProjBrowseDepthPng" className="aw-button aw-button-compact" disabled={props.projDepthPngDisabled} tabIndex={props.projDepthPngTab} onClick={() => setstudioProjBrowseDepthPngCount(p => p + 1)}>찾아보기</button>
      </div>
      <div className="kk-studio-field-row">
        <label className="kk-studio-field-label" htmlFor="studioProjDepthModelInput">깊이 모델</label>
        <input id="studioProjDepthModelInput" className="aw-text-input kk-studio-grow" type="text" disabled={props.projDepthModelDisabled} tabIndex={props.projDepthModelTab} value={props.projDepthModelValue}/>
      </div>
    </article>
    <article className="kk-studio-card">
      <h2>단위 · 평면 · 제한 각도 ([-30..30] / [-20..20])</h2>
      <div className="aw-filter-group" role="group" aria-label="깊이 단위">
        <button id="studioProjKindRelative" className="aw-filter" aria-pressed={props.projKindRelative} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjKindRelativeCount(p => p + 1)}>상대 깊이 (Relative)</button>
        <button id="studioProjKindMetric" className="aw-filter" aria-pressed={props.projKindMetric} disabled={props.projKindMetricDisabled} tabIndex={props.projKindMetricTab} onClick={() => setstudioProjKindMetricCount(p => p + 1)}>미터 깊이 (Metric)</button>
        <button id="studioProjInvertDepth" className="aw-filter" aria-pressed={props.projInvertOn} disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjInvertDepthCount(p => p + 1)}>깊이 반전</button>
      </div>
      <div className="kk-depth-ramp" aria-hidden="true"></div>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioProjMetricMin">최소 (m)</label>
        <input id="studioProjMetricMin" className="aw-text-input kk-studio-num-input" type="text" disabled={props.projMetricDisabled} tabIndex={props.projMetricTab} value={props.projMetricMinValue}/>
        <label className="kk-studio-field-label" htmlFor="studioProjMetricMax">최대 (m)</label>
        <input id="studioProjMetricMax" className="aw-text-input kk-studio-num-input" type="text" disabled={props.projMetricDisabled} tabIndex={props.projMetricTab} value={props.projMetricMaxValue}/>
      </div>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioProjRangeMin">범위 최소</label>
        <input id="studioProjRangeMin" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projRangeMinValue}/>
        <label className="kk-studio-field-label" htmlFor="studioProjRangeMax">범위 최대</label>
        <input id="studioProjRangeMax" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projRangeMaxValue}/>
        <label className="kk-studio-field-label" htmlFor="studioProjPlaneCount">평면 수</label>
        <input id="studioProjPlaneCount" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projPlaneCountValue}/>
        <label className="kk-studio-field-label" htmlFor="studioProjGridStep">격자</label>
        <input id="studioProjGridStep" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projGridStepValue}/>
        <label className="kk-studio-field-label" htmlFor="studioProjDiscontinuity">불연속</label>
        <input id="studioProjDiscontinuity" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projDiscontinuityValue}/>
      </div>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioProjYawInput">Yaw°</label>
        <input id="studioProjYawInput" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projYawValue}/>
        <button id="studioProjYawMinus" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjYawMinusCount(p => p + 1)}>-5°</button>
        <button id="studioProjYawPlus" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjYawPlusCount(p => p + 1)}>+5°</button>
        <label className="kk-studio-field-label" htmlFor="studioProjPitchInput">Pitch°</label>
        <input id="studioProjPitchInput" className="aw-text-input kk-studio-num-input" type="text" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} value={props.projPitchValue}/>
        <button id="studioProjPitchMinus" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjPitchMinusCount(p => p + 1)}>-5°</button>
        <button id="studioProjPitchPlus" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjPitchPlusCount(p => p + 1)}>+5°</button>
        <button id="studioProjAngleReset" className="aw-button aw-button-compact" disabled={props.noStudioProjCreate} tabIndex={props.studioProjCreateTab} onClick={() => setstudioProjAngleResetCount(p => p + 1)}>각도 초기화</button>
      </div>
    </article>
  </div>
</section>"#.to_owned()
}
