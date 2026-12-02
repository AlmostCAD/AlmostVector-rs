//! The agent tool table on the open drawings: the control channel's `tool.list` and `tool.call`.
//!
//! The tools are the MCP server's (`vectorcraft-mcp`: draw_path, draw_shape, transform, pathfinder,
//! export, …), run here on the app itself, so an agent driving the app (a host page through
//! `window.vectorcraft.request`, or the loopback channel) draws in the drawings the person sees, and
//! every change is a step of the same undo list Edit › Undo takes back (a drawing tool's commands are
//! one batch, one step). What they do not do here:
//! - touch files: a tool runs with no read or write authority
//!   ([`AutomationRoots::no_access`](vectorcraft_engine::file_access::AutomationRoots::no_access)),
//!   so a command that names a path is refused; `export` without a path hands the bytes back for the
//!   host to write.
//! - open, save, close or print the person's files, or quit: those commands are the person's (and the
//!   host's), refused by name.
//! - drive the window: the tools that press keys, move the pointer, answer dialogs or capture the
//!   window are not offered (the channel's own `ui.*` methods do that).
//!
//! - `tool.list {}` → `{tools: [{name, title, description, inputSchema, annotations}]}`.
//! - `tool.call {name, arguments?}` → `{content: [{type: "text", text} | {type: "image", data,
//!   mimeType}], isError}`, the MCP result; a refused tool is the request's error.

use serde_json::{Value, json};
use vectorcraft_engine::file_access::{self, AutomationRoots};
use vectorcraft_mcp::{Backend, call_tool, tool_definitions};

use crate::VectorcraftApp;

/// The tools `tool.call` runs: the drawing, inspecting and exporting ones.
const OFFERED: &[&str] = &[
    "command_list",
    "command_run",
    "command_batch",
    "doc_inspect",
    "render_preview",
    "list_commands",
    "run_command",
    "inspect_document",
    "draw_path",
    "draw_shape",
    "set_paint",
    "add_text",
    "apply_effect",
    "pathfinder",
    "transform",
    "export",
    "create_graph",
    "text_wrap",
    "undo",
    "redo",
];

/// Commands a tool may not run: they open, save, close, print or place the person's files, or quit.
fn persons_command(id: &str) -> bool {
    const FILE: &[&str] =
        &["file.open", "file.save", "file.close", "file.place", "file.export", "file.revert", "file.print", "file.quit", "file.package"];
    FILE.iter().any(|p| id.starts_with(p)) || id.starts_with("app.") || id.starts_with("document.save") || id.starts_with("document.open")
}

/// The commands a control request runs: `engine.execute`'s, and each step of a `command.batch`.
fn commands_of(method: &str, params: &Value) -> Vec<String> {
    if !matches!(method, "engine.execute" | "ui.menu.invoke" | "command") {
        return Vec::new();
    }
    let id = params.get("command").or_else(|| params.get("id")).and_then(Value::as_str).unwrap_or_default();
    let mut out = vec![id.to_string()];
    if id == "command.batch"
        && let Some(steps) = params.get("params").and_then(|p| p.get("commands")).and_then(Value::as_array)
    {
        out.extend(steps.iter().filter_map(|s| s.get("command").and_then(Value::as_str)).map(str::to_string));
    }
    out
}

/// The app as the tools' backend: each method a tool calls goes to the control channel's own table.
struct InApp<'a> {
    app: &'a mut VectorcraftApp,
    ctx: &'a egui::Context,
}

impl Backend for InApp<'_> {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        if method.starts_with("tool.") || method.starts_with("app.") {
            return Err(format!("`{method}` does not run from a tool"));
        }
        if let Some(id) = commands_of(method, &params).into_iter().find(|id| persons_command(id)) {
            return Err(format!("`{id}` opens, saves, closes or prints the person's files: it is theirs (and the host's) to run, not a tool's"));
        }
        match crate::control::dispatch(self.app, self.ctx, method, &params) {
            craft::automation::Reply::Done(reply) if reply.get("ok") == Some(&json!(true)) => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
            craft::automation::Reply::Done(reply) => Err(reply.get("error").and_then(Value::as_str).unwrap_or("failed").to_string()),
            _ => Err(format!("`{method}` waits on the window: not from a tool")),
        }
    }
    fn has_ui(&self) -> bool {
        false
    }
    fn describe(&self) -> String {
        "the app's open drawings".into()
    }
}

/// `tool.list` and `tool.call`.
pub(crate) fn handle(app: &mut VectorcraftApp, ctx: &egui::Context, method: &str, p: &Value) -> Result<Value, String> {
    let allowed = |k: &str, keys: &[&str]| keys.contains(&k);
    if let Some(key) =
        p.as_object().and_then(|o| o.keys().find(|k| !allowed(k, if method == "tool.list" { &[] } else { &["name", "arguments"] })).cloned())
    {
        return Err(format!("{method}: unknown parameter `{key}`"));
    }
    if method == "tool.list" {
        let tools: Vec<Value> =
            tool_definitions().into_iter().filter(|t| t.get("name").and_then(Value::as_str).is_some_and(|n| OFFERED.contains(&n))).collect();
        return Ok(json!({ "tools": tools }));
    }
    let name = p.get("name").and_then(Value::as_str).ok_or("tool.call: missing string parameter `name` (tool.list lists the tools)")?;
    if !OFFERED.contains(&name) {
        let known = tool_definitions().iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name));
        return Err(if known {
            format!("`{name}` does not run on the app's open drawings: it opens or saves files or drives the window")
        } else {
            format!("unknown tool `{name}` (tool.list lists the tools)")
        });
    }
    let args = match p.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => return Err("tool.call: `arguments` must be an object".into()),
    };
    let roots = AutomationRoots::no_access();
    let result = file_access::confine(Some(&roots), || call_tool(&mut InApp { app, ctx }, name, &args));
    Ok(result.to_value())
}

#[cfg(test)]
mod tests {
    use super::{commands_of, persons_command};
    use craft::automation::{ControlRequest, Reply};
    use serde_json::{Value, json};
    use vectorcraft_engine::Session;

    use crate::{Services, VectorcraftApp};

    /// A request through the control channel: `Ok(result)` or `Err(error)`.
    fn request(app: &mut VectorcraftApp, method: &str, params: Value) -> Result<Value, String> {
        let (req, _) = ControlRequest::new(method, params);
        let Reply::Done(r) = crate::control::handle(app, &crate::testing::ui_context(), &req) else {
            panic!("{method}: expected an immediate reply")
        };
        if r["ok"] == true { Ok(r["result"].clone()) } else { Err(r["error"].as_str().unwrap_or_default().to_string()) }
    }

    /// A tool through `tool.call`: its result parsed from the text block, and whether it was an error.
    fn tool(app: &mut VectorcraftApp, name: &str, arguments: Value) -> (Value, bool) {
        let r = request(app, "tool.call", json!({"name": name, "arguments": arguments})).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = r["content"][0]["text"].as_str().unwrap_or_default().to_string();
        (serde_json::from_str(&text).unwrap_or(Value::String(text)), r["isError"] == true)
    }

    fn drawing() -> VectorcraftApp {
        let mut app = VectorcraftApp::new(Session::new(), Services::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app
    }

    /// The number of objects the open drawing holds: every node of its layer tree but the layers.
    fn objects(app: &mut VectorcraftApp) -> usize {
        fn count(nodes: &Value) -> usize {
            nodes.as_array().map_or(0, |list| list.iter().map(|n| usize::from(n["kind"] != "Layer") + count(&n["children"])).sum())
        }
        count(&request(app, "document.inspect", json!({})).unwrap()["layers"])
    }

    #[test]
    fn the_tools_draw_in_the_open_drawing_one_undo_step_each() {
        let mut app = drawing();
        let listed = request(&mut app, "tool.list", json!({})).unwrap();
        let names: Vec<&str> = listed["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"draw_shape") && names.contains(&"pathfinder") && names.contains(&"export"), "{names:?}");
        assert!(!names.contains(&"save_file") && !names.contains(&"open_file") && !names.contains(&"press_key"), "{names:?}");
        let before = objects(&mut app);
        let (made, failed) =
            tool(&mut app, "draw_shape", json!({"shape": "rectangle", "x": 20, "y": 20, "width": 100, "height": 50, "fill": "#ff0000"}));
        assert!(!failed, "{made}");
        assert!(made["id"].is_number(), "the new object is named: {made}");
        assert!(objects(&mut app) > before);
        let (_, failed) = tool(&mut app, "draw_path", json!({"points": [[10, 10], [200, 10], [200, 120]], "closed": true, "stroke": "#000000"}));
        assert!(!failed);
        let two = objects(&mut app);
        // Edit › Undo takes back one drawing tool, its fill and stroke with it.
        request(&mut app, "engine.execute", json!({"command": "edit.undo"})).unwrap();
        assert_eq!(objects(&mut app), two - 1);
        let (_, failed) = tool(&mut app, "undo", json!({}));
        assert!(!failed);
        assert_eq!(objects(&mut app), before);
    }

    #[test]
    fn exports_come_back_as_bytes_and_files_stay_the_persons() {
        let mut app = drawing();
        tool(&mut app, "draw_shape", json!({"shape": "ellipse", "x": 50, "y": 50, "width": 72, "height": 72}));
        let (svg, failed) = tool(&mut app, "export", json!({"format": "svg"}));
        assert!(!failed, "{svg}");
        assert!(svg["dataBase64"].as_str().is_some_and(|d| !d.is_empty()), "the SVG comes back in the reply: {svg}");
        let path = std::env::temp_dir().join("vc-tool-call-export.svg");
        let (wrote, failed) = tool(&mut app, "export", json!({"format": "svg", "path": path.to_string_lossy()}));
        assert!(failed, "a path is refused: {wrote}");
        assert!(!path.exists());
        let (saved, failed) = tool(&mut app, "command_run", json!({"id": "file.saveAs", "params": {}}));
        assert!(failed && saved.to_string().contains("person"), "{saved}");
        let refused = request(&mut app, "tool.call", json!({"name": "save_file", "arguments": {"path": "x.avec"}}));
        assert!(refused.is_err_and(|e| e.contains("does not run")));
    }

    #[test]
    fn the_persons_file_commands_are_told_apart_in_a_batch_too() {
        assert!(persons_command("file.save") && persons_command("file.saveAs") && persons_command("document.open") && persons_command("app.quit"));
        assert!(!persons_command("file.new") && !persons_command("document.export") && !persons_command("shape.rectangle"));
        let batch = json!({"command": "command.batch", "params": {"commands": [{"command": "shape.rectangle"}, {"command": "file.saveAs"}]}});
        assert!(commands_of("engine.execute", &batch).iter().any(|c| persons_command(c)));
        assert!(commands_of("document.inspect", &json!({})).is_empty());
    }
}
