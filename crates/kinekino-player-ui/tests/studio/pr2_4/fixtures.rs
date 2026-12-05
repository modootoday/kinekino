//! Shared deterministic helpers for PR 2-4 Studio UI tests.
use crate::support::FakeEngine;
use blitz_dom::local_name;
use kinekino_player_ui::Controller;
use meari_native::domain::Viewport;
use meari_native::infrastructure::document::InteractiveDocument;
use std::time::Duration;

pub(super) fn settle_all(c: &mut Controller<FakeEngine>) {
    for _ in 0..60 {
        c.poll();
        if !c.view.studio.busy {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn dom_text_by_id(doc: &InteractiveDocument, sel: &str) -> String {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .text_content()
}

pub(super) fn is_disabled(doc: &InteractiveDocument, sel: &str) -> bool {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .attr(local_name!("disabled"))
        .is_some()
}

pub(super) fn tabindex(doc: &InteractiveDocument, sel: &str) -> Option<String> {
    let base = &*doc.renderer.document;
    let id = base.query_selector(sel).ok()??;
    base.get_node(id)?
        .attr(local_name!("tabindex"))
        .map(str::to_owned)
}

pub(super) fn has_display_none_ancestor(doc: &InteractiveDocument, sel: &str) -> bool {
    let base = &*doc.renderer.document;
    let Some(mut cur) = base.query_selector(sel).ok().flatten() else {
        return true;
    };
    while let Some(node) = base.get_node(cur) {
        if node
            .primary_styles()
            .is_some_and(|s| s.clone_display().is_none())
        {
            return true;
        }
        match node.parent {
            Some(p) => cur = p,
            None => break,
        }
    }
    false
}

pub(super) fn set_doc_viewport(doc: &mut InteractiveDocument, width: u32, height: u32) -> Viewport {
    let vp = Viewport {
        width,
        height,
        dark: true,
    };
    doc.viewport = vp.clone();
    let mut bvp = doc.renderer.document.get_viewport();
    bvp.window_size = (width, height);
    doc.renderer.document.set_viewport(bvp);
    vp
}

pub(super) fn assert_panel_no_overflow(doc: &InteractiveDocument, panel_sel: &str, label: &str) {
    let base = &*doc.renderer.document;
    let id = base.query_selector(panel_sel).unwrap().unwrap();
    let layout = *base.get_node(id).unwrap().final_layout();
    if layout.scrollable_overflow_rect.right > layout.size.width + 1.0 {
        let mut offenders = Vec::new();
        let mut stack = vec![id];
        while let Some(nid) = stack.pop() {
            if let Some(n) = base.get_node(nid) {
                if n.is_element() {
                    let nl = *n.final_layout();
                    if nl.size.width > 380.0
                        || nl.scrollable_overflow_rect.right > 380.0
                        || nl.location.x + nl.size.width > 380.0
                    {
                        let tag = n.element_data().map_or("?", |e| e.name.local.as_ref());
                        let eid = n.attr(local_name!("id")).unwrap_or("");
                        let cls = n.attr(local_name!("class")).unwrap_or("");
                        offenders.push(format!(
                            "{tag}#{eid}.{cls}(x={:.1},w={:.1},scroll={:.1})",
                            nl.location.x, nl.size.width, nl.scrollable_overflow_rect.right
                        ));
                    }
                }
                stack.extend(n.children.iter().copied());
            }
        }
        panic!(
            "{label}: {panel_sel} horizontal overflow: scroll={} > width={}; offenders={offenders:?}",
            layout.scrollable_overflow_rect.right, layout.size.width
        );
    }
}
