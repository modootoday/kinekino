//! PR 1 shared design-token, focus-parity, asset-path, and viewing-layout regression checks.
use kinekino_player_ui::{Session, View, meari_props};
use meari_native::{application::Renderer, domain::Viewport};
use std::{collections::BTreeSet, path::Path};

const TOKENS_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/tokens.css");
const COMPONENTS_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/components.css");
const VIEWING_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/viewing.css");
const STUDIO_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/studio.css");
const OBJECTS_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/objects.css");
const SEGMENTS_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/segments.css");
const SHORTS_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/shorts.css");
const SUBTITLES_CSS: &str =
    include_str!("../../kinekino-player/src/presentation/web_ui/styles/subtitles.css");
const PLAYER_CSS: &str = include_str!("../src/player.css");
const STUDIO_VIEWS_CSS: &str = include_str!("../src/studio_views.css");
const SETTINGS_CSS: &str = include_str!("../../kinekino-settings-ui/src/settings.css");

fn defined_aw_tokens(css: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = css;
    while let Some(idx) = rest.find("--aw-") {
        let after = &rest[idx..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let tail = &after[name.len()..];
        if tail.trim_start().starts_with(':') {
            out.insert(name);
        }
        rest = &after[5..];
    }
    out
}

fn referenced_aw_tokens(css: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = css;
    while let Some(idx) = rest.find("var(--aw-") {
        let after = &rest[idx + 4..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if !name.is_empty() {
            out.insert(name.clone());
        }
        rest = &after[name.len()..];
    }
    out
}

fn extract_urls(css: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = css;
    while let Some(idx) = rest.find("url(") {
        let after = &rest[idx + 4..];
        let Some(end) = after.find(')') else {
            break;
        };
        let raw = after[..end].trim().trim_matches('"').trim_matches('\'');
        if !raw.is_empty() {
            urls.push(raw.to_owned());
        }
        rest = &after[end + 1..];
    }
    urls
}

#[test]
fn all_stylesheets_reference_only_defined_aw_tokens() {
    let root_tokens = defined_aw_tokens(TOKENS_CSS);
    let sheets = [
        ("components.css", COMPONENTS_CSS),
        ("viewing.css", VIEWING_CSS),
        ("studio.css", STUDIO_CSS),
        ("objects.css", OBJECTS_CSS),
        ("segments.css", SEGMENTS_CSS),
        ("shorts.css", SHORTS_CSS),
        ("subtitles.css", SUBTITLES_CSS),
        ("player.css", PLAYER_CSS),
        ("studio_views.css", STUDIO_VIEWS_CSS),
        ("settings.css", SETTINGS_CSS),
    ];
    for (name, css) in sheets {
        let local_tokens = defined_aw_tokens(css);
        for token in referenced_aw_tokens(css) {
            assert!(
                root_tokens.contains(&token) || local_tokens.contains(&token),
                "{name} references undefined token {token}"
            );
        }
    }
}

#[test]
fn components_styles_both_button_focus_and_input_focus_with_focus_token() {
    for selector_target in ["button:focus", "input:focus"] {
        let rule = COMPONENTS_CSS
            .lines()
            .find(|line| {
                line.split('{')
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .any(|s| s.trim() == selector_target)
            })
            .unwrap_or_else(|| {
                panic!("components.css must style {selector_target} (Meari has no :focus-visible)")
            });
        assert!(
            rule.contains("outline: var(--aw-border-focus) solid var(--aw-focus)"),
            "{selector_target} must use --aw-focus: {rule}"
        );
    }
}

#[test]
fn tokens_preserve_transport_height_and_define_wcag_aa_tokens() {
    assert!(
        TOKENS_CSS.contains("--aw-transport-height: 56px;"),
        "must preserve --aw-transport-height: 56px;"
    );
    assert!(
        TOKENS_CSS.contains("--aw-surface-chrome: #191b1f;"),
        "must preserve --aw-surface-chrome: #191b1f; for native product pixel checks"
    );
    for expected in [
        "--aw-text-secondary: #c2c8d4;",
        "--aw-text-muted: #949ba8;",
        "--aw-text-disabled: #7b8290;",
        "--aw-border-control: #6b7280;",
        "--aw-border-subtle: #2d323b;",
        "--aw-surface-elevated: #262a33;",
        "--aw-surface-overlay:",
        "--aw-surface-field: #171a20;",
        "--aw-surface-input: #111318;",
        "--aw-surface-hover: #2f343f;",
        "--aw-surface-selected: #282d38;",
        "--aw-surface-pressed: #3b3324;",
        "--aw-on-accent: #16181c;",
        "--aw-accent-hover: #f0c970;",
        "--aw-accent-pressed: #c99d3e;",
        "--aw-accent-subtle: #29251d;",
        "--aw-danger-surface: #2b191c;",
        "--aw-danger-border: #c45258;",
        "--aw-danger-text: #ff9b9e;",
        "--aw-warning-border: #9b742c;",
        "--aw-info-border: #4778b8;",
        "--aw-toast-offset: 112px;",
        "--aw-check-size: 18px;",
        "--aw-check-mark: 10px;",
        "--aw-check-glyph-offset: 1px;",
        "--aw-browse-max-width: 680px;",
        "--aw-menu-min-width: 220px;",
        "--aw-context-width: 280px;",
        "--aw-context-item-height: 26px;",
        "--aw-context-icon: 14px;",
        "--aw-playlist-header: 42px;",
        "--aw-playlist-work: 46px;",
        "--aw-playlist-row: 45px;",
        "--aw-playlist-mark: 31px;",
        "--aw-playlist-num: 38px;",
        "--aw-mascot-size: 64px;",
        "--aw-mascot-offset: 76px;",
        "--aw-checkbox: 18px;",
        "--aw-row-settings: 44px;",
        "--aw-space-5: 20px;",
        "--aw-space-6: 24px;",
        "--aw-font-label: 12px;",
        "--aw-font-title: 14px;",
        "--aw-font-panel-heading: 15px;",
        "--aw-shadow-panel:",
        "--aw-shadow-popup:",
        "--aw-seek-height: 4px;",
        "--aw-seek-thumb: 12px;",
    ] {
        assert!(
            TOKENS_CSS.contains(expected),
            "tokens.css missing expected token declaration: {expected}"
        );
    }
}

#[test]
fn stylesheet_asset_urls_resolve_to_existing_design_files() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sheets = [
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "components.css",
            COMPONENTS_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "viewing.css",
            VIEWING_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "studio.css",
            STUDIO_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "objects.css",
            OBJECTS_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "segments.css",
            SEGMENTS_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "shorts.css",
            SHORTS_CSS,
        ),
        (
            manifest_dir.join("../kinekino-player/src/presentation/web_ui/styles"),
            "subtitles.css",
            SUBTITLES_CSS,
        ),
        (manifest_dir.join("src"), "player.css", PLAYER_CSS),
        (
            manifest_dir.join("src"),
            "studio_views.css",
            STUDIO_VIEWS_CSS,
        ),
        (
            manifest_dir.join("../kinekino-settings-ui/src"),
            "settings.css",
            SETTINGS_CSS,
        ),
    ];
    for (base_dir, name, css) in sheets {
        for url in extract_urls(css) {
            let resolved = base_dir.join(&url);
            assert!(
                resolved.is_file(),
                "{name} references missing asset {url} (resolved: {})",
                resolved.display()
            );
            assert!(
                url.contains("assets/design/"),
                "{name} asset url must stay under assets/design/: {url}"
            );
        }
    }
}

#[test]
fn viewing_css_bounds_start_content_and_status_width_to_prevent_vertical_wrap() {
    let start_rule = VIEWING_CSS
        .lines()
        .find(|l| l.starts_with(".aw-start-content {"))
        .expect(".aw-start-content rule in viewing.css");
    assert!(
        start_rule.contains("width: 100%")
            && start_rule.contains("max-width: var(--aw-browse-max-width)"),
        ".aw-start-content must bound width cleanly: {start_rule}"
    );
    let status_rule = VIEWING_CSS
        .lines()
        .find(|l| l.starts_with(".aw-connection-status {"))
        .expect(".aw-connection-status rule in viewing.css");
    assert!(
        status_rule.contains("width: 100%"),
        ".aw-connection-status must set width: 100%: {status_rule}"
    );

    let view = View {
        opening: true,
        status: "여는 중…".into(),
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    let viewport = Viewport {
        width: 960,
        height: 540,
        dark: true,
    };
    doc.viewport = viewport.clone();
    doc.update_module_props(meari_props(&view)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    let base = &*doc.renderer.document;
    let id = base.query_selector("#status").unwrap().unwrap();
    let layout = *base.get_node(id).unwrap().final_layout();
    assert!(
        layout.size.width >= 200.0 && layout.size.height <= 110.0,
        "#status wrapped vertically on opening screen: {}x{}",
        layout.size.width,
        layout.size.height
    );
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn player_css_has_no_banned_hex_or_hardcoded_skip_offset_and_defines_context_icons() {
    let live = strip_css_comments(PLAYER_CSS);
    for banned in ["#383b42", "#1b1e22", "#2f2a23", "#34363a", "48px"] {
        assert!(
            !live.contains(banned),
            "player.css must not contain hardcoded/banned value {banned}"
        );
    }
    for icon in [
        "minus",
        "plus",
        "back",
        "forward",
        "refresh",
        "clip",
        "segments",
        "eraser",
        "track-audio",
    ] {
        assert!(
            PLAYER_CSS.contains(&format!(".aw-icon-{icon}")),
            "player.css missing .aw-icon-{icon}"
        );
    }
}

fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some((r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn token_hex_map(css: &str) -> std::collections::BTreeMap<String, (u8, u8, u8)> {
    let mut map = std::collections::BTreeMap::new();
    let mut rest = css;
    while let Some(idx) = rest.find("--aw-") {
        let after = &rest[idx..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let tail = &after[name.len()..];
        if let Some(colon) = tail.strip_prefix(':') {
            let val = colon.split(';').next().unwrap_or("").trim();
            if let Some(rgb) = parse_hex_color(val) {
                map.insert(name.clone(), rgb);
            }
        }
        rest = &after[5..];
    }
    map
}

fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let chan = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b)
}

fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn has_raw_hex(css: &str) -> Option<String> {
    let live = strip_css_comments(css);
    for (idx, _) in live.match_indices('#') {
        let hex: String = live[idx + 1..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if !hex.is_empty() {
            return Some(format!("#{hex}"));
        }
    }
    None
}

#[test]
fn studio_css_uses_only_aw_tokens_fixes_filter_border_and_preserves_primary_contrast() {
    assert_eq!(
        has_raw_hex(STUDIO_CSS),
        None,
        "studio.css must use ONLY --aw-* tokens (zero raw hex)"
    );
    assert_eq!(
        has_raw_hex(STUDIO_VIEWS_CSS),
        None,
        "studio_views.css must use ONLY --aw-* tokens (zero raw hex)"
    );
    let filter_rule = STUDIO_CSS
        .lines()
        .find(|line| line.trim_start().starts_with(".aw-filter {"))
        .expect(".aw-filter rule in studio.css");
    assert!(
        filter_rule.contains("var(--aw-border-control)")
            && !filter_rule.contains("var(--aw-border)"),
        ".aw-filter must use --aw-border-control (>=3.0:1), got: {filter_rule}"
    );
    assert!(
        !STUDIO_CSS.contains(".aw-button-primary { background: var(--aw-accent); border-color: var(--aw-accent); color: var(--aw-surface-chrome); }"),
        "studio.css must not override .aw-button-primary color with --aw-surface-chrome; let components.css use --aw-on-accent"
    );
    let studio_item_rule = STUDIO_VIEWS_CSS
        .lines()
        .find(|line| line.trim_start().starts_with(".kk-studio-item {"))
        .expect(".kk-studio-item rule in studio_views.css");
    assert!(
        studio_item_rule.contains("solid var(--aw-border-control)")
            && !studio_item_rule.contains("solid var(--aw-border)"),
        ".kk-studio-item must use --aw-border-control (>=3.0:1), got: {studio_item_rule}"
    );
    let tool_btn_rule = STUDIO_VIEWS_CSS
        .lines()
        .find(|line| line.trim_start().starts_with(".kk-tool-btn {"))
        .expect(".kk-tool-btn rule in studio_views.css");
    assert!(
        tool_btn_rule.contains("solid var(--aw-border-control)"),
        ".kk-tool-btn must use --aw-border-control (>=3.0:1), got: {tool_btn_rule}"
    );
    for expected in [
        ".kk-checkerboard",
        ".kk-hole-hatch",
        ".kk-depth-ramp",
        ".kk-tool-rail",
    ] {
        assert!(
            STUDIO_VIEWS_CSS.contains(expected),
            "studio_views.css missing PR 2-4 class {expected}"
        );
    }
    for expected in [
        ".aw-notice-warning",
        ".aw-notice-danger",
        ".aw-badge",
        ".aw-two-col",
    ] {
        assert!(
            STUDIO_CSS.contains(expected),
            "studio.css missing required class {expected}"
        );
    }
}

#[test]
fn studio_and_token_color_pairs_pass_wcag_2_1_aa() {
    let tokens = token_hex_map(TOKENS_CSS);
    let text_pairs = [
        ("--aw-text", "--aw-surface-chrome"),
        ("--aw-text", "--aw-surface-panel"),
        ("--aw-text", "--aw-surface-field"),
        ("--aw-text-secondary", "--aw-surface-chrome"),
        ("--aw-text-secondary", "--aw-surface-panel"),
        ("--aw-text-secondary", "--aw-surface-selected"),
        ("--aw-text-muted", "--aw-surface-chrome"),
        ("--aw-text-muted", "--aw-surface-panel"),
        ("--aw-accent", "--aw-surface-chrome"),
        ("--aw-accent", "--aw-surface-panel"),
        ("--aw-accent", "--aw-warning-surface"),
        ("--aw-on-accent", "--aw-accent"),
        ("--aw-info-text", "--aw-info-surface"),
        ("--aw-danger-text", "--aw-danger-surface"),
    ];
    for (fg, bg) in text_pairs {
        let ratio = contrast_ratio(tokens[fg], tokens[bg]);
        assert!(
            ratio >= 4.5,
            "WCAG AA text contrast failed for {fg} on {bg}: {ratio:.2}:1 (<4.5:1)"
        );
    }
    let ui_pairs = [
        ("--aw-border-control", "--aw-surface-field"),
        ("--aw-border-control", "--aw-surface-panel"),
        ("--aw-border-control", "--aw-surface-chrome"),
        ("--aw-focus", "--aw-surface-panel"),
        ("--aw-danger-border", "--aw-danger-surface"),
        ("--aw-warning-border", "--aw-warning-surface"),
        ("--aw-info-border", "--aw-info-surface"),
    ];
    for (fg, bg) in ui_pairs {
        let ratio = contrast_ratio(tokens[fg], tokens[bg]);
        assert!(
            ratio >= 3.0,
            "WCAG AA UI contrast failed for {fg} on {bg}: {ratio:.2}:1 (<3.0:1)"
        );
    }
}

#[test]
fn player_styles_embed_studio_css_views_css_and_icons() {
    let styles = kinekino_player_ui::prepare_styles().expect("styles::prepare()");
    assert!(
        styles.css.contains(".aw-studio-shell"),
        "prepared CSS must embed studio.css"
    );
    assert!(
        styles.css.contains(".kk-studio-root"),
        "prepared CSS must embed studio_views.css"
    );
    for icon in [
        "assets/design/icons/model.svg",
        "assets/design/icons/export.svg",
        "assets/design/icons/info.svg",
        "assets/design/icons/warning.svg",
        "assets/design/icons/subject.svg",
        "assets/design/icons/layers.svg",
        "assets/design/icons/cube.svg",
        "assets/design/icons/image.svg",
        "assets/design/icons/delete.svg",
        "assets/design/icons/chevron-down.svg",
        "assets/design/icons/file-output.svg",
        "assets/design/icons/source-link.svg",
        "assets/design/icons/selection-pointer.svg",
        "assets/design/icons/brush-add.svg",
        "assets/design/icons/mask-exclude.svg",
        "assets/design/icons/hand.svg",
        "assets/design/icons/zoom-in.svg",
        "assets/design/icons/eye-off.svg",
        "assets/design/icons/unlock.svg",
        "assets/design/icons/move-view.svg",
        "assets/design/icons/file-image.svg",
        "assets/design/icons/file-mask.svg",
        "assets/design/icons/file-depth.svg",
        "assets/design/icons/file-json.svg",
    ] {
        assert!(
            styles
                .assets
                .manifest()
                .files
                .keys()
                .any(|p| p.as_str() == icon),
            "styles::prepare() missing embedded studio icon {icon}"
        );
    }
}
