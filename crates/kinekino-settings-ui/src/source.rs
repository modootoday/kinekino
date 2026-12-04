//! Settings page model (JSON from `kinekino-app`) → bounded Meari TSX source.
//! Field rows are fixed per page; values live in source `useState` slots and the
//! status texts are typed props, so an apply result updates props without a remount.
use serde_json::Value;

/// One editable row: its state slot and how its text maps back to a typed JSON value.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: String,
    pub kind: String,
    pub slot: String,
    /// The page value as the state slot shows it (for change detection and reset).
    pub shown: StateText,
}

/// Value as held by a source state slot.
#[derive(Debug, Clone, PartialEq)]
pub enum StateText {
    Text(String),
    Bool(bool),
}

/// Product name shown in the caption brand row (same as the player).
pub const PRODUCT: &str = "kinekino";

/// Page-protocol buttons the host watches (caption close shares the close op).
pub const BUTTONS: [&str; 6] = [
    "apply",
    "reset",
    "close",
    "windowClose",
    "dialogContinue",
    "dialogCancel",
];

/// Caption controls handled only in the window host (not page-protocol messages).
pub const HOST_BUTTONS: [&str; 2] = ["minimize", "maximize"];

fn quote(text: &str) -> String {
    serde_json::to_string(text).expect("string")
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

pub fn shown(kind: &str, value: &Value) -> StateText {
    match (kind, value) {
        ("toggle", v) => StateText::Bool(v.as_bool().unwrap_or(false)),
        ("list", Value::Array(items)) => StateText::Text(
            items
                .iter()
                .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_owned))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        (_, Value::String(s)) => StateText::Text(s.clone()),
        (_, Value::Null) => StateText::Text(String::new()),
        (_, v) => StateText::Text(v.to_string()),
    }
}

/// Typed JSON for a slot's current text (the same rules the old page script used).
pub fn typed(kind: &str, state: &StateText) -> Value {
    match state {
        StateText::Bool(b) => Value::Bool(*b),
        StateText::Text(text) => match kind {
            "number" | "integer" => match text.trim().parse::<f64>() {
                Ok(n) if !text.trim().is_empty() => serde_json::Number::from_f64(n)
                    .map(|n| {
                        if kind == "integer" && n.as_f64().is_some_and(|f| f.fract() == 0.0) {
                            Value::from(n.as_f64().unwrap_or_default() as i64)
                        } else {
                            Value::Number(n)
                        }
                    })
                    .unwrap_or_else(|| Value::String(text.clone())),
                _ => Value::String(text.clone()),
            },
            "list" => Value::Array(
                text.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Value::String(s.into()))
                    .collect(),
            ),
            _ => Value::String(text.clone()),
        },
    }
}

const SECTIONS: [&str; 5] = [
    "추론 및 모델",
    "비용 한도 및 동의",
    "네트워크 및 자격 증명",
    "MCP 서버",
    "기타",
];

fn section_title(key: &str) -> &'static str {
    if key == "inference.mode"
        || key.starts_with("inference.models.")
        || key.starts_with("inference.diarization.")
    {
        "추론 및 모델"
    } else if key.starts_with("inference.budget.") || key.starts_with("inference.consent.") {
        "비용 한도 및 동의"
    } else if key == "inference.local_packs"
        || key.starts_with("inference.network.")
        || key == "inference.token"
        || key.starts_with("network.")
    {
        "네트워크 및 자격 증명"
    } else if key.starts_with("mcp.") {
        "MCP 서버"
    } else {
        "기타"
    }
}

fn field_has_error(key: &str, errors: &[String]) -> bool {
    errors.iter().any(|err| {
        if err.starts_with("적용하지 않음") {
            return false;
        }
        let prefix = err.split(':').next().unwrap_or("").trim();
        prefix == key
            || key
                .strip_prefix("inference.")
                .is_some_and(|short| prefix == short)
    })
}

fn render_editable_control(
    index: usize,
    field: &Value,
    hooks: &mut String,
    rows: &mut Vec<Row>,
) -> String {
    let key = field["key"].as_str().unwrap_or_default();
    let kind = field["kind"].as_str().unwrap_or("text");
    let raw_label = field["label"].as_str().unwrap_or(key);
    let slot = format!("f{index}");
    let setter = format!("setF{index}");
    let id = format!("field-{index}");
    let state = shown(kind, &field["value"]);
    let initial = match &state {
        StateText::Bool(b) => b.to_string(),
        StateText::Text(t) => quote(t),
    };
    hooks.push_str(&format!(
        "  const [{slot}, {setter}] = useState({initial});\n"
    ));
    rows.push(Row {
        key: key.into(),
        kind: kind.into(),
        slot: slot.clone(),
        shown: state,
    });
    match kind {
        "toggle" => format!(
            "<button id={} role=\"checkbox\" className=\"aw-settings-checkbox\" aria-label={} aria-checked={{{slot}}} aria-invalid={{props.err{index}}} onClick={{() => {setter}(previous => !previous)}}>{{{slot} && <span className=\"aw-settings-checkbox-mark\" aria-hidden=\"true\">✓</span>}}</button>",
            quote(&id),
            quote(raw_label)
        ),
        "choice" => {
            let mut out = format!(
                "<span id={} className=\"aw-settings-choice\" aria-invalid={{props.err{index}}}>",
                quote(&id)
            );
            for (o, option) in field["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .enumerate()
            {
                let opt_q = quote(option);
                out.push_str(&format!(
                    "<button id={} className={{props.choiceClass{index}_{o}}} aria-pressed={{props.choice{index} === {opt_q}}} onClick={{() => {setter}({opt_q})}}>{}</button>",
                    quote(&format!("{id}-{o}")),
                    jsx_text(option)
                ));
            }
            out.push_str("</span>");
            out
        }
        _ => {
            let input_class = if matches!(kind, "number" | "integer") {
                "aw-text-input aw-input-numeric"
            } else {
                "aw-text-input"
            };
            format!(
                "<input id={} className=\"{input_class}\" aria-label={} aria-invalid={{props.err{index}}} value={{{slot}}} onChange={{event => {setter}(event.currentTarget.value)}} />",
                quote(&id),
                quote(raw_label)
            )
        }
    }
}

fn render_field(index: usize, field: &Value, hooks: &mut String, rows: &mut Vec<Row>) -> String {
    let key = field["key"].as_str().unwrap_or_default();
    let kind = field["kind"].as_str().unwrap_or("text");
    let raw_label = field["label"].as_str().unwrap_or(key);
    let label = jsx_text(raw_label);
    let id = format!("field-{index}");
    let control = if kind == "secret" {
        let status = if let Some(e) = field["store_error"].as_str() {
            format!("자격 증명 저장소 사용 불가: {e}")
        } else if field["registered"].as_bool() == Some(true) {
            "등록됨".to_owned()
        } else {
            "미등록 (보안 입력으로만 등록)".to_owned()
        };
        format!(
            "<span id={} className=\"aw-settings-hint\">{}</span>",
            quote(&id),
            jsx_text(&status)
        )
    } else {
        render_editable_control(index, field, hooks, rows)
    };
    format!(
        "        <div className={{props.rowClass{index}}}><label>{label}</label>{control}</div>\n"
    )
}

fn prop_declarations(page: &Value) -> String {
    let mut decls = String::new();
    for (index, field) in page["fields"].as_array().into_iter().flatten().enumerate() {
        decls.push_str(&format!(" err{index}: boolean; rowClass{index}: string;"));
        if field["kind"].as_str() == Some("choice") {
            decls.push_str(&format!(" choice{index}: string;"));
            let count = field["options"].as_array().map_or(0, Vec::len);
            for o in 0..count {
                decls.push_str(&format!(" choiceClass{index}_{o}: string;"));
            }
        }
    }
    decls
}

fn tsx_template(hooks: &str, prop_decls: &str, body: &str) -> String {
    let click = |id: &str| format!("onClick={{() => set{id}Count(previous => previous + 1)}}");
    let caption = |id: &str, label: &str, icon: &str, class: &str| {
        format!(
            "<button id=\"{id}\" className=\"{class}\" aria-label={label} {}><span className={icon} aria-hidden=\"true\"></span></button>",
            click(id)
        )
    };
    format!(
        r#"import {{ useState }} from "react";
type Props = {{ ledger: string; errors: string; hasErrors: boolean; dialogText: string; dialogOpen: boolean; dialogTab: string; canContinue: boolean; maximizeIcon: string; maximizeLabel: string;{prop_decls} }};
export function SettingsWindow(props: Props) {{
{hooks}  return <main className="aw-settings-root" aria-label="{product} 설정">
    <div className="aw-window-chrome" role="banner">
      <div className="aw-window-brand"><span className="aw-icon aw-icon-brand" aria-hidden="true"></span><span className="aw-product-name">{product}</span><span className="aw-window-context">설정</span></div>
      <div className="aw-window-captions" aria-label="창 제어">
        {min}
        {max}
        {win_close}
      </div>
    </div>
    <section id="dialog" className="aw-settings-dialog" role="alertdialog" hidden={{!props.dialogOpen}}>
      <p><span className="aw-icon aw-icon-warning" aria-hidden="true"></span><span id="dialog-text">{{props.dialogText}}</span></p>
      <div className="aw-settings-dialog-actions">
        <button id="dialogContinue" className="aw-button aw-button-compact aw-button-outline-accent" disabled={{!props.canContinue}} tabIndex={{props.dialogTab}} {c_continue}>계속</button>
        <button id="dialogCancel" className="aw-button aw-button-compact" tabIndex={{props.dialogTab}} {c_cancel}>취소</button>
      </div>
    </section>
    <section className="aw-settings-body">
      <div className="aw-settings-container">
        <p id="ledger" className="aw-settings-ledger"><span className="aw-icon aw-icon-info" aria-hidden="true"></span><span>{{props.ledger}}</span></p>
        <p id="errors" className="aw-settings-errors" role="alert" hidden={{!props.hasErrors}}><span className="aw-icon aw-icon-warning" aria-hidden="true"></span><span id="errors-text">{{props.errors}}</span></p>
{body}      </div>
    </section>
    <footer className="aw-settings-footer">
      <button id="reset" className="aw-button aw-button-compact" {c_reset}><span className="aw-icon aw-icon-undo" aria-hidden="true"></span>되돌리기</button>
      <button id="apply" className="aw-button aw-button-compact aw-button-primary" {c_apply}>적용</button>
      <button id="close" className="aw-button aw-button-compact" {c_close}>닫기</button>
    </footer>
  </main>;
}}
"#,
        product = PRODUCT,
        min = caption(
            "minimize",
            "\"최소화\"",
            "\"aw-icon aw-icon-minimize\"",
            "aw-caption",
        ),
        max = caption(
            "maximize",
            "{props.maximizeLabel}",
            "{props.maximizeIcon}",
            "aw-caption",
        ),
        win_close = caption(
            "windowClose",
            "\"닫기\"",
            "\"aw-icon aw-icon-close\"",
            "aw-caption aw-caption-close",
        ),
        c_continue = click("dialogContinue"),
        c_cancel = click("dialogCancel"),
        c_reset = click("reset"),
        c_apply = click("apply"),
        c_close = click("close"),
    )
}

/// Builds the TSX module and its editable rows from one page model.
pub fn build(page: &Value) -> (String, Vec<Row>) {
    let mut hooks = String::new();
    let mut rows = Vec::new();
    let prop_decls = prop_declarations(page);
    let mut buckets: [String; 5] = Default::default();
    for (index, field) in page["fields"].as_array().into_iter().flatten().enumerate() {
        let key = field["key"].as_str().unwrap_or_default();
        let row_markup = render_field(index, field, &mut hooks, &mut rows);
        let bucket_idx = SECTIONS
            .iter()
            .position(|&s| s == section_title(key))
            .unwrap_or(SECTIONS.len() - 1);
        buckets[bucket_idx].push_str(&row_markup);
    }
    let mut body = String::new();
    for (title, content) in SECTIONS.iter().zip(buckets.iter()) {
        if !content.is_empty() {
            body.push_str(&format!(
                "      <section className=\"aw-settings-section\">\n        <h2 className=\"aw-settings-section-title\">{title}</h2>\n{content}      </section>\n"
            ));
        }
    }
    for button in BUTTONS.iter().chain(HOST_BUTTONS.iter()) {
        hooks.push_str(&format!(
            "  const [{button}Count, set{button}Count] = useState(0);\n"
        ));
    }
    (tsx_template(&hooks, &prop_decls, &body), rows)
}

fn push_field_props(page: &Value, errors: &[String], out: &mut Vec<(String, Value)>) {
    for (index, field) in page["fields"].as_array().into_iter().flatten().enumerate() {
        let key = field["key"].as_str().unwrap_or_default();
        let has_err = field_has_error(key, errors);
        out.push((format!("err{index}"), Value::Bool(has_err)));
        out.push((
            format!("rowClass{index}"),
            Value::String(
                if has_err {
                    "aw-settings-row aw-settings-row-error"
                } else {
                    "aw-settings-row"
                }
                .into(),
            ),
        ));
        if field["kind"].as_str() == Some("choice") {
            let current = field["value"].as_str().unwrap_or_default();
            out.push((format!("choice{index}"), Value::String(current.into())));
            for (o, option) in field["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .enumerate()
            {
                out.push((
                    format!("choiceClass{index}_{o}"),
                    Value::String(
                        if option == current {
                            "aw-button aw-button-compact aw-choice-active"
                        } else {
                            "aw-button aw-button-compact"
                        }
                        .into(),
                    ),
                ));
            }
        }
    }
}

/// Status props for one page model plus the last apply outcome.
pub fn props(page: &Value, apply_errors: &[String]) -> Vec<(String, Value)> {
    // `+ 0.0` turns the ledger's empty-sum `-0.0` into `0.00`.
    let ledger = match page["ledger"].as_object() {
        Some(l) => format!(
            "사용액 {}: 이번 달 ${:.2} / 누적 ${:.2}",
            page["month"].as_str().unwrap_or_default(),
            l.get("month_usd")
                .and_then(Value::as_f64)
                .unwrap_or_default()
                + 0.0,
            l.get("total_usd")
                .and_then(Value::as_f64)
                .unwrap_or_default()
                + 0.0
        ),
        None => "원장을 읽지 못했습니다".into(),
    };
    let mut errors: Vec<String> = page["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str().map(str::to_owned))
        .collect();
    if !apply_errors.is_empty() {
        errors.insert(0, "적용하지 않음(전부 또는 없음):".into());
        errors.extend(apply_errors.iter().cloned());
    }
    let dialog = &page["limit_dialog"];
    let dialog_text = dialog["reason"].as_str().map_or_else(String::new, |r| {
        let state = if dialog["state"] == "blocked" {
            "한도 도달: "
        } else {
            "한도 근접: "
        };
        format!("{state}{r}")
    });
    let can_continue = dialog["actions"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == "continue"));
    let dialog_open = dialog.is_object();
    let mut out = vec![
        ("ledger".into(), Value::String(ledger)),
        ("hasErrors".into(), Value::Bool(!errors.is_empty())),
        ("errors".into(), Value::String(errors.join("\n"))),
        ("dialogText".into(), Value::String(dialog_text)),
        ("dialogOpen".into(), Value::Bool(dialog_open)),
        (
            "dialogTab".into(),
            Value::String(if dialog_open { "0" } else { "-1" }.into()),
        ),
        ("canContinue".into(), Value::Bool(can_continue)),
        (
            "maximizeIcon".into(),
            Value::String("aw-icon aw-icon-maximize".into()),
        ),
        ("maximizeLabel".into(), Value::String("최대화".into())),
    ];
    push_field_props(page, &errors, &mut out);
    out
}

/// Caption maximize icon/label for the current maximized state.
pub fn maximize_props(maximized: bool) -> [(&'static str, Value); 2] {
    if maximized {
        [
            (
                "maximizeIcon",
                Value::String("aw-icon aw-icon-restore".into()),
            ),
            ("maximizeLabel", Value::String("이전 크기".into())),
        ]
    } else {
        [
            (
                "maximizeIcon",
                Value::String("aw-icon aw-icon-maximize".into()),
            ),
            ("maximizeLabel", Value::String("최대화".into())),
        ]
    }
}
