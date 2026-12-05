//! Studio Projection (`PROJ`) `Package` sub-tab & inspector TSX builders.
use super::{STUDIO_PROJ_FILE_ROWS, STUDIO_PROJ_VAL_ROWS};

pub fn package_panel() -> String {
    let mut files = String::new();
    for i in 0..STUDIO_PROJ_FILE_ROWS {
        files.push_str(&format!(
            "<div className=\"kk-studio-row\" hidden={{props.noProjFile{i}}}><span className=\"aw-icon aw-icon-file-json\" aria-hidden=\"true\"></span><span className=\"kk-studio-grow\">{{props.projFileName{i}}}</span><span className=\"aw-badge\">{{props.projFileRole{i}}}</span></div>\n"
        ));
    }
    let mut vals = String::new();
    for i in 0..STUDIO_PROJ_VAL_ROWS {
        vals.push_str(&format!(
            "<div className=\"kk-studio-row\" hidden={{props.noProjVal{i}}}><strong>{{props.projValKey{i}}}</strong><span className=\"aw-badge\">{{props.projValStatus{i}}}</span><span className=\"aw-muted\">{{props.projValDetail{i}}}</span></div>\n"
        ));
    }
    format!(
        r#"<section id="studioProjPackagePanel" className={{props.studioProjPackageClass}} aria-label="투영 패키지 확인" aria-hidden={{props.noStudioProjPackage}}>
  <article className="kk-studio-card">
    <h2>glTF 2.0 GLB + projection.json 내보내기 (overwrite: false)</h2>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioProjOutDir">출력 폴더</label>
      <input id="studioProjOutDir" className="aw-text-input kk-studio-grow" type="text" placeholder="새 디렉터리 절대 경로 (overwrite: false)" disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} value={{props.projOutDirValue}}/>
      <button id="studioProjBrowseOutDir" className="aw-button aw-button-compact" disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjBrowseOutDirCount(p => p + 1)}}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>폴더 선택</button>
    </div>
    <div className="kk-studio-row">
      <div className="aw-filter-group" role="group" aria-label="투영 하위 모드">
        <button id="studioProjSubMode25d" className="aw-filter" aria-pressed={{props.projSub25d}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjSubMode25dCount(p => p + 1)}}>2.5D 깊이</button>
        <button id="studioProjSubModePackage" className="aw-filter" aria-pressed={{props.projSubPackage}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjSubModePackageCount(p => p + 1)}}>투영 패키지</button>
      </div>
      <div className="aw-filter-group" role="group" aria-label="기하 모드">
        <button id="studioProjGeomPlanes" className="aw-filter" aria-pressed={{props.projGeomPlanes}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjGeomPlanesCount(p => p + 1)}}>다층 평면</button>
        <button id="studioProjGeomMesh" className="aw-filter" aria-pressed={{props.projGeomMesh}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjGeomMeshCount(p => p + 1)}}>제한 깊이 메시</button>
      </div>
    </div>
    <div className="kk-studio-row">
      <div className="aw-filter-group" role="group" aria-label="glTF 알파 모드">
        <button id="studioProjAlphaOpaque" className="aw-filter" aria-pressed={{props.projAlphaOpaque}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjAlphaOpaqueCount(p => p + 1)}}>OPAQUE</button>
        <button id="studioProjAlphaMask" className="aw-filter" aria-pressed={{props.projAlphaMask}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjAlphaMaskCount(p => p + 1)}}>MASK</button>
        <button id="studioProjAlphaBlend" className="aw-filter" aria-pressed={{props.projAlphaBlend}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjAlphaBlendCount(p => p + 1)}}>BLEND</button>
      </div>
      <label className="kk-studio-field-label" htmlFor="studioProjOpacityInput">불투명도</label>
      <input id="studioProjOpacityInput" className="aw-text-input kk-studio-num-input" type="text" disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} value={{props.projOpacityValue}}/>
      <button id="studioProjConfirm" className="aw-filter" aria-pressed={{props.projConfirmPressed}} disabled={{props.noStudioProjPackage}} tabIndex={{props.studioProjPackageTab}} onClick={{() => setstudioProjConfirmCount(p => p + 1)}}>내보내기 동의 (confirmed)</button>
      <button id="studioProjExportBtn" className="aw-button aw-button-primary" disabled={{props.projExportDisabled}} tabIndex={{props.projExportTab}} onClick={{() => setstudioProjExportBtnCount(p => p + 1)}}><span className="aw-icon aw-icon-export" aria-hidden="true"></span>패키지 내보내기 (GLB + projection.json)</button>
    </div>
    <div className="aw-notice aw-notice-warning" role="status" hidden={{!props.projDirCollision}}>
      <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
      <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌 (overwrite: false)</p><p className="aw-notice-detail">출력 폴더가 이미 존재합니다. 새 디렉터리 경로를 지정하세요.</p></div>
    </div>
  </article>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h3>생성 파일 목록</h3>
      {files}
    </article>
    <article className="kk-studio-card">
      <div className="kk-studio-row">
        <h3 className="kk-studio-grow">ProjectionSpec 검증</h3>
        <span className="aw-badge aw-badge-warning">{{props.projReviewText}}</span>
      </div>
      {vals}
    </article>
  </div>
</section>"#
    )
}

pub fn projection_inspector() -> String {
    r#"<aside id="studioProjectionInspector" className="aw-inspector" aria-label="3D 투영 규격 및 게이트" hidden={props.noStudioProjectionInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-cube" aria-hidden="true"></span><h2>투영 규격 (PROJ)</h2></div>
    <section className="aw-inspector-section">
      <h3>좌표계 · 단위</h3>
      <dl className="aw-metadata">
        <dt>축 규칙</dt><dd>+Y up / -Z forward / +X right</dd>
        <dt>행렬 · 좌표</dt><dd>column_major / right_handed</dd>
        <dt>깊이 단위</dt><dd>{props.projUnitLabel}</dd>
        <dt>메시 통계</dt><dd className="aw-numeric">{props.projMeshStats}</dd>
        <dt>검토 상태</dt><dd>{props.projReviewText}</dd>
        <dt>외부 뷰어</dt><dd>{props.projRoundtripText}</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>연구 게이트 (PROJ-14)</h3>
      <div className="kk-studio-actions">
        <button id="studioProjFull3dDisabled" className="aw-button aw-button-compact" disabled={true} tabIndex="-1">완전 3D 메시 생성 (연구 게이트 비활성)</button>
        <button id="studioProjRiggingDisabled" className="aw-button aw-button-compact" disabled={true} tabIndex="-1">리깅 생성 (연구 게이트 비활성)</button>
      </div>
      <dl className="aw-metadata">
        <dt>패키징</dt><dd>{props.projCapPack}</dd>
        <dt>Mock 깊이</dt><dd>{props.projCapMock}</dd>
      </dl>
    </section>
  </div>
</aside>"#.to_owned()
}
