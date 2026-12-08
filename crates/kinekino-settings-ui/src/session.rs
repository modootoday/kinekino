//! Headless half of the window: the Meari document, reading what the user did from its
//! source state, and turning that into the settings page protocol messages.
use crate::source::{self, BUTTONS, HOST_BUTTONS, Row, StateText};
use meari::application::source_modules::ModuleProgram;
use meari::domain::{Value as MeariValue, build::BuildPath, component_state::StateValue};
use meari_native::domain::{Viewport, widgets::Action};
use meari_native::infrastructure::document::InteractiveDocument;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const VIEWPORT: Viewport = Viewport {
    width: 760,
    height: 720,
    dark: true,
};

pub fn resolve_viewport(width: Option<u32>, height: Option<u32>) -> Result<Viewport, String> {
    let viewport = Viewport {
        width: width.unwrap_or(VIEWPORT.width),
        height: height.unwrap_or(VIEWPORT.height),
        dark: VIEWPORT.dark,
    };
    viewport.validate()?;
    Ok(viewport)
}
const ENTRY: &str = "settings/settings-window.tsx";

/// What the page edits look like now versus the page model.
/// Caption control handled only by the window host (not page protocol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostControl {
    Minimize,
    Maximize,
}

pub struct Session {
    rows: Vec<Row>,
    counts: BTreeMap<&'static str, i64>,
    host_counts: BTreeMap<&'static str, i64>,
    page: Value,
    /// Current choice selections mirrored into props for segmented active pill rendering.
    choices: BTreeMap<usize, String>,
    /// Errors of the last rejected apply, shown until the next page or apply.
    errors: Vec<String>,
    /// The limit dialog was answered; keep it hidden on later prop updates.
    dialog_dismissed: bool,
    /// Window maximize state mirrored in the caption icon/label.
    maximized: bool,
}

fn to_meari<K: Into<String>>(
    props: impl IntoIterator<Item = (K, Value)>,
) -> BTreeMap<String, MeariValue> {
    props
        .into_iter()
        .map(|(k, v)| {
            let v = match v {
                Value::Bool(b) => MeariValue::Bool(b),
                other => MeariValue::String(other.as_str().unwrap_or_default().to_owned()),
            };
            (k.into(), v)
        })
        .collect()
}

fn state(document: &InteractiveDocument) -> Result<BTreeMap<String, StateValue>, String> {
    let projection = document.module_projection()?;
    let mut values = BTreeMap::new();
    for commit in projection.instances.values() {
        values.extend(commit.values.clone());
    }
    Ok(values)
}

fn count(value: Option<&StateValue>) -> i64 {
    match value {
        Some(StateValue::Number(n)) => n.as_f64().map_or(0, |n| n as i64),
        _ => 0,
    }
}

fn text(value: Option<&StateValue>) -> Option<StateText> {
    match value? {
        StateValue::String(s) => Some(StateText::Text(s.clone())),
        StateValue::Bool(b) => Some(StateText::Bool(*b)),
        _ => None,
    }
}

fn initial_choices(page: &Value) -> BTreeMap<usize, String> {
    page["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, f)| f["kind"].as_str() == Some("choice"))
        .map(|(i, f)| (i, f["value"].as_str().unwrap_or_default().to_owned()))
        .collect()
}

impl Session {
    /// Mounts the page as a Meari document (fixed rows, initial values in source state).
    pub fn mount(page: Value) -> Result<(Self, InteractiveDocument), String> {
        Self::mount_with_viewport(page, VIEWPORT)
    }

    /// Mounts the page with an explicit validated viewport.
    pub fn mount_with_viewport(
        page: Value,
        viewport: Viewport,
    ) -> Result<(Self, InteractiveDocument), String> {
        viewport.validate()?;
        let (tsx, rows) = source::build(&page);
        let entry = BuildPath::try_from(ENTRY.to_owned())?;
        let graph = meari::parse_module_graph(&entry, &BTreeMap::from([(entry.clone(), tsx)]))
            .map_err(|e| format!("{e:?}"))?;
        let program = ModuleProgram::mount(
            graph,
            to_meari(source::props(&page, &[])),
            "kinekino-settings".into(),
            1,
        )
        .map_err(|e| format!("{e:?}"))?;
        let styles = crate::styles::prepare()?;
        let document = InteractiveDocument::from_module_program_with_assets(
            program,
            &styles.css,
            viewport,
            styles.assets,
        )?;
        let counts = BUTTONS.iter().map(|b| (*b, 0)).collect();
        let host_counts = HOST_BUTTONS.iter().map(|b| (*b, 0)).collect();
        let choices = initial_choices(&page);
        Ok((
            Self {
                rows,
                counts,
                host_counts,
                page,
                choices,
                errors: Vec::new(),
                dialog_dismissed: false,
                maximized: false,
            },
            document,
        ))
    }

    pub fn page(&self) -> &Value {
        &self.page
    }

    /// Edited rows as typed JSON (`key → value`) — only rows whose text differs.
    pub fn edits(&self, document: &InteractiveDocument) -> Result<Map<String, Value>, String> {
        let state = state(document)?;
        let mut out = Map::new();
        for row in &self.rows {
            let now = text(state.get(&row.slot)).ok_or("settings state slot missing")?;
            if now != row.shown {
                out.insert(row.key.clone(), source::typed(&row.kind, &now));
            }
        }
        Ok(out)
    }

    /// Buttons clicked since the last call, as page protocol messages in click order.
    pub fn messages(&mut self, document: &InteractiveDocument) -> Result<Vec<String>, String> {
        let state = state(document)?;
        let mut out = Vec::new();
        for button in BUTTONS {
            let now = count(state.get(&format!("{button}Count")));
            let seen = self.counts.insert(button, now).unwrap_or_default();
            for _ in seen..now {
                out.push(
                    match button {
                        "apply" => json!({"op": "apply", "edits": self.edits(document)?}),
                        "reset" => json!({"op": "reset"}),
                        "close" | "windowClose" => json!({"op": "close"}),
                        "dialogContinue" => json!({"op": "dialog", "action": "continue"}),
                        _ => json!({"op": "dialog", "action": "cancel"}),
                    }
                    .to_string(),
                );
            }
        }
        Ok(out)
    }

    /// A new page (after a successful apply) becomes the baseline; errors are shown.
    pub fn update_props(
        &mut self,
        page: Option<Value>,
        errors: &[String],
    ) -> BTreeMap<String, MeariValue> {
        if let Some(page) = page {
            for row in &mut self.rows {
                if let Some(field) = page["fields"]
                    .as_array()
                    .and_then(|f| f.iter().find(|f| f["key"] == row.key.as_str()))
                {
                    row.shown = source::shown(&row.kind, &field["value"]);
                }
            }
            self.choices = initial_choices(&page);
            self.page = page;
        }
        self.errors = errors.to_vec();
        self.props()
    }

    /// Reads current choice selections from the document state; true when any changed.
    pub fn refresh_choices(&mut self, document: &InteractiveDocument) -> Result<bool, String> {
        let state = state(document)?;
        let mut changed = false;
        for (row_idx, row) in self.rows.iter().enumerate() {
            if row.kind != "choice" {
                continue;
            }
            if let Some(StateText::Text(val)) = text(state.get(&row.slot)) {
                let field_idx = self.field_index(row_idx);
                if self.choices.get(&field_idx) != Some(&val) {
                    self.choices.insert(field_idx, val);
                    changed = true;
                }
            }
        }
        Ok(changed)
    }

    /// Syncs choice props into the mounted document when local choice state changed.
    pub fn sync(&mut self, document: &mut InteractiveDocument) -> Result<(), String> {
        if self.refresh_choices(document)? {
            document.update_module_props(self.props())?;
        }
        Ok(())
    }

    /// Every declared document prop for the current state. Meari rejects partial
    /// updates ("exact declared bindings required"), so caption changes send this too.
    pub fn props(&self) -> BTreeMap<String, MeariValue> {
        let mut props = to_meari(source::props(&self.page, &self.errors));
        for (&index, val) in &self.choices {
            props.insert(format!("choice{index}"), MeariValue::String(val.clone()));
            if let Some(opts) = self.page["fields"][index]["options"].as_array() {
                for (o, option) in opts.iter().filter_map(Value::as_str).enumerate() {
                    props.insert(
                        format!("choiceClass{index}_{o}"),
                        MeariValue::String(
                            if option == val {
                                "aw-button aw-button-compact aw-choice-active"
                            } else {
                                "aw-button aw-button-compact"
                            }
                            .into(),
                        ),
                    );
                }
            }
        }
        props.extend(to_meari(source::maximize_props(self.maximized)));
        if self.dialog_dismissed {
            props.insert("dialogOpen".into(), MeariValue::Bool(false));
            props.insert("dialogTab".into(), MeariValue::String("-1".into()));
        }
        props
    }

    /// Resets choice props back to the page baseline (used after `reset`).
    pub fn reset_choices(&mut self) {
        self.choices = initial_choices(&self.page);
    }

    /// Ensures DOM/AccessKit focus never stays on a hidden or disabled element.
    pub fn guard_hidden_focus(document: &mut InteractiveDocument) {
        if document.renderer.document.get_focussed_node_id().is_none() {
            return;
        }
        document.renderer.document.resolve(0.0);
        let Some(fid) = document.renderer.document.get_focussed_node_id() else {
            return;
        };
        if node_hidden_or_disabled(&document.renderer.document, fid) {
            document.renderer.document.clear_focus();
        }
    }

    /// Button id that `Escape` activates for the current dialog visibility.
    pub fn escape_target_id(document: &InteractiveDocument) -> &'static str {
        let base = &*document.renderer.document;
        let dialog_open = base
            .get_element_by_id("dialog")
            .and_then(|id| base.get_node(id))
            .is_some_and(|n| n.attr(blitz_dom::local_name!("hidden")).is_none());
        if dialog_open { "dialogCancel" } else { "close" }
    }

    /// Activates the Escape action directly against a mounted document (used in tests).
    pub fn handle_escape(document: &mut InteractiveDocument) -> Result<(), String> {
        activate(document, Self::escape_target_id(document))
    }

    /// The limit dialog was answered (continue/cancel): later updates keep it closed.
    pub fn dismiss_dialog(&mut self) {
        self.dialog_dismissed = true;
    }

    /// Records the window maximize state; `true` when it changed (props need a commit).
    pub fn set_maximized(&mut self, on: bool) -> bool {
        let changed = self.maximized != on;
        self.maximized = on;
        changed
    }

    /// Puts every row back to the page value through the same input routes a user uses.
    pub fn reset(&self, document: &mut InteractiveDocument) -> Result<(), String> {
        let state = state(document)?;
        for (index, row) in self.rows.iter().enumerate() {
            let now = text(state.get(&row.slot));
            if now.as_ref() == Some(&row.shown) {
                continue;
            }
            let base = format!("field-{}", self.field_index(index));
            match &row.shown {
                StateText::Bool(_) => activate(document, &base)?,
                StateText::Text(t) if row.kind == "choice" => {
                    let option = self.page["fields"][self.field_index(index)]["options"]
                        .as_array()
                        .and_then(|o| o.iter().position(|x| x == t.as_str()))
                        .ok_or("choice option missing")?;
                    activate(document, &format!("{base}-{option}"))?
                }
                StateText::Text(t) => {
                    let path = path_of(document, &base)?;
                    document.set_input_value(&path, t)?;
                }
            }
        }
        Ok(())
    }

    fn field_index(&self, row: usize) -> usize {
        let key = &self.rows[row].key;
        self.page["fields"]
            .as_array()
            .and_then(|f| f.iter().position(|f| f["key"] == key.as_str()))
            .unwrap_or(row)
    }

    /// Rows on screen and whether the dialog / errors are visible (smoke evidence).
    pub fn rendered(&self, document: &InteractiveDocument) -> Value {
        let elements = document.elements();
        let rows = elements
            .iter()
            .filter(|e| {
                e.attributes
                    .get("class")
                    .is_some_and(|c| c.contains("aw-settings-row"))
            })
            .count();
        let visible = |id: &str| {
            elements
                .iter()
                .find(|e| e.id == id)
                .is_some_and(|e| !e.attributes.contains_key("hidden"))
        };
        let errors = elements
            .iter()
            .find(|e| e.id == "errors-text")
            .map(|e| {
                e.text_runs
                    .iter()
                    .map(|r| r.text.as_str())
                    .collect::<String>()
            })
            .unwrap_or_default();
        json!({"rendered": rows, "dialog": visible("dialog"), "errors_shown": errors})
    }

    /// Caption minimize/maximize clicks since the last call (host-local, not page protocol).
    pub fn host_controls(
        &mut self,
        document: &InteractiveDocument,
    ) -> Result<Vec<HostControl>, String> {
        let state = state(document)?;
        let mut out = Vec::new();
        for button in HOST_BUTTONS {
            let now = count(state.get(&format!("{button}Count")));
            let seen = self.host_counts.insert(button, now).unwrap_or_default();
            for _ in seen..now {
                out.push(match button {
                    "minimize" => HostControl::Minimize,
                    _ => HostControl::Maximize,
                });
            }
        }
        Ok(out)
    }
}

fn node_hidden_or_disabled(dom: &blitz_dom::BaseDocument, id: blitz_dom::NodeId) -> bool {
    use blitz_dom::local_name;
    let Some(node) = dom.get_node(id) else {
        return true;
    };
    if node.attr(local_name!("disabled")).is_some()
        || node.attr(local_name!("aria-disabled")) == Some("true")
    {
        return true;
    }
    let mut cur = Some(id);
    while let Some(nid) = cur {
        let Some(anc) = dom.get_node(nid) else {
            return true;
        };
        if anc.attr(local_name!("hidden")).is_some()
            || anc.attr(local_name!("aria-hidden")) == Some("true")
            || anc.attr(local_name!("inert")).is_some()
            || anc.primary_styles().is_some_and(|s| {
                s.clone_display().is_none()
                    || matches!(
                        dom.resolved_style_value(nid, "visibility").as_str(),
                        "hidden" | "collapse"
                    )
            })
        {
            return true;
        }
        cur = anc.parent;
    }
    false
}

pub fn path_of(document: &InteractiveDocument, id: &str) -> Result<String, String> {
    document
        .elements()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.path.clone())
        .ok_or_else(|| format!("settings element {id} missing"))
}

pub fn activate(document: &mut InteractiveDocument, id: &str) -> Result<(), String> {
    let path = path_of(document, id)?;
    document.dispatch(Action::Activate { path }).map(|_| ())
}
