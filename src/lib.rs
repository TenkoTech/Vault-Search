//! Arrange the Vault Search results: group hits, choose their details, place the status line and restyle Open.
//! Enter a pattern, then pick a scope to apply its filters and search once. Tenko runs every search, keeps the query, scope, hidden file types and index, and opens each hit's own file or tagged item, framing a canvas hit's node. Switching the layout never launches a query.
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

// Action, short caption and public icon. An empty icon keeps Tenko's glyph.
// Edit the last two values or reorder the layout below. Actions stay local.
const BUTTONS: &[(&str, &str, &str)] = &[
    ("names", "Names", "file"),
    ("notes", "Notes", "edit"),
    ("boards", "Canvases", "image"),
    ("documents", "Notes and canvases", "folder"),
    ("content", "Text content", "search"),
];

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "notes" => &["notes", "boards", "documents", "names"],
        "code" => &["content", "names", "notes"],
        _ => &["names", "documents", "content"],
    }
}

// One result list. Tenko fills every row from the hits of the current search and opens each one.
struct View {
    // Grouping, outermost first: "folder" (one level per folder in the hit's path), "file",
    // "type" (the file extension) or "kind" (file names, text matches, canvas nodes, tagged targets).
    // At most three, each once. Grouping only arranges hits: it never hides one or changes what Open opens.
    // Groups keep the order the search finds them in, as Tenko's list does while a search streams in,
    // and come before the hits beside them. Kinds keep the order above.
    groups: &'static [&'static str],
    // Details after the name, in order: "type", "line", "match", "folder" or "file". Each at most once.
    // Tenko keeps its own column titles. A header that differs follows Tenko's title in the column's
    // tooltip: up to 36 characters, starting with a letter or digit.
    columns: &'static [(&'static str, &'static str)],
    // Where the status line sits: false above the results (Tenko's place), true below them.
    status_below: bool,
    // Open on each hit: a short caption and a public icon, "external-link", "file", "eye" or "chevron-right".
    // The caption follows Tenko's description in the tooltip. Empty values keep Tenko's Open. An icon needs a caption.
    // Tenko opens a text hit's file at its top, not at the line, so a caption should not promise a jump.
    open: (&'static str, &'static str),
    // Compact density. Accepted, but this list does not draw it: Appearance Row Height sets the height
    // of every row, as in Tenko's other lists.
    compact: bool,
}

// Tenko's list as a search streams it in, row for row: folders and files in the order found,
// each file with its type and each hit with its line and match.
const WORK: View = View {
    groups: &["folder", "file"],
    columns: &[("type", "Type"), ("line", "Line"), ("match", "Match")],
    status_below: false,
    open: ("", ""),
    compact: false,
};

// File names, text and canvas hits apart, then by file, with the snippet first and the folder last.
const NOTES: View = View {
    groups: &["kind", "file"],
    columns: &[("match", "Match"), ("line", "Line"), ("folder", "Folder")],
    status_below: false,
    open: ("", ""),
    compact: false,
};

// By file type and folder, one row per hit named by its file, with the status line below.
const CODE: View = View {
    groups: &["type", "folder"],
    columns: &[("line", "Line"), ("match", "Match")],
    status_below: true,
    open: ("Open hit", "chevron-right"),
    compact: true,
};

fn view(layout: &str) -> &'static View {
    match layout {
        "notes" => &NOTES,
        "code" => &CODE,
        _ => &WORK,
    }
}

// The shortcut row above the list. Tenko binds each action to the matching
// local command and adds its description to the tooltip.
fn toolbar(settings: &Value) -> Result<Vec<Value>, String> {
    let layout = tools(settings["layout"].as_str().unwrap_or_default());
    let first = settings["first"].as_str().filter(|key| BUTTONS.iter().any(|b| b.0 == *key));
    let style = settings["toolbar"].as_str().unwrap_or_default();
    let count = if style == "compact" { 2 } else { BUTTONS.len() };
    let mut nodes = vec![json!({"id":"tools","kind":"row","parent":null,"props":{"wrap":true}})];
    let others = layout.iter().copied().filter(|key| Some(*key) != first);
    for id in first.into_iter().chain(others).take(count) {
        let &(_, caption, icon) = BUTTONS.iter().find(|b| b.0 == id).ok_or("Unknown shortcut")?;
        let mut button = json!({"action":id, "label":id, "size":"compact"});
        if style != "system" {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":id, "kind":"button", "parent":"tools", "props":button}));
    }
    Ok(nodes)
}

// True when a name appears twice.
fn repeated(names: &[&str]) -> bool {
    names.iter().enumerate().any(|(at, name)| names[..at].contains(name))
}

// Declare the result list after the shortcuts: the details, the status line and the hit rows
// with Open. No hit, path, query or count is sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    // A misspelt or repeated name fails the render, so the list never changes without notice.
    let fields: Vec<&str> = view.columns.iter().map(|column| column.0).collect();
    if fields.iter().any(|field| !["type", "line", "match", "folder", "file"].contains(field)) || repeated(&fields) {
        return Err("Unknown or repeated search result detail".into());
    }
    let keys = ["folder", "file", "type", "kind"];
    if view.groups.iter().any(|key| !keys.contains(key)) || repeated(view.groups) || view.groups.len() > 3 {
        return Err("Unknown or repeated search result grouping".into());
    }
    let (caption, icon) = view.open;
    if !icon.is_empty() && (caption.is_empty() || !["external-link", "file", "eye", "chevron-right"].contains(&icon)) {
        return Err("Unknown Open icon, or an icon without a caption".into());
    }
    let density = if view.compact { json!({"token":"compact"}) } else { json!({}) };
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":density}));
    nodes.push(json!({"id":"columns", "kind":"row", "parent":"view", "props":{}}));
    for &(field, header) in view.columns {
        nodes.push(json!({"id":format!("columns.{field}"), "kind":"text", "parent":"columns", "props":{"text":header}}));
    }
    // The status line is one row Tenko draws. Declared before the hits it sits above them, after them below.
    let status = json!({"id":"status", "kind":"row", "parent":"view", "props":{}});
    let (above, below) = if view.status_below { (None, Some(status)) } else { (Some(status), None) };
    nodes.extend(above);
    nodes.push(json!({"id":"hits", "kind":"column", "parent":"view", "props":{}}));
    for &key in view.groups {
        nodes.push(json!({"id":format!("hits.by-{key}"), "kind":"row", "parent":"hits", "props":{}}));
    }
    // The hit row stays the last child, with Open: the one tool every hit keeps.
    nodes.push(json!({"id":"hits.row", "kind":"row", "parent":"hits", "props":{}}));
    nodes.push(json!({"id":"hits.row.tools", "kind":"row", "parent":"hits.row", "props":{}}));
    let mut open = json!({"action":"open", "label":"open"});
    if !caption.is_empty() {
        open["iconOnly"] = json!(true);
        open["label"] = json!(caption);
        if !icon.is_empty() { open["icon"] = json!(icon); }
    }
    nodes.push(json!({"id":"hits.row.open", "kind":"button", "parent":"hits.row.tools", "props":open}));
    nodes.extend(below);
    Ok(())
}

struct Panel;

impl bindings::exports::nucleus::public_widget::widget::Guest for Panel {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid panel settings")?;
        // Older desktops get the original buttons.
        if input["panelToolbarVersion"].as_u64() != Some(1) {
            return tenko_layout_sdk::render(&props, tools);
        }
        let settings = &input["settings"];
        let mut nodes = toolbar(settings)?;
        if input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1) {
            declare(&mut nodes, view(settings["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(json!({"version":4, "nodes":nodes}).to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Panel with_types_in bindings);
