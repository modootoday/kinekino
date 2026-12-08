//! Player view model → bounded Meari TSX source. Playlist rows are fixed per mount; every
//! changing value is a typed prop, so playback ticks update props without a remount.
pub mod studio;
mod view;

pub use view::{BUTTONS, PRODUCT, PlaylistItem, Prop, View, props};

use crate::catalog::BROWSE_ROWS;

fn quote(text: &str) -> String {
    format!("{text:?}")
}

/// Escape text for a JSX text child.
fn jsx_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '{' | '}' | '<' | '>' | '&' => format!("{{{}}}", quote(&c.to_string())),
            c => c.to_string(),
        })
        .collect()
}

fn icon_button(id: &str, label: &str, icon: &str, extra: &str) -> String {
    format!(
        "<button id=\"{id}\" className=\"aw-icon-button\" aria-label={label}{extra} onClick={{() => set{id}Count(p => p + 1)}}><span className={icon} aria-hidden=\"true\"></span></button>"
    )
}

/// TSX for a window with `episodes` fixed rows.
pub fn build(episodes: &[PlaylistItem]) -> String {
    let mut types = String::from(
        "context: string; title: string; work: string; status: string; statusClass: string; notice: string; noNotice: boolean; noSkipOffer: boolean; hasMedia: boolean; noMedia: boolean; hideStart: boolean; noBrowse: boolean; noBrowsePlugin: boolean; browseClass: string; browseHeading: string; browseStatus: string; browseStatusClass: string; noBrowseStatus: boolean; noBrowseMore: boolean; noBrowseLayout: boolean; noBrowseLists: boolean; noBrowseActions: boolean; noBrowseEmptyAction: boolean; noBrowseErrorAction: boolean; noBrowseSearch: boolean; searchClass: string; browseTab: string; browseSearchTab: string; browseLayoutTab: string; browseMoreTab: string; browseEmptyTab: string; browseErrorTab: string; chromeTab: string; skipTab: string; startOpenTab: string; startBrowseTab: string; transportTab: string; panelTab: string; menuTab: string; contextTab: string; ctxBrowseTab: string; ctxAutoNextClass: string; rowsClass: string; layoutIcon: string; layoutLabel: string; fullscreen: boolean; panelOpen: boolean; noWork: boolean; noMenu: boolean; noContextMenu: boolean; autoNext: boolean; contextMenuStyle: string; menuPanelLabel: string; subtitle1: string; subtitle2: string; noSubtitle: boolean; noSubtitle2: boolean; rootClass: string; stageClass: string; frameClass: string; transportClass: string; playIcon: string; playLabel: string; volumeIcon: string; maximizeIcon: string; maximizeLabel: string; fullscreenLabel: string; position: string; duration: string; seek: string; volume: string;",
    );
    let mut state = String::new();
    let mut rows = String::new();
    let mut browse_rows = String::new();
    for i in 0..BROWSE_ROWS {
        types.push_str(&format!(
            " brText{i}: string; noBr{i}: boolean; brTab{i}: string; hasBrThumb{i}: boolean; noBrThumb{i}: boolean;"
        ));
        state.push_str(&format!(
            "  const [br{i}Count, setbr{i}Count] = useState(0);\n"
        ));
        browse_rows.push_str(&format!(
            "<button id=\"br{i}\" className=\"aw-button aw-episode-row\" hidden={{props.noBr{i}}} tabIndex={{props.brTab{i}}} onClick={{() => setbr{i}Count(p => p + 1)}}><span className=\"kk-grid-thumb\" aria-hidden=\"true\"><video id=\"brThumb{i}\" className=\"kk-grid-thumb-img\" tabIndex=\"-1\" aria-hidden=\"true\" hidden={{props.noBrThumb{i}}}></video><span className=\"aw-icon aw-icon-cards\" hidden={{props.hasBrThumb{i}}}></span></span><span className=\"aw-episode-row-title\">{{props.brText{i}}}</span></button>\n"
        ));
    }
    for button in BUTTONS {
        state.push_str(&format!(
            "  const [{button}Count, set{button}Count] = useState(0);\n"
        ));
    }
    for (i, e) in episodes.iter().enumerate() {
        types.push_str(&format!(" cur{i}: boolean; aria{i}: string;"));
        state.push_str(&format!(
            "  const [ep{i}Count, setep{i}Count] = useState(0);\n"
        ));
        rows.push_str(&format!(
            "<button id=\"ep{i}\" role=\"radio\" className=\"aw-button aw-episode-row kk-pl-row\" tabIndex={{props.panelTab}} aria-checked={{props.aria{i}}} aria-current={{props.aria{i}}} onClick={{() => setep{i}Count(p => p + 1)}}><span className=\"kk-pl-mark\"><span className=\"aw-icon aw-icon-play\" aria-hidden=\"true\" hidden={{!props.cur{i}}}></span></span><span className=\"kk-pl-num\">{}</span><span className=\"aw-episode-row-title\">{}</span></button>\n",
            jsx_text(&e.number),
            jsx_text(&e.title)
        ));
    }
    types.push_str(&studio::prop_types());
    state.push_str(&studio::state_hooks());
    let studio_shell = studio::render_shell();
    let click = |id: &str| format!("onClick={{() => set{id}Count(p => p + 1)}}");
    let caption = |id: &str, label: &str, icon: &str, class: &str| {
        format!(
            "<button id=\"{id}\" className=\"{class}\" aria-label={label} tabIndex={{props.chromeTab}} {}><span className={icon} aria-hidden=\"true\"></span></button>",
            click(id)
        )
    };
    format!(
        r#"import {{ useState }} from "react";
type Props = {{ {types} }};
export function KinekinoPlayer(props: Props) {{
{state}  const [seekAt, setSeekAt] = useState("");
  const [volumeAt, setVolumeAt] = useState("");
  const [queryAt, setQueryAt] = useState("");
  return <div id="appShell"><div id="player" className={{props.rootClass}} aria-hidden={{props.studioOpen}}>
  <main className={{props.frameClass}}>
    <div className="aw-viewing-chrome" hidden={{props.fullscreen}}>
      <div className="aw-window-chrome" role="banner">
        <div className="aw-window-brand"><span className="aw-icon aw-icon-brand" aria-hidden="true"></span><span className="aw-product-name">{PRODUCT}</span><span id="context" className="aw-window-context" title={{props.context}}>{{props.context}}</span></div>
        <div className="aw-window-captions" aria-label="창 제어">
          {min}
          {max}
          {close}
        </div>
      </div>
    </div>
    <div className={{props.stageClass}}>
      <video id="video" className="aw-viewing-video" tabIndex="-1" aria-hidden="true" hidden={{props.noMedia}}></video>
      <p id="subtitle" className="kk-subtitle" aria-live="polite" hidden={{props.noSubtitle}}><span className="kk-subtitle-line">{{props.subtitle1}}</span><span className="kk-subtitle-line" hidden={{props.noSubtitle2}}>{{props.subtitle2}}</span></p>
      <p id="notice" className="kk-toast" role="status" hidden={{props.noNotice}}><span className="kk-toast-text">{{props.notice}}</span></p>
      <div id="skipOffer" className="kk-skip-offer" hidden={{props.noSkipOffer}}>
        <button id="skipSegment" className="aw-button" aria-label="건너뛰기" tabIndex={{props.skipTab}} {c_skip}><span className="aw-icon aw-icon-next" aria-hidden="true"></span>건너뛰기</button>
        <button id="clearSkip" className="aw-button aw-button-outline-accent" aria-label="구간 지우기" tabIndex={{props.skipTab}} {c_clear_skip}>구간 지우기</button>
      </div>
      <section id="start" className="aw-viewing-start" aria-label="시청 시작" hidden={{props.hideStart}}>
        <div className="aw-start-content">
          <span className="aw-start-mark" aria-hidden="true"></span>
          <h1 className="aw-start-title">{PRODUCT}</h1>
          <div className="aw-start-actions">
            <button id="open" className="aw-button aw-button-primary" tabIndex={{props.startOpenTab}} {c_open}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>파일 열기</button>
            <button id="browse" className="aw-button" hidden={{props.noBrowsePlugin}} tabIndex={{props.startBrowseTab}} {c_browse}><span className="aw-icon aw-icon-search" aria-hidden="true"></span>작품 탐색</button>
            <button id="openStudio" className="aw-button" tabIndex={{props.startOpenTab}} {c_open_studio}><span className="aw-icon aw-icon-segments" aria-hidden="true"></span>AI 제작</button>
          </div>
          <p className="aw-start-shortcut">Ctrl+O로 파일 열기</p>
          <p id="status" className={{props.statusClass}} role="status">{{props.status}}</p>
        </div>
      </section>
      <section id="browseView" className={{props.browseClass}} aria-label="작품 탐색" aria-hidden={{props.noBrowse}}>
        <div className="aw-catalog-browser kk-browse-panel">
          <div className="aw-episode-heading"><h2>{{props.browseHeading}}</h2><div className="kk-heading-actions">{browse_layout}{browse_back}</div></div>
          <div className={{props.searchClass}} role="search"><input id="browseQuery" className="aw-text-input" type="text" disabled={{props.noBrowseSearch}} tabIndex={{props.browseSearchTab}} aria-label="검색어" placeholder="검색어" value={{queryAt}} onChange={{event => setQueryAt(event.currentTarget.value)}}/><button id="browseSearch" className="aw-button" disabled={{props.noBrowseSearch}} tabIndex={{props.browseSearchTab}} {c_browse_search}><span className="aw-icon aw-icon-search" aria-hidden="true"></span>검색</button></div>
          <p id="browseStatus" className={{props.browseStatusClass}} role="status" hidden={{props.noBrowseStatus}}>{{props.browseStatus}}</p>
          <div id="browseActions" className="kk-browse-actions" hidden={{props.noBrowseActions}}>
            <button id="browseOpenFile" className="aw-button aw-button-primary" hidden={{props.noBrowseEmptyAction}} tabIndex={{props.browseEmptyTab}} {c_browse_open_file}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>파일 열기…</button>
            <button id="browseRetry" className="aw-button aw-button-outline-accent" hidden={{props.noBrowseErrorAction}} tabIndex={{props.browseErrorTab}} {c_browse_retry}><span className="aw-icon aw-icon-refresh" aria-hidden="true"></span>다시 시도</button>
            <button id="browseToSources" className="aw-button" hidden={{props.noBrowseErrorAction}} tabIndex={{props.browseErrorTab}} {c_browse_to_sources}><span className="aw-icon aw-icon-back" aria-hidden="true"></span>소스 목록으로</button>
          </div>
          <div id="browseLists" className="aw-catalog-lists" hidden={{props.noBrowseLists}}><div id="browseRows" className={{props.rowsClass}} role="list" aria-label="목록">
{browse_rows}          </div></div>
          <button id="browseMore" className="aw-button" hidden={{props.noBrowseMore}} tabIndex={{props.browseMoreTab}} {c_browse_more}>더 보기</button>
        </div>
      </section>
      <aside id="panel" className="aw-episode-panel kk-playlist" aria-label="회차 목록" hidden={{!(props.panelOpen && !props.fullscreen)}}>
        <div className="aw-catalog-browser">
          <div className="aw-episode-heading"><h2>회차 목록</h2>{panel_close}</div>
          <p id="panelWork" className="aw-episode-title" hidden={{props.noWork}}>{{props.work}}</p>
          <div className="aw-episode-body aw-catalog-lists"><div role="radiogroup" aria-label="회차">
{rows}{empty_row}          </div></div>
        </div>
      </aside>
    </div>
    <section id="transport" className={{props.transportClass}} aria-label="재생 제어">
      <div className="aw-seek-range"><input id="seek" className="aw-range-input" type="range" data-meari-range-parts="compact" min="0" max="1000" step="1" value={{props.seek}} aria-label="재생 위치" disabled={{props.noMedia || props.studioOpen}} tabIndex={{props.transportTab}} onChange={{event => setSeekAt(event.currentTarget.value)}}/></div>
      <div className="aw-transport-row">
        <div className="aw-transport-group">
          {prev}
          {play}
          {next}
          <span id="time" className="aw-time-label"><span className="kk-time-cur">{{props.position}}</span> / <span className="kk-time-dur">{{props.duration}}</span></span>
        </div>
        <div className="aw-transport-group">
          {mute}
          <div className="aw-volume-range"><input id="volume" className="aw-range-input" type="range" data-meari-range-parts="compact" min="0" max="100" step="1" value={{props.volume}} aria-label="음량" disabled={{props.studioOpen}} tabIndex={{props.transportTab}} onChange={{event => setVolumeAt(event.currentTarget.value)}}/></div>
          <span className="aw-divider"></span>
          {episodes}
          {fullscreen}
          {studio_entry}
          <div className="kk-more">
            {more}
            <div id="menu" className="kk-menu" role="menu" aria-label="더 보기" hidden={{props.noMenu}}>
              <button id="menuOpen" className="aw-button kk-menu-item" role="menuitem" tabIndex={{props.menuTab}} {c_menu_open}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>파일 열기…<span className="kk-menu-key">Ctrl+O</span></button>
              <button id="menuEpisodes" className="aw-button kk-menu-item" role="menuitem" tabIndex={{props.menuTab}} {c_menu_episodes}><span className="aw-icon aw-icon-episodes" aria-hidden="true"></span>{{props.menuPanelLabel}}</button>
              <button id="menuFullscreen" className="aw-button kk-menu-item" role="menuitem" tabIndex={{props.menuTab}} {c_menu_fullscreen}><span className="aw-icon aw-icon-fullscreen" aria-hidden="true"></span>{{props.fullscreenLabel}}<span className="kk-menu-key">F</span></button>
            </div>
          </div>
          <span className="aw-divider"></span>
          <span className="kk-engine-label" title="재생 엔진">네이티브</span>
        </div>
      </div>
    </section>
  </main>
  <div id="contextMenu" className="kk-menu kk-context-menu" role="menu" aria-label="메뉴" style={{props.contextMenuStyle}} hidden={{props.noContextMenu}}>
{context_items}  </div>
  </div>{studio_shell}</div>;
}}
"#,
        min = caption(
            "minimize",
            "\"최소화\"",
            "\"aw-icon aw-icon-minimize\"",
            "aw-caption"
        ),
        max = caption(
            "maximize",
            "{props.maximizeLabel}",
            "{props.maximizeIcon}",
            "aw-caption"
        ),
        close = caption(
            "close",
            "\"닫기\"",
            "\"aw-icon aw-icon-close\"",
            "aw-caption aw-caption-close"
        ),
        context_items = context_items(),
        c_open = click("open"),
        c_open_studio = click("openStudio"),
        c_menu_open = click("menuOpen"),
        c_menu_episodes = click("menuEpisodes"),
        c_menu_fullscreen = click("menuFullscreen"),
        c_browse = click("browse"),
        c_browse_more = click("browseMore"),
        c_browse_search = click("browseSearch"),
        c_browse_open_file = click("browseOpenFile"),
        c_browse_retry = click("browseRetry"),
        c_browse_to_sources = click("browseToSources"),
        c_skip = click("skipSegment"),
        c_clear_skip = click("clearSkip"),
        studio_shell = studio_shell,
        studio_entry = icon_button(
            "studioEntry",
            "\"AI 제작\"",
            "\"aw-icon aw-icon-segments\"",
            " tabIndex={props.transportTab}"
        ),
        browse_layout = icon_button(
            "browseLayout",
            "{props.layoutLabel}",
            "{props.layoutIcon}",
            " hidden={props.noBrowseLayout} tabIndex={props.browseLayoutTab}"
        ),
        browse_back = icon_button(
            "browseBack",
            "\"뒤로\"",
            "\"aw-icon aw-icon-close\"",
            " tabIndex={props.browseTab}"
        ),
        prev = icon_button(
            "previous",
            "\"이전 항목\"",
            "\"aw-icon aw-icon-previous\"",
            " disabled={props.noMedia} tabIndex={props.transportTab}"
        ),
        play = icon_button(
            "playPause",
            "{props.playLabel}",
            "{props.playIcon}",
            " disabled={props.noMedia} tabIndex={props.transportTab}"
        ),
        next = icon_button(
            "next",
            "\"다음 항목\"",
            "\"aw-icon aw-icon-next\"",
            " disabled={props.noMedia} tabIndex={props.transportTab}"
        ),
        mute = icon_button(
            "mute",
            "\"음소거\"",
            "{props.volumeIcon}",
            " tabIndex={props.transportTab}"
        ),
        episodes = icon_button(
            "episodes",
            "\"회차 목록\"",
            "\"aw-icon aw-icon-episodes\"",
            " tabIndex={props.transportTab}"
        ),
        fullscreen = icon_button(
            "fullscreen",
            "{props.fullscreenLabel}",
            "\"aw-icon aw-icon-fullscreen\"",
            " tabIndex={props.transportTab}"
        ),
        more = icon_button(
            "more",
            "\"더 보기\"",
            "\"aw-icon aw-icon-more\"",
            " tabIndex={props.transportTab}"
        ),
        panel_close = icon_button(
            "panelClose",
            "\"회차 목록 닫기\"",
            "\"aw-icon aw-icon-close\"",
            " tabIndex={props.panelTab}"
        ),
        empty_row = if episodes.is_empty() {
            "<p className=\"kk-pl-empty\">회차 정보가 없습니다</p>\n".to_owned()
        } else {
            String::new()
        },
    )
}

/// The right-click menu groups (ADR 20261105161614 / M2-3): headings, then flat items.
fn context_items() -> String {
    let item_with_tab = |id: &str, icon: &str, label: &str, key: &str, tab: &str, extra: &str| {
        format!(
            "    <button id=\"{id}\" className=\"aw-button kk-menu-item\" role=\"menuitem\" tabIndex={{{tab}}}{extra} onClick={{() => set{id}Count(p => p + 1)}}><span className={icon} aria-hidden=\"true\"></span>{label}<span className=\"kk-menu-key\">{key}</span></button>\n"
        )
    };
    let item = |id: &str, icon: &str, label: &str, key: &str, extra: &str| {
        item_with_tab(id, icon, label, key, "props.contextTab", extra)
    };
    let heading = |text: &str| format!("    <p className=\"kk-menu-heading\">{text}</p>\n");
    let media = " disabled={props.noMedia}";
    [
        heading("열기"),
        item(
            "ctxOpen",
            "\"aw-icon aw-icon-folder\"",
            "파일 열기…",
            "Ctrl+O",
            "",
        ),
        item_with_tab(
            "ctxBrowse",
            "\"aw-icon aw-icon-search\"",
            "작품 탐색",
            "",
            "props.ctxBrowseTab",
            " hidden={props.noBrowsePlugin}",
        ),
        heading("재생"),
        item(
            "ctxPlayPause",
            "{props.playIcon}",
            "{props.playLabel}",
            "Space",
            media,
        ),
        item(
            "ctxPrevious",
            "\"aw-icon aw-icon-previous\"",
            "이전 항목",
            "PageUp",
            media,
        ),
        item(
            "ctxNext",
            "\"aw-icon aw-icon-next\"",
            "다음 항목",
            "PageDown",
            media,
        ),
        "    <button id=\"ctxAutoNext\" className={props.ctxAutoNextClass} role=\"menuitem\" tabIndex={props.contextTab} aria-checked={props.autoNext} onClick={() => setctxAutoNextCount(p => p + 1)}><span className=\"aw-icon aw-icon-refresh\" aria-hidden=\"true\"></span>자동 다음화<span className=\"kk-menu-key\"></span></button>\n".to_owned(),
        item(
            "ctxSpeedDown",
            "\"aw-icon aw-icon-minus\"",
            "속도 느리게",
            "X",
            media,
        ),
        item(
            "ctxSpeedUp",
            "\"aw-icon aw-icon-plus\"",
            "속도 빠르게",
            "C",
            media,
        ),
        item(
            "ctxSpeedReset",
            "\"aw-icon aw-icon-refresh\"",
            "속도 1.0×",
            "Z",
            media,
        ),
        item(
            "ctxSeekBack5",
            "\"aw-icon aw-icon-back\"",
            "5초 뒤로",
            "←",
            media,
        ),
        item(
            "ctxSeekFwd5",
            "\"aw-icon aw-icon-forward\"",
            "5초 앞으로",
            "→",
            media,
        ),
        item(
            "ctxSeekBack30",
            "\"aw-icon aw-icon-back\"",
            "30초 뒤로",
            "Ctrl+←",
            media,
        ),
        item(
            "ctxSeekFwd30",
            "\"aw-icon aw-icon-forward\"",
            "30초 앞으로",
            "Ctrl+→",
            media,
        ),
        heading("구간"),
        item(
            "ctxMarkSkipStart",
            "\"aw-icon aw-icon-clip\"",
            "구간 시작",
            "Ctrl+[",
            media,
        ),
        item(
            "ctxMarkSkipEnd",
            "\"aw-icon aw-icon-segments\"",
            "구간 끝",
            "Ctrl+]",
            media,
        ),
        item(
            "ctxSkipSegment",
            "\"aw-icon aw-icon-forward\"",
            "건너뛰기",
            "S",
            media,
        ),
        item(
            "ctxClearSkip",
            "\"aw-icon aw-icon-eraser\"",
            "구간 지우기",
            "Ctrl+\\",
            media,
        ),
        heading("자막"),
        item(
            "ctxSubtitle",
            "\"aw-icon aw-icon-subtitles\"",
            "자막 바꾸기",
            "Alt+L",
            media,
        ),
        heading("오디오"),
        item(
            "ctxAudio",
            "\"aw-icon aw-icon-track-audio\"",
            "오디오 바꾸기",
            "Alt+A",
            media,
        ),
        item(
            "ctxVolumeUp",
            "\"aw-icon aw-icon-volume\"",
            "음량 올리기",
            "↑",
            "",
        ),
        item(
            "ctxVolumeDown",
            "\"aw-icon aw-icon-minus\"",
            "음량 내리기",
            "↓",
            "",
        ),
        item(
            "ctxMute",
            "\"aw-icon aw-icon-volume-zero\"",
            "음소거",
            "M",
            "",
        ),
        heading("화면"),
        item(
            "ctxFullscreen",
            "\"aw-icon aw-icon-fullscreen\"",
            "{props.fullscreenLabel}",
            "F",
            "",
        ),
    ]
    .concat()
}
