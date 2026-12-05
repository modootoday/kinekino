//! Studio shell TSX builder (`StudioFrame`, `StudioNavigation`, `InspectorDock`, `QueueFooter`).
use super::{asset2d, cards, frame, projection, short, subject, subtitles, views};
use crate::source::PRODUCT;
use kinekino_core::studio::StudioWorkspace;

fn nav_icon(ws: StudioWorkspace) -> &'static str {
    match ws {
        StudioWorkspace::Overview => "aw-icon aw-icon-segments",
        StudioWorkspace::Subtitles => "aw-icon aw-icon-subtitles",
        StudioWorkspace::Subject => "aw-icon aw-icon-subject",
        StudioWorkspace::Short => "aw-icon aw-icon-clip",
        StudioWorkspace::Snapshot => "aw-icon aw-icon-image",
        StudioWorkspace::Cards => "aw-icon aw-icon-cards",
        StudioWorkspace::Asset2d => "aw-icon aw-icon-layers",
        StudioWorkspace::Projection => "aw-icon aw-icon-cube",
        StudioWorkspace::Download => "aw-icon aw-icon-export",
        StudioWorkspace::Models => "aw-icon aw-icon-model",
        StudioWorkspace::Queue => "aw-icon aw-icon-episodes",
        StudioWorkspace::Export => "aw-icon aw-icon-export",
    }
}

fn nav_item(id: &str, label: &str, icon: &str, current_prop: &str, tab_prop: &str) -> String {
    format!(
        "<button id=\"{id}\" className=\"aw-navigation-item\" aria-current={{{current_prop}}} tabIndex={{{tab_prop}}} onClick={{() => set{id}Count(p => p + 1)}}><span className=\"{icon}\" aria-hidden=\"true\"></span><span className=\"aw-navigation-label\">{label}</span></button>"
    )
}

pub fn render_shell() -> String {
    let mut tools = String::new();
    for ws in StudioWorkspace::ALL {
        if matches!(ws, StudioWorkspace::Queue | StudioWorkspace::Export) {
            continue;
        }
        let wid = ws.id();
        tools.push_str(&nav_item(
            &format!("studioNav{wid}"),
            ws.label(),
            nav_icon(ws),
            &format!("props.studioNav{wid}Current"),
            "props.studioTab",
        ));
        tools.push('\n');
    }
    let back = nav_item(
        "studioNavVIEW",
        "시청으로 돌아가기",
        "aw-icon aw-icon-back",
        "\"false\"",
        "props.studioTab",
    );
    let bottom = format!(
        "{}\n{}",
        nav_item(
            "studioNavJOB",
            StudioWorkspace::Queue.label(),
            nav_icon(StudioWorkspace::Queue),
            "props.studioNavJOBCurrent",
            "props.studioTab",
        ),
        nav_item(
            "studioNavOUT",
            StudioWorkspace::Export.label(),
            nav_icon(StudioWorkspace::Export),
            "props.studioNavOUTCurrent",
            "props.studioTab",
        )
    );
    let workspaces = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        views::overview_workspace(),
        subtitles::subtitles_workspace(),
        subject::subject_workspace(),
        frame::frame_workspace(),
        short::short_workspace(),
        cards::cards_workspace(),
        asset2d::asset2d_workspace(),
        projection::projection_workspace(),
        views::queue_workspace(),
        views::models_workspace(),
        views::export_workspace(),
        views::placeholder_workspace(),
    );
    let inspectors = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        views::overview_inspector(),
        subtitles::subtitles_inspector(),
        subject::subject_inspector(),
        frame::frame_inspector(),
        short::short_inspector(),
        cards::cards_inspector(),
        asset2d::asset2d_inspector(),
        projection::projection_inspector(),
        views::queue_inspector(),
        views::models_inspector(),
        views::export_inspector(),
        views::placeholder_inspector(),
    );

    format!(
        r#"<section id="studioRoot" className={{props.studioRootClass}} aria-label="AI 스튜디오" aria-hidden={{props.noStudio}}>
  <main className="aw-studio-shell">
    <div className="aw-window-chrome" role="banner">
      <div className="aw-window-brand"><span className="aw-icon aw-icon-brand" aria-hidden="true"></span><span className="aw-product-name">{PRODUCT}</span><span className="aw-window-context">{{props.studioContext}}</span></div>
      <div className="aw-window-captions" aria-label="창 제어">
        <button id="studioMin" className="aw-caption" aria-label="최소화" tabIndex={{props.studioTab}} onClick={{() => setstudioMinCount(p => p + 1)}}><span className="aw-icon aw-icon-minimize" aria-hidden="true"></span></button>
        <button id="studioMax" className="aw-caption" aria-label={{props.maximizeLabel}} tabIndex={{props.studioTab}} onClick={{() => setstudioMaxCount(p => p + 1)}}><span className={{props.maximizeIcon}} aria-hidden="true"></span></button>
        <button id="studioClose" className="aw-caption aw-caption-close" aria-label="닫기" tabIndex={{props.studioTab}} onClick={{() => setstudioCloseCount(p => p + 1)}}><span className="aw-icon aw-icon-close" aria-hidden="true"></span></button>
      </div>
    </div>
    <div className={{props.studioLayoutClass}}>
      <nav id="studioNav" className="aw-studio-navigation" aria-label="제작 작업 탐색">
        {back}
        <div className="aw-navigation-tools">
          {tools}
        </div>
        <div className="aw-navigation-bottom">
          {bottom}
        </div>
      </nav>
      <div className="aw-workspace-slot">
        {workspaces}
      </div>
      <div className="aw-inspector-trigger" hidden={{props.noStudioInspectorToggle}}>
        <button id="studioInspectorToggle" className="aw-button aw-button-compact" aria-label="검사기 열기 또는 닫기" tabIndex={{props.studioInspectorToggleTab}} onClick={{() => setstudioInspectorToggleCount(p => p + 1)}}>설정</button>
      </div>
      <aside id="studioInspectorDock" className={{props.studioInspectorClass}} aria-label="작업 검사기" aria-hidden={{props.noStudioInspector}}>
        <div className="aw-inspector-dock-header" hidden={{props.noStudioInspectorClose}}>
          <h2>{{props.studioInspectorTitle}}</h2>
          <button id="studioInspectorClose" className="aw-icon-button" aria-label="검사기 닫기" tabIndex={{props.studioInspectorTab}} onClick={{() => setstudioInspectorCloseCount(p => p + 1)}}><span className="aw-icon aw-icon-close" aria-hidden="true"></span></button>
        </div>
        {inspectors}
      </aside>
    </div>
    <footer id="studioQueueFooter" className="aw-queue-footer">
      <div className="aw-queue-summary">
        <button id="studioQueueFooterToggle" className="aw-queue-toggle" aria-expanded={{props.studioQueueFooterOpen}} aria-controls="studioQueueDetails" tabIndex={{props.studioTab}} onClick={{() => setstudioQueueFooterToggleCount(p => p + 1)}}><span className="aw-icon aw-icon-episodes" aria-hidden="true"></span>작업 대기열</button>
        <span>{{props.studioQueueFooterSummary}}</span>
      </div>
      <section id="studioQueueDetails" className="aw-queue-details" hidden={{!props.studioQueueFooterOpen}} aria-label="작업 대기열 상세">
        <p>{{props.studioQueueFooterDetail}}</p>
      </section>
    </footer>
  </main>
</section>"#
    )
}
