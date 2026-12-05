//! Studio workspace & inspector TSX builders for `overview`, `queue`, `models`, `export`,
//! and honest PR 2-2..2-4 placeholders.
use super::{STUDIO_JOB_ROWS, STUDIO_MODEL_FILE_ROWS, STUDIO_MODEL_ROWS};

pub fn overview_workspace() -> String {
    r#"<section id="studioOverviewPanel" className={props.studioOverviewClass} aria-label="구간 감지 개요" aria-hidden={props.noStudioOverview}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 구간 건너뛰기</h1><p>로컬 파일의 수동 건너뛰기 구간을 편집·미리보기하고 기능 연결 상태를 확인합니다.</p></header>
  <div className="kk-studio-stage">
    <video id="studioVideo" className="kk-studio-video" tabIndex="-1" aria-hidden="true" hidden={props.noStudioOverviewMedia}></video>
    <p className="aw-muted" hidden={!props.noStudioOverviewMedia}>열린 미디어가 없습니다. 시청 화면에서 동영상을 열면 미리보기가 표시됩니다.</p>
  </div>
  <div className="kk-studio-row">
    <button id="studioSkipPlayPause" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipPlayPauseCount(p => p + 1)}><span className={props.playIcon} aria-hidden="true"></span>{props.playLabel}</button>
    <span className="aw-numeric">{props.studioSkipClock}</span>
    <span className="aw-badge">{props.studioSkipInRangeText}</span>
    <button id="studioSkipJumpStart" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipJumpStartCount(p => p + 1)}>시작으로</button>
    <button id="studioSkipJumpEnd" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipJumpEndCount(p => p + 1)}>끝으로</button>
  </div>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h2>수동 구간 편집 (로컬 SkipRangeStore)</h2>
      <p id="studioOverviewSkipSummary" className="aw-numeric">{props.studioOverviewSkipSummary}</p>
      <div className="kk-studio-row">
        <label className="kk-studio-field-label" htmlFor="studioSkipStartInput">시작 (m:ss)</label>
        <input id="studioSkipStartInput" className="aw-text-input" type="text" placeholder="예: 0:32" disabled={props.noStudioOverview} tabIndex={props.studioOverviewTab} value={props.studioSkipStartValue}/>
        <label className="kk-studio-field-label" htmlFor="studioSkipEndInput">끝 (m:ss)</label>
        <input id="studioSkipEndInput" className="aw-text-input" type="text" placeholder="예: 1:58" disabled={props.noStudioOverview} tabIndex={props.studioOverviewTab} value={props.studioSkipEndValue}/>
      </div>
      <div className="kk-studio-actions">
        <button id="studioSkipMarkStart" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipMarkStartCount(p => p + 1)}>현재 위치 → 시작</button>
        <button id="studioSkipMarkEnd" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipMarkEndCount(p => p + 1)}>현재 위치 → 끝</button>
        <button id="studioSkipSave" className="aw-button aw-button-primary aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipSaveCount(p => p + 1)}>입력 구간 저장</button>
        <button id="studioSkipPreview" className="aw-button aw-button-outline-accent aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipPreviewCount(p => p + 1)}>3초 전 미리보기</button>
        <button id="studioSkipApply" className="aw-button aw-button-compact" disabled={props.studioSkipApplyDisabled} tabIndex={props.studioSkipApplyTab} onClick={() => setstudioSkipApplyCount(p => p + 1)}>지금 건너뛰기</button>
        <button id="studioSkipClear" className="aw-button aw-button-compact" disabled={props.studioSkipMediaDisabled} tabIndex={props.studioSkipMediaTab} onClick={() => setstudioSkipClearCount(p => p + 1)}>구간 지우기</button>
      </div>
      <p id="studioSkipNotice" className="aw-muted" role="status">{props.studioSkipNotice}</p>
    </article>
    <article className="kk-studio-card">
      <h2>바로 이동 · 정책 안내</h2>
      <p className="aw-muted">OP/ED 자동 감지 및 세션 5초 되돌리기는 현재 미지원입니다.</p>
      <div className="kk-studio-actions">
        <button id="studioOverviewGoQueue" className="aw-button aw-button-compact" tabIndex={props.studioOverviewTab} onClick={() => setstudioOverviewGoQueueCount(p => p + 1)}>작업 대기열</button>
        <button id="studioOverviewGoModels" className="aw-button aw-button-compact" tabIndex={props.studioOverviewTab} onClick={() => setstudioOverviewGoModelsCount(p => p + 1)}>모델 관리</button>
        <button id="studioOverviewGoExport" className="aw-button aw-button-compact" tabIndex={props.studioOverviewTab} onClick={() => setstudioOverviewGoExportCount(p => p + 1)}>내보내기</button>
      </div>
    </article>
  </div>
  <div id="studioOverviewNotice" className="aw-notice aw-notice-info" role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content">
      <p className="aw-notice-title">구간 감지 상태</p>
      <p className="aw-notice-detail">{props.studioOverviewNotice}</p>
    </div>
  </div>
</section>"#.to_owned()
}

pub fn overview_inspector() -> String {
    r#"<aside id="studioOverviewInspector" className="aw-inspector" aria-label="구간 감지 검사기" hidden={props.noStudioOverviewInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-segments" aria-hidden="true"></span><h2>구간 감지</h2></div>
    <section className="aw-inspector-section">
      <h3>지원 상태</h3>
      <dl className="aw-metadata">
        <dt>자동 감지</dt><dd>{props.studioOverviewCapDetect}</dd>
        <dt>작업 대기열</dt><dd>{props.studioOverviewCapJobs}</dd>
        <dt>모델 카탈로그</dt><dd>{props.studioOverviewCapModels}</dd>
        <dt>내보내기</dt><dd>{props.studioOverviewCapExport}</dd>
      </dl>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioOverviewDetect" className="aw-button aw-button-primary" tabIndex={props.studioOverviewInspectorTab} onClick={() => setstudioOverviewDetectCount(p => p + 1)}><span className="aw-icon aw-icon-play" aria-hidden="true"></span>구간 분석 시작</button>
  </div>
</aside>"#.to_owned()
}

pub fn queue_workspace() -> String {
    let mut rows = String::new();
    for i in 0..STUDIO_JOB_ROWS {
        rows.push_str(&format!(
            "<button id=\"studioJobRow{i}\" className=\"aw-job-row\" role=\"row\" hidden={{props.noJobRow{i}}} aria-selected={{props.jobRowSel{i}}} tabIndex={{props.jobRowTab{i}}} onClick={{() => setstudioJobRow{i}Count(p => p + 1)}}><span className=\"aw-job-task\"><span className=\"aw-job-task-label\"><span className=\"aw-job-title\">{{props.jobRowOp{i}}}</span><span className=\"aw-muted\">{{props.jobRowId{i}}}</span></span></span><span className=\"aw-job-cell\">{{props.jobRowSrc{i}}}</span><span className={{props.jobRowBadge{i}}}>{{props.jobRowState{i}}}</span><span className=\"aw-numeric\">—</span><span className=\"aw-job-cell\">{{props.jobRowOut{i}}}</span></button>\n"
        ));
    }
    format!(
        r#"<section id="studioQueuePanel" className="aw-workspace" aria-label="작업 대기열" hidden={{props.noStudioQueue}}>
  <header className="aw-workspace-heading"><h1>작업 대기열</h1><p>등록된 작업의 상태, 입력, 검증된 출력을 확인합니다.</p></header>
  <div className="aw-job-toolbar">
    <div className="aw-filter-group" role="group" aria-label="상태 필터">
      <button id="studioJobFilterAll" className="aw-filter" aria-pressed={{props.jobFilterAll}} tabIndex={{props.studioQueueTab}} onClick={{() => setstudioJobFilterAllCount(p => p + 1)}}>전체</button>
      <button id="studioJobFilterRunning" className="aw-filter" aria-pressed={{props.jobFilterRunning}} tabIndex={{props.studioQueueTab}} onClick={{() => setstudioJobFilterRunningCount(p => p + 1)}}>실행 중</button>
      <button id="studioJobFilterNeedsInput" className="aw-filter" aria-pressed={{props.jobFilterNeedsInput}} tabIndex={{props.studioQueueTab}} onClick={{() => setstudioJobFilterNeedsInputCount(p => p + 1)}}>확인 필요</button>
      <button id="studioJobFilterFailed" className="aw-filter" aria-pressed={{props.jobFilterFailed}} tabIndex={{props.studioQueueTab}} onClick={{() => setstudioJobFilterFailedCount(p => p + 1)}}>실패</button>
      <button id="studioJobFilterCompleted" className="aw-filter" aria-pressed={{props.jobFilterCompleted}} tabIndex={{props.studioQueueTab}} onClick={{() => setstudioJobFilterCompletedCount(p => p + 1)}}>완료</button>
    </div>
    <div className="aw-job-run">
      <span className="aw-muted">동시 실행 수: —</span>
      <button id="studioQueueRefresh" className="aw-button aw-button-compact" tabIndex={{props.studioQueueTab}} onClick={{() => setstudioQueueRefreshCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>새로고침</button>
      <button id="studioJobStartAll" className="aw-button aw-button-primary aw-button-compact" disabled={{true}} tabIndex="-1" onClick={{() => setstudioJobStartAllCount(p => p + 1)}}>전체 시작</button>
    </div>
  </div>
  <div className={{props.studioQueueNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.studioQueueNotice}}</p></div>
  </div>
  <div className="aw-job-table" role="table" aria-label="작업 목록">
    <div className="aw-job-table-head" role="row"><span role="columnheader">작업</span><span role="columnheader">입력</span><span role="columnheader">상태</span><span role="columnheader">진행</span><span role="columnheader">출력</span></div>
    <div>{rows}</div>
    <p className="aw-muted" hidden={{!props.studioQueueEmpty}}>표시할 작업이 없습니다.</p>
  </div>
</section>"#
    )
}

pub fn queue_inspector() -> String {
    r#"<aside id="studioQueueInspector" className="aw-inspector" aria-label="작업 상세" hidden={props.noStudioQueueInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-episodes" aria-hidden="true"></span><h2>{props.jobSelOp}</h2></div>
    <p className="aw-muted">{props.jobSelId}</p>
    <div id="studioJobDiagnostic" className={props.jobDiagClass} role="status">
      <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
      <div className="aw-notice-content">
        <p className="aw-notice-title">{props.jobSelState}</p>
        <p className="aw-notice-detail">{props.jobDiagDetail}</p>
      </div>
    </div>
    <section className="aw-inspector-section">
      <h3>현재 기록</h3>
      <dl className="aw-metadata">
        <dt>revision</dt><dd className="aw-numeric">{props.jobSelRevision}</dd>
        <dt>시도</dt><dd className="aw-numeric">{props.jobSelAttempt}</dd>
        <dt>진행률 · 남은 시간</dt><dd>—</dd>
        <dt>원본 SHA256</dt><dd>{props.jobSelSrcSha}</dd>
        <dt>출력 경로</dt><dd>{props.jobSelOutPath}</dd>
      </dl>
      <pre className="kk-studio-pre">{props.jobSelParams}</pre>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioJobRetry" className="aw-button aw-button-outline-accent" disabled={props.jobRetryDisabled} tabIndex={props.jobRetryTab} onClick={() => setstudioJobRetryCount(p => p + 1)}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>다시 시도</button>
    <button id="studioJobCancel" className="aw-button" disabled={props.jobCancelDisabled} tabIndex={props.jobCancelTab} onClick={() => setstudioJobCancelCount(p => p + 1)}>취소</button>
    <p className="aw-muted">{props.jobCapHint}</p>
  </div>
</aside>"#.to_owned()
}

pub fn models_workspace() -> String {
    let mut rows = String::new();
    for i in 0..STUDIO_MODEL_ROWS {
        rows.push_str(&format!(
            "<button id=\"studioModelRow{i}\" className=\"kk-studio-item\" hidden={{props.noModelRow{i}}} aria-selected={{props.modelRowSel{i}}} tabIndex={{props.modelRowTab{i}}} onClick={{() => setstudioModelRow{i}Count(p => p + 1)}}><span><strong>{{props.modelRowId{i}}}</strong> · {{props.modelRowRepo{i}}} · <span className=\"aw-numeric\">{{props.modelRowRev{i}}}</span></span><span className=\"aw-badge\">{{props.modelRowTask{i}}} · {{props.modelRowFmt{i}}}</span></button>\n"
        ));
    }
    format!(
        r#"<section id="studioModelsPanel" className={{props.studioModelsClass}} aria-label="모델 관리" aria-hidden={{props.noStudioModels}}>
  <header className="aw-workspace-heading"><h1>모델 관리</h1><p>고정 리비전 모델 카탈로그와 로컬 파일 무결성을 확인합니다.</p></header>
  <div className="kk-studio-row">
    <input id="studioModelQuery" className="aw-text-input kk-studio-grow" type="text" placeholder="모델 ID, 저장소, 형식 검색" disabled={{props.noStudioModels}} tabIndex={{props.studioModelsTab}} value={{studioModelQueryAt}} onChange={{event => setstudioModelQueryAt(event.currentTarget.value)}}/>
    <button id="studioModelsRefresh" className="aw-button aw-button-compact" tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelsRefreshCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>새로고침</button>
  </div>
  <div className="aw-filter-group" role="group" aria-label="작업 유형 필터">
    <button id="studioModelTaskAll" className="aw-filter" aria-pressed={{props.modelTaskAll}} tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelTaskAllCount(p => p + 1)}}>전체</button>
    <button id="studioModelTaskAsr" className="aw-filter" aria-pressed={{props.modelTaskAsr}} tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelTaskAsrCount(p => p + 1)}}>음성 인식</button>
    <button id="studioModelTaskOcr" className="aw-filter" aria-pressed={{props.modelTaskOcr}} tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelTaskOcrCount(p => p + 1)}}>화면 OCR</button>
    <button id="studioModelTaskSubject" className="aw-filter" aria-pressed={{props.modelTaskSubject}} tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelTaskSubjectCount(p => p + 1)}}>피사체 분할</button>
    <button id="studioModelTaskDepth" className="aw-filter" aria-pressed={{props.modelTaskDepth}} tabIndex={{props.studioModelsTab}} onClick={{() => setstudioModelTaskDepthCount(p => p + 1)}}>깊이 추정</button>
  </div>
  <div className={{props.studioModelsNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content">
      <p className="aw-notice-title">{{props.studioModelsNotice}}</p>
      <p className="aw-notice-detail">카탈로그 SHA256: {{props.modelCatalogSha}} · runtime_admitted: {{props.modelRuntimeAdmitted}} · license_permission: {{props.modelLicensePerm}}</p>
    </div>
  </div>
  <div className="kk-studio-list" role="listbox" aria-label="모델 목록">
    {rows}
    <p className="aw-muted" hidden={{!props.studioModelsEmpty}}>표시할 모델이 없습니다.</p>
  </div>
</section>"#
    )
}

pub fn models_inspector() -> String {
    let mut files = String::new();
    for i in 0..STUDIO_MODEL_FILE_ROWS {
        files.push_str(&format!(
            "<div className=\"kk-studio-row\" hidden={{props.noModelFile{i}}}><span>{{props.modelFilePath{i}}}</span><span className=\"aw-badge\">{{props.modelFileState{i}}}</span></div>\n"
        ));
    }
    format!(
        r#"<aside id="studioModelsInspector" className="aw-inspector" aria-label="모델 정보" hidden={{props.noStudioModelsInspector}}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-model" aria-hidden="true"></span><h2>{{props.modelSelId}}</h2></div>
    <section className="aw-inspector-section">
      <h3>고정 출처 및 무결성</h3>
      <dl className="aw-metadata">
        <dt>repo_id</dt><dd>{{props.modelSelRepo}}</dd>
        <dt>revision</dt><dd className="aw-numeric">{{props.modelSelRev}}</dd>
        <dt>형식 · 양자화</dt><dd>{{props.modelSelFormat}}</dd>
        <dt>라이선스</dt><dd>{{props.modelSelLicense}}</dd>
        <dt>무결성 상태</dt><dd>{{props.modelSelIntegrity}}</dd>
        <dt>실행 승인</dt><dd>runtime_admitted: {{props.modelRuntimeAdmitted}} / license_permission: {{props.modelLicensePerm}}</dd>
      </dl>
    </section>
    <section className="aw-inspector-section">
      <h3>로컬 파일 관측</h3>
      {files}
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioModelVerify" className="aw-button aw-button-outline-accent" disabled={{props.modelVerifyDisabled}} tabIndex={{props.modelVerifyTab}} onClick={{() => setstudioModelVerifyCount(p => p + 1)}}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>무결성 검증</button>
    <button id="studioModelInstall" className="aw-button" disabled={{true}} tabIndex="-1" onClick={{() => setstudioModelInstallCount(p => p + 1)}}>설치 (미지원)</button>
    <button id="studioModelRemove" className="aw-button" disabled={{true}} tabIndex="-1" onClick={{() => setstudioModelRemoveCount(p => p + 1)}}>삭제 (미지원)</button>
  </div>
</aside>"#
    )
}

pub fn export_workspace() -> String {
    r#"<section id="studioExportPanel" className={props.studioExportClass} aria-label="내보내기 확인" aria-hidden={props.noStudioExport}>
  <header className="aw-workspace-heading"><h1>내보내기 확인</h1><p>고정 프로젝트 리비전을 새 파일로만 내보냅니다 (덮어쓰기 불가).</p></header>
  <article className="kk-studio-card">
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioExportProject">프로젝트 ID</label>
      <input id="studioExportProject" className="aw-text-input kk-studio-grow" type="text" placeholder="예: proj-01" disabled={props.noStudioExport} tabIndex={props.studioExportTab} value={studioExportProjectAt} onChange={event => setstudioExportProjectAt(event.currentTarget.value)}/>
      <button id="studioExportInspect" className="aw-button aw-button-compact" tabIndex={props.studioExportTab} onClick={() => setstudioExportInspectCount(p => p + 1)}>조회</button>
    </div>
    <div className="kk-studio-field-row">
      <label className="kk-studio-field-label" htmlFor="studioExportPath">저장 경로</label>
      <input id="studioExportPath" className="aw-text-input kk-studio-grow" type="text" placeholder="절대 파일 경로" disabled={props.noStudioExport} tabIndex={props.studioExportTab} value={props.studioExportPathValue}/>
      <button id="studioExportBrowse" className="aw-button aw-button-compact" tabIndex={props.studioExportTab} onClick={() => setstudioExportBrowseCount(p => p + 1)}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>찾아보기</button>
    </div>
  </article>
  <div className="aw-two-col">
    <article className="kk-studio-card">
      <h3>프로젝트 요약</h3>
      <dl className="aw-metadata">
        <dt>제목</dt><dd>{props.exportProjTitle}</dd>
        <dt>리비전</dt><dd className="aw-numeric">{props.exportProjRev}</dd>
        <dt>리비전 SHA256</dt><dd>{props.exportProjSha}</dd>
        <dt>제안 수</dt><dd className="aw-numeric">{props.exportProjProposals}</dd>
      </dl>
    </article>
    <article className="kk-studio-card">
      <h3>충돌 정책</h3>
      <button id="studioExportModeReject" className="aw-described-choice" role="radio" aria-checked="true" tabIndex={props.studioExportTab} onClick={() => setstudioExportModeRejectCount(p => p + 1)}><span>새 파일로만 저장 (collision_policy: reject)</span><span className="aw-muted">기존 파일이 있으면 거부합니다.</span></button>
      <button id="studioExportOverwrite" className="aw-described-choice" role="radio" aria-checked="false" disabled={true} tabIndex="-1" onClick={() => setstudioExportOverwriteCount(p => p + 1)}><span>덮어쓰기 (미지원 · overwrite: false)</span><span className="aw-muted">현재 SDK는 기존 파일 덮어쓰기를 지원하지 않습니다.</span></button>
    </article>
  </div>
  <div id="studioExportCollision" className="aw-notice aw-notice-warning" role="status" hidden={!props.exportHasCollision}>
    <span className="aw-icon aw-icon-warning" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">경로 충돌</p><p className="aw-notice-detail">{props.exportCollisionNotice}</p></div>
  </div>
  <div id="studioExportStatus" className={props.exportStatusClass} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{props.exportStatusNotice}</p><p className="aw-notice-detail">{props.exportReceiptText}</p></div>
  </div>
</section>"#.to_owned()
}

pub fn export_inspector() -> String {
    r#"<aside id="studioExportInspector" className="aw-inspector" aria-label="내보내기 실행" hidden={props.noStudioExportInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-export" aria-hidden="true"></span><h2>내보내기 확인</h2></div>
    <section className="aw-inspector-section">
      <h3>출력 정보</h3>
      <dl className="aw-metadata">
        <dt>프로젝트</dt><dd>{props.exportProjId}</dd>
        <dt>대상 경로</dt><dd>{props.exportPathPreview}</dd>
        <dt>정책</dt><dd>collision_policy: reject</dd>
      </dl>
    </section>
  </div>
  <div className="aw-inspector-footer">
    <button id="studioExportRun" className="aw-button aw-button-primary" disabled={props.exportRunDisabled} tabIndex={props.exportRunTab} onClick={() => setstudioExportRunCount(p => p + 1)}><span className="aw-icon aw-icon-file-output" aria-hidden="true"></span>내보내기 시작</button>
  </div>
</aside>"#.to_owned()
}

pub fn placeholder_workspace() -> String {
    r#"<section id="studioPlaceholder" className="aw-workspace" aria-label="준비 중인 작업 화면" hidden={props.noStudioPlaceholder}>
  <header className="aw-workspace-heading"><h1>{props.studioPlaceholderTitle}</h1><p>이 작업 화면은 다음 단계에서 실제 SDK/Jobs 유스케이스에 연결됩니다.</p></header>
  <div className="aw-notice aw-notice-info" role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content">
      <p className="aw-notice-title">지원 예정 (PR 2-2..2-4)</p>
      <p className="aw-notice-detail">미구현 화면에서는 가짜 목업 데이터를 표시하지 않습니다.</p>
    </div>
  </div>
</section>"#.to_owned()
}

pub fn placeholder_inspector() -> String {
    r#"<aside id="studioPlaceholderInspector" className="aw-inspector" aria-label="안내" hidden={props.noStudioPlaceholderInspector}>
  <div className="aw-inspector-scroll">
    <div className="aw-inspector-heading"><span className="aw-icon aw-icon-info" aria-hidden="true"></span><h2>{props.studioPlaceholderTitle}</h2></div>
    <p className="aw-muted">준비 중입니다.</p>
  </div>
</aside>"#.to_owned()
}
