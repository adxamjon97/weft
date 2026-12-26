//! Live web renderer: compile a Weft program's IR to an interactive HTML+CSS+JS page.
//!
//! Unlike the static export in `weft-runtime::web` (pixel-faithful, no behaviour),
//! this emits a page the browser lays out with flexbox and re-renders from a small
//! state object, so bindings update, `if`/`for` react and handlers run. The page changes only
//! the elements that differ (`web_live.js`). It is opt-in: `weft build --web --live`.
//!
//! Scope (phase 1): the common element and expression set. Signals with no Weft
//! handler (meant for Rust) become no-ops; Canvas/GPU and raw image files are not
//! rendered. Everything is a pure function of the state object `S`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use weft_compiler::ir::{AssignOp, BinOp, Child, Const, Expr, Handler, Node, NodeId, Program, Stmt, T, UnOp};
use weft_runtime::schema;

pub fn generate(prog: &Program, width: f32, height: f32) -> Result<String, String> {
    let theme = match prog.node(prog.root).bindings.iter().find(|(n, _)| n == "theme") {
        Some((_, Expr::Const(Const::Str(name)))) => name,
        _ => "weft",
    };
    weft_runtime::theme::set_current(theme);
    let t = weft_runtime::theme::current();
    let loops = loops_around(prog);
    let stateful = stateful_props(prog);
    let mut g = Gen {
        prog,
        handlers: Vec::new(),
        outs: out_props(prog, &stateful),
        loops,
        stateful,
        loop_scope: Vec::new(),
        around: Vec::new(),
        row: Vec::new(),
        handler_locals: Vec::new(),
        emitting: RefCell::default(),
    };
    let body = g.node_js(prog.root);
    let (init, title) = g.state_init();
    let icons = schema::ICONS
        .iter()
        .map(|(name, _)| format!("{}:{}", js_str(name), js_str(&schema::icon_svg(name).unwrap_or_default())))
        .collect::<Vec<_>>()
        .join(",");
    let ready = g.ready_js();
    let resources = g.resources();
    let persist = g.persist_init();
    let shortcut = g.signal(prog.root, "shortcut").map_or("null".into(), |k| k.to_string());
    // The part for what elements write themselves; most pages do without.
    let outs = if g.outs.is_empty() {
        String::new()
    } else {
        let mut names: Vec<&str> = g.outs.iter().map(|(_, p)| p.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        format!("const OUTS={};\n{}", js_str(&names.join(" ")), include_str!("web_outs.js"))
    };
    let rows = if g.loops.is_empty() { "" } else { include_str!("web_rows.js") };
    // The same for lists that write only the rows in view.
    let lists = if (0..prog.nodes.len()).any(|id| prog.lazy_rows(id)) { include_str!("web_lists.js") } else { "" };
    let code = if prog.nodes.iter().any(|n| n.kind == "CodeEditor") { include_str!("web_code.js") } else { "" };
    // The same for handlers of changed properties. What there is at the start is no change.
    let watched = g.watch_js();
    let (watch, first) = if watched.is_empty() {
        (String::new(), "")
    } else {
        (format!("function W(see,shown){{{watched}}}\n{}", include_str!("web_watch.js")), "_watch();")
    };
    let handlers = g
        .handlers
        .iter()
        .enumerate()
        .map(|(i, code)| format!("function h{i}(e,a,b){{{code}}}"))
        .collect::<Vec<_>>()
        .join("\n");

    Ok(format!(
        r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
 *{{margin:0;padding:0;box-sizing:border-box}}
 :root{{--bg:{bg};--text:{text};--muted:{muted};--pri:{pri};--on:{on};--surf:{surf};--line:{line}}}
 html,body{{height:100%;font:14px/1.3 Inter,-apple-system,Segoe UI,Roboto,system-ui,sans-serif;color:var(--text);accent-color:var(--pri)}}
 #app{{width:{w}px;height:{h}px;margin:0 auto;display:flex}}
 [data-n]{{--off:1;position:relative}}
 .w-win{{background:var(--bg);width:100%}}
 .w-col{{display:flex;flex-direction:column}}
 .w-row{{display:flex;flex-direction:row}}
 .w-scr>*{{flex-shrink:0}}
 .w-list{{overflow-anchor:none}}
 .w-sep>:not(:last-child)::after{{content:"";position:absolute;left:0;right:0;top:calc(100% + var(--gap)/2);height:1px;background:var(--line);opacity:.6;pointer-events:none}}
 .w-list>*{{height:var(--row)!important;min-height:0}}
 .w-text{{align-content:center}}
 .w-sel{{-webkit-user-select:text;user-select:text;cursor:text}}
 .w-text:empty::before{{content:"\200b"}}
 .w-btn{{border:{edge};border-radius:{radius}px;padding:7px 14px;min-height:32px;background:var(--surf);color:{label};cursor:pointer;font:inherit;display:inline-flex;align-items:center;justify-content:center;white-space:pre}}
 .w-pri{{border:none;background:var(--pri);color:var(--on);font-weight:700}}
 .w-in{{font:inherit;outline:none;color:inherit;background:var(--surf);border:1px solid var(--line);border-radius:6px;padding:7px 10px}}
 :focus-visible{{outline:2px solid var(--pri);outline-offset:2px}}
 .w-dlg:focus{{outline:none}}
 [inert]{{--off:.5;opacity:.5}}
 [data-calm],[data-calm] *{{transition:none!important}}
 @media (prefers-reduced-motion:reduce){{[data-n]{{transition:none!important}}}}
 label.w-ck{{display:inline-flex;align-items:center;gap:8px;cursor:pointer;user-select:none}}
 .w-tabs{{display:flex;flex-direction:row;height:38px;flex:none;border-bottom:1px solid var(--line)}}
 .w-tab{{border:none;background:none;cursor:pointer;font:inherit;padding:0 16px;margin-bottom:-1px;color:var(--muted)}}
 .w-tab[aria-selected=true]{{color:var(--pri);border-bottom:2px solid var(--pri)}}
 .w-icon{{display:inline-flex;align-items:center;justify-content:center}}
 .w-icon svg{{width:100%;height:100%}}
 textarea.w-in{{resize:none}}
 .w-code{{display:flex;overflow:hidden;background:#1f1f1f;color:#d4d4d4;font-family:'JetBrains Mono',ui-monospace,monospace;line-height:round(1.5em,1px)}}
 .w-code textarea{{border:none;outline:none;resize:none;background:none;color:inherit;font:inherit;white-space:pre;tab-size:4}}
 .w-code textarea::selection{{background:var(--sel)}}
 .w-prog{{position:relative;height:8px;border-radius:4px;background:var(--line);overflow:hidden;min-width:120px}}
 .w-prog>span{{display:block;height:100%;background:var(--pri);border-radius:4px}}
 .w-line{{background:var(--line);align-self:stretch}}
 .w-dlg{{position:fixed;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;z-index:100;background:rgba(0,0,0,0.6)}}
</style></head><body>
<div id="app"></div>
<script>
"use strict";
const S = {{}};
const ICONS = {{{icons}}};
{init}
{handlers}
function _t(x){{return x==null?'':String(x)}}
function _esc(x){{x=_t(x);return !/[&"<]/.test(x)?x:x.replace(/&/g,'&amp;').replace(/"/g,'&quot;').replace(/</g,'&lt;')}}
function _tip(x){{x=_t(x);return x&&' title="'+_esc(x)+'"'}}
function _name(x,role){{x=_t(x);return x&&(role&&' role="'+role+'"')+' aria-label="'+_esc(x)+'"'}}
function _col(c){{var m=String(c).match(/rgba?\(([^)]+)\)/);if(m){{var p=m[1].split(',');return[+p[0]||0,+p[1]||0,+p[2]||0,p[3]==null?1:+p[3]]}}var h=String(c).replace('#','');if(h.length>=6)return[parseInt(h.slice(0,2),16),parseInt(h.slice(2,4),16),parseInt(h.slice(4,6),16),h.length>=8?parseInt(h.slice(6,8),16)/255:1];return[0,0,0,1]}}
function _cs(a){{return'rgba('+Math.round(a[0])+','+Math.round(a[1])+','+Math.round(a[2])+','+(+a[3]).toFixed(3)+')'}}
function _shade(c,t,m){{var a=_col(c);m=Math.min(Math.max(m,0),1);return _cs([a[0]+(t-a[0])*m,a[1]+(t-a[1])*m,a[2]+(t-a[2])*m,a[3]])}}
function _mix(x,y,t){{var a=_col(x),b=_col(y);t=Math.min(Math.max(t,0),1);return _cs([a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,a[2]+(b[2]-a[2])*t,a[3]+(b[3]-a[3])*t])}}
function _alpha(c,v){{var a=_col(c);a[3]=Math.min(Math.max(v,0),1);return _cs(a)}}
function _rgb(r,g,b,al){{return _cs([r,g,b,al==null?1:al])}}
function _a(h,a){{return h.replace(/^<[a-z]+/,function(m){{return m+a}})}}
function _len(x){{return x==null?0:x.length==null?Object.keys(x).length:x.length}}
function _ix(x){{return x==null||x===''?-1:x}}
function V(){{return {body}}}
const SHORTCUT={shortcut};
{script}{rows}{outs}{lists}{code}{watch}
{persist}{first}{resources}{ready}R();
</script></body></html>
"#,
        bg = css_color(t.background),
        text = css_color(t.text),
        muted = css_color(t.muted),
        pri = css_color(t.primary),
        on = css_color(t.on_primary),
        surf = css_color(t.surface),
        line = css_color(t.border),
        edge = if t.outlined { "1px solid var(--line)" } else { "none" },
        label = if t.outlined { "inherit" } else { "var(--pri)" },
        radius = t.radius,
        w = width as i32,
        h = height as i32,
        script = include_str!("web_live.js"),
    ))
}

struct Gen<'a> {
    prog: &'a Program,
    handlers: Vec<String>,
    /// Props that change at runtime (two-way targets and assignment targets): held in `S`.
    /// Every other bound prop is derived and recomputed inline on each render.
    stateful: HashSet<(NodeId, String)>,
    /// Props that an element writes itself (`hovered`) and something reads. Their values are in `S`
    /// too, with the row in the key.
    outs: HashSet<(NodeId, String)>,
    /// The items of the loops around an element, for those inside loops.
    loops: HashMap<NodeId, Vec<u32>>,
    /// Loop locals (item/index ids) in scope at the element currently being emitted, so a
    /// delegated event handler can be given their per-row values (via a `data-le` attribute).
    loop_scope: Vec<u32>,
    /// The items of all loops around the element being emitted.
    around: Vec<u32>,
    /// Items of the loops right around the element being emitted: they tell its row from others.
    row: Vec<u32>,
    /// While a handler body is being emitted: the loop locals to read from `_L` instead of the
    /// render-time `L<id>` closure variables, which do not exist in the delegated handler.
    handler_locals: Vec<u32>,
    /// The signals whose handlers are being written out.
    emitting: RefCell<Vec<(NodeId, String)>>,
}

/// What the user changes in an element, and its value at the start.
fn user_props(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "TextInput" | "TextArea" | "CodeEditor" => &[("text", "''")],
        "Checkbox" | "Switch" | "RadioButton" => &[("checked", "false")],
        "Slider" => &[("value", "0")],
        "ComboBox" => &[("currentIndex", "-1"), ("currentText", "''")],
        "TabView" => &[("currentIndex", "0")],
        _ => &[],
    }
}

/// What works without being seen: it starts with the page, or with its row.
const RESOURCES: [&str; 3] = ["Http", "Timer", "WebSocket"];

/// Collect the props that are mutated at runtime: two-way targets, handler assignment targets and
/// what the user changes in elements that do not follow a binding.
fn stateful_props(prog: &Program) -> HashSet<(NodeId, String)> {
    let mut set = HashSet::new();
    for (id, node) in prog.nodes.iter().enumerate() {
        for (name, _) in user_props(node.kind) {
            // The text of the chosen option follows from its number.
            if *name == "currentText" {
                continue;
            }
            let own = node.bindings.iter().find(|(n, _)| n == name).is_none_or(|(_, e)| matches!(e, Expr::Const(_)));
            // The browser keeps what is typed or ticked, but not the tab.
            let own = own || node.kind == "TabView";
            if own && !node.two_way.iter().any(|(p, _, _)| p == name) {
                set.insert((id, name.to_string()));
            }
        }
        for (_, tn, tp) in &node.two_way {
            set.insert((*tn, tp.clone()));
        }
        for h in &node.handlers {
            collect_assign_targets(&h.body, &mut set);
        }
        // An Http node's outputs are written by the fetch, so bindings must read them from `S`.
        if node.kind == "Http" {
            for p in ["response", "loading", "status", "ok"] {
                set.insert((id, p.to_string()));
            }
        }
        // A Timer's `ticks` is written by the interval, so bindings read it from `S`.
        if node.kind == "Timer" {
            set.insert((id, "ticks".to_string()));
        }
        // A WebSocket's outputs are written by the socket events, so bindings read them from `S`;
        // `send` is written by the user and dispatched to the socket.
        if node.kind == "WebSocket" {
            for p in ["connected", "message", "send"] {
                set.insert((id, p.to_string()));
            }
        }
        // A @persist property is written on load, so it lives in `S`.
        for cp in node.custom_props.iter().filter(|p| p.persist) {
            set.insert((id, cp.name.clone()));
        }
        // Every `store` property is mutable global state, read reactively and written from handlers.
        if node.kind == "Store" {
            for cp in &node.custom_props {
                set.insert((id, cp.name.clone()));
            }
        }
    }
    set
}

fn collect_assign_targets(stmts: &[Stmt], set: &mut HashSet<(NodeId, String)>) {
    for s in stmts {
        match s {
            Stmt::Assign { node, prop, .. } => {
                set.insert((*node, prop.clone()));
            }
            Stmt::If { then, otherwise, .. } => {
                collect_assign_targets(then, set);
                collect_assign_targets(otherwise, set);
            }
            Stmt::Expr(_) | Stmt::Return => {}
        }
    }
}

impl Gen<'_> {
    /// Collect initial state assignments and the window title.
    fn state_init(&self) -> (String, String) {
        let mut out = String::new();
        let mut title = "Weft".to_string();
        for (id, node) in self.prog.nodes.iter().enumerate() {
            // A row starts by itself: reading gives the first value until there is another.
            if self.loops.contains_key(&id) && !node.custom_props.iter().any(|p| p.persist) {
                continue;
            }
            for (name, start) in user_props(node.kind) {
                if self.stateful.contains(&(id, name.to_string())) {
                    out.push_str(&format!("S[{}]={start};\n", js_str(&key(id, name))));
                }
            }
            for p in schema::element(node.kind).into_iter().flat_map(|d| d.all_props()).map(|p| p.name) {
                let known = self.bound(id, p).is_some() || user_props(node.kind).iter().any(|(u, _)| *u == p);
                if !known && self.stateful.contains(&(id, p.to_string())) {
                    out.push_str(&format!("S[{}]={};\n", js_str(&key(id, p)), default_js(node, p)));
                }
            }
            for cp in node.custom_props.iter().filter(|p| self.bound(id, &p.name).is_none()) {
                out.push_str(&format!("S[{}]={};\n", js_str(&key(id, &cp.name)), empty_js(&cp.ty)));
            }
            for (name, expr) in &node.bindings {
                // Reactive state: a property that is a plain value we can seed.
                if name == "title"
                    && id == self.prog.root
                    && let Expr::Const(Const::Str(s)) = expr
                {
                    title = s.clone();
                }
                // Seed only runtime state (mutated props). Derived bindings are recomputed
                // inline on each render, and loop-local initialisers are per-iteration.
                if !self.stateful.contains(&(id, name.clone())) || !fixed(expr) {
                    continue;
                }
                out.push_str(&format!("S[{}]={};\n", js_str(&key(id, name)), self.expr_js(expr)));
            }
        }
        (out, esc_js(&title))
    }

    /// JS expression (a string) that builds this node's HTML from the current state.
    fn node_js(&mut self, id: NodeId) -> String {
        let node = self.prog.node(id);
        let kind = node.kind;
        // Rows of a list are told apart by their items, everything else by its number.
        let row = std::mem::take(&mut self.row);
        let in_loop = self.loops.contains_key(&id);
        if in_loop && RESOURCES.contains(&kind) {
            let start = self.resource_js(id);
            self.row = row;
            return format!("_once({},function(_here){{{start}}})", self.slot_js(id, "start"));
        }
        let lazy = self.prog.lazy_rows(id);
        let children = match &node.children[..] {
            [Child::For { model, item, index, body, .. }] if lazy => {
                let (m, f) = self.rows_js(model, *item, *index, None, body);
                let num = |v: String, d: &str| if v == "''" { d.to_string() } else { v };
                let size = num(self.prop_js(id, "rowHeight"), "0");
                let gap = num(self.prop_js(id, "spacing"), "0");
                format!("_win({},{size},{gap},{m},{f})", self.slot_js(id, "win"))
            }
            children => self.children_js(children),
        };
        let style = self.style_js(id);
        // Any container or leaf (not just Button) may carry an `onClicked`; wire it for delegation.
        let mut click = if kind == "Button" { String::new() } else { self.handler_attr(id, "clicked") };
        if !click.is_empty() {
            // Reached with Tab, pressed with Enter and Space.
            click.push_str(" tabindex=\\\"0\\\" role=\\\"button\\\"");
        }
        let input = self.input_attr(id);
        // The element that is called so lies inside the outer one.
        let inner = self.name_attr(id, "").map(|n| format!("'+{n}+'")).unwrap_or_default();

        let html = match kind {
            "Window" => format!("'<div class=\\\"w-col w-win\\\" style=\"'+{style}+'\">'+{children}+'</div>'"),
            "Column" => format!("'<div class=\\\"w-col\\\" style=\"'+{style}+'\"{click}>'+{children}+'</div>'"),
            "Row" => format!("'<div class=\\\"w-row\\\" style=\"'+{style}+'\"{click}>'+{children}+'</div>'"),
            "Text" => {
                let text = self.prop_js(id, "text");
                let sel = self.class_if(id, "selectable", "w-sel");
                format!("'<div class=\\\"w-text{sel}\\\" style=\"'+{style}+'\"{click}>'+_esc({text})+'</div>'")
            }
            "Button" => {
                let text = self.prop_js(id, "text");
                let c = self.handler_attr(id, "clicked");
                let pri = self.class_if(id, "primary", "w-pri");
                format!("'<button class=\\\"w-btn{pri}\\\" style=\"'+{style}+'\"{c}>'+_esc({text})+'</button>'")
            }
            "TextInput" => {
                let val = self.prop_js(id, "text");
                let ph = self.prop_js(id, "placeholder");
                format!(
                    "'<input class=\\\"w-in\\\" type=\\\"text\\\" style=\"'+{style}+'\"{input} value=\\\"'+_esc({val})+'\\\" placeholder=\\\"'+_esc({ph})+'\\\">'"
                )
            }
            "Checkbox" | "Switch" => {
                let text = self.prop_js(id, "text");
                let checked = self.prop_js(id, "checked");
                let role = if kind == "Switch" { " role=\\\"switch\\\"" } else { "" };
                format!(
                    "'<label class=\\\"w-ck\\\" style=\"'+{style}+'\"><input type=\\\"checkbox\\\"{role}{input}{inner} '+(({checked})?'checked':'')+'>'+_esc({text})+'</label>'"
                )
            }
            "Rectangle" => format!("'<div class=\\\"w-col\\\" style=\"'+{style}+'\"{click}>'+{children}+'</div>'"),
            // A modal overlay: a fixed, centered scrim with the content, shown only when `open`.
            "Dialog" => {
                let open = self.prop_js(id, "open");
                format!(
                    "(({open})?'<div class=\\\"w-dlg\\\" role=\\\"dialog\\\" aria-modal=\\\"true\\\" tabindex=\\\"-1\\\" style=\"'+{style}+'\">'+{children}+'</div>':'')"
                )
            }
            "TabView" => {
                let current = self.prop_js(id, "currentIndex");
                self.handler_locals = self.loop_scope.clone();
                let (slot, was) = (self.slot_js(id, "currentIndex"), self.prop_js(id, "currentIndex"));
                self.handler_locals.clear();
                let tabs: Vec<NodeId> = node
                    .children
                    .iter()
                    .filter_map(|c| match c {
                        Child::Node(n) if self.prog.node(*n).kind == "Tab" => Some(*n),
                        _ => None,
                    })
                    .collect();
                let mut heads = Vec::new();
                let mut bodies = Vec::new();
                for (i, tid) in tabs.iter().enumerate() {
                    let title = self.prop_js(*tid, "title");
                    let changed = self.signal_code(id, "changed").unwrap_or_default();
                    let hk = self.push_handler(format!("if(({was}||0)==={i})return;a={i};S[{slot}]=a;{changed}"));
                    let row = self.row_attr();
                    heads.push(format!(
                        "'<button class=\\\"w-tab\\\" role=\\\"tab\\\" data-c=\\\"{hk}\\\"{row} aria-selected=\\\"'+(({current}||0)==={i})+'\\\">'+_esc({title})+'</button>'"
                    ));
                    bodies.push(format!("function(){{return {}}}", self.node_js(*tid)));
                }
                let head = if heads.is_empty() { "''".to_string() } else { heads.join("+") };
                let body = if bodies.is_empty() {
                    "''".to_string()
                } else {
                    format!("([{}][{current}||0]||String)()", bodies.join(","))
                };
                format!(
                    "'<div class=\\\"w-col\\\" style=\"'+{style}+'\"><div class=\\\"w-tabs\\\" role=\\\"tablist\\\"{inner}>'+{head}+'</div>'+{body}+'</div>'"
                )
            }
            "Navigator" => {
                // Show the Screen whose `name` matches `route`, else the first screen.
                let route = self.prop_js(id, "route");
                let screens: Vec<NodeId> = node
                    .children
                    .iter()
                    .filter_map(|c| match c {
                        Child::Node(n) if self.prog.node(*n).kind == "Screen" => Some(*n),
                        _ => None,
                    })
                    .collect();
                let names: Vec<String> = screens.iter().map(|s| self.prop_js(*s, "name")).collect();
                let bodies: Vec<String> =
                    screens.iter().map(|s| format!("function(){{return {}}}", self.node_js(*s))).collect();
                let body = if bodies.is_empty() {
                    "''".to_string()
                } else {
                    format!(
                        "(function(){{var _r={route};var _i=[{}].indexOf(_r);if(_i<0)_i=0;return [{}][_i]();}})()",
                        names.join(","),
                        bodies.join(",")
                    )
                };
                format!("'<div class=\\\"w-col\\\" style=\"'+{style}+'\">'+{body}+'</div>'")
            }
            "Screen" => format!("'<div class=\\\"w-col\\\" style=\"'+{style}+'\">'+{children}+'</div>'"),
            // Non-visual data resource: renders nothing; the fetch runs from the init script.
            "Http" => "''".to_string(),
            "WebSocket" => "''".to_string(),
            // Non-visual: renders nothing; the interval runs from the init script.
            "Timer" => "''".to_string(),
            // A page cannot see paths of files, so there is nothing to give.
            "FileDialog" => "''".to_string(),
            "Slider" => {
                let val = self.prop_js(id, "value");
                let min = self.prop_js(id, "min");
                let max = Some(self.prop_js(id, "max")).filter(|m| m != "''").unwrap_or("1".into());
                format!(
                    "'<input type=\\\"range\\\" style=\"'+{style}+'\"{input} step=\\\"any\\\" min=\\\"'+_t({min})+'\\\" max=\\\"'+_t({max})+'\\\" value=\\\"'+_t({val})+'\\\">'"
                )
            }
            "ProgressBar" => {
                // Defaults match the native element: min 0, max 1 when not set.
                let dflt = |p: String, d: &str| if p == "''" { d.to_string() } else { p };
                let val = dflt(self.prop_js(id, "value"), "0");
                let min = dflt(self.prop_js(id, "min"), "0");
                let max = dflt(self.prop_js(id, "max"), "1");
                // Fill fraction = (value-min)/(max-min), clamped; recomputed on every render.
                format!(
                    "(function(v,lo,hi){{var k=hi>lo?Math.max(0,Math.min(1,(v-lo)/(hi-lo))):0;return '<div class=\\\"w-prog\\\" role=\\\"progressbar\\\" aria-valuenow=\\\"'+v+'\\\" aria-valuemin=\\\"'+lo+'\\\" aria-valuemax=\\\"'+hi+'\\\" style=\"'+{style}+'\"><span style=\\\"width:'+(k*100)+'%\\\"></span></div>'}})(Number({val}),Number({min}),Number({max}))"
                )
            }
            "RadioButton" => {
                // One group, or one parent, has one chosen button.
                let parent = node.parent.unwrap_or(0);
                let parent = match self.place_js(parent) {
                    p if p.is_empty() => format!("'p{parent}'"),
                    p => format!("('p{parent}'+{p})"),
                };
                let group = match self.prop_js(id, "group") {
                    g if g == "''" => parent,
                    g => format!("({g}||{parent})"),
                };
                let text = self.prop_js(id, "text");
                let checked = self.prop_js(id, "checked");
                format!(
                    "'<label class=\\\"w-ck\\\" style=\"'+{style}+'\"><input type=\\\"radio\\\"{input}{inner} name=\\\"'+_esc({group})+'\\\" '+(({checked})?'checked':'')+'>'+_esc({text})+'</label>'"
                )
            }
            "ComboBox" => {
                let opts = self.prop_js(id, "options");
                let idx = self.prop_js(id, "currentIndex");
                let hint = self.prop_js(id, "placeholder");
                format!(
                    "'<select class=\\\"w-in\\\" style=\"'+{style}+'\"{input}>'+(function(l,c){{return (c<0?'<option value=\\\"-1\\\" selected disabled hidden>'+_esc({hint})+'</option>':'')+l.map(function(o,i){{return '<option value=\\\"'+i+'\\\"'+(i===c?' selected':'')+'>'+_esc(o)+'</option>'}}).join('')}})(({opts})||[],_ix({idx}))+'</select>'"
                )
            }
            "TextArea" => {
                let (ph, val) = (self.prop_js(id, "placeholder"), self.prop_js(id, "text"));
                format!(
                    "'<textarea class=\\\"w-in\\\" style=\"'+{style}+'\"{input} placeholder=\\\"'+_esc({ph})+'\\\">\\n'+_esc({val})+'</textarea>'"
                )
            }
            "CodeEditor" => {
                let code = self.code_js(id);
                let (val, locked) = (self.prop_js(id, "text"), self.prop_js(id, "readOnly"));
                let row = if input.contains("data-le") { String::new() } else { self.row_attr() };
                let (caret, picked) = (self.look_js(id, "caretColor"), self.look_js(id, "selectionColor"));
                format!(
                    "'<div class=\\\"w-code\\\" style=\"'+{style}+'\"><textarea spellcheck=\\\"false\\\" wrap=\\\"off\\\"{input}{row}{inner} data-code=\\\"'+_esc(JSON.stringify({code}))+'\\\" style=\\\"caret-color:'+{caret}+';--sel:'+{picked}+'\\\"'+(({locked})?' readonly':'')+'>\\n'+_esc({val})+'</textarea></div>'"
                )
            }
            "Icon" => {
                let name = self.prop_js(id, "name");
                // Resolve the icon at runtime from a name->SVG map baked into the page.
                format!("'<span class=\\\"w-icon\\\" style=\"'+{style}+'\"{click}>'+(ICONS[{name}]||'')+'</span>'")
            }
            "Svg" | "Image" => {
                let src = self.prop_js(id, "source");
                format!(
                    "(function(s){{return s.indexOf('<')===0?'<span class=\\\"w-icon\\\" style=\"'+{style}+'\"{click}>'+s+'</span>':'<img style=\"'+{style}+'\"{click} src=\\\"'+_esc(s)+'\\\">'}})({src})"
                )
            }
            "Spacer" => "'<div style=\\\"flex:1 1 0\\\"></div>'".to_string(),
            "Divider" => format!("'<div class=\\\"w-line\\\" style=\"'+{style}+'\"></div>'"),
            "ScrollView" | "ListView" => {
                let mut at = self.scroll_attr(id);
                if lazy {
                    at.push_str(&format!(" data-win=\\\"'+{}+'\\\"", self.slot_js(id, "win")));
                }
                let rows = if self.css(id, "rowHeight").is_some() { " w-list" } else { "" };
                let lines = match self.prop_js(id, "separators") {
                    _ if kind == "ScrollView" => String::new(),
                    v if v == "''" || v == "true" => " w-sep".into(),
                    v => format!("'+(({v})?' w-sep':'')+'"),
                };
                format!("'<div class=\\\"w-col w-scr{rows}{lines}\\\"{at} style=\"'+{style}+'\">'+{children}+'</div>'")
            }
            _ => format!("'<div class=\\\"w-col\\\" style=\"'+{style}+'\">'+{children}+'</div>'"),
        };
        let attrs = self.common_attrs(id, &row);
        let mut html = match html.strip_prefix("'<").and_then(|h| h.split_once(' ')) {
            Some((tag, rest)) => format!("'<{tag}'+{attrs}+' {rest}"),
            None => format!("_a({html},{attrs})"),
        };
        if !row.is_empty() {
            html = format!("_row({html})");
        }
        self.row = row;
        // `visible: false` removes the element (as in native layout); a bound expression
        // is evaluated on every render, so toggling visibility just works.
        let html = match self.prop_js(id, "visible") {
            v if v == "''" => html,
            v => format!("(({v})?{html}:'')"),
        };
        match self.on_ready(id) {
            code if in_loop && !code.is_empty() => {
                format!("(_once({},function(){{{code}}})+{html})", self.slot_js(id, "start"))
            }
            _ => html,
        }
    }

    fn children_js(&mut self, children: &[Child]) -> String {
        if children.is_empty() {
            return "''".into();
        }
        let parts: Vec<String> = children.iter().map(|c| self.child_js(c)).collect();
        parts.join("+")
    }

    fn child_js(&mut self, child: &Child) -> String {
        match child {
            Child::Node(id) => self.node_js(*id),
            Child::If { cond, then, otherwise } => {
                let c = self.expr_js(cond);
                let t = self.children_js(then);
                let e = self.children_js(otherwise);
                format!("(({c})?({t}):({e}))")
            }
            Child::For { model, item, index, filter, body } => {
                let (m, f) = self.rows_js(model, *item, *index, filter.as_ref(), body);
                format!("({m}).map({f}).join('')")
            }
            Child::Slot => "''".to_string(),
        }
    }

    /// The model of a `for` and the function that writes a row, as JS.
    fn rows_js(
        &mut self,
        model: &Expr,
        item: u32,
        index: Option<u32>,
        filter: Option<&Expr>,
        body: &[Child],
    ) -> (String, String) {
        let mut m = self.expr_js(model);
        let ids: Vec<String> = (0..self.prog.nodes.len())
            .filter(|id| self.loops.get(id).is_some_and(|l| l.contains(&item)) && self.has_state(*id))
            .map(|id| id.to_string())
            .collect();
        if !ids.is_empty() {
            let at = self.around.iter().map(|i| format!("+\":\"+I{i}")).collect::<String>();
            m = format!("_trim({m},{item},\"\"{at},[{}])", ids.join(","));
        }
        // Loop locals are in scope while emitting the body, so handlers inside can capture
        // their per-row values.
        self.loop_scope.push(item);
        self.row.push(item);
        self.around.push(item);
        self.loop_scope.extend(index);
        let b = self.children_js(body);
        self.row.pop();
        self.around.pop();
        self.loop_scope.truncate(self.loop_scope.len() - 1 - index.iter().len());
        // `I<item>` is the place in the model, `L<index>` the same under the program's name.
        let idx = index.map(|i| format!("var L{i}=I{item};")).unwrap_or_default();
        // With a filter, items that fail it render as '' — this keeps each surviving item's
        // original index, matching the native backend.
        let b = match filter {
            Some(f) => format!("({})?({b}):''", self.expr_js(f)),
            None => b,
        };
        (m, format!("function(L{item},I{item}){{{idx}return {b}}}"))
    }

    /// Whether `S` holds something for each row this element is in.
    fn has_state(&self, id: NodeId) -> bool {
        let node = self.prog.node(id);
        self.outs.iter().chain(&self.stateful).any(|(n, _)| *n == id)
            || RESOURCES.contains(&node.kind)
            || self.prog.lazy_rows(id)
            || node.handlers.iter().any(|h| h.signal == "ready")
    }

    /// Inline-style JS string for a node: what is constant is text, the rest is computed on
    /// every render. A value the program has not given yet makes a rule the browser skips.
    fn style_js(&self, id: NodeId) -> String {
        let node = self.prog.node(id);
        let kind = node.kind;
        let layout = schema::element(kind).map(|d| d.layout);
        let get = |name: &str| self.css(id, name);
        let lit = |s: &str| Css::Text(s.to_string());
        let mut st = Style::default();

        if layout == Some(schema::Layout::Leaf) && !matches!(kind, "Text" | "CodeEditor") {
            st.text("flex-shrink:0;");
        }
        for (prop, css) in [
            ("width", "width:"),
            ("height", "height:"),
            ("minWidth", "min-width:"),
            ("maxWidth", "max-width:"),
            ("minHeight", "min-height:"),
            ("maxHeight", "max-height:"),
            ("margin", "margin:"),
            ("padding", "padding:"),
            ("spacing", "gap:"),
            ("font.size", "font-size:"),
        ] {
            // The window is as big as its place in the page.
            if let Some(v) = get(prop).filter(|_| kind != "Window" || !matches!(prop, "width" | "height")) {
                st.put([lit(css), v, lit("px;")]);
            }
        }
        // Placed by hand: out of the flow, from the corner of the parent.
        let (x, y) = (get("x"), get("y"));
        if x.is_some() || y.is_some() {
            let or0 = |v: Option<Css>| v.unwrap_or(lit("0"));
            st.put([lit("position:absolute;left:"), or0(x), lit("px;top:"), or0(y), lit("px;")]);
        }
        if let Some(ar) = get("aspectRatio") {
            st.put([lit("aspect-ratio:"), ar.positive("auto"), lit(";")]);
        }
        // What takes the free space, or scrolls, may also be squeezed.
        let squeezed = matches!(kind, "ScrollView" | "ListView" | "TabView" | "CodeEditor" | "Tab");
        let grow = get("grow").or((kind == "Tab").then(|| lit("1")));
        if squeezed || grow.as_ref().is_some_and(|g| !matches!(g, Css::Text(t) if t == "0")) {
            for (prop, css) in [("minWidth", "min-width:0;"), ("minHeight", "min-height:0;")] {
                if get(prop).is_none() {
                    st.text(css);
                }
            }
        }
        if let Some(g) = grow {
            st.put([lit("flex-grow:"), g, lit(";")]);
        }
        st.flag(get("clip"), "overflow:hidden;", "");
        match kind {
            "Text" => {
                let wrap = get("wrap").unwrap_or(lit("false"));
                let lines = get("maxLines").filter(|l| !matches!(l, Css::Text(t) if t == "0"));
                match &lines {
                    Some(_) => st.text("white-space:pre-wrap;"),
                    None => st.flag(Some(wrap), "white-space:pre-wrap;", "white-space:pre;"),
                }
                if let Some(l) = lines {
                    // `none` makes no clamp, and a box of one block looks the same.
                    st.text("display:-webkit-box;-webkit-box-orient:vertical;overflow:hidden;");
                    st.put([lit("-webkit-line-clamp:"), l.positive("none"), lit(";")]);
                }
                st.flag(get("font.italic"), "font-style:italic;", "");
                st.flag(get("font.bold"), "font-weight:700;", "");
                // The native font has no bold either.
                st.flag(get("font.mono"), "font-family:'JetBrains Mono',ui-monospace,monospace;font-weight:400;", "");
                if let Some(v) = get("font.letterSpacing") {
                    st.put([lit("letter-spacing:"), v, lit("px;")]);
                }
                if let Some(v) = get("font.lineHeight") {
                    // 0: as usual.
                    st.put([
                        lit("line-height:"),
                        v.map(
                            |t| if t == "0" { "1.3".into() } else { format!("{t}px") },
                            |j| format!("(({j})>0?({j})+\"px\":1.3)"),
                        ),
                    ]);
                    st.text(";");
                }
                if let Some(v) = get("textAlign") {
                    st.put([lit("text-align:"), v, lit(";")]);
                }
            }
            "Icon" => {
                let size = get("size").unwrap_or(lit("20"));
                for (prop, css) in [("width", "width:"), ("height", "height:")] {
                    if get(prop).is_none() {
                        st.put([lit(css), size.clone(), lit("px;")]);
                    }
                }
            }
            "Image" => {
                if let Some(v) = get("fit") {
                    st.put([lit("object-fit:"), v, lit(";")]);
                }
            }
            "Divider" => {
                let t = get("thickness").unwrap_or(lit("1"));
                let side = get("vertical").unwrap_or(lit("false")).map(
                    |v| if v == "true" { "width:" } else { "height:" }.into(),
                    |j| format!("(({j})?\"width:\":\"height:\")"),
                );
                st.put([side, t, lit("px;")]);
            }
            "Row" | "Column" => st.flag(get("wrap"), "flex-wrap:wrap;", ""),
            "Grid" => {
                let cols = get("columns").unwrap_or(lit("2"));
                st.put([lit("display:grid;grid-template-columns:repeat("), cols, lit(",1fr);")]);
            }
            "ScrollView" | "ListView" => {
                st.text("overflow:auto;");
                if let Some(h) = get("rowHeight") {
                    st.put([lit("--row:"), h, lit("px;")]);
                }
                if kind == "ListView" {
                    st.put([lit("--gap:"), get("spacing").unwrap_or(lit("0")), lit("px;")]);
                }
            }
            _ => {}
        }
        let align = get("align");
        if let Some(a) = &align {
            st.put([lit("align-items:"), a.clone(), lit(";")]);
        }
        if let Some(j) = get("justify") {
            let j = j.map(
                |t| if matches!(&*t, "between" | "around") { format!("space-{t}") } else { t },
                |j| format!("({j}).replace(/^(between|around)$/,\"space-$1\")"),
            );
            st.put([lit("justify-content:"), j, lit(";")]);
        } else if layout == Some(schema::Layout::Stack)
            && let Some(a) = align
        {
            // `align: center` of a stack puts its children in the middle both ways.
            st.flag(
                Some(a.map(|t| (t == "center").to_string(), |j| format!("({j})===\"center\""))),
                "justify-content:center;",
                "",
            );
        }
        self.box_css(id, &mut st);

        let ink = match kind {
            "Window" | "CodeEditor" => Some(("background:", "background")),
            "Rectangle" | "Divider" | "Canvas" => Some(("background:", "color")),
            "Text" | "Icon" | "Svg" => Some(("color:", "color")),
            _ => None,
        };
        if let Some((css, prop)) = ink
            && let Some(c) = get(prop)
        {
            st.put([lit(css), c, lit(";")]);
        }
        if kind == "CodeEditor"
            && let Some(c) = get("color")
        {
            st.put([lit("color:"), c, lit(";")]);
        }
        if kind == "Dialog"
            && let Some(c) = get("scrim")
        {
            st.put([lit("background:"), c, lit(";")]);
        }
        if matches!(kind, "Rectangle" | "Window") {
            self.gradient_css(id, &mut st);
        }

        if matches!(kind, "Button" | "TextInput") {
            st.flag(get("flat"), "background:none;border-color:transparent;border-radius:inherit;", "");
        }

        // `animate prop: ms easing` -> a CSS transition so the browser eases the change.
        let eased: Vec<String> = node
            .animations
            .iter()
            .map(|(prop, ms, easing)| {
                let css = match prop.as_str() {
                    "color" if matches!(kind, "Text" | "Icon" | "Svg") => "color",
                    "color" | "background" => "background-color",
                    "border.color" => "border-color",
                    "border.width" => "border-width",
                    "radius" => "border-radius",
                    p if p.starts_with("shadow") => "box-shadow",
                    p if p.starts_with("gradient") => "background-image",
                    p => p,
                };
                format!("{css} {ms}ms {}", css_easing(easing))
            })
            .collect();
        if !eased.is_empty() {
            st.text(&format!("transition:{};", eased.join(",")));
        }
        st.js()
    }

    /// Corners, border, shadow and opacity.
    fn box_css(&self, id: NodeId, st: &mut Style) {
        let get = |name: &str| self.css(id, name);
        let lit = |s: &str| Css::Text(s.to_string());
        if let Some(r) = get("radius") {
            st.put([lit("border-radius:"), r, lit("px;")]);
        }
        // A corner or a side at -1 is like the others: the browser skips a negative length.
        for (prop, css) in [
            ("radius.topLeft", "border-top-left-radius:"),
            ("radius.topRight", "border-top-right-radius:"),
            ("radius.bottomLeft", "border-bottom-left-radius:"),
            ("radius.bottomRight", "border-bottom-right-radius:"),
        ] {
            if let Some(v) = get(prop) {
                st.put([lit(css), v, lit("px;")]);
            }
        }
        let sides = [
            ("border.width", "border-width:"),
            ("border.top", "border-top-width:"),
            ("border.right", "border-right-width:"),
            ("border.bottom", "border-bottom-width:"),
            ("border.left", "border-left-width:"),
        ];
        if sides.iter().any(|(p, _)| get(p).is_some()) {
            st.put([lit("border:0 solid "), get("border.color").unwrap_or(lit("#000")), lit(";")]);
            for (prop, css) in sides {
                if let Some(v) = get(prop) {
                    st.put([lit(css), v, lit("px;")]);
                }
            }
        }
        let mut shadows = Vec::new();
        for name in ["shadow", "shadow2"] {
            let Some(c) = get(&format!("{name}.color")) else { continue };
            let n = |p: &str| get(&format!("{name}.{p}")).unwrap_or(lit("0"));
            shadows.push(lit(if shadows.is_empty() { "box-shadow:" } else { "," }));
            shadows.extend([n("x"), lit("px "), n("y"), lit("px "), n("blur"), lit("px "), c]);
            if let Some(inset) = get("shadow.inset") {
                let css = |on: bool| if on { " inset" } else { "" }.to_string();
                shadows.push(inset.map(|t| css(t == "true"), |j| format!("(({j})?\" inset\":\"\")")));
            }
        }
        if !shadows.is_empty() {
            shadows.push(lit(";"));
            st.put(shadows);
        }
        if let Some(o) = get("opacity") {
            st.put([lit("opacity:calc("), o, lit("*var(--off));")]);
        }
    }

    /// Linear gradient; it covers the flat colour.
    fn gradient_css(&self, id: NodeId, st: &mut Style) {
        let get = |name: &str| self.css(id, name);
        let lit = |s: &str| Css::Text(s.to_string());
        // Our angle 0 = left→right; CSS 90deg = left→right, 180deg = top→bottom.
        let angle = get("gradient.angle")
            .unwrap_or(lit("0"))
            .map(|t| t.parse::<f64>().map_or(t.clone(), |v| (v + 90.0).to_string()), |j| format!("(({j})+90)"));
        // Several stops take precedence over from/to.
        let stops = match self.bound(id, "gradient.stops") {
            Some(Expr::List(xs)) if xs.len() >= 2 => {
                Some(Css::Js(format!("({}).join()", self.prop_js(id, "gradient.stops"))))
            }
            Some(Expr::List(_)) | None => None,
            Some(_) => Some(Css::Js(format!("({}).join()", self.prop_js(id, "gradient.stops")))),
        };
        let from = match self.bound(id, "gradient.from") {
            Some(Expr::Const(Const::Color(c))) if c & 0xff == 0 => None,
            _ => get("gradient.from"),
        };
        if let Some(from) = from {
            let to = get("gradient.to").unwrap_or(from.clone());
            st.put([lit("background:linear-gradient("), angle.clone(), lit("deg,"), from, lit(","), to, lit(");")]);
        }
        if let Some(stops) = stops {
            st.put([lit("background:linear-gradient("), angle, lit("deg,"), stops, lit(");")]);
        }
    }

    /// The value of a property as CSS sees it; None when the program does not set it.
    fn css(&self, id: NodeId, name: &str) -> Option<Css> {
        let changes = self.stateful.contains(&(id, name.to_string())) || self.two_way(id, name).is_some();
        let text = match self.bound(id, name) {
            Some(Expr::Const(c)) if !changes => match c {
                Const::Int(v) => v.to_string(),
                Const::Real(v) => weft_runtime::theme::resolve_real(*v).to_string(),
                Const::Bool(v) => v.to_string(),
                Const::Str(s) => s.clone(),
                Const::Color(c) => css_color(*c),
                Const::Enum(s) => s.to_string(),
            },
            None if !changes => return None,
            _ => return Some(Css::Js(self.prop_js(id, name))),
        };
        Some(Css::Text(text))
    }

    fn bound(&self, id: NodeId, name: &str) -> Option<&Expr> {
        self.prog.node(id).bindings.iter().find(|(n, _)| n == name).map(|(_, e)| e)
    }

    /// A node property as a JS expression; `''` when the program does not set it.
    fn prop_js(&self, id: NodeId, name: &str) -> String {
        if let Some((node, prop)) = self.two_way(id, name) {
            return self.read_js(node, prop);
        }
        match self.bound(id, name) {
            _ if self.stateful.contains(&(id, name.to_string())) => self.read_js(id, name),
            Some(e) => self.expr_js(e),
            None => "''".into(),
        }
    }

    /// The current value of a property that something reads.
    fn read_js(&self, id: NodeId, name: &str) -> String {
        if let Some((node, prop)) = self.two_way(id, name) {
            return self.read_js(node, prop);
        }
        let start = || match self.bound(id, name) {
            Some(e) => self.expr_js(e),
            None => default_js(self.prog.node(id), name),
        };
        let at = (id, name.to_string());
        if self.stateful.contains(&at) {
            // What follows other properties does so until it is changed itself, and a row starts
            // with what its item says.
            let slot = self.slot_js(id, name);
            return if self.rows_of(id, name) || self.bound(id, name).is_some_and(|e| !fixed(e)) {
                format!("(S[{slot}]??{})", start())
            } else {
                format!("S[{slot}]")
            };
        }
        if self.outs.contains(&at) {
            // Written by `_sync` of web_outs.js.
            return format!("(S[{}]??{})", self.slot_js(id, name), start());
        }
        start()
    }

    /// Whether each row has its own value of a property. A saved one is the same everywhere.
    fn rows_of(&self, id: NodeId, name: &str) -> bool {
        self.loops.contains_key(&id) && !self.prog.node(id).custom_props.iter().any(|p| p.persist && p.name == name)
    }

    /// Where `S` holds a property, as a JS string: `"7.open"`, in rows `"7.open"+":2:0"`.
    fn slot_js(&self, id: NodeId, name: &str) -> String {
        if let Some((node, prop)) = self.two_way(id, name) {
            return self.slot_js(node, prop);
        }
        let k = js_str(&key(id, name));
        if self.rows_of(id, name) { format!("{k}+{}", self.place_js(id)) } else { k }
    }

    /// Which row of the loops around it an element is in, as a JS string: `":2:0"`.
    fn place_js(&self, id: NodeId) -> String {
        let Some(loops) = self.loops.get(&id) else { return String::new() };
        let index = |i: &u32| {
            let i = if self.handler_locals.contains(i) { format!("_L.i{i}") } else { format!("I{i}") };
            format!("\":\"+{i}")
        };
        loops.iter().map(index).collect::<Vec<_>>().join("+")
    }

    fn two_way(&self, id: NodeId, prop: &str) -> Option<(NodeId, &str)> {
        self.prog.node(id).two_way.iter().find(|(p, _, _)| p == prop).map(|(_, tn, tp)| (*tn, tp.as_str()))
    }

    /// `onReady` handler bodies, run once (in document order) before the first render.
    fn ready_js(&self) -> String {
        (0..self.prog.nodes.len()).filter(|id| !self.loops.contains_key(id)).map(|id| self.on_ready(id)).collect()
    }

    fn on_ready(&self, id: NodeId) -> String {
        let ready = self.prog.node(id).handlers.iter().filter(|h| h.signal == "ready");
        ready.flat_map(|h| &h.body).map(|s| self.stmt_js(s)).collect()
    }

    /// Calls `see` for every property with an `on...Changed` handler, as JS; empty without any.
    fn watch_js(&self) -> String {
        let stores = (0..self.prog.nodes.len()).filter(|id| self.prog.node(*id).kind == "Store");
        let mut out: String = stores.map(|id| self.watch_node(id)).collect();
        out.push_str(&self.watch_children(&[Child::Node(self.prog.root)], "", &Cell::new(0)));
        out
    }

    fn watch_node(&self, id: NodeId) -> String {
        let one = |(prop, h): (&str, &Handler)| {
            let code: String = h.body.iter().map(|s| self.stmt_js(s)).collect();
            format!("see({},{},function(){{{code}}});", self.slot_js(id, h.signal.as_str()), self.read_js(id, prop))
        };
        changes(self.prog.node(id)).map(one).collect()
    }

    /// `at` is the row, as JS that goes after a string; `ifs` counts the conditions.
    fn watch_children(&self, children: &[Child], at: &str, ifs: &Cell<u32>) -> String {
        let one = |c: &Child| match c {
            Child::Node(id) => {
                let own = if self.prog.node(*id).kind == "Store" { String::new() } else { self.watch_node(*id) };
                own + &self.watch_children(&self.prog.node(*id).children, at, ifs)
            }
            Child::If { cond, then, otherwise } => {
                let cond = self.expr_js(cond);
                let branch = |body: &[Child], now: &str| {
                    let code = self.watch_children(body, at, ifs);
                    if code.is_empty() {
                        return code;
                    }
                    ifs.set(ifs.get() + 1);
                    format!("if(shown(\"if{}\"{at},{now}({cond}))){{{code}}}", ifs.get())
                };
                branch(then, "!!") + &branch(otherwise, "!")
            }
            // Rows that a filter leaves out listen too.
            Child::For { model, item, index, body, .. } => {
                let code = self.watch_children(body, &format!("{at}+\":\"+I{item}"), ifs);
                if code.is_empty() {
                    return code;
                }
                let index = index.map(|i| format!("var L{i}=I{item};")).unwrap_or_default();
                format!("({}).forEach(function(L{item},I{item}){{{index}{code}}});", self.expr_js(model))
            }
            Child::Slot => String::new(),
        };
        children.iter().map(one).collect()
    }

    /// Starts all `Http`, `Timer` and `WebSocket` outside of rows.
    fn resources(&self) -> String {
        let ids = |kind| {
            let of = move |id: &NodeId| self.prog.node(*id).kind == kind && !self.loops.contains_key(id);
            (0..self.prog.nodes.len()).filter(of)
        };
        RESOURCES.into_iter().flat_map(ids).map(|id| self.resource_js(id)).collect()
    }

    /// The JS that starts one of them. In a row `_here()` tells whether the row is still there.
    fn resource_js(&self, id: NodeId) -> String {
        match self.prog.node(id).kind {
            "Http" => self.http_js(id),
            "Timer" => self.timer_js(id),
            _ => self.ws_js(id),
        }
    }

    /// `then` for an event that comes when the row may be gone.
    fn if_gone(&self, id: NodeId, then: &str) -> String {
        if self.loops.contains_key(&id) { format!("if(!_here())return {then};") } else { String::new() }
    }

    /// What a resource does on a signal: its handler, called with `arg`.
    fn heard(&self, id: NodeId, signal: &str, arg: &str) -> String {
        let Some(h) = self.prog.node(id).handlers.iter().find(|h| h.signal == signal) else { return String::new() };
        let code = h.body.iter().map(|s| self.stmt_js(s)).collect::<String>();
        let p = h.params.first().map(|l| format!("L{l}")).unwrap_or_else(|| "_x".into());
        format!("(function({p}){{{code}}})({arg});")
    }

    /// Fetch the url of an `Http` once, update its outputs in `S`, and run its
    /// `onLoaded` / `onFailed` handler. Re-fetch on url change is a later step.
    fn http_js(&self, id: NodeId) -> String {
        let Some(url) = self.bound(id, "url").map(|e| self.expr_js(e)) else { return String::new() };
        let method = self.bound(id, "method").map_or("'GET'".into(), |e| self.expr_js(e));
        let body = self.bound(id, "body").map(|e| self.expr_js(e));
        let headers = self.bound(id, "headers").map(|e| self.expr_js(e));
        let [resp, status, ok, loading] = ["response", "status", "ok", "loading"].map(|p| self.slot_js(id, p));
        let loaded = self.heard(id, "loaded", "_t");
        let failed = self.heard(id, "failed", "String(_e)");
        let gone = self.if_gone(id, "");
        // Build a headers object from the "Key: value" list, if any.
        let hdr_init = match &headers {
            Some(h) => format!(
                "var _h={{}};({h}).forEach(function(_l){{var _i=_l.indexOf(':');\
if(_i>0)_h[_l.slice(0,_i).trim()]=_l.slice(_i+1).trim();}});"
            ),
            None => String::new(),
        };
        let hdr_opt = if headers.is_some() { ",headers:_h" } else { "" };
        let opts = match body {
            Some(b) => format!("{{method:{method},body:{b}{hdr_opt}}}"),
            None => format!("{{method:{method}{hdr_opt}}}"),
        };
        format!(
            "S[{loading}]=true;(function(){{var _u={url};if(!_u)return;{hdr_init}\
fetch(_u,{opts}).then(function(r){{return r.text().then(function(_t){{{gone}\
S[{resp}]=_t;S[{status}]=r.status;S[{ok}]=r.ok;S[{loading}]=false;{loaded}R();}});}})\
.catch(function(_e){{{gone}S[{loading}]=false;S[{ok}]=false;S[{status}]=0;{failed}R();}});}})();\n"
        )
    }

    /// Open the connection of a `WebSocket`, wire its events to `S` + handlers, and
    /// register the socket in `_WS` so an assignment to `send` can push a message.
    fn ws_js(&self, id: NodeId) -> String {
        let Some(url) = self.bound(id, "url").map(|e| self.expr_js(e)) else { return String::new() };
        let [connected, message, send] = ["connected", "message", "send"].map(|p| self.slot_js(id, p));
        let opened = self.heard(id, "opened", "");
        let message_h = self.heard(id, "message", "_d");
        let closed = self.heard(id, "closed", "");
        let error_h = self.heard(id, "error", "'error'");
        let (gone, close) = (self.if_gone(id, ""), self.if_gone(id, "_s.close()"));
        format!(
            "window._WS=window._WS||{{}};\
(function(){{var _u={url};if(!_u)return;try{{var _s=new WebSocket(_u);window._WS[{send}]=_s;\
_s.onopen=function(){{{close}S[{connected}]=true;{opened}R();}};\
_s.onmessage=function(_e){{{close}var _d=_e.data;S[{message}]=_d;{message_h}R();}};\
_s.onclose=function(){{{gone}S[{connected}]=false;{closed}R();}};\
_s.onerror=function(){{{gone}S[{connected}]=false;{error_h}R();}};}}catch(_err){{}}}})();\n"
        )
    }

    fn timer_js(&self, id: NodeId) -> String {
        let interval = self.bound(id, "interval").map_or("1000".into(), |e| self.expr_js(e));
        let running = self.bound(id, "running").map_or("true".into(), |e| self.expr_js(e));
        let ticks = self.slot_js(id, "ticks");
        // The onTick handler, invoked with the new tick count.
        let on = self.heard(id, "tick", &format!("S[{ticks}]"));
        let gone = self.if_gone(id, "clearInterval(_i)");
        let var = if gone.is_empty() { "" } else { "var _i=" };
        // `running` is re-checked each tick, so a bound flag can start/stop the timer.
        format!(
            "S[{ticks}]=0;{var}setInterval(function(){{{gone}if(!({running}))return;\
S[{ticks}]=(S[{ticks}]||0)+1;{on}R();}},{interval});\n"
        )
    }

    fn persist_init(&mut self) -> String {
        // (localStorage key under the prop's name, the S[] slot it maps to)
        let mut props: Vec<(String, String)> = Vec::new();
        for (id, node) in self.prog.nodes.iter().enumerate() {
            for cp in node.custom_props.iter().filter(|p| p.persist) {
                props.push((js_str(&cp.name), js_str(&key(id, &cp.name))));
            }
        }
        if props.is_empty() {
            return String::new();
        }
        let loads = props.iter().map(|(n, k)| format!("if({n} in s)S[{k}]=s[{n}];")).collect::<String>();
        let saveobj = props.iter().map(|(n, k)| format!("{n}:S[{k}]")).collect::<Vec<_>>().join(",");
        // Load saved values before the first render, then persist after every render. Keyed by the
        // property's name, so it matches the native store.
        format!(
            "(function(){{var K='weft-state',s;try{{s=JSON.parse(localStorage.getItem(K)||'{{}}')}}catch(_e){{s={{}}}}\
{loads}\
var _R=R;R=function(){{_R();try{{localStorage.setItem(K,JSON.stringify({{{saveobj}}}))}}catch(_e){{}}}};}})();\n"
        )
    }

    fn push_handler(&mut self, code: String) -> usize {
        let k = self.handlers.len();
        self.handlers.push(code);
        k
    }

    /// The body of a handler, its parameters taken from `a` and `b`; None when there is no handler.
    fn signal_code(&mut self, id: NodeId, signal: &str) -> Option<String> {
        let h = self.prog.node(id).handlers.iter().find(|h| h.signal == signal)?;
        let mut code: String = h.params.iter().zip(["a", "b"]).map(|(l, v)| format!("var L{l}={v};")).collect();
        // Inside the handler body, loop locals must be read from `_L` (set per event)
        // rather than the render-time `L<id>` closure variables.
        self.handler_locals = self.loop_scope.clone();
        code.extend(h.body.iter().map(|s| self.stmt_js(s)));
        self.handler_locals.clear();
        Some(code)
    }

    /// Register the handler of a signal and return its number.
    fn signal(&mut self, id: NodeId, signal: &str) -> Option<usize> {
        let code = self.signal_code(id, signal)?;
        Some(self.push_handler(code))
    }

    /// The attribute that carries this row's loop locals to the delegated handler as JSON.
    fn row_attr(&self) -> String {
        if self.loop_scope.is_empty() {
            return String::new();
        }
        let mut obj: Vec<String> = self.loop_scope.iter().map(|i| format!("{i}:L{i}")).collect();
        // The places of the rows, if something in a loop is read by them.
        if self.outs.iter().chain(&self.stateful).any(|(n, _)| self.loops.contains_key(n)) {
            obj.extend(self.around.iter().map(|i| format!("i{i}:I{i}")));
        }
        let obj = obj.join(",");
        format!(" data-le=\\\"'+_esc(JSON.stringify({{{obj}}}))+'\\\"")
    }

    /// The ` data-c="k"` attribute that calls the handler on a click, or nothing.
    fn handler_attr(&mut self, id: NodeId, signal: &str) -> String {
        match self.signal(id, signal) {
            Some(k) => format!(" data-c=\\\"{k}\\\"{}", self.row_attr()),
            None => String::new(),
        }
    }

    /// For what the user types into or switches: where its value goes and which handlers hear of it.
    fn input_attr(&mut self, id: NodeId) -> String {
        let kind = self.prog.node(id).kind;
        let (signal, enter) = match kind {
            "TextInput" => ("edited", self.signal(id, "accepted")),
            "TextArea" | "CodeEditor" => ("edited", None),
            "Checkbox" | "Switch" | "RadioButton" => ("toggled", None),
            "Slider" => ("moved", None),
            "ComboBox" => ("activated", None),
            _ => return String::new(),
        };
        let mut out = String::new();
        for ((prop, _), attr) in user_props(kind).iter().zip(["data-i", "data-t"]) {
            if self.two_way(id, prop).is_some() || self.stateful.contains(&(id, prop.to_string())) {
                out.push_str(&format!(" {attr}=\\\"'+{}+'\\\"", self.slot_js(id, prop)));
            }
        }
        let heard = self.signal(id, signal);
        for (attr, k) in [("data-s", heard), ("data-enter", enter)] {
            if let Some(k) = k {
                out.push_str(&format!(" {attr}=\\\"{k}\\\""));
            }
        }
        if heard.or(enter).is_some() {
            out.push_str(&self.row_attr());
        }
        out
    }

    /// The class of an element while its property is true, as the rest of a `class` attribute.
    fn class_if(&self, id: NodeId, prop: &str, class: &str) -> String {
        match self.css(id, prop) {
            Some(Css::Text(t)) if t == "true" => format!(" {class}"),
            Some(Css::Js(j)) => format!("'+(({j})?' {class}':'')+'"),
            _ => String::new(),
        }
    }

    /// A property of the look, the default when it is not set.
    fn look_js(&self, id: NodeId, name: &str) -> String {
        match self.css(id, name) {
            Some(_) => self.prop_js(id, name),
            None => default_js(self.prog.node(id), name),
        }
    }

    /// What `web_code.js` has to know of a CodeEditor, as a JS object.
    fn code_js(&mut self, id: NodeId) -> String {
        let mut out = String::from("{");
        for (key, prop) in [
            ("line", "line"),
            ("stop", "currentLine"),
            ("points", "breakpoints"),
            ("marks", "marks"),
            ("comment", "comment"),
            ("popup", "popup"),
            ("gutter", "gutterColor"),
            ("active", "activeLineColor"),
            ("stopColor", "currentLineColor"),
            ("error", "errorColor"),
            ("warning", "warningColor"),
        ] {
            out.push_str(&format!("{key}:{},", self.look_js(id, prop)));
        }
        // Where the program keeps the place of the caret, when it sets it too.
        for (key, prop) in [("lineKey", "line"), ("columnKey", "column")] {
            if self.two_way(id, prop).is_some() || self.stateful.contains(&(id, prop.to_string())) {
                out.push_str(&format!("{key}:{},", self.slot_js(id, prop)));
            }
        }
        for (key, signal) in [("moved", "moved"), ("clicked", "gutterClicked"), ("asked", "popupKey")] {
            if let Some(k) = self.signal(id, signal) {
                out.push_str(&format!("{key}:{k},"));
            }
        }
        out.push('}');
        out
    }

    /// Where a scroller stands when the program says so, and the state that follows it.
    fn scroll_attr(&self, id: NodeId) -> String {
        let y = self.prop_js(id, "scrollY");
        if y == "''" {
            return String::new();
        }
        let state = if self.two_way(id, "scrollY").is_some() || self.stateful.contains(&(id, "scrollY".into())) {
            format!(" data-i=\\\"'+{}+'\\\"", self.slot_js(id, "scrollY"))
        } else {
            String::new()
        };
        format!("{state} data-y=\\\"'+({y})+'\\\"")
    }

    /// `accessibleName` as attributes, if the program gives one.
    fn name_attr(&self, id: NodeId, role: &str) -> Option<String> {
        self.css(id, "accessibleName").map(|_| format!("_name({},'{role}')", self.prop_js(id, "accessibleName")))
    }

    /// Attributes any element may have, as a JS string: which element it is, how it comes and
    /// goes, whether it is off.
    fn common_attrs(&self, id: NodeId, row: &[u32]) -> String {
        let node = self.prog.node(id);
        let items = row.iter().map(|i| format!("L{i}")).collect::<Vec<_>>().join(",");
        let item = if row.is_empty() { String::new() } else { format!(":'+_esc(JSON.stringify([{items}]))+'") };
        let mut out = format!("' data-n=\\\"{id}{item}\\\"");
        // Which row of a list that writes only those in view.
        if let ([i], Some(true)) = (row, node.parent.map(|p| self.prog.lazy_rows(p))) {
            out.push_str(&format!(" data-w=\\\"'+I{i}+'\\\""));
        }
        for (attr, way) in [("data-in", &node.enter), ("data-out", &node.exit)] {
            if let Some((kind, ms, easing)) = way {
                out.push_str(&format!(" {attr}=\\\"{kind} {ms} {}\\\"", css_easing(easing)));
            }
        }
        let mine: Vec<&str> = out_names(node).filter(|p| self.outs.contains(&(id, p.to_string()))).collect();
        if !mine.is_empty() {
            out.push_str(&format!(" data-o=\\\"{}\\\"", mine.join(" ")));
            match self.place_js(id) {
                p if p.is_empty() => {}
                p => out.push_str(&format!(" data-k=\\\"'+{p}+'\\\"")),
            }
        }
        out.push('\'');
        if node.kind == "Window" && self.css(id, "animations").is_some() {
            out.push_str(&format!("+(({})?'':' data-calm')", self.prop_js(id, "animations")));
        }
        if self.css(id, "tooltip").is_some() {
            out.push_str(&format!("+_tip({})", self.prop_js(id, "tooltip")));
        }
        let role = match node.kind {
            // Named inside: see `node_js`.
            "Checkbox" | "Switch" | "RadioButton" | "TabView" | "CodeEditor" => None,
            "Svg" | "Icon" | "Canvas" | "Shader" | "Viewport3D" => Some("img"),
            "Rectangle" if node.handlers.iter().any(|h| h.signal == "clicked") => Some(""),
            "Rectangle" | "ListView" => Some("group"),
            _ => Some(""),
        };
        if let Some(name) = role.and_then(|r| self.name_attr(id, r)) {
            out.push_str(&format!("+{name}"));
        }
        match self.prop_js(id, "enabled") {
            v if v == "''" || v == "true" => {}
            v => out.push_str(&format!("+(({v})?'':' inert')")),
        }
        out
    }

    fn stmt_js(&self, s: &Stmt) -> String {
        match s {
            Stmt::Expr(e) => format!("{};", self.expr_js(e)),
            Stmt::Assign { node, prop, op, ty, value } => {
                let k = self.slot_js(*node, prop);
                let v = self.expr_js(value);
                let old = self.read_js(*node, prop);
                let assign = match op {
                    AssignOp::Set => format!("S[{k}]={v};"),
                    AssignOp::Add => format!("S[{k}]={};", self.binop_code(BinOp::Add, ty, &old, &v)),
                    AssignOp::Sub => format!("S[{k}]={};", self.binop_code(BinOp::Sub, ty, &old, &v)),
                    AssignOp::Mul => format!("S[{k}]={};", self.binop_code(BinOp::Mul, ty, &old, &v)),
                    AssignOp::Div => format!("S[{k}]={};", self.binop_code(BinOp::Div, ty, &old, &v)),
                };
                // Assigning a WebSocket's `send` dispatches the message to the live socket.
                if prop == "send" && self.prog.node(*node).kind == "WebSocket" {
                    format!(
                        "{assign}if(window._WS&&window._WS[{k}]&&window._WS[{k}].readyState===1)window._WS[{k}].send(S[{k}]);"
                    )
                } else {
                    assign
                }
            }
            Stmt::If { cond, then, otherwise } => {
                let c = self.expr_js(cond);
                let t = then.iter().map(|s| self.stmt_js(s)).collect::<String>();
                let e = otherwise.iter().map(|s| self.stmt_js(s)).collect::<String>();
                if otherwise.is_empty() { format!("if({c}){{{t}}}") } else { format!("if({c}){{{t}}}else{{{e}}}") }
            }
            Stmt::Return => "return;".into(),
        }
    }

    fn expr_js(&self, e: &Expr) -> String {
        match e {
            Expr::Const(c) => const_js(c),
            Expr::List(xs) => format!("[{}]", xs.iter().map(|x| self.expr_js(x)).collect::<Vec<_>>().join(",")),
            Expr::Map(pairs) => format!(
                "{{{}}}",
                pairs.iter().map(|(k, v)| format!("{}:{}", js_str(k), self.expr_js(v))).collect::<Vec<_>>().join(",")
            ),
            Expr::Prop(n, p) => self.read_js(*n, p),
            Expr::Local(id) => {
                // In a delegated handler, a loop local lives in `_L`, not the `L<id>` closure var.
                if self.handler_locals.contains(id) { format!("(_L[{id}])") } else { format!("L{id}") }
            }
            Expr::Concat(parts) => {
                let s = parts.iter().map(|p| format!("_t({})", self.expr_js(p))).collect::<Vec<_>>().join("+");
                format!("({s})")
            }
            Expr::ToReal(x) => format!("(+{})", self.expr_js(x)),
            Expr::ParseColor(x) => self.expr_js(x),
            Expr::Unary(op, x) => {
                let x = self.expr_js(x);
                match op {
                    UnOp::Neg => format!("(-{x})"),
                    UnOp::Not => format!("(!{x})"),
                }
            }
            Expr::Binary(op, ty, a, b) => {
                let a = self.expr_js(a);
                let b = self.expr_js(b);
                self.binop_code(*op, ty, &a, &b)
            }
            Expr::Ternary(c, a, b) => {
                format!("(({})?({}):({}))", self.expr_js(c), self.expr_js(a), self.expr_js(b))
            }
            Expr::Call(name, args) => {
                let parts: Vec<String> = args.iter().map(|x| self.expr_js(x)).collect();
                let a = parts.join(",");
                let arg = |i: usize| parts.get(i).cloned().unwrap_or_else(|| "''".into());
                match *name {
                    "round" => format!("Math.round({a})"),
                    "abs" => format!("Math.abs({a})"),
                    "floor" => format!("Math.floor({a})"),
                    "sqrt" => format!("Math.sqrt({a})"),
                    "sin" => format!("Math.sin({a})"),
                    "cos" => format!("Math.cos({a})"),
                    "tan" => format!("Math.tan({a})"),
                    "pow" => format!("Math.pow({a})"),
                    "atan2" => format!("Math.atan2({a})"),
                    "sign" => format!("Math.sign({a})"),
                    "clamp" => format!("Math.min(Math.max({},{}),{})", arg(0), arg(1), arg(2)),
                    "lerp" => format!("({a0}+({a1}-{a0})*{a2})", a0 = arg(0), a1 = arg(1), a2 = arg(2)),
                    "upper" => format!("String({}).toUpperCase()", arg(0)),
                    "lower" => format!("String({}).toLowerCase()", arg(0)),
                    "trim" => format!("String({}).trim()", arg(0)),
                    "append" => format!("(({}).concat([{}]))", arg(0), arg(1)),
                    "without" => format!(
                        "(function(h,x){{return h.filter(function(e){{return e!==x}})}})({},{})",
                        arg(0),
                        arg(1)
                    ),
                    "contains" => format!(
                        "(function(h,n){{return Array.isArray(h)?h.indexOf(n)>=0:String(h).indexOf(String(n))>=0}})({},{})",
                        arg(0),
                        arg(1)
                    ),
                    "fixed" => format!("(+({})).toFixed({})", arg(0), arg(1)),
                    "ceil" => format!("Math.ceil({})", arg(0)),
                    "startsWith" => format!("String({}).startsWith(String({}))", arg(0), arg(1)),
                    "endsWith" => format!("String({}).endsWith(String({}))", arg(0), arg(1)),
                    "indexOf" => format!(
                        "(function(h,n){{return Array.isArray(h)?h.indexOf(n):String(h).indexOf(String(n))}})({},{})",
                        arg(0),
                        arg(1)
                    ),
                    "replace" => format!("String({}).split(String({})).join(String({}))", arg(0), arg(1), arg(2)),
                    "repeat" => format!("String({}).repeat(Math.max(0,{}))", arg(0), arg(1)),
                    "substring" => format!("String({}).substring({},{})", arg(0), arg(1), arg(2)),
                    "split" => format!(
                        "(function(s,d){{return d===''?s.split(''):s.split(d)}})(String({}),String({}))",
                        arg(0),
                        arg(1)
                    ),
                    "min" => format!("Math.min({a})"),
                    "max" => format!("Math.max({a})"),
                    "range" => {
                        // range(end) | range(start,end) | range(start,end,step) → int array.
                        format!(
                            "(function(){{var _p=[{a}];var s=_p.length>1?_p[0]:0,e=_p.length>1?_p[1]:_p[0],st=_p.length>2?_p[2]:1,o=[];if(st>0){{for(var i=s;i<e;i+=st)o.push(i)}}else if(st<0){{for(var i=s;i>e;i+=st)o.push(i)}}return o}})()"
                        )
                    }
                    "sum" => format!("({}).reduce(function(x,y){{return x+y}},0)", arg(0)),
                    "avg" => {
                        format!(
                            "(function(_a){{return _a.length?_a.reduce(function(x,y){{return x+y}},0)/_a.length:0}})({})",
                            arg(0)
                        )
                    }
                    "sorted" => format!(
                        "({}).slice().sort(function(a,b){{return (typeof a===\"number\")?a-b:String(a).localeCompare(String(b))}})",
                        arg(0)
                    ),
                    "reversed" => format!("({}).slice().reverse()", arg(0)),
                    "len" => format!("_len({})", arg(0)),
                    "first" => format!("(function(_a){{return _a.length?_a[0]:null}})({})", arg(0)),
                    "last" => format!("(function(_a){{return _a.length?_a[_a.length-1]:null}})({})", arg(0)),
                    "join" => format!("({}).map(String).join({})", arg(0), arg(1)),
                    "print" => format!("console.log({})", arg(0)),
                    "log" => format!("console.log('[log]',{})", arg(0)),
                    "copyText" => format!("navigator.clipboard.writeText(String({}))", arg(0)),
                    "dbg" => format!("(function(_v){{console.log('[dbg]',_v);return _v}})({})", arg(0)),
                    "rgb" => format!("_rgb({},{},{},1)", arg(0), arg(1), arg(2)),
                    "rgba" => format!("_rgb({},{},{},{})", arg(0), arg(1), arg(2), arg(3)),
                    "lighten" => format!("_shade({},255,{})", arg(0), arg(1)),
                    "darken" => format!("_shade({},0,{})", arg(0), arg(1)),
                    "alpha" => format!("_alpha({},{})", arg(0), arg(1)),
                    "mix" => format!("_mix({},{},{})", arg(0), arg(1), arg(2)),
                    "toJson" => format!("JSON.stringify({})", arg(0)),
                    // `fromJson`: parse, but never throw — an invalid string yields null.
                    "fromJson" => {
                        format!("(function(s){{try{{return JSON.parse(s)}}catch(e){{return null}}}})({})", arg(0))
                    }
                    // `Debug { }` content always renders in the web preview.
                    "__debug" => "true".into(),
                    // `Assert { }`: warn when the condition is false; evaluate to false (renders nothing).
                    "assert" => format!("((!({}))&&console.error('[assert] failed: '+{}),false)", arg(0), arg(1)),
                    _ => format!("({a})"),
                }
            }
            // A signal of a component: its handler, called with the arguments.
            Expr::Emit(n, signal, args) => {
                let Some(h) = self.prog.node(*n).handlers.iter().find(|h| h.signal == *signal) else {
                    return "undefined".into();
                };
                // A handler that sends its own signal again would never end.
                let at = (*n, signal.clone());
                if self.emitting.borrow().contains(&at) {
                    return "undefined".into();
                }
                self.emitting.borrow_mut().push(at);
                let args = args.iter().map(|x| self.expr_js(x)).collect::<Vec<_>>().join(",");
                let params = h.params.iter().map(|l| format!("L{l}")).collect::<Vec<_>>().join(",");
                let code = h.body.iter().map(|s| self.stmt_js(s)).collect::<String>();
                self.emitting.borrow_mut().pop();
                format!("(function({params}){{{code}}})({args})")
            }
            Expr::Len(x) => format!("_len({})", self.expr_js(x)),
            Expr::Index(l, i) => format!("({})[{}]", self.expr_js(l), self.expr_js(i)),
        }
    }

    fn binop_code(&self, op: BinOp, ty: &T, a: &str, b: &str) -> String {
        let sym = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => {
                return if *ty == T::Int { format!("Math.trunc({a}/{b})") } else { format!("({a}/{b})") };
            }
            BinOp::Rem => "%",
            BinOp::Eq => "===",
            BinOp::Ne => "!==",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        };
        format!("({a}{sym}{b})")
    }
}

fn key(id: NodeId, prop: &str) -> String {
    format!("{id}.{prop}")
}

/// Whether an expression has the same value everywhere and always, so it can start a state.
fn fixed(e: &Expr) -> bool {
    let mut same = true;
    walk(e, &mut |x| same &= !matches!(x, Expr::Local(_) | Expr::Prop(..)));
    same
}

/// `f` of an expression and of every part of it.
fn walk<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    f(e);
    match e {
        Expr::Local(_) | Expr::Const(_) | Expr::Prop(..) => {}
        Expr::List(xs) | Expr::Concat(xs) | Expr::Call(_, xs) | Expr::Emit(_, _, xs) => {
            xs.iter().for_each(|x| walk(x, f))
        }
        Expr::Map(pairs) => pairs.iter().for_each(|(_, v)| walk(v, f)),
        Expr::ToReal(x) | Expr::ParseColor(x) | Expr::Unary(_, x) | Expr::Len(x) => walk(x, f),
        Expr::Binary(_, _, a, b) | Expr::Index(a, b) => [a, b].into_iter().for_each(|x| walk(x, f)),
        Expr::Ternary(c, a, b) => [c, a, b].into_iter().for_each(|x| walk(x, f)),
    }
}

/// The `on...Changed` handlers of an element with their properties; a signal may have such a name too.
fn changes(node: &Node) -> impl Iterator<Item = (&str, &Handler)> {
    let signal = |name: &str| {
        schema::element(node.kind).is_some_and(|d| d.signal(name).is_some())
            || node.custom_signals.iter().any(|s| s.name == name)
    };
    let own = move |h: &&Handler| !signal(&h.signal);
    node.handlers.iter().filter(own).filter_map(|h| Some((h.signal.strip_suffix("Changed")?, h)))
}

/// Every property the program reads or listens to.
fn reads(prog: &Program) -> HashSet<(NodeId, String)> {
    fn stmts<'e>(body: &'e [Stmt], out: &mut Vec<&'e Expr>) {
        for s in body {
            match s {
                Stmt::Expr(e) | Stmt::Assign { value: e, .. } => out.push(e),
                Stmt::If { cond, then, otherwise } => {
                    out.push(cond);
                    stmts(then, out);
                    stmts(otherwise, out);
                }
                Stmt::Return => {}
            }
        }
    }
    fn kids<'e>(children: &'e [Child], out: &mut Vec<&'e Expr>) {
        for c in children {
            match c {
                Child::Node(_) | Child::Slot => {}
                Child::If { cond, then, otherwise } => {
                    out.push(cond);
                    kids(then, out);
                    kids(otherwise, out);
                }
                Child::For { model, filter, body, .. } => {
                    out.push(model);
                    out.extend(filter);
                    kids(body, out);
                }
            }
        }
    }
    let mut all = Vec::new();
    for n in &prog.nodes {
        all.extend(n.bindings.iter().map(|(_, e)| e));
        n.handlers.iter().for_each(|h| stmts(&h.body, &mut all));
        kids(&n.children, &mut all);
    }
    let mut out = HashSet::new();
    for (id, n) in prog.nodes.iter().enumerate() {
        out.extend(changes(n).map(|(p, _)| (id, p.to_string())));
    }
    for e in all {
        walk(e, &mut |x| {
            if let Expr::Prop(n, p) = x {
                out.insert((*n, p.clone()));
            }
        });
    }
    out
}

/// The items of the loops around each element that is inside of some.
fn loops_around(prog: &Program) -> HashMap<NodeId, Vec<u32>> {
    fn go(prog: &Program, children: &[Child], loops: &mut Vec<u32>, out: &mut HashMap<NodeId, Vec<u32>>) {
        for c in children {
            match c {
                Child::Node(id) => {
                    if !loops.is_empty() {
                        out.insert(*id, loops.clone());
                    }
                    go(prog, &prog.node(*id).children, loops, out);
                }
                Child::If { then, otherwise, .. } => {
                    go(prog, then, loops, out);
                    go(prog, otherwise, loops, out);
                }
                Child::For { item, body, .. } => {
                    loops.push(*item);
                    go(prog, body, loops, out);
                    loops.pop();
                }
                Child::Slot => {}
            }
        }
    }
    let mut out = HashMap::new();
    go(prog, &prog.node(prog.root).children, &mut Vec::new(), &mut out);
    out
}

/// What an element writes itself and a page can tell, as in `Ui` of the native renderer: only
/// what takes clicks is hovered or focused, and a slider has no focus.
fn out_names(node: &Node) -> impl Iterator<Item = &'static str> {
    let kind = node.kind;
    let presses = kind == "Rectangle" && node.handlers.iter().any(|h| h.signal == "clicked");
    let types = matches!(kind, "TextInput" | "TextArea" | "CodeEditor");
    let ticks = matches!(kind, "Checkbox" | "Switch" | "RadioButton");
    let (slider, combo, code) = (kind == "Slider", kind == "ComboBox", kind == "CodeEditor");
    let focused = presses || types || ticks || combo || kind == "Button";
    let shown = !matches!(kind, "Http" | "WebSocket" | "Timer" | "FileDialog" | "Store" | "Spacer");
    [
        ("hovered", focused || slider || kind == "TabView"),
        ("focused", focused),
        ("pressed", kind == "Button"),
        ("actualWidth", shown),
        ("actualHeight", shown),
        ("scrollY", matches!(kind, "ScrollView" | "ListView")),
        ("text", types),
        ("checked", ticks),
        ("value", slider),
        ("currentIndex", combo),
        ("currentText", combo),
        ("open", combo),
        ("line", code),
        ("column", code),
    ]
    .into_iter()
    .filter_map(|(name, has)| has.then_some(name))
}

/// Which of these have to be followed: those that are read, and a scroll offset that is state.
fn out_props(prog: &Program, stateful: &HashSet<(NodeId, String)>) -> HashSet<(NodeId, String)> {
    let reads = reads(prog);
    let mut out = HashSet::new();
    for (id, node) in prog.nodes.iter().enumerate() {
        for name in out_names(node) {
            let at = (id, name.to_string());
            let state = stateful.contains(&at) || node.two_way.iter().any(|(p, _, _)| p == name);
            let placed = name == "scrollY" && node.bindings.iter().any(|(p, _)| p == name);
            let follow = if state { name == "scrollY" } else { placed || reads.contains(&at) };
            if follow && !node.custom_props.iter().any(|p| p.name == name) {
                out.insert(at);
            }
        }
    }
    out
}

/// A property that the program does not set, as JS.
fn default_js(node: &Node, name: &str) -> String {
    if let Some(p) = node.custom_props.iter().find(|p| p.name == name) {
        return empty_js(&p.ty);
    }
    let Some(p) = schema::element(node.kind).and_then(|d| d.prop(name)) else { return "undefined".into() };
    match p.default {
        schema::Init::Int(v) => v.to_string(),
        schema::Init::Real(v) => v.to_string(),
        schema::Init::Bool(v) => v.to_string(),
        schema::Init::Str(s) | schema::Init::Enum(s) => js_str(s),
        schema::Init::Color(c) => js_str(&css_color(c)),
        schema::Init::Auto if p.ty == schema::Ty::StringList => "[]".into(),
        schema::Init::Auto => "undefined".into(),
    }
}

/// The value a property of this type starts with.
fn empty_js(ty: &T) -> String {
    match ty {
        T::Int | T::Real => "0",
        T::Bool => "false",
        T::List(_) => "[]",
        T::Map(_) | T::Model(..) => "{}",
        T::Color => "\"rgba(0,0,0,0.000)\"",
        _ => "\"\"",
    }
    .into()
}

/// A value in a style: known now, or an expression of the page.
#[derive(Clone)]
enum Css {
    Text(String),
    Js(String),
}

impl Css {
    fn map(self, text: impl FnOnce(String) -> String, js: impl FnOnce(String) -> String) -> Css {
        match self {
            Css::Text(t) => Css::Text(text(t)),
            Css::Js(j) => Css::Js(js(j)),
        }
    }

    /// 0 means "not set" and becomes `none`.
    fn positive(self, none: &str) -> Css {
        self.map(|t| if t == "0" { none.into() } else { t }, |j| format!("(({j})||\"{none}\")"))
    }
}

/// The rules of one element: JS that adds up strings, constant neighbours joined.
#[derive(Default)]
struct Style {
    parts: Vec<Css>,
}

impl Style {
    fn text(&mut self, s: &str) {
        match self.parts.last_mut() {
            Some(Css::Text(t)) => t.push_str(s),
            _ => self.parts.push(Css::Text(s.to_string())),
        }
    }

    fn put(&mut self, parts: impl IntoIterator<Item = Css>) {
        for p in parts {
            match p {
                Css::Text(t) => self.text(&t),
                js => self.parts.push(js),
            }
        }
    }

    /// `yes` where a bool holds, `no` where it does not or is not set.
    fn flag(&mut self, v: Option<Css>, yes: &str, no: &str) {
        match v {
            Some(Css::Js(j)) => self.parts.push(Css::Js(format!("(({j})?{}:{})", js_str(yes), js_str(no)))),
            Some(Css::Text(t)) if t == "true" => self.text(yes),
            _ => self.text(no),
        }
    }

    fn js(&self) -> String {
        let one = |p: &Css| match p {
            Css::Text(t) => js_str(t),
            Css::Js(j) => format!("({j})"),
        };
        // It starts with a string, so `+` never adds numbers.
        match self.parts.first() {
            None => "\"\"".into(),
            Some(Css::Js(_)) => format!("(\"\"+{})", self.parts.iter().map(one).collect::<Vec<_>>().join("+")),
            _ => format!("({})", self.parts.iter().map(one).collect::<Vec<_>>().join("+")),
        }
    }
}

fn const_js(c: &Const) -> String {
    match c {
        Const::Int(n) => n.to_string(),
        Const::Real(n) => {
            let n = weft_runtime::theme::resolve_real(*n);
            if n.fract() == 0.0 { format!("{n:.1}") } else { n.to_string() }
        }
        Const::Bool(b) => b.to_string(),
        Const::Str(s) => js_str(s),
        Const::Color(c) => js_str(&css_color(*c)),
        Const::Enum(s) => js_str(s),
    }
}

fn css_easing(name: &str) -> &'static str {
    match name {
        "easeIn" => "ease-in",
        "easeOut" => "ease-out",
        "easeInOut" => "ease-in-out",
        _ => "linear",
    }
}

/// 0xRRGGBBAA -> a CSS rgba() string literal.
fn css_color(c: u32) -> String {
    let c = weft_runtime::theme::resolve_color(c);
    let (r, g, b, a) = ((c >> 24) & 0xff, (c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff);
    format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
}

/// A Rust string as a JS string literal.
fn js_str(s: &str) -> String {
    format!("\"{}\"", esc_js(s))
}

fn esc_js(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_and_strings() {
        assert_eq!(css_color(0xff0000ff), "rgba(255,0,0,1.000)");
        assert_eq!(js_str("a\"b"), "\"a\\\"b\"");
    }

    /// State of a row has the row in its key and starts with the item.
    #[test]
    fn rows_have_state() {
        let src = "component Fold: Button { property int n: 0\n property bool open: n == 1\n \
                   text: open ? \"yes\" : \"no\"\n onClicked: open = !open }\n\
                   Window { for i in range(3): Column { for j in range(2): Fold { n: i + j } } }";
        let html = generate(&weft_compiler::compile_str(src).unwrap(), 100.0, 100.0).unwrap();
        let has = |s: &str| assert!(html.contains(s), "{s}\n{html}");
        has("S[\"2.open\"+\":\"+I0+\":\"+I1]??((L0+L1)===1)");
        has("S[\"2.open\"+\":\"+_L.i0+\":\"+_L.i1]=(!");
        assert!(!html.contains("S[\"2.open\"]"));
    }

    /// Only what is read is followed, and a page that reads nothing has no code for it.
    #[test]
    fn follows_what_is_read() {
        let page = |src: &str| {
            let prog = weft_compiler::compile_str(src).unwrap_or_else(|e| panic!("{e:?}"));
            generate(&prog, 100.0, 100.0).unwrap()
        };
        let row = |color: &str| {
            page(&format!("Window {{ for i in range(2): Rectangle {{ color: {color}\n onClicked: print(\"a\") }} }}"))
        };
        assert!(!row("\"red\"").contains("_hover"));
        // The same for rows and for lists that write only what is in view.
        let list = |inside: &str| page(&format!("Window {{ ListView {{ rowHeight: 20\n {inside} }} }}"));
        assert!(!page("Window { Text { text: \"a\" } }").contains("function _row"));
        assert!(!row("\"red\"").contains("function _win"));
        assert!(!list("Text { text: \"a\" }").contains("function _win"));
        assert!(list("for i in range(9): Text { text: \"a\" }").contains("function _win"));
        let html = row("hovered ? \"red\" : \"blue\"");
        assert!(html.contains("data-o=\\\"hovered\\\"") && html.contains("_hover"));
        assert!(html.contains("(S[\"1.hovered\"+\":\"+I"), "a value for each row");
    }
}
