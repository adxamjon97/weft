//! `weft mcp`: a Model Context Protocol server on stdin/stdout, so AI tools (Claude Code,
//! Cursor, ...) can write `.weft` code, check it, look at it and click through it.
//!
//! Tools: check, render, interact, fmt, schema, components, docs.

use std::io::{BufRead, Write};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

use base64::Engine as _;
use serde_json::{Value as J, json};
use weft_runtime::{Key, NodeRc, Ui};

const GUIDE: &[(&str, &str)] = &[
    ("overview", include_str!(concat!(env!("WEFT_GUIDE"), "/index.md"))),
    ("start", include_str!(concat!(env!("WEFT_GUIDE"), "/01-start.md"))),
    ("tutorial", include_str!(concat!(env!("WEFT_GUIDE"), "/02-tutorial.md"))),
    ("language", include_str!(concat!(env!("WEFT_GUIDE"), "/03-language.md"))),
    ("project", include_str!(concat!(env!("WEFT_GUIDE"), "/04-project.md"))),
    ("tools", include_str!(concat!(env!("WEFT_GUIDE"), "/05-tools.md"))),
    ("web", include_str!(concat!(env!("WEFT_GUIDE"), "/06-web.md"))),
    ("studio", include_str!(concat!(env!("WEFT_GUIDE"), "/07-studio.md"))),
    ("rust", include_str!(concat!(env!("WEFT_GUIDE"), "/08-rust.md"))),
    ("roadmap", include_str!(concat!(env!("WEFT_GUIDE"), "/09-roadmap.md"))),
];

const INSTRUCTIONS: &str = "Weft is a declarative UI language (.weft files, QML-like) compiled to Rust. \
Workflow: write .weft -> `check` (errors with line/col and hints) -> `render` (look at the PNG) -> fix. \
Style: 2-space indent, one property per line, no `;`, English names in full words, imports with the full \
path including .weft. Read `docs` topic `language` first; `schema` lists every element, property and type.";

fn tools() -> J {
    let path = json!({"type": "string", "description": "Path of the .weft file (absolute or relative to the server's folder)"});
    let text =
        json!({"type": "string", "description": "Optional: unsaved source text to use instead of the file on disk"});
    let component =
        json!({"type": "string", "description": "Optional: show only this component (uses its `preview` block)"});
    let theme = json!({"type": "string", "description": "Optional theme: weft, material, fluent, cupertino, each also -dark, or a custom theme"});
    json!([
        {
            "name": "check",
            "description": "Compile a .weft file with its imports. Returns [] when it is fine, or the error with file, line, column and message (with a 'did you mean' hint when there is one).",
            "inputSchema": {"type": "object", "properties": {"path": path, "text": text, "component": component}, "required": ["path"]}
        },
        {
            "name": "render",
            "description": "Draw a .weft file (or one component) to a PNG and return the image, so you can see the result.",
            "inputSchema": {"type": "object", "properties": {
                "path": path, "text": text, "component": component, "theme": theme,
                "width": {"type": "number"}, "height": {"type": "number"},
                "scale": {"type": "number", "description": "Pixel scale, default 1"}
            }, "required": ["path"]}
        },
        {
            "name": "interact",
            "description": "Run a .weft UI headless, perform actions in order, then return a screenshot and the requested property values. Actions: {\"click\": \"<id or visible text>\"}, {\"type\": \"text\"} (into the focused input), {\"key\": \"Enter|Tab|Backspace|Escape|Left|Right|Up|Down|Home|End|Delete\"}, {\"scroll\": \"<id or text inside the list>\", \"dy\": 200} (mouse wheel, dy > 0 scrolls down), {\"set\": {\"id\": \"<id or root>\", \"prop\": \"name\", \"value\": ...}}.",
            "inputSchema": {"type": "object", "properties": {
                "path": path, "text": text, "component": component, "theme": theme,
                "actions": {"type": "array", "items": {"type": "object"}},
                "read": {"type": "array", "items": {"type": "string"}, "description": "Properties to return, as \"prop\" (root) or \"id.prop\""}
            }, "required": ["path"]}
        },
        {
            "name": "kit",
            "description": "Weft Kit: ready components (Card, Field, SearchBar, LoginForm, StatCard, Alert, ...). Without `name`: the list with descriptions. With `name`: its properties, signals and full source. With `name` and `project`: copy it into <project>/components/ (same as `weft add`), after which it can be used by name.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string", "description": "Kit folder or component name, e.g. card or MediaCard"},
                "project": {"type": "string", "description": "Project folder to copy the component into"},
                "lang": {"type": "string", "enum": ["en", "ru", "uz"], "description": "Write the copied code in English (default), Russian or Uzbek; without it, the language of the project's main.weft"}
            }}
        },
        {
            "name": "test",
            "description": "Run UI tests in *.test.weft files (a file or a folder) headless and report each test with the failing line and reason. Test commands: mount Name|\"file.weft\" [theme \"x\"], click \"text\"|id, type \"text\", key Enter, scroll \"text\" 200, set path = value, expect path == value, expect visible|hidden \"text\", snapshot \"name\".",
            "inputSchema": {"type": "object", "properties": {
                "path": {"type": "string"},
                "filter": {"type": "string", "description": "Only tests whose name contains this"},
                "update": {"type": "boolean", "description": "Accept changed snapshots"}
            }, "required": ["path"]}
        },
        {
            "name": "fmt",
            "description": "Format .weft source in the house style (2 spaces, one member per line). Pass `text` to get it back formatted, or `path` to rewrite the file. `lang`: rewrite the code in English, Russian or Uzbek (Weft has all three: `Button { text: \"Ok\"; onClicked: ... }` = `Кнопка { текст: \"Ok\"; приНажатии: ... }`).",
            "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}, "text": {"type": "string"}, "lang": {"type": "string", "enum": ["en", "ru", "uz"]}}}
        },
        {
            "name": "schema",
            "description": "Every built-in element with its properties (name and type), signals, built-in functions and themes.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "components",
            "description": "Components visible to a .weft file (its own, imported ones and components/), with the file each comes from.",
            "inputSchema": {"type": "object", "properties": {"path": path}, "required": ["path"]}
        },
        {
            "name": "docs",
            "description": "Weft documentation in Markdown. Topics: overview, start, tutorial, language, project, tools, web, studio, rust, roadmap; without a topic: the list.",
            "inputSchema": {"type": "object", "properties": {"topic": {"type": "string"}}}
        }
    ])
}

/// Serve until stdin closes.
pub fn serve() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().split(b'\n') {
        let Ok(line) = line else { break };
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<J>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue }; // notifications need no answer
        let method = msg["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "weft", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => Ok(call(msg["params"]["name"].as_str().unwrap_or(""), &msg["params"]["arguments"])),
            _ => Err(json!({"code": -32601, "message": format!("unknown method {method}")})),
        };
        let reply = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
        };
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
    }
}

fn text_result(s: impl Into<String>, error: bool) -> J {
    json!({"content": [{"type": "text", "text": s.into()}], "isError": error})
}

/// Run one tool; a failure is reported as a tool error the model can read.
pub fn call(name: &str, a: &J) -> J {
    match run_tool(name, a) {
        Ok(v) => v,
        Err(e) => text_result(e, true),
    }
}

fn path_arg(a: &J) -> Result<PathBuf, String> {
    a["path"].as_str().map(PathBuf::from).ok_or_else(|| "missing `path`".to_string())
}

fn compile(a: &J) -> Result<weft_compiler::Compiled, String> {
    let path = path_arg(a)?;
    weft_compiler::check(&path, a["text"].as_str(), a["component"].as_str()).map_err(|e| e.rendered)
}

fn build(a: &J) -> Result<Ui, String> {
    let c = compile(a)?;
    let root = weft_interp::instantiate(std::rc::Rc::new(c.program));
    if let Some(theme) = a["theme"].as_str() {
        if weft_runtime::theme::find(theme).is_none() {
            return Err(format!("unknown theme `{theme}` (built in: {})", weft_runtime::theme::BUILTIN.join(", ")));
        }
        if root.kind() == "Window" {
            root.set("theme", theme);
        }
    }
    let mut ui = Ui::new(root);
    if let (Some(w), Some(h)) = (a["width"].as_f64(), a["height"].as_f64()) {
        ui.resize(w as f32, h as f32);
    }
    Ok(ui)
}

fn png(ui: &mut Ui, scale: f32) -> Result<J, String> {
    let pm = ui.snapshot(scale);
    let bytes = pm.encode_png().map_err(|e| e.to_string())?;
    Ok(
        json!({"type": "image", "mimeType": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(bytes)}),
    )
}

fn run_tool(name: &str, a: &J) -> Result<J, String> {
    match name {
        "check" => {
            let path = path_arg(a)?;
            let r = match weft_compiler::check(&path, a["text"].as_str(), a["component"].as_str()) {
                Ok(c) => json!({"ok": true, "files": c.deps}),
                Err(e) => json!({"ok": false, "errors": [{
                    "file": e.file, "line": e.line, "col": e.col, "endLine": e.end_line, "endCol": e.end_col,
                    "message": e.message, "rendered": e.rendered
                }]}),
            };
            Ok(text_result(r.to_string(), false))
        }
        "render" => {
            let mut ui = build(a)?;
            let img = png(&mut ui, a["scale"].as_f64().unwrap_or(1.0) as f32)?;
            let info = format!("{}x{} logical pixels", ui.width, ui.height);
            Ok(json!({"content": [img, {"type": "text", "text": info}], "isError": false}))
        }
        "interact" => {
            let mut ui = build(a)?;
            ui.snapshot(1.0); // lay out once so geometry is known
            let mut log = Vec::new();
            for act in a["actions"].as_array().cloned().unwrap_or_default() {
                if let Some(target) = act["click"].as_str() {
                    let (x, y) = click_point(&ui, target)
                        .ok_or_else(|| format!("no element with id or text `{target}` on screen"))?;
                    ui.pointer_move(x, y);
                    ui.pointer_down(x, y);
                    ui.pointer_up(x, y);
                    log.push(format!("clicked {target}"));
                } else if let Some(target) = act["scroll"].as_str() {
                    let (x, y) = click_point(&ui, target)
                        .ok_or_else(|| format!("no element with id or text `{target}` on screen"))?;
                    let dy = act["dy"].as_f64().unwrap_or(100.0) as f32;
                    ui.wheel(x, y, dy);
                    log.push(format!("scrolled {target} by {dy}"));
                } else if let Some(t) = act["type"].as_str() {
                    ui.text_input(t);
                    log.push(format!("typed {t:?}"));
                } else if let Some(k) = act["key"].as_str() {
                    let key = match k {
                        "Enter" => Key::Enter,
                        "Tab" => Key::Tab,
                        "Backspace" => Key::Backspace,
                        "Delete" => Key::Delete,
                        "Escape" => Key::Escape,
                        "Left" => Key::Left,
                        "Right" => Key::Right,
                        "Home" => Key::Home,
                        "End" => Key::End,
                        "Up" => Key::Up,
                        "Down" => Key::Down,
                        _ => return Err(format!("unknown key `{k}`")),
                    };
                    ui.key(key);
                    log.push(format!("pressed {k}"));
                } else if act.get("set").is_some() {
                    let s = &act["set"];
                    let id = s["id"].as_str().unwrap_or("root");
                    let n = if id == "root" { Some(ui.root.clone()) } else { ui.root.find(id) };
                    let n = n.ok_or_else(|| format!("no element with id `{id}`"))?;
                    let prop = s["prop"].as_str().ok_or("`set` needs `prop`")?;
                    let old = n.prop(prop).ok_or_else(|| format!("`{id}` has no property `{prop}`"))?.get_untracked();
                    n.set(prop, json_to_value(&s["value"], &old)?);
                    log.push(format!("set {id}.{prop}"));
                } else {
                    return Err(format!("unknown action {act}"));
                }
                weft_runtime::flush();
                ui.snapshot(1.0);
            }
            let mut values = serde_json::Map::new();
            for r in a["read"].as_array().cloned().unwrap_or_default() {
                let r = r.as_str().unwrap_or("");
                let (node, prop) = match r.rsplit_once('.') {
                    Some((id, p)) if ui.root.find(id).is_some() => (ui.root.find(id), p),
                    _ => (Some(ui.root.clone()), r),
                };
                let v = node.and_then(|n| n.prop(prop)).map(|p| p.get_untracked().to_string());
                values.insert(r.to_string(), v.map_or(J::Null, J::String));
            }
            let img = png(&mut ui, 1.0)?;
            let text = json!({"done": log, "values": values}).to_string();
            Ok(json!({"content": [img, {"type": "text", "text": text}], "isError": false}))
        }
        "kit" => {
            let Some(name) = a["name"].as_str() else {
                let list: Vec<J> = crate::kit::all()
                    .iter()
                    .map(|i| json!({"name": i.name, "component": i.component, "about": i.about}))
                    .collect();
                return Ok(text_result(J::Array(list).to_string(), false));
            };
            if let Some(project) = a["project"].as_str() {
                let f = crate::kit::add(
                    name,
                    std::path::Path::new(project),
                    false,
                    a["lang"].as_str().and_then(weft_syntax::lang::Lang::parse),
                )?;
                return Ok(text_result(format!("added {}", f.display()), false));
            }
            let i = crate::kit::find(name).ok_or_else(|| format!("no kit component `{name}`"))?;
            let props: Vec<J> = i
                .props
                .iter()
                .map(|p| json!({"name": p.name, "type": p.ty, "default": p.default, "doc": p.doc}))
                .collect();
            let signals: Vec<J> = i.signals.iter().map(|(sig, doc)| json!({"signal": sig, "doc": doc})).collect();
            let r = json!({"name": i.name, "component": i.component, "about": i.about, "properties": props,
                "signals": signals, "add": format!("weft add {}", i.name), "source": i.source});
            Ok(text_result(r.to_string(), false))
        }
        "test" => {
            let path = path_arg(a)?;
            let files = crate::test::find_tests(&path);
            if files.is_empty() {
                return Err(format!("no *.test.weft files in {}", path.display()));
            }
            let mut results = Vec::new();
            for f in files {
                let o = crate::test::run_file(&f, a["update"].as_bool().unwrap_or(false), a["filter"].as_str())?;
                for (name, err) in o.results {
                    results.push(json!({"file": f, "test": name, "ok": err.is_none(), "error": err}));
                }
            }
            let failed = results.iter().filter(|r| r["ok"] == false).count();
            let summary = json!({"passed": results.len() - failed, "failed": failed, "tests": results});
            Ok(text_result(summary.to_string(), failed > 0))
        }
        "fmt" => {
            let lang = a["lang"].as_str().and_then(weft_syntax::lang::Lang::parse);
            if let Some(t) = a["text"].as_str() {
                return Ok(text_result(crate::format_in(t, lang)?, false));
            }
            let path = path_arg(a)?;
            let src = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let out = crate::format_in(&src, lang)?;
            if out != src {
                std::fs::write(&path, &out).map_err(|e| e.to_string())?;
                Ok(text_result(format!("formatted {}", path.display()), false))
            } else {
                Ok(text_result("already formatted", false))
            }
        }
        "schema" => {
            let mut s: J = serde_json::from_str(&crate::schema_json()).map_err(|e| e.to_string())?;
            s["themes"] = json!(weft_runtime::schema::THEMES);
            s["themeTokens"] = json!(weft_runtime::schema::THEME_TOKENS.iter().map(|(n, _)| *n).collect::<Vec<_>>());
            s["russian"] =
                json!(weft_syntax::lang::WORDS.iter().map(|(en, ru, _)| json!([en, ru])).collect::<Vec<_>>());
            s["uzbek"] = json!(weft_syntax::lang::WORDS.iter().map(|(en, _, uz)| json!([en, uz])).collect::<Vec<_>>());
            Ok(text_result(s.to_string(), false))
        }
        "components" => {
            let c = compile(a)?;
            let mut list = Vec::new();
            for f in &c.deps {
                if let Ok(src) = std::fs::read_to_string(f) {
                    for line in src.lines() {
                        if let Some(rest) = line.strip_prefix("component ") {
                            let (name, base) = rest.split_once(':').unwrap_or((rest, ""));
                            let base = base.trim().trim_end_matches('{').trim();
                            list.push(json!({"name": name.trim(), "base": base, "file": f}));
                        }
                    }
                }
            }
            Ok(text_result(J::Array(list).to_string(), false))
        }
        "docs" => match a["topic"].as_str() {
            None | Some("") => Ok(text_result(
                format!("Topics: {}", GUIDE.iter().map(|(t, _)| *t).collect::<Vec<_>>().join(", ")),
                false,
            )),
            Some(t) => GUIDE
                .iter()
                .find(|(n, _)| *n == t)
                .map(|(_, md)| text_result(*md, false))
                .ok_or_else(|| format!("unknown topic `{t}`")),
        },
        _ => Err(format!("unknown tool `{name}`")),
    }
}

/// Where to click for `target`: an element `id`, else visible text (`text`, a tab `title`,
/// a `placeholder` or a ComboBox's `currentText`), preferring interactive elements over plain `Text`.
pub fn click_point(ui: &Ui, target: &str) -> Option<(f32, f32)> {
    let center = |r: weft_runtime::Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    if let Some(n) = ui.root.find(target)
        && weft_runtime::layout::is_shown(&n)
    {
        return Some(center(n.geom.get()));
    }
    // Options of an open ComboBox list.
    let mut option = None;
    ui.root.walk(&mut |n| {
        if option.is_none() && n.kind() == "ComboBox" && n.get("open").as_bool() {
            let opts = n.get("options");
            if let Some(i) = opts.as_list().iter().position(|o| o.as_str() == target) {
                let r = weft_runtime::layout::popup_rect(n);
                let h = weft_runtime::layout::OPTION_H;
                option = Some((r.x + r.w / 2.0, r.y + 4.0 + h * i as f32 + h / 2.0));
            }
        }
    });
    if option.is_some() {
        return option;
    }
    // Tab titles live in the TabView header.
    let mut tab = None;
    ui.root.walk(&mut |n| {
        if tab.is_none() && n.kind() == "TabView" {
            let titles: Vec<String> =
                n.children().iter().filter(|c| c.kind() == "Tab").map(|c| c.text("title")).collect();
            if let Some(i) = titles.iter().position(|t| t == target) {
                tab = weft_runtime::layout::tab_rects(n).get(i).copied();
            }
        }
    });
    if let Some(r) = tab {
        return Some(center(r));
    }
    let matches =
        |n: &NodeRc| ["text", "placeholder", "currentText"].iter().any(|p| n.prop(p).is_some() && n.text(p) == target);
    let shown = |n: &NodeRc| n.geom.get().w > 0.0 && weft_runtime::layout::is_shown(n);
    let mut hit = None;
    for pass in 0..2 {
        ui.root.walk(&mut |n| {
            if hit.is_none() && shown(n) && matches(n) && (pass == 1 || n.kind() != "Text") {
                hit = Some(center(n.geom.get()));
            }
        });
    }
    hit
}

pub fn json_to_value(j: &J, like: &weft_runtime::Value) -> Result<weft_runtime::Value, String> {
    use weft_runtime::Value as V;
    Ok(match (like, j) {
        (V::Int(_), J::Number(n)) => V::Int(n.as_i64().unwrap_or(n.as_f64().unwrap_or(0.0) as i64)),
        (V::Real(_), J::Number(n)) => V::Real(n.as_f64().unwrap_or(0.0)),
        (V::Bool(_), J::Bool(b)) => V::Bool(*b),
        (V::Color(_), J::String(s)) => V::Color(weft_runtime::value::parse_color(s)),
        (V::Enum(_), J::String(s)) => V::Enum(Box::leak(s.clone().into_boxed_str())),
        (_, J::String(s)) => V::str(s),
        (_, other) => return Err(format!("cannot set this property to {other}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter() -> String {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/counter.weft")).display().to_string()
    }

    fn text(r: &J) -> String {
        r["content"].as_array().unwrap().iter().find(|c| c["type"] == "text").unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn check_reports_error_with_hint() {
        let r = call("check", &json!({"path": counter(), "text": "Window {\n  Txt { }\n}\n"}));
        let t = text(&r);
        assert!(t.contains("did you mean `Text`"), "{t}");
        assert!(t.contains("\"line\":2"), "{t}");
    }

    #[test]
    fn interact_clicks_by_text() {
        let r = call(
            "interact",
            &json!({"path": counter(), "actions": [{"click": "+"}, {"click": "+"}, {"click": "-"}], "read": ["count"]}),
        );
        assert_eq!(r["content"][0]["type"], "image");
        assert!(text(&r).contains("\"count\":\"1\""), "{}", text(&r));
    }

    #[test]
    fn render_theme_and_errors() {
        let r = call("render", &json!({"path": counter(), "theme": "material-dark"}));
        assert_eq!(r["content"][0]["mimeType"], "image/png");
        let r = call("render", &json!({"path": counter(), "theme": "materal"}));
        assert_eq!(r["isError"], true);
    }

    #[test]
    fn runs_example_tests() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/tests");
        let r = call("test", &json!({"path": dir}));
        assert_eq!(r["isError"], false, "{}", text(&r));
        assert!(text(&r).contains("\"failed\":0"));
    }

    #[test]
    fn odd_arguments_are_no_harm() {
        let odd = [
            json!(null),
            json!(-1),
            json!(1e300),
            json!(0),
            json!(""),
            json!("ş\u{0}"),
            json!([]),
            json!([{}]),
            json!({"set": 1}),
        ];
        for scale in [-1.0, 0.0, 1e-300, 1e300] {
            let a = json!({"path": counter(), "text": "Window {}", "width": 9, "height": 1e-9, "scale": scale});
            assert_eq!(call("render", &a)["isError"], false);
        }
        for tool in ["check", "render", "kit", "test", "fmt", "schema", "components", "docs", "", "x"] {
            for v in &odd {
                call(tool, v);
                call(tool, &json!({"path": v, "text": v, "name": v, "topic": v, "lang": v}));
                call(
                    tool,
                    &json!({"path": counter(), "text": "Window { width: 20; height: 20 }", "width": v, "height": 20, "theme": v}),
                );
            }
        }
        for v in &odd {
            let actions = [
                json!({"click": v}),
                json!({"key": v}),
                json!({"type": v}),
                json!({"scroll": "x", "dy": v}),
                json!({"set": v}),
                json!({"set": {"prop": "width", "value": v}}),
                json!({"set": {"prop": "title", "value": v}}),
            ];
            for act in actions {
                let text = "Window { width: 20; height: 20; Text { text: \"x\" } }";
                call("interact", &json!({"path": counter(), "text": text, "actions": [act], "read": [v]}));
            }
        }
    }

    #[test]
    fn docs_and_fmt() {
        assert!(text(&call("docs", &json!({}))).contains("language"));
        assert!(text(&call("docs", &json!({"topic": "language"}))).len() > 1000);
        assert_eq!(text(&call("fmt", &json!({"text": "Window {\n    width: 10\n}\n"}))), "Window {\n  width: 10\n}\n");
    }
}
