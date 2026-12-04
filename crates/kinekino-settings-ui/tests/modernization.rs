//! PR 3 Settings UI/UX modernization tests (test-first): section grouping, custom dark
//! checkbox, active choice pills, per-row validation highlight, and multi-viewport layout.
use blitz_dom::local_name;
use kinekino_settings_ui::Session;
use meari_native::{application::Renderer, domain::Viewport, domain::widgets::Action};
use serde_json::{Value, json};

fn sample_page(dialog: Value) -> Value {
    json!({
        "fields": [
            {"key": "inference.mode", "label": "추론 모드", "kind": "choice", "value": "cloud", "default": "cloud", "options": ["cloud", "local_first", "local_only"]},
            {"key": "inference.models.asr", "label": "음성 인식 모델", "kind": "text", "value": "whisper", "default": "whisper"},
            {"key": "inference.budget.confirm_ratio", "label": "확인 비율", "kind": "number", "value": 0.8, "default": 0.8},
            {"key": "inference.local_packs", "label": "로컬 팩", "kind": "list", "value": ["a"], "default": []},
            {"key": "inference.network.max_retries", "label": "재시도", "kind": "integer", "value": 2, "default": 2},
            {"key": "inference.token", "label": "토큰", "kind": "secret", "registered": false},
            {"key": "mcp.enabled", "label": "MCP", "kind": "toggle", "value": false, "default": false},
            {"key": "custom.experimental", "label": "기타 항목", "kind": "toggle", "value": true, "default": false}
        ],
        "errors": [],
        "ledger": {"total_usd": 1.5, "month_usd": 0.25},
        "month": "2026-10",
        "limit_dialog": dialog
    })
}

fn full_page(dialog: Value) -> Value {
    json!({
        "fields": [
            {"key": "inference.mode", "label": "추론 모드", "kind": "choice", "value": "cloud", "default": "cloud", "options": ["cloud", "local_first", "local_only"]},
            {"key": "inference.models.asr", "label": "음성 인식 모델", "kind": "text", "value": "whisper", "default": "whisper"},
            {"key": "inference.models.ocr", "label": "OCR 모델", "kind": "text", "value": "paddle", "default": "paddle"},
            {"key": "inference.models.segment", "label": "구간 분할 모델", "kind": "text", "value": "seg", "default": "seg"},
            {"key": "inference.models.translate", "label": "번역 모델", "kind": "text", "value": "tr", "default": "tr"},
            {"key": "inference.models.summarize", "label": "요약 모델", "kind": "text", "value": "sum", "default": "sum"},
            {"key": "inference.budget.total_usd", "label": "총 한도(USD)", "kind": "number", "value": 20.0, "default": 20.0},
            {"key": "inference.budget.per_call_usd", "label": "호출당 한도(USD)", "kind": "number", "value": 2.0, "default": 2.0},
            {"key": "inference.budget.monthly_usd", "label": "월 한도(USD)", "kind": "number", "value": 10.0, "default": 10.0},
            {"key": "inference.budget.confirm_ratio", "label": "확인 비율", "kind": "number", "value": 0.8, "default": 0.8},
            {"key": "inference.consent.scope", "label": "업로드 동의 범위", "kind": "choice", "value": "task", "default": "task", "options": ["task", "project", "always"]},
            {"key": "inference.local_packs", "label": "로컬 팩", "kind": "list", "value": [], "default": []},
            {"key": "inference.network.connect_timeout_s", "label": "연결 제한(초)", "kind": "integer", "value": 5, "default": 5},
            {"key": "inference.network.total_timeout_s", "label": "전체 제한(초)", "kind": "integer", "value": 30, "default": 30},
            {"key": "inference.network.max_retries", "label": "재시도 횟수", "kind": "integer", "value": 2, "default": 2},
            {"key": "inference.diarization.mode", "label": "화자 분리", "kind": "choice", "value": "off", "default": "off", "options": ["off", "local"]},
            {"key": "inference.token", "label": "Hugging Face 토큰", "kind": "secret", "registered": false},
            {"key": "mcp.enabled", "label": "MCP 서버 사용", "kind": "toggle", "value": false, "default": false},
            {"key": "mcp.allowed_tools", "label": "MCP 허용 도구", "kind": "choice", "value": "read_only", "default": "read_only", "options": ["read_only", "all"]},
            {"key": "mcp.confirm_destructive", "label": "쓰기 도구 확인", "kind": "toggle", "value": true, "default": true}
        ],
        "errors": [],
        "ledger": {"total_usd": 1.5, "month_usd": 0.25},
        "month": "2026-10",
        "limit_dialog": dialog
    })
}

fn id_path(doc: &meari_native::infrastructure::document::InteractiveDocument, id: &str) -> String {
    doc.elements()
        .iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("missing element #{id}"))
        .path
        .clone()
}

fn has_class(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    id: &str,
    class: &str,
) -> bool {
    doc.elements()
        .iter()
        .find(|e| e.id == id)
        .and_then(|e| e.attributes.get("class"))
        .is_some_and(|c| c.split_whitespace().any(|t| t == class))
}

#[test]
fn settings_renders_section_groups_and_preserves_field_ids() {
    let (_, doc) = Session::mount(sample_page(Value::Null)).unwrap();
    let base = &*doc.renderer.document;
    let titles: Vec<String> = base
        .query_selector_all(".aw-settings-section-title")
        .unwrap()
        .into_iter()
        .filter_map(|nid| base.get_node(nid))
        .map(|n| n.text_content())
        .collect();
    assert_eq!(
        titles,
        vec![
            "추론 및 모델",
            "비용 한도 및 동의",
            "네트워크 및 자격 증명",
            "MCP 서버",
            "기타",
        ]
    );
    for id in [
        "field-0-0",
        "field-1",
        "field-2",
        "field-5",
        "field-6",
        "field-7",
    ] {
        assert!(
            base.get_element_by_id(id).is_some(),
            "missing preserved field id #{id}"
        );
    }
}

fn set_doc_viewport(
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
    width: u32,
    height: u32,
) -> Viewport {
    let mut blitz_vp = doc.renderer.document.viewport().clone();
    blitz_vp.window_size = (width, height);
    doc.renderer.document.set_viewport(blitz_vp);
    let vp = Viewport {
        width,
        height,
        dark: true,
    };
    doc.viewport = vp.clone();
    vp
}

#[test]
fn toggle_renders_as_accessible_dark_checkbox_and_flips_on_activate() {
    let (session, mut doc) = Session::mount(sample_page(Value::Null)).unwrap();
    let viewport = set_doc_viewport(&mut doc, 760, 1080);
    let before = doc.renderer.rasterize(&viewport).unwrap();

    let el = doc
        .elements()
        .iter()
        .find(|e| e.id == "field-6")
        .expect("field-6")
        .clone();
    assert_eq!(
        el.attributes.get("role").map(String::as_str),
        Some("checkbox")
    );
    assert_eq!(
        el.attributes.get("aria-checked").map(String::as_str),
        Some("false")
    );
    assert!(has_class(&doc, "field-6", "aw-settings-checkbox"));

    let path = id_path(&doc, "field-6");
    doc.dispatch(Action::Activate { path }).unwrap();
    let after = doc.renderer.rasterize(&viewport).unwrap();

    let el_after = doc
        .elements()
        .iter()
        .find(|e| e.id == "field-6")
        .expect("field-6 after");
    assert_eq!(
        el_after.attributes.get("aria-checked").map(String::as_str),
        Some("true")
    );
    let text = {
        let base = &*doc.renderer.document;
        let nid = base.get_element_by_id("field-6").unwrap();
        base.get_node(nid).unwrap().text_content()
    };
    assert!(text.contains('✓'), "expected checkmark in toggle: {text:?}");
    assert_ne!(
        before, after,
        "toggling checkbox must change rendered pixels"
    );
    assert_eq!(session.edits(&doc).unwrap()["mcp.enabled"], json!(true));

    session.reset(&mut doc).unwrap();
    let el_reset = doc
        .elements()
        .iter()
        .find(|e| e.id == "field-6")
        .expect("field-6 reset");
    assert_eq!(
        el_reset.attributes.get("aria-checked").map(String::as_str),
        Some("false")
    );
    assert!(session.edits(&doc).unwrap().is_empty());
}

#[test]
fn choice_buttons_reflect_active_class_and_aria_pressed() {
    let (mut session, mut doc) = Session::mount(sample_page(Value::Null)).unwrap();
    assert!(has_class(&doc, "field-0-0", "aw-choice-active"));
    assert!(!has_class(&doc, "field-0-1", "aw-choice-active"));
    assert!(!has_class(&doc, "field-0-2", "aw-choice-active"));

    let pressed = |d: &meari_native::infrastructure::document::InteractiveDocument, id: &str| {
        d.elements()
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.attributes.get("aria-pressed"))
            .cloned()
    };
    assert_eq!(pressed(&doc, "field-0-0").as_deref(), Some("true"));
    assert_eq!(pressed(&doc, "field-0-2").as_deref(), Some("false"));

    let path = id_path(&doc, "field-0-2");
    doc.dispatch(Action::Activate { path }).unwrap();
    session.sync(&mut doc).unwrap();
    assert!(!has_class(&doc, "field-0-0", "aw-choice-active"));
    assert!(has_class(&doc, "field-0-2", "aw-choice-active"));
    assert_eq!(pressed(&doc, "field-0-0").as_deref(), Some("false"));
    assert_eq!(pressed(&doc, "field-0-2").as_deref(), Some("true"));
    assert_eq!(
        session.edits(&doc).unwrap()["inference.mode"],
        json!("local_only")
    );

    session.reset(&mut doc).unwrap();
    session.reset_choices();
    doc.update_module_props(session.props()).unwrap();
    assert!(has_class(&doc, "field-0-0", "aw-choice-active"));
    assert_eq!(pressed(&doc, "field-0-0").as_deref(), Some("true"));
    assert_eq!(pressed(&doc, "field-0-2").as_deref(), Some("false"));
}

#[test]
fn rejected_apply_highlights_only_matching_row_and_sets_aria_invalid() {
    let (mut session, mut doc) = Session::mount(sample_page(Value::Null)).unwrap();
    let props = session.update_props(None, &["budget.confirm_ratio: must be in (0, 1]".into()]);
    doc.update_module_props(props).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    {
        let base = &*doc.renderer.document;
        let confirm_nid = base.get_element_by_id("field-2").unwrap();
        let confirm_node = base.get_node(confirm_nid).unwrap();
        assert_eq!(
            confirm_node.attr(local_name!("aria-invalid")),
            Some("true"),
            "offending field must set aria-invalid=true"
        );
        let confirm_row = base.get_node(confirm_node.parent.unwrap()).unwrap();
        assert!(
            confirm_row
                .attr(local_name!("class"))
                .unwrap_or("")
                .contains("aw-settings-row-error"),
            "offending row must carry aw-settings-row-error"
        );

        let asr_nid = base.get_element_by_id("field-1").unwrap();
        let asr_node = base.get_node(asr_nid).unwrap();
        assert_ne!(asr_node.attr(local_name!("aria-invalid")), Some("true"));
        let asr_row = base.get_node(asr_node.parent.unwrap()).unwrap();
        assert!(
            !asr_row
                .attr(local_name!("class"))
                .unwrap_or("")
                .contains("aw-settings-row-error"),
            "unrelated row must not carry aw-settings-row-error"
        );
    }
    if let Some(out) = std::env::var_os("KINEKINO_SETTINGS_ERROR_SHOT") {
        let vp = set_doc_viewport(&mut doc, 760, 960);
        let rgba = doc.renderer.rasterize(&vp).unwrap();
        kinekino_settings_ui::write_png(std::path::Path::new(&out), vp.width, vp.height, &rgba)
            .unwrap();
    }
}

#[test]
fn stylesheet_uses_semantic_danger_info_tabular_and_primary_cta() {
    let css = include_str!("../src/settings.css");
    assert!(css.contains("--aw-danger-surface") && css.contains("--aw-danger-border"));
    assert!(css.contains("--aw-info-surface") && css.contains("--aw-info-border"));
    assert!(css.contains("tabular-nums"));
    let (_, doc) = Session::mount(sample_page(Value::Null)).unwrap();
    assert!(has_class(&doc, "apply", "aw-button-primary"));
    let base = &*doc.renderer.document;
    assert!(
        base.query_selector("#ledger .aw-icon-info")
            .unwrap()
            .is_some(),
        "#ledger must include info icon"
    );
}

fn abs_node_box(
    base: &blitz_dom::BaseDocument,
    mut nid: blitz_dom::NodeId,
) -> (f32, f32, f32, f32, f32) {
    let layout = *base.get_node(nid).unwrap().final_layout();
    let mut x = layout.location.x;
    let mut y = layout.location.y;
    while let Some(pid) = base.get_node(nid).and_then(|n| n.parent) {
        let pl = *base.get_node(pid).unwrap().final_layout();
        x += pl.location.x;
        y += pl.location.y;
        nid = pid;
    }
    (
        x,
        y,
        layout.size.width,
        layout.size.height,
        layout.padding.bottom,
    )
}

fn assert_viewport_layout(w: u32, h: u32) {
    let (_, mut doc) = Session::mount(full_page(Value::Null)).unwrap();
    let viewport = set_doc_viewport(&mut doc, w, h);
    doc.renderer.rasterize(&viewport).unwrap();

    let (
        container_w,
        chrome_bottom,
        body_top,
        body_bottom,
        footer_top,
        pad_bottom,
        scroll_h,
        last_row_bottom,
    ) = {
        let base = &*doc.renderer.document;
        let sel = |s: &str| abs_node_box(base, base.query_selector(s).unwrap().unwrap());
        let (_, _, container_w, _, _) = sel(".aw-settings-container");
        let (_, chrome_y, _, chrome_h, _) = sel(".aw-window-chrome");
        let (_, body_y, _, body_h, pad_bottom) = sel(".aw-settings-body");
        let (_, footer_y, _, _, _) = sel(".aw-settings-footer");
        let body_id = base.query_selector(".aw-settings-body").unwrap().unwrap();
        let body_scroll = base.get_node(body_id).unwrap().scroll_height();
        let rows = base.query_selector_all(".aw-settings-row").unwrap();
        assert_eq!(rows.len(), 20);
        let (_, last_y, _, last_h, _) = abs_node_box(base, *rows.last().unwrap());
        (
            container_w,
            chrome_y + chrome_h,
            body_y,
            body_y + body_h,
            footer_y,
            pad_bottom,
            body_scroll,
            last_y + last_h,
        )
    };

    assert!(
        container_w <= 681.0,
        "{w}x{h}: container {container_w} > 680px"
    );
    assert!(
        chrome_bottom <= body_top + 0.5,
        "{w}x{h}: chrome {chrome_bottom} > body {body_top}"
    );
    assert!(
        body_bottom <= footer_top + 0.5,
        "{w}x{h}: body {body_bottom} > footer {footer_top}"
    );
    assert!(
        pad_bottom >= 23.5,
        "{w}x{h}: body padding.bottom {pad_bottom} < 24px"
    );
    assert!(
        last_row_bottom + 20.0 <= body_top + scroll_h + 1.0,
        "{w}x{h}: last row bottom ({last_row_bottom}) lacks 24px scroll clearance inside body_top({body_top}) + scroll_h({scroll_h})"
    );
    if w == 760 && h == 720 {
        maybe_capture_full_shot(&mut doc, &viewport, scroll_h);
    }
}

fn maybe_capture_full_shot(
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
    viewport: &Viewport,
    scroll_h: f32,
) {
    let Some(out) = std::env::var_os("KINEKINO_SETTINGS_FULL_SHOT") else {
        return;
    };
    let body_id = doc
        .renderer
        .document
        .query_selector(".aw-settings-body")
        .unwrap()
        .unwrap();
    doc.renderer.document.scroll_to(
        body_id,
        0.0,
        f64::from(scroll_h),
        blitz_dom::ScrollBehavior::Instant,
    );
    let rgba = doc.renderer.rasterize(viewport).unwrap();
    kinekino_settings_ui::write_png(
        std::path::Path::new(&out),
        viewport.width,
        viewport.height,
        &rgba,
    )
    .unwrap();
}

#[test]
fn layout_and_scroll_clearance_hold_at_960_760_and_1920() {
    for (w, h) in [(960, 540), (760, 720), (1920, 1080)] {
        assert_viewport_layout(w, h);
    }
}

fn assert_accesskit_focus_valid(
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
) {
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();
    let tree = doc.renderer.document.build_accessibility_tree();
    assert!(
        tree.nodes.iter().any(|(id, _)| *id == tree.focus),
        "AccessKit focus {:?} missing from tree",
        tree.focus
    );
}

#[test]
fn hiding_errors_while_focused_clears_hidden_focus_for_accesskit() {
    let (mut session, mut doc) = Session::mount(sample_page(Value::Null)).unwrap();
    let props = session.update_props(None, &["budget.confirm_ratio: must be in (0, 1]".into()]);
    doc.update_module_props(props).unwrap();
    let errors_nid = doc.renderer.document.get_element_by_id("errors").unwrap();
    assert!(doc.renderer.document.set_focus_to(errors_nid));
    assert_eq!(
        doc.renderer.document.get_focussed_node_id(),
        Some(errors_nid)
    );

    let clear_props = session.update_props(Some(sample_page(Value::Null)), &[]);
    doc.update_module_props(clear_props).unwrap();
    Session::guard_hidden_focus(&mut doc);

    assert_ne!(
        doc.renderer.document.get_focussed_node_id(),
        Some(errors_nid)
    );
    assert_accesskit_focus_valid(&mut doc);
}

#[test]
fn escape_cancels_open_dialog_and_clears_hidden_focus_for_accesskit() {
    let dialog =
        json!({"state": "near", "reason": "월 한도 90%", "actions": ["continue", "cancel"]});
    let (mut session, mut doc) = Session::mount(sample_page(dialog)).unwrap();
    let cancel_nid = doc
        .renderer
        .document
        .get_element_by_id("dialogCancel")
        .unwrap();
    assert!(doc.renderer.document.set_focus_to(cancel_nid));

    Session::handle_escape(&mut doc).unwrap();
    assert_eq!(
        session.messages(&doc).unwrap(),
        [r#"{"action":"cancel","op":"dialog"}"#]
    );
    session.dismiss_dialog();
    doc.update_module_props(session.props()).unwrap();
    Session::guard_hidden_focus(&mut doc);

    assert_ne!(
        doc.renderer.document.get_focussed_node_id(),
        Some(cancel_nid)
    );
    assert_accesskit_focus_valid(&mut doc);
}

#[test]
fn disabling_dialog_continue_clears_focus_for_accesskit() {
    let near = json!({"state": "near", "reason": "월 한도 90%", "actions": ["continue", "cancel"]});
    let blocked = json!({"state": "blocked", "reason": "한도 초과", "actions": ["cancel"]});
    let (mut session, mut doc) = Session::mount(sample_page(near)).unwrap();
    let continue_nid = doc
        .renderer
        .document
        .get_element_by_id("dialogContinue")
        .unwrap();
    assert!(doc.renderer.document.set_focus_to(continue_nid));

    let props = session.update_props(Some(sample_page(blocked)), &[]);
    doc.update_module_props(props).unwrap();
    Session::guard_hidden_focus(&mut doc);

    assert_ne!(
        doc.renderer.document.get_focussed_node_id(),
        Some(continue_nid)
    );
    assert_accesskit_focus_valid(&mut doc);
}

#[test]
fn closing_dialog_while_continue_focused_clears_focus_for_accesskit() {
    let near = json!({"state": "near", "reason": "월 한도 90%", "actions": ["continue", "cancel"]});
    let (mut session, mut doc) = Session::mount(sample_page(near)).unwrap();
    let continue_nid = doc
        .renderer
        .document
        .get_element_by_id("dialogContinue")
        .unwrap();
    assert!(doc.renderer.document.set_focus_to(continue_nid));

    session.dismiss_dialog();
    doc.update_module_props(session.props()).unwrap();
    Session::guard_hidden_focus(&mut doc);

    assert_ne!(
        doc.renderer.document.get_focussed_node_id(),
        Some(continue_nid)
    );
    assert_accesskit_focus_valid(&mut doc);
}

#[test]
fn css_display_none_and_visibility_hidden_ancestors_clear_focus() {
    let near = json!({"state": "near", "reason": "월 한도 90%", "actions": ["continue", "cancel"]});
    let style_attr =
        blitz_dom::QualName::new(None, blitz_dom::Namespace::from(""), local_name!("style"));
    for decl in [
        "display: none",
        "visibility: hidden",
        "visibility: collapse",
    ] {
        let (_, mut doc) = Session::mount(sample_page(near.clone())).unwrap();
        let continue_nid = doc
            .renderer
            .document
            .get_element_by_id("dialogContinue")
            .unwrap();
        let actions_nid = doc
            .renderer
            .document
            .query_selector(".aw-settings-dialog-actions")
            .unwrap()
            .unwrap();
        assert!(doc.renderer.document.set_focus_to(continue_nid));
        doc.renderer
            .document
            .mutate()
            .set_attribute(actions_nid, style_attr.clone(), decl);
        doc.renderer.document.resolve(0.0);
        Session::guard_hidden_focus(&mut doc);

        assert_ne!(
            doc.renderer.document.get_focussed_node_id(),
            Some(continue_nid),
            "focus must clear when ancestor has `{decl}`"
        );
        assert_accesskit_focus_valid(&mut doc);
    }
}

#[test]
fn escape_without_dialog_emits_close_op() {
    let (mut session, mut doc) = Session::mount(sample_page(Value::Null)).unwrap();
    Session::handle_escape(&mut doc).unwrap();
    assert_eq!(session.messages(&doc).unwrap(), [r#"{"op":"close"}"#]);
}
