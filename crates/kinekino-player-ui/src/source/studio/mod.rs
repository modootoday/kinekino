//! Studio Meari 0.3 view model, button inventory, and TSX/props composition.
pub mod layout;
pub mod props;
pub mod views;

use kinekino_core::studio::{
    ExportProjectReceipt, JobDetail, JobStatusFilter, JobSummary, ModelDetail, ModelSummary,
    ProjectExportSummary, StudioCapabilities, StudioWorkspace,
};

pub const STUDIO_JOB_ROWS: usize = 16;
pub const STUDIO_MODEL_ROWS: usize = 16;
pub const STUDIO_MODEL_FILE_ROWS: usize = 8;

/// Fixed Studio + Viewing-entry buttons watched by `Session::commands`.
pub const STUDIO_BUTTONS: [&str; 48] = [
    "openStudio",
    "studioEntry",
    "studioMin",
    "studioMax",
    "studioClose",
    "studioNavVIEW",
    "studioNavSEG",
    "studioNavSUB",
    "studioNavOBJ",
    "studioNavCLIP",
    "studioNavFRAME",
    "studioNavCARD",
    "studioNavA2D",
    "studioNavPROJ",
    "studioNavSAVE",
    "studioNavMODEL",
    "studioNavJOB",
    "studioNavOUT",
    "studioInspectorToggle",
    "studioInspectorClose",
    "studioQueueFooterToggle",
    "studioOverviewDetect",
    "studioOverviewGoQueue",
    "studioOverviewGoModels",
    "studioOverviewGoExport",
    "studioQueueRefresh",
    "studioJobFilterAll",
    "studioJobFilterRunning",
    "studioJobFilterNeedsInput",
    "studioJobFilterFailed",
    "studioJobFilterCompleted",
    "studioJobStartAll",
    "studioJobRetry",
    "studioJobCancel",
    "studioModelsRefresh",
    "studioModelTaskAll",
    "studioModelTaskAsr",
    "studioModelTaskOcr",
    "studioModelTaskSubject",
    "studioModelTaskDepth",
    "studioModelVerify",
    "studioModelInstall",
    "studioModelRemove",
    "studioExportInspect",
    "studioExportBrowse",
    "studioExportModeReject",
    "studioExportOverwrite",
    "studioExportRun",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioOverviewView {
    pub skip_summary: String,
    pub detect_notice: String,
    pub detect_is_error: bool,
}

impl Default for StudioOverviewView {
    fn default() -> Self {
        Self {
            skip_summary: "수동 구간이 지정되지 않았습니다.".into(),
            detect_notice: "자동 구간 감지는 현재 미지원입니다. 수동 구간 지정을 사용하세요."
                .into(),
            detect_is_error: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioQueueView {
    pub filter: JobStatusFilter,
    pub rows: Vec<JobSummary>,
    pub selected_index: Option<usize>,
    pub selected_detail: Option<JobDetail>,
    pub notice: String,
    pub notice_kind: &'static str, // "info" | "warning" | "danger"
    pub loaded: bool,
}

impl Default for StudioQueueView {
    fn default() -> Self {
        Self {
            filter: JobStatusFilter::All,
            rows: Vec::new(),
            selected_index: None,
            selected_detail: None,
            notice: "작업 대기열을 새로고침하여 상태를 확인하세요.".into(),
            notice_kind: "info",
            loaded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioModelsView {
    pub task_filter: String,
    pub query: String,
    pub catalog_sha256: String,
    pub runtime_admitted: bool,
    pub quality_approved: bool,
    pub license_permission: String,
    pub task_counts: Vec<(String, String, usize)>,
    pub rows: Vec<ModelSummary>,
    pub selected_index: Option<usize>,
    pub selected_detail: Option<ModelDetail>,
    pub notice: String,
    pub notice_kind: &'static str,
    pub loaded: bool,
}

impl Default for StudioModelsView {
    fn default() -> Self {
        Self {
            task_filter: "all".into(),
            query: String::new(),
            catalog_sha256: String::new(),
            runtime_admitted: false,
            quality_approved: false,
            license_permission: "not_verified".into(),
            task_counts: Vec::new(),
            rows: Vec::new(),
            selected_index: None,
            selected_detail: None,
            notice: "모델 카탈로그를 새로고침하세요 (읽기 전용 · 설치/삭제 미지원).".into(),
            notice_kind: "info",
            loaded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioExportView {
    pub project_id_input: String,
    pub output_path: String,
    pub summary: Option<ProjectExportSummary>,
    pub collision: bool,
    pub collision_notice: String,
    pub receipt: Option<ExportProjectReceipt>,
    pub status_notice: String,
    pub status_kind: &'static str,
}

impl Default for StudioExportView {
    fn default() -> Self {
        Self {
            project_id_input: String::new(),
            output_path: String::new(),
            summary: None,
            collision: false,
            collision_notice: String::new(),
            receipt: None,
            status_notice: "프로젝트 ID를 조회한 뒤 새 출력 경로를 지정하세요.".into(),
            status_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioView {
    pub open: bool,
    pub workspace: StudioWorkspace,
    pub inspector_open: bool,
    pub queue_footer_open: bool,
    pub busy: bool,
    pub capabilities: StudioCapabilities,
    pub overview: StudioOverviewView,
    pub queue: StudioQueueView,
    pub models: StudioModelsView,
    pub export: StudioExportView,
}

impl Default for StudioView {
    fn default() -> Self {
        Self {
            open: false,
            workspace: StudioWorkspace::Overview,
            inspector_open: true,
            queue_footer_open: false,
            busy: false,
            capabilities: StudioCapabilities::default(),
            overview: StudioOverviewView::default(),
            queue: StudioQueueView::default(),
            models: StudioModelsView::default(),
            export: StudioExportView::default(),
        }
    }
}

pub fn prop_types() -> String {
    props::prop_types()
}

pub fn state_hooks() -> String {
    let mut s = String::new();
    for id in STUDIO_BUTTONS {
        s.push_str(&format!(
            "  const [{id}Count, set{id}Count] = useState(0);\n"
        ));
    }
    for i in 0..STUDIO_JOB_ROWS {
        s.push_str(&format!(
            "  const [studioJobRow{i}Count, setstudioJobRow{i}Count] = useState(0);\n"
        ));
    }
    for i in 0..STUDIO_MODEL_ROWS {
        s.push_str(&format!(
            "  const [studioModelRow{i}Count, setstudioModelRow{i}Count] = useState(0);\n"
        ));
    }
    s.push_str("  const [studioModelQueryAt, setstudioModelQueryAt] = useState(\"\");\n");
    s.push_str("  const [studioExportProjectAt, setstudioExportProjectAt] = useState(\"\");\n");
    s.push_str("  const [studioExportPathAt, setstudioExportPathAt] = useState(\"\");\n");
    s
}

pub fn render_shell() -> String {
    layout::render_shell()
}
