// Weft for VS Code: live errors (weft check), formatting (weft fmt), completion and hover
// (weft schema), and "▶ Preview" above every window, component and preview block.
// Plain JavaScript with no dependencies: the `weft` program does the real work.
"use strict";

const vscode = require("vscode");
const cp = require("child_process");
const path = require("path");

let schema = null; // { elements: [{name, props: [{name, type}], signals, gpu}], functions }
const terminals = new Map();

function weftPath() {
  return vscode.workspace.getConfiguration("weft").get("path") || "weft";
}

/** Run weft with `args`, feeding `input` on stdin. Resolves with stdout (or rejects). */
function weft(args, input, cwd) {
  return new Promise((resolve, reject) => {
    const p = cp.spawn(weftPath(), args, { cwd });
    let out = "";
    let err = "";
    p.stdout.on("data", (d) => (out += d));
    p.stderr.on("data", (d) => (err += d));
    p.on("error", reject);
    p.on("close", (code) => (code === 0 ? resolve(out) : reject(new Error(err || out))));
    if (input !== undefined) p.stdin.end(input);
  });
}

// ---------- errors while typing ----------

function activateDiagnostics(context) {
  const diags = vscode.languages.createDiagnosticCollection("weft");
  context.subscriptions.push(diags);
  const timers = new Map();
  // Files that got an error from another file's check (an imported component).
  const foreign = new Map();

  async function check(doc) {
    if (doc.languageId !== "weft" || doc.uri.scheme !== "file") return;
    const file = doc.uri.fsPath;
    let list;
    try {
      const out = await weft(["check", file, "--json", "--stdin"], doc.getText(), path.dirname(file));
      list = JSON.parse(out);
    } catch (e) {
      vscode.window.setStatusBarMessage(`weft: ${String(e.message).split("\n")[0]}`, 5000);
      return;
    }
    const mine = [];
    const old = foreign.get(file);
    if (old) diags.delete(old);
    foreign.delete(file);
    for (const e of list) {
      const range = new vscode.Range(e.line - 1, e.col - 1, e.endLine - 1, Math.max(e.endCol - 1, e.col));
      const d = new vscode.Diagnostic(range, e.message, vscode.DiagnosticSeverity.Error);
      d.source = "weft";
      const target = path.resolve(path.dirname(file), e.file);
      if (path.resolve(e.file) === file || target === file || e.file === file) {
        mine.push(d);
      } else {
        const other = vscode.Uri.file(path.isAbsolute(e.file) ? e.file : path.resolve(e.file));
        diags.set(other, [d]);
        foreign.set(file, other);
        // Also mark this file, so the error is visible where the user is typing.
        const here = new vscode.Diagnostic(
          new vscode.Range(0, 0, 0, 0),
          `${e.file}:${e.line}:${e.col}: ${e.message}`,
          vscode.DiagnosticSeverity.Error
        );
        here.source = "weft";
        mine.push(here);
      }
    }
    diags.set(doc.uri, mine);
  }

  function schedule(doc, ms) {
    clearTimeout(timers.get(doc.uri.toString()));
    timers.set(doc.uri.toString(), setTimeout(() => check(doc), ms));
  }

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((d) => schedule(d, 0)),
    vscode.workspace.onDidSaveTextDocument((d) => schedule(d, 0)),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (vscode.workspace.getConfiguration("weft").get("checkOnType")) schedule(e.document, 300);
    }),
    vscode.workspace.onDidCloseTextDocument((d) => diags.delete(d.uri))
  );
  vscode.workspace.textDocuments.forEach((d) => schedule(d, 0));
}

// ---------- formatting ----------

const formatter = {
  async provideDocumentFormattingEdits(doc) {
    try {
      const out = await weft(["fmt", doc.uri.fsPath, "--stdin"], doc.getText(), path.dirname(doc.uri.fsPath));
      if (out === doc.getText()) return [];
      const all = new vscode.Range(doc.positionAt(0), doc.positionAt(doc.getText().length));
      return [vscode.TextEdit.replace(all, out)];
    } catch (e) {
      return [];
    }
  },
};

// ---------- completion and hover ----------

async function loadSchema() {
  if (schema) return schema;
  try {
    schema = JSON.parse(await weft(["schema"]));
  } catch (e) {
    schema = { elements: [], functions: [] };
  }
  return schema;
}

// ---------- English and Russian ----------
// The same code can be written in Russian (`Кнопка { текст: "Ok" }`); `weft schema` gives the
// word table. A file is Russian when a Weft word in it is Russian; completion follows it.

function maps(s) {
  if (!s._m) {
    const mk = (obj) => {
      const to = new Map(Object.entries(obj || {}));
      const from = new Map([...to].map(([en, w]) => [w, en]));
      return { to, from };
    };
    s._m = { ru: mk(s.russian), uz: mk(s.uzbek) };
    // keep the old field names for the hover helper
    s._ru = s._m.ru.to;
    s._en = s._m.ru.from;
    s._alias = new Map([
      ["ha", "true"], ["töğri", "true"], ["yöq", "false"], ["notöğri", "false"], ["qaçon", "if"],
      ["да", "true"], ["верно", "true"], ["неверно", "false"], ["когда", "if"],
    ]);
  }
  return s;
}

/** The language a file is written in: "en", "ru" or "uz". */
function fileLang(s, text) {
  maps(s);
  const clean = text.replace(/"[^"\n]*"|\/\/.*$/gm, "");
  let ru = 0, uz = 0;
  for (const m of clean.matchAll(/[\p{L}_][\p{L}\p{N}_]*/gu)) {
    const w = m[0];
    if (/[^\x00-\x7f]/.test(w) && (s._m.ru.from.has(w) || /^при\p{Lu}/u.test(w) || /^(Начало|начало|Конец|конец)$/.test(w))) ru++;
    if (/^(Boşlaş|boşlaş|Tugaş|tugaş)$/.test(w) || ["ha", "töğri", "yöq", "notöğri", "qaçon"].includes(w)) uz++;
    else { const en = s._m.uz.from.get(w); if (en && en !== w) uz++; }
  }
  if (uz > 0 && uz >= ru) return "uz";
  if (ru > 0) return "ru";
  return "en";
}

/** `font.size` -> the word in `lang` ("en" leaves it unchanged). */
function say(s, name, lang) {
  if (lang === true) lang = "ru"; // back-compat
  if (!lang || lang === "en") return name;
  maps(s);
  const M = s._m[lang].to;
  const cap = (x) => x[0].toUpperCase() + x.slice(1);
  const low = (x) => x[0].toLowerCase() + x.slice(1);
  const inner = (x) => cap(M.get(low(x)) || low(x));
  return name
    .split(".")
    .map((w) => {
      if (M.has(w)) return M.get(w);
      const h = /^on(\p{Lu})(.*)$/u.exec(w);
      if (!h) return w;
      const rest = h[1] + h[2];
      if (lang === "ru") return rest.endsWith("Changed") ? "приИзменении" + inner(rest.slice(0, -7)) : "при" + inner(rest);
      // Uzbek: suffix
      if (rest.endsWith("Changed")) return low(M.get(low(rest.slice(0, -7))) || low(rest.slice(0, -7))) + "Özgarganda";
      return low(M.get(low(rest)) || low(rest)) + "Da";
    })
    .join(".");
}

/** A Russian or Uzbek word -> English (for looking things up in the schema). */
function english(s, name) {
  maps(s);
  return name
    .split(".")
    .map((w) => s._alias.get(w) || s._m.ru.from.get(w) || s._m.uz.from.get(w) || w)
    .join(".");
}

/** `Начало`/`Begin`/`Boşlaş` and `Конец`/`End`/`Tugaş` as braces, keeping every offset. */
function braces(text) {
  return text.replace(
    /(^|[^\p{L}\p{N}_])(Начало|начало|Begin|Boşlaş|boşlaş|Конец|конец|End|Tugaş|tugaş)(?![\p{L}\p{N}_])/gu,
    (m, pre, w) => {
      const open = /^(Начало|начало|Begin|Boşlaş|boşlaş)$/.test(w);
      return pre + (open ? "{" : "}") + " ".repeat(w.length - 1);
    }
  );
}

/** Name of the element whose `{ ... }` contains `offset` (e.g. "Text"), if any. */
function enclosingElement(text0, offset) {
  const text = braces(text0);
  let depth = 0;
  for (let i = offset - 1; i >= 0; i--) {
    const c = text[i];
    if (c === "}") depth++;
    else if (c === "{") {
      if (depth === 0) {
        const m = /(\p{Lu}[\p{L}\p{N}_]*)\s*$/u.exec(text.slice(Math.max(0, i - 80), i));
        if (m) {
          // `component Card: Rectangle {` -> Rectangle (the base element)
          return m[1];
        }
        return null;
      }
      depth--;
    }
  }
  return null;
}

/** Components declared in the workspace: name -> base element. */
async function workspaceComponents() {
  const map = new Map();
  const files = await vscode.workspace.findFiles("**/*.weft", "**/target/**", 500);
  for (const f of files) {
    const doc = await vscode.workspace.openTextDocument(f);
    for (const m of doc.getText().matchAll(/(?:component|компонент)\s+(\p{Lu}[\p{L}\p{N}_]*)\s*:\s*(\p{Lu}[\p{L}\p{N}_]*)/gu)) {
      map.set(m[1], m[2]);
    }
  }
  return map;
}

function baseElement(s, comps, name) {
  for (let i = 0; i < 10 && name; i++) {
    const en = english(s, name);
    const el = s.elements.find((e) => e.name === en);
    if (el) return el;
    name = comps.get(name);
  }
  return null;
}

const completion = {
  async provideCompletionItems(doc, pos) {
    const s = await loadSchema();
    const comps = await workspaceComponents();
    const items = [];
    const text = doc.getText();
    const lang = fileLang(s, text);
    const line = doc.lineAt(pos.line).text.slice(0, pos.character);
    const afterColon = /:\s*[\p{L}\p{N}_.]*$/u.test(line);
    const owner = enclosingElement(text, doc.offsetAt(pos));
    const el = baseElement(s, comps, owner);
    if (afterColon) {
      // Values: enum members of this property, functions.
      const prop = /(\p{Ll}[\p{L}\p{N}_.]*)\s*:\s*[\p{L}\p{N}_]*$/u.exec(line);
      const p = el && prop && el.props.find((x) => x.name === english(s, prop[1]));
      if (p && p.type.includes("|")) {
        for (const v of p.type.split("|")) {
          items.push(new vscode.CompletionItem(say(s, v, lang), vscode.CompletionItemKind.EnumMember));
        }
      }
      for (const f0 of s.functions) {
        const f = say(s, f0, lang);
        const it = new vscode.CompletionItem(f, vscode.CompletionItemKind.Function);
        it.insertText = new vscode.SnippetString(`${f}($1)`);
        items.push(it);
      }
      return items;
    }
    if (el) {
      for (const p of el.props) {
        const name = say(s, p.name, lang);
        const it = new vscode.CompletionItem(name, vscode.CompletionItemKind.Property);
        it.detail = p.type.includes("|") ? p.type.replace(/\|/g, " | ") : p.type;
        if (ru) it.detail += ` (${p.name})`;
        it.insertText = new vscode.SnippetString(`${name}: $0`);
        items.push(it);
      }
      for (const sig of el.signals) {
        const h = say(s, "on" + sig[0].toUpperCase() + sig.slice(1), lang);
        const it = new vscode.CompletionItem(h, vscode.CompletionItemKind.Event);
        it.insertText = new vscode.SnippetString(`${h}: $0`);
        items.push(it);
      }
    }
    // Elements and components, inserted as a block in the 2-space style.
    const names = s.elements.map((e) => [e.name, e.gpu ? "built-in (gpu)" : "built-in"]);
    for (const [c, base] of comps) names.push([c, `component: ${base}`]);
    for (const [n0, detail] of names) {
      const n = say(s, n0, lang);
      const it = new vscode.CompletionItem(n, vscode.CompletionItemKind.Class);
      it.detail = detail;
      it.insertText = new vscode.SnippetString(`${n} {\n  $0\n}`);
      items.push(it);
    }
    for (const k of ["property", "signal", "if", "for", "component", "preview", "import"]) {
      items.push(new vscode.CompletionItem(say(s, k, lang), vscode.CompletionItemKind.Keyword));
    }
    return items;
  },
};

const hover = {
  async provideHover(doc, pos) {
    const s = await loadSchema();
    const range = doc.getWordRangeAtPosition(pos, /[\p{L}_][\p{L}\p{N}_.]*/u);
    if (!range) return null;
    const lang = fileLang(s, doc.getText());
    const word = english(s, doc.getText(range));
    // both names, so a reader of either language sees the other one
    const both = (n) => {
      const t = say(s, n, lang === "en" ? "ru" : lang);
      return lang !== "en" ? `\`${say(s, n, lang)}\` (\`${n}\`)` : (t !== n ? `\`${n}\` (\`${t}\`)` : `\`${n}\``);
    };
    const el = s.elements.find((e) => e.name === word);
    if (el) {
      const props = el.props.map((p) => `${both(p.name)}: ${p.type.replace(/\|/g, " | ")}`).join("  \n");
      return new vscode.Hover(new vscode.MarkdownString(`**${both(el.name)}**${el.gpu ? " (gpu)" : ""}\n\n${props}`));
    }
    const comps = await workspaceComponents();
    const owner = baseElement(s, comps, enclosingElement(doc.getText(), doc.offsetAt(range.start)));
    const p = owner && owner.props.find((x) => x.name === word);
    if (p) return new vscode.Hover(new vscode.MarkdownString(`${both(p.name)}: ${p.type.replace(/\|/g, " | ")}`));
    return null;
  },
};

// ---------- ▶ Preview above windows, components and preview blocks ----------

const lenses = {
  provideCodeLenses(doc) {
    const out = [];
    const seen = new Set();
    for (let i = 0; i < doc.lineCount; i++) {
      const line = doc.lineAt(i).text;
      let m;
      const range = new vscode.Range(i, 0, i, 0);
      if ((m = /^test\s+"([^"]*)"/.exec(line))) {
        out.push(new vscode.CodeLens(range, { title: "▶ Run test", command: "weft.test", arguments: [doc.uri, m[1]] }));
        continue;
      }
      if ((m = /^component\s+([A-Z]\w*)/.exec(line)) || (m = /^preview\s+([A-Z]\w*)/.exec(line))) {
        if (line.startsWith("preview") && seen.has(m[1])) continue;
        seen.add(m[1]);
        out.push(
          new vscode.CodeLens(range, {
            title: `▶ Preview ${m[1]}`,
            command: "weft.preview",
            arguments: [doc.uri, m[1]],
          })
        );
      } else if (/^[A-Z]\w*\s*\{/.test(line)) {
        out.push(new vscode.CodeLens(range, { title: "▶ Run (hot reload)", command: "weft.run", arguments: [doc.uri] }));
      }
    }
    return out;
  },
};

// ---------- Ctrl+click: paths in strings, component names ----------

const fs = require("fs");
const LINKABLE = /\.(weft|wgsl|json|toml|ya?ml|png|jpe?g|svg|txt|csv|md|html|css)$/i;

/** What a path in `import "..."` / `file("...")` / any "x.ext" string opens. */
function resolvePath(base, rel) {
  const p = path.resolve(base, rel);
  try {
    const st = fs.statSync(p);
    if (st.isFile()) return { file: p };
    if (st.isDirectory()) {
      const own = path.join(p, path.basename(p) + ".weft");
      return fs.existsSync(own) ? { file: own } : { dir: p };
    }
  } catch (e) {
    if (fs.existsSync(p + ".weft")) return { file: p + ".weft" };
  }
  return null;
}

const links = {
  provideDocumentLinks(doc) {
    const out = [];
    const base = path.dirname(doc.uri.fsPath);
    const text = doc.getText();
    const re = /\b(import|use)\s+"([^"\n]+)"|\bfile\(\s*"([^"\n]+)"\s*\)|"([^"\n{}]+)"/g;
    for (let m; (m = re.exec(text)); ) {
      const rel = m[2] || m[3] || m[4];
      if (m[4] && !LINKABLE.test(rel)) continue; // plain strings: only ones that look like files
      const target = resolvePath(base, rel);
      if (!target) continue;
      const start = m.index + m[0].indexOf('"') + 1;
      const range = new vscode.Range(doc.positionAt(start), doc.positionAt(start + rel.length));
      let uri;
      if (target.file) uri = vscode.Uri.file(target.file);
      else {
        const arg = encodeURIComponent(JSON.stringify([vscode.Uri.file(target.dir)]));
        uri = vscode.Uri.parse(`command:revealInExplorer?${arg}`);
      }
      const link = new vscode.DocumentLink(range, uri);
      link.tooltip = target.file ? `Open ${path.relative(base, target.file)}` : "Show folder";
      out.push(link);
    }
    return out;
  },
};

/** Ctrl+click on `StatCard` goes to `component StatCard: ...`. */
const definitions = {
  async provideDefinition(doc, pos) {
    const range = doc.getWordRangeAtPosition(pos, /[A-Z]\w*/);
    if (!range) return null;
    const name = doc.getText(range);
    const re = new RegExp(`^\\s*component\\s+${name}\\b`, "m");
    const docs = [doc];
    for (const f of await vscode.workspace.findFiles("**/*.weft", "**/target/**", 500)) {
      if (f.fsPath !== doc.uri.fsPath) docs.push(await vscode.workspace.openTextDocument(f));
    }
    for (const d of docs) {
      const m = re.exec(d.getText());
      if (m) {
        const at = d.positionAt(m.index + m[0].indexOf(name));
        return new vscode.Location(d.uri, at);
      }
    }
    return null;
  },
};

function runInTerminal(name, args, cwd) {
  let t = terminals.get(name);
  if (t && t.exitStatus === undefined) t.dispose();
  t = vscode.window.createTerminal({ name, cwd });
  terminals.set(name, t);
  const quote = (a) => (/[\s"']/.test(a) ? `"${a.replace(/"/g, '\\"')}"` : a);
  t.sendText([weftPath(), ...args].map(quote).join(" "));
  t.show(true);
}

async function pickComponent(uri) {
  const doc = await vscode.workspace.openTextDocument(uri);
  const names = [...doc.getText().matchAll(/^component\s+([A-Z]\w*)/gm)].map((m) => m[1]);
  if (names.length === 0) return null;
  return names.length === 1 ? names[0] : vscode.window.showQuickPick(names, { placeHolder: "Component to preview" });
}

function activate(context) {
  const sel = { language: "weft", scheme: "file" };
  activateDiagnostics(context);
  context.subscriptions.push(
    vscode.languages.registerDocumentFormattingEditProvider(sel, formatter),
    vscode.languages.registerCompletionItemProvider(sel, completion, ":", " ", "\n"),
    vscode.languages.registerHoverProvider(sel, hover),
    vscode.languages.registerCodeLensProvider(sel, lenses),
    vscode.languages.registerDocumentLinkProvider(sel, links),
    vscode.languages.registerDefinitionProvider(sel, definitions),
    vscode.commands.registerCommand("weft.preview", async (uri, name) => {
      uri = uri || vscode.window.activeTextEditor?.document.uri;
      if (!uri) return;
      name = name || (await pickComponent(uri));
      if (!name) return;
      await vscode.workspace.saveAll(false);
      const file = uri.fsPath;
      runInTerminal(`Weft: ${name}`, ["run", file, "--component", name], path.dirname(file));
    }),
    vscode.commands.registerCommand("weft.test", async (uri, name) => {
      uri = uri || vscode.window.activeTextEditor?.document.uri;
      if (!uri) return;
      await vscode.workspace.saveAll(false);
      const args = ["test", uri.fsPath];
      if (name) args.push(name);
      runInTerminal("Weft: test", args, path.dirname(uri.fsPath));
    }),
    vscode.commands.registerCommand("weft.run", async (uri) => {
      uri = uri || vscode.window.activeTextEditor?.document.uri;
      if (!uri) return;
      await vscode.workspace.saveAll(false);
      runInTerminal(`Weft: ${path.basename(uri.fsPath)}`, ["run", uri.fsPath], path.dirname(uri.fsPath));
    })
  );
}

function deactivate() {}

module.exports = { activate, deactivate, enclosingElement, resolvePath, links };
