//! Shared product tokens/components and viewing layout plus the derived player layout,
//! delivered through the settings window's asset path (pinned Noto, declared icons).
use kinekino_settings_ui::{Styles, prepare_with};

const STYLES: [(&str, &str); 8] = [
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/tokens.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/tokens.css"),
    ),
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/components.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/components.css"),
    ),
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/viewing.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/viewing.css"),
    ),
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/studio.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/studio.css"),
    ),
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/subtitles.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/subtitles.css"),
    ),
    (
        "crates/kinekino-player/src/presentation/web_ui/styles/shorts.css",
        include_str!("../../kinekino-player/src/presentation/web_ui/styles/shorts.css"),
    ),
    (
        "crates/kinekino-player-ui/src/player.css",
        include_str!("player.css"),
    ),
    (
        "crates/kinekino-player-ui/src/studio_views.css",
        include_str!("studio_views.css"),
    ),
];

macro_rules! asset {
    ($path:literal) => {
        (
            $path,
            include_bytes!(concat!("../../../", $path)).as_slice(),
        )
    };
}
/// Every icon the stylesheets name must be declared, used here or not.
const ICONS: [(&str, &[u8]); 67] = [
    asset!("assets/design/icons/brand.svg"),
    asset!("assets/design/window/minimize.svg"),
    asset!("assets/design/window/maximize.svg"),
    asset!("assets/design/window/restore.svg"),
    asset!("assets/design/window/close.svg"),
    asset!("assets/design/icons/folder.svg"),
    asset!("assets/design/icons/search.svg"),
    asset!("assets/design/icons/previous.svg"),
    asset!("assets/design/icons/play.svg"),
    asset!("assets/design/icons/pause.svg"),
    asset!("assets/design/icons/next.svg"),
    asset!("assets/design/icons/volume.svg"),
    asset!("assets/design/icons/volume-zero.svg"),
    asset!("assets/design/icons/list.svg"),
    asset!("assets/design/icons/cards.svg"),
    asset!("assets/design/icons/fullscreen.svg"),
    asset!("assets/design/icons/more-vertical.svg"),
    asset!("assets/design/icons/subtitles.svg"),
    asset!("assets/design/icons/start-mark.svg"),
    asset!("assets/design/icons/logo.svg"),
    asset!("assets/design/icons/mascot-idle.png"),
    asset!("assets/design/icons/mascot-loading.png"),
    asset!("assets/design/icons/mascot-error.png"),
    asset!("assets/design/icons/minus.svg"),
    asset!("assets/design/icons/plus.svg"),
    asset!("assets/design/icons/back.svg"),
    asset!("assets/design/icons/forward.svg"),
    asset!("assets/design/icons/refresh.svg"),
    asset!("assets/design/icons/clip.svg"),
    asset!("assets/design/icons/segments.svg"),
    asset!("assets/design/icons/eraser.svg"),
    asset!("assets/design/icons/track-audio.svg"),
    asset!("assets/design/icons/info.svg"),
    asset!("assets/design/icons/subject.svg"),
    asset!("assets/design/icons/image.svg"),
    asset!("assets/design/icons/layers.svg"),
    asset!("assets/design/icons/cube.svg"),
    asset!("assets/design/icons/model.svg"),
    asset!("assets/design/icons/export.svg"),
    asset!("assets/design/icons/warning.svg"),
    asset!("assets/design/icons/delete.svg"),
    asset!("assets/design/icons/chevron-down.svg"),
    asset!("assets/design/icons/file-output.svg"),
    asset!("assets/design/icons/source-link.svg"),
    asset!("assets/design/icons/undo.svg"),
    asset!("assets/design/icons/eye.svg"),
    asset!("assets/design/icons/merge.svg"),
    asset!("assets/design/icons/redo.svg"),
    asset!("assets/design/icons/microphone.svg"),
    asset!("assets/design/icons/scan-text.svg"),
    asset!("assets/design/icons/text-document.svg"),
    asset!("assets/design/icons/copy.svg"),
    asset!("assets/design/icons/lock.svg"),
    asset!("assets/design/icons/track-video.svg"),
    asset!("assets/design/icons/track-subtitle.svg"),
    asset!("assets/design/icons/selection-pointer.svg"),
    asset!("assets/design/icons/brush-add.svg"),
    asset!("assets/design/icons/mask-exclude.svg"),
    asset!("assets/design/icons/hand.svg"),
    asset!("assets/design/icons/zoom-in.svg"),
    asset!("assets/design/icons/eye-off.svg"),
    asset!("assets/design/icons/unlock.svg"),
    asset!("assets/design/icons/move-view.svg"),
    asset!("assets/design/icons/file-image.svg"),
    asset!("assets/design/icons/file-mask.svg"),
    asset!("assets/design/icons/file-depth.svg"),
    asset!("assets/design/icons/file-json.svg"),
];

pub fn prepare() -> Result<Styles, String> {
    prepare_with(&STYLES, &ICONS)
}

/// The player styles plus a mockup's extra stylesheets and icons.
pub fn prepare_extra(styles: &[(&str, &str)], icons: &[(&str, &[u8])]) -> Result<Styles, String> {
    let all: Vec<(&str, &str)> = STYLES
        .iter()
        .copied()
        .chain(styles.iter().copied())
        .collect();
    let mut set: Vec<(&str, &[u8])> = ICONS.to_vec();
    for icon in icons {
        if !set.iter().any(|(p, _)| p == &icon.0) {
            set.push(*icon);
        }
    }
    prepare_with(&all, &set)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_stylesheets_define_subtitles_icon_and_single_line_start_hint() {
        let combined: String = STYLES.iter().map(|(_, css)| *css).collect();
        assert!(
            combined.contains(".aw-icon-subtitles"),
            "missing .aw-icon-subtitles"
        );
        assert!(
            combined.contains("subtitles.svg"),
            "missing subtitles.svg asset reference"
        );
        assert!(
            combined.contains(".aw-start-shortcut") && combined.contains("white-space: nowrap"),
            "start shortcut hint must stay on one centered line"
        );
        assert!(
            ICONS
                .iter()
                .any(|(path, _)| *path == "assets/design/icons/subtitles.svg"),
            "subtitles.svg must be embedded in player ICONS"
        );
    }
}
