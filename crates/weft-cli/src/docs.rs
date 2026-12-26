//! `weft docs [out]`: the documentation site (static HTML, opens without a server).
//!
//! Sections:
//! - Documentation: the guide pages from `docs/guide/*.md` and the element reference, which is
//!   generated from the engine's own schema, so it cannot fall behind the code;
//! - Examples: every `examples/*.weft` and `examples/*/main.weft`, with a picture drawn by Weft
//!   itself (or `examples/shots/<name>.png` for GPU examples), the run command and all files.
//!
//! Every example is compiled while the site is built: a broken example stops the build.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use weft_runtime::{Ui, schema};

use crate::i18n::{self, t};

struct Page {
    slug: String,
    title: String,
    section: &'static str,
    body: String,
}

struct Example {
    slug: String,
    title: String,
    about: String,
    entry: PathBuf,
    files: Vec<PathBuf>,
}

/// `llms.txt` (index for language models) and `llms-full.txt` (all guide pages in one file).
fn llms(mds: &[PathBuf], out: &Path) -> Result<(), String> {
    let mut index = String::from(
        "# Weft\n\n> Declarative UI language (.weft, QML-like) compiled to a small native Rust binary. \
         2-space indent, one property per line, `import { A } from \"x.weft\"`. \
         Tools for AI: `weft mcp` (check, render, interact, fmt, schema, components, docs).\n\n## Docs\n\n",
    );
    let mut full = String::new();
    for md in mds {
        let text = std::fs::read_to_string(md).map_err(|e| e.to_string())?;
        let stem = md.file_stem().unwrap().to_string_lossy();
        let slug = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
        let title = text.lines().next().unwrap_or("").trim_start_matches('#').trim();
        index.push_str(&format!("- [{title}](en/{slug}.html)\n"));
        full.push_str(&text);
        full.push_str("\n\n");
    }
    index.push_str("- [Elements](en/elements.html)\n- [Themes](en/themes.html)\n\nFull text: llms-full.txt\n");
    full.push_str("# Elements (JSON schema)\n\n```json\n");
    full.push_str(&crate::schema_json());
    full.push_str("\n```\n");
    std::fs::write(out.join("llms.txt"), index).map_err(|e| e.to_string())?;
    std::fs::write(out.join("llms-full.txt"), full).map_err(|e| e.to_string())
}

/// Build the site in every language: `<out>/<lang>/*.html`, shared `img/` and `style.css`,
/// and `<out>/index.html` that opens the reader's language.
pub fn build(root: &Path, out: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(out.join("img")).map_err(|e| e.to_string())?;
    let mut total = 0;
    for (lang, _) in i18n::LANGS {
        i18n::set(lang);
        total += build_lang(root, out, lang)?;
    }
    i18n::set("ru");
    std::fs::write(out.join("style.css"), CSS).map_err(|e| e.to_string())?;
    std::fs::write(out.join("favicon.svg"), FAVICON).map_err(|e| e.to_string())?;
    // The system diagram, shared by every language.
    if let Ok(diagram) = std::fs::read_to_string(root.join("docs/architecture.html")) {
        let _ = std::fs::write(out.join("architecture.html"), diagram);
    }
    std::fs::write(out.join("index.html"), LANG_REDIRECT).map_err(|e| e.to_string())?;
    llms(&guide_files(&root.join("docs/guide/en"))?, out)?;
    Ok(total)
}

fn guide_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut mds: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    mds.sort();
    Ok(mds)
}

/// Pictures are drawn once and shared by every language.
fn drawn_before(file: &Path) -> bool {
    thread_local! {
        static DONE: std::cell::RefCell<std::collections::HashSet<PathBuf>> = Default::default();
    }
    DONE.with(|d| !d.borrow_mut().insert(file.to_path_buf()))
}

fn build_lang(root: &Path, site: &Path, lang: &str) -> Result<usize, String> {
    let out = &site.join(lang);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut pages = Vec::new();

    // Documentation: guide pages, then the generated element reference.
    let guide = root.join("docs/guide").join(lang);
    let mut mds: Vec<PathBuf> = std::fs::read_dir(&guide)
        .map_err(|e| format!("cannot read {}: {e}", guide.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    mds.sort();
    for md in &mds {
        let text = std::fs::read_to_string(md).map_err(|e| e.to_string())?;
        let stem = md.file_stem().unwrap().to_string_lossy();
        let slug = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-').to_string();
        let title = text.lines().next().unwrap_or("").trim_start_matches('#').trim().to_string();
        let body = markdown(&text, root, site)?;
        pages.push(Page { slug, title, section: "docs", body });
    }
    pages.push(Page { slug: "elements".into(), title: t("Элементы"), section: "docs", body: elements() });
    pages.push(Page {
        slug: "words".into(), title: t("English, русский и özbek"), section: "docs", body: words()
    });
    pages.push(Page {
        slug: "themes".into(), title: t("Темы и каталог"), section: "docs", body: themes(root, site)?
    });

    // Weft Kit: one page per component, pictures in every theme.
    kit_pages(site, &mut pages)?;

    // Examples.
    let examples = find_examples(&root.join("examples"))?;
    let mut cards = String::new();
    for ex in &examples {
        let img = example_image(root, ex, site)?;
        let _ = write!(
            cards,
            "<a class=\"card\" href=\"ex-{slug}.html\"><img src=\"{img}\" alt=\"\"><b>{t}</b><span>{a}</span></a>",
            slug = ex.slug,
            t = esc(&ex.title),
            a = esc(first_sentence(&ex.about)),
        );
        let mut body = format!("<h1>{}</h1>", esc(&ex.title));
        if !ex.about.is_empty() {
            let _ = write!(body, "<p>{}</p>", inline(&esc(&ex.about)));
        }
        let rel = ex.entry.strip_prefix(root).unwrap_or(&ex.entry).display().to_string();
        let _ = write!(
            body,
            "<img class=\"shot\" src=\"{img}\" alt=\"\"><p>{run}</p><pre><code>weft run {rel}</code></pre>",
            run = t("Запуск с hot reload:")
        );
        for f in &ex.files {
            let name = f.strip_prefix(ex.entry.parent().unwrap()).unwrap_or(f).display().to_string();
            let code = std::fs::read_to_string(f).map_err(|e| e.to_string())?;
            let lang = if name.ends_with(".wgsl") { "wgsl" } else { "weft" };
            let _ = write!(body, "<h2 class=\"file\">{}</h2>{}", esc(&name), code_block(&code, lang));
        }
        pages.push(Page { slug: format!("ex-{}", ex.slug), title: ex.title.clone(), section: "examples", body });
    }
    pages.push(Page {
        slug: "examples".into(),
        title: t("Примеры"),
        section: "examples",
        body: format!(
            "<h1>{}</h1><p>{}</p><div class=\"cards\">{cards}</div>",
            t("Примеры"),
            t("Каждый пример — настоящий файл из <code>examples/</code>; при сборке сайта он компилируется, а картинку рисует сам Weft.")
        ),
    });

    // Home page: `<!-- examples -->` in index.md shows the gallery.
    for p in pages.iter_mut().filter(|p| p.slug == "index") {
        p.body = p.body.replace("<p>&lt;!-- examples --&gt;</p>", &format!("<div class=\"cards\">{cards}</div>"));
    }
    let home = std::fs::read_to_string(guide.join("index.md")).ok();
    if home.is_none() {
        let first = pages.iter().find(|p| p.section == "docs").map(|p| p.slug.clone()).unwrap_or_default();
        pages.push(Page {
            slug: "index".into(),
            title: "Weft".into(),
            section: "docs",
            body: format!("<meta http-equiv=\"refresh\" content=\"0; url={first}.html\">"),
        });
    }

    let index = search_index(&pages);
    for p in &pages {
        // pictures and styles are shared one level up
        let html = layout(p, &pages, &examples)
            .replace("src=\"img/", "src=\"../img/")
            .replace("data-base=\"img/", "data-base=\"../img/")
            .replace("href=\"style.css\"", "href=\"../style.css\"")
            .replace("href=\"favicon.svg\"", "href=\"../favicon.svg\"");
        std::fs::write(out.join(format!("{}.html", p.slug)), html).map_err(|e| e.to_string())?;
    }
    let search = SEARCH_JS.replace("Ничего не найдено", &t("Ничего не найдено"));
    std::fs::write(out.join("search.js"), format!("const WEFT_INDEX = {index};\n{search}"))
        .map_err(|e| e.to_string())?;
    Ok(pages.len())
}

// ---------- Weft Kit ----------

/// Draw kit component `item` in `theme`, cropped to the component, at 2x.
fn kit_shot(item: &crate::kit::Item, theme: &str, file: &Path) -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("weft-kit-{}-{}.weft", std::process::id(), item.name));
    std::fs::write(&tmp, item.source).map_err(|e| e.to_string())?;
    let c = weft_compiler::compile_component(&tmp, &item.component);
    let _ = std::fs::remove_file(&tmp);
    let c = c.map_err(|e| format!("kit `{}` does not compile:\n{e}", item.name))?;
    let root = weft_interp::instantiate(std::rc::Rc::new(c.program));
    root.set("theme", theme);
    let mut ui = Ui::new(root);
    let pm = ui.snapshot(2.0);
    let r = ui.root.children().first().map(|n| n.geom.get()).unwrap_or_default();
    let pad = 24.0;
    let (x0, y0) = (((r.x - pad).max(0.0) * 2.0) as i32, ((r.y - pad).max(0.0) * 2.0) as i32);
    let x1 = (((r.x + r.w + pad) * 2.0) as i32).min(pm.width() as i32);
    let y1 = (((r.y + r.h + pad) * 2.0) as i32).min(pm.height() as i32);
    let rect = tiny_skia::IntRect::from_ltrb(x0, y0, x1.max(x0 + 1), y1.max(y0 + 1)).ok_or("empty kit picture")?;
    let crop = pm.clone_rect(rect).ok_or("empty kit picture")?;
    crop.save_png(file).map_err(|e| e.to_string())
}

/// `<img>` that follows the theme picked in the site header.
fn themed_img(base: &str, alt: &str) -> String {
    format!("<img class=\"themed\" data-base=\"{base}\" src=\"{base}-weft.png\" alt=\"{}\">", esc(alt))
}

fn kit_pages(out: &Path, pages: &mut Vec<Page>) -> Result<String, String> {
    std::fs::create_dir_all(out.join("img/kit")).map_err(|e| e.to_string())?;
    let mut cards = String::new();
    for item in crate::kit::all() {
        for theme in schema::THEMES {
            let file = out.join(format!("img/kit/{}-{theme}.png", item.name));
            if !drawn_before(&file) {
                kit_shot(&item, theme, &file)?;
            }
        }
        let base = format!("img/kit/{}", item.name);
        let _ = write!(
            cards,
            "<a class=\"card kit\" href=\"kit-{n}.html\"><div class=\"pic\">{img}</div><b>{c}</b><span>{a}</span></a>",
            n = item.name,
            img = themed_img(&base, &item.component),
            c = item.component,
            a = esc(&crate::kit::tr(&item.about)),
        );
        let mut body = format!("<h1>{}</h1><p>{}</p>", item.component, inline(&esc(&crate::kit::tr(&item.about))));
        let _ = write!(body, "<div class=\"kitshot\">{}</div>", themed_img(&base, &item.component));
        let _ = write!(
            body,
            "<h2>{}</h2><pre><code>weft add {n}</code></pre><p>{}</p>",
            t("Добавить в проект"),
            t("Файл появится в <code>components/{n}/{n}.weft</code> — код ваш, меняйте как нужно. Компонент сразу доступен по имени <code>{c}</code>.")
                .replace("{n}", item.name)
                .replace("{c}", &item.component),
            n = item.name,
        );
        if !item.props.is_empty() {
            let _ = write!(
                body,
                "<h2>{}</h2><table><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>",
                t("Свойства"),
                t("Свойство"),
                t("Тип"),
                t("По умолчанию"),
                t("Описание")
            );
            for p in &item.props {
                let _ = write!(
                    body,
                    "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    p.name,
                    p.ty,
                    if p.default.is_empty() { String::new() } else { format!("<code>{}</code>", esc(&p.default)) },
                    inline(&esc(&crate::kit::tr(&p.doc)))
                );
            }
            body += "</table>";
        }
        if !item.signals.is_empty() {
            let _ = write!(
                body,
                "<h2>{}</h2><table><tr><th>{}</th><th>{}</th></tr>",
                t("Сигналы"),
                t("Сигнал"),
                t("Описание")
            );
            for (sig, doc) in &item.signals {
                let doc = crate::kit::tr(doc);
                let _ = write!(body, "<tr><td><code>{}</code></td><td>{}</td></tr>", esc(sig), inline(&esc(&doc)));
            }
            body += "</table>";
        }
        let _ = write!(body, "<h2 class=\"file\">{}.weft</h2>{}", item.name, code_block(item.source, "weft"));
        pages.push(Page { slug: format!("kit-{}", item.name), title: item.component.clone(), section: "kit", body });
    }
    pages.push(Page {
        slug: "kit".into(),
        title: t("Компоненты"),
        section: "kit",
        body: format!(
            "<h1>{}</h1><p>{}</p><div class=\"cards\">{cards}</div>",
            t("Компоненты (Weft Kit)"),
            t("Готовые компоненты в духе shadcn/ui: это не библиотека, а код, который вы копируете в свой проект командой <code>weft add имя</code> и дальше меняете как хотите. Цвета и скругления берутся из темы (<code>theme.surface</code>, <code>theme.radius</code>…), поэтому компоненты сами подстраиваются под выбранную тему — переключите её вверху страницы. AI-ассистенты получают тот же список через инструмент <code>kit</code> сервера <code>weft mcp</code>. Код можно получить и по-русски: <code>weft add имя --lang ru</code>.")
        ),
    });
    Ok(cards)
}

// ---------- examples ----------

fn find_examples(dir: &Path) -> Result<Vec<Example>, String> {
    let mut out = Vec::new();
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let (slug, entry) = if p.is_file() && p.extension().is_some_and(|x| x == "weft") {
            (p.file_stem().unwrap().to_string_lossy().to_string(), p.clone())
        } else if p.is_dir() && p.join("main.weft").is_file() {
            (p.file_name().unwrap().to_string_lossy().to_string(), p.join("main.weft"))
        } else {
            continue;
        };
        let c = weft_compiler::compile_file(&entry).map_err(|e| format!("example {slug} does not compile:\n{e}"))?;
        let src = std::fs::read_to_string(&entry).map_err(|e| e.to_string())?;
        let about: Vec<&str> = src
            .lines()
            .take_while(|l| l.starts_with("//"))
            .map(|l| l.trim_start_matches('/').trim())
            .filter(|l| !l.starts_with("Run:"))
            .collect();
        let mut title: String = slug.replace(['_', '-'], " ");
        title[..1].make_ascii_uppercase();
        out.push(Example { slug, title, about: about.join(" "), entry, files: c.deps });
    }
    Ok(out)
}

fn example_image(root: &Path, ex: &Example, out: &Path) -> Result<String, String> {
    let name = format!("img/ex-{}.png", ex.slug);
    let shot = root.join("examples/shots").join(format!("{}.png", ex.slug));
    if drawn_before(&out.join(&name)) {
        return Ok(name);
    }
    if shot.is_file() {
        std::fs::copy(&shot, out.join(&name)).map_err(|e| e.to_string())?;
        return Ok(name);
    }
    let (root_node, _) = weft_interp::load_file(&ex.entry)?;
    let mut ui = Ui::new(root_node);
    ui.snapshot(1.0).save_png(out.join(&name)).map_err(|e| e.to_string())?;
    Ok(name)
}

fn first_sentence(s: &str) -> &str {
    s.split_inclusive(". ").next().unwrap_or(s).trim()
}

// ---------- element reference (from the schema) ----------

fn init_text(i: &schema::Init) -> String {
    match i {
        schema::Init::Auto => t("авто"),
        schema::Init::Int(v) => v.to_string(),
        schema::Init::Real(v) => v.to_string(),
        schema::Init::Bool(v) => v.to_string(),
        schema::Init::Str(s) => format!("\"{s}\""),
        schema::Init::Color(c) => format!("#{c:08x}"),
        schema::Init::Enum(s) => s.to_string(),
    }
}

fn ty_text(t: &schema::Ty) -> String {
    match t {
        schema::Ty::Enum(vs) => vs.join(" | "),
        t => t.name().into(),
    }
}

fn props_table(props: &[schema::Prop]) -> String {
    let mut s = format!(
        "<table><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>",
        t("Свойство"),
        t("По-русски"),
        t("Тип"),
        t("По умолчанию")
    );
    let ro_text = format!(" <small>{}</small>", t("(только чтение)"));
    for p in props {
        let ro = if p.read_only() { ro_text.as_str() } else { "" };
        let _ = write!(
            s,
            "<tr><td><code>{}</code>{ro}</td><td><code>{}</code></td><td>{}</td><td><code>{}</code></td></tr>",
            p.name,
            ru(p.name),
            esc(&ty_text(&p.ty)),
            esc(&init_text(&p.default))
        );
    }
    s + "</table>"
}

/// The Russian name of a Weft word (`font.size` → `шрифт.размер`).
fn ru(name: &str) -> String {
    name.split('.').map(|w| weft_syntax::lang::word_in(w, weft_syntax::lang::Lang::Ru)).collect::<Vec<_>>().join(".")
}

/// All Weft words in both languages, from the same table the lexer uses.
fn words() -> String {
    use weft_syntax::lang::WORDS;
    let groups = [
        ("import", t("Ключевые слова")),
        ("int", t("Типы")),
        ("Window", t("Элементы")),
        ("width", t("Свойства")),
        ("start", t("Значения")),
        ("abs", t("Функции")),
        ("muted", t("Значения темы (кроме совпадающих со свойствами)")),
        ("onClicked", t("Обработчики")),
        ("Field", "Weft Kit".to_string()),
    ];
    let mut s = format!(
        "<h1>{}</h1><p>{}</p>",
        t("English, русский и özbek"),
        t(
            "Код Weft можно писать на английском (по умолчанию), на русском, как в 1С, или на узбекском. Это один и тот же язык: каждое слово ниже значит одно и то же, а <code>weft fmt --lang en|ru|uz</code> переводит файл целиком. Строки, комментарии и ваши собственные имена остаются как есть. Подробнее — в разделе <a href=\"language.html\">Язык</a>."
        )
    );
    s += &code_block("Кнопка Начало\n  текст: \"+1\"\n  основной: истина\n  приНажатии: счёт += 1\nКонец", "weft");
    s += &code_block("Tugma Boşlaş\n  matn: \"+1\"\n  asosiy: rost\n  bosilganda: hisob += 1\nTugaş", "weft");
    let _ = write!(
        s,
        "<p>{}</p><p>{}</p>",
        t(
            "Обработчики своих сигналов и изменений строятся по правилу: <code>onReset</code> → <code>приReset</code>, <code>onCountChanged</code> → <code>приИзмененииCount</code>; для своего свойства <code>счёт</code> — <code>приИзмененииСчёт</code>."
        ),
        t(
            "Блок пишется несколькими способами, их можно смешивать: <code>{ … }</code>, <code>Начало … Конец</code> (или <code>начало … конец</code>), <code>Begin … End</code> и по-узбекски <code>Boşlaş … Tugaş</code>. <code>weft fmt --lang ru</code> пишет <code>Начало … Конец</code>, <code>--lang uz</code> — <code>Boşlaş … Tugaş</code>, <code>--lang en</code> — фигурные скобки."
        )
    );
    let mut open = false;
    for (en, ru, uz) in WORDS {
        if let Some((_, title)) = groups.iter().find(|(first, _)| first == en) {
            if open {
                s += "</table>";
            }
            let _ = write!(
                s,
                "<h2>{title}</h2><table><tr><th>English</th><th>{}</th><th>O‘zbekcha</th></tr>",
                t("Русский")
            );
            open = true;
        }
        let _ = write!(s, "<tr><td><code>{en}</code></td><td><code>{ru}</code></td><td><code>{uz}</code></td></tr>");
    }
    if open {
        s += "</table>";
    }
    s
}

fn elements() -> String {
    let mut s = format!(
        "<h1>{}</h1><p>{}</p><ul class=\"toc\">",
        t("Элементы"),
        t(
            "Эта страница собирается из описания элементов в самом движке (<code>weft-schema</code>), поэтому всегда совпадает с кодом."
        )
    );
    for e in schema::ELEMENTS {
        let _ = write!(s, "<li><a href=\"#{0}\">{0}</a></li>", e.name);
    }
    s += "</ul>";
    for e in schema::ELEMENTS {
        let gpu = if e.gpu { " <small>(GPU)</small>" } else { "" };
        let _ = write!(s, "<h2 id=\"{0}\">{0} <small>· {1}</small>{gpu}</h2>", e.name, ru(e.name));
        let own: Vec<schema::Prop> = e.props.to_vec();
        if own.is_empty() {
            let _ = write!(s, "<p>{}</p>", t("Только общие свойства."));
        } else {
            s += &props_table(&own);
        }
        if e.name == "Icon" {
            let _ = write!(
                s,
                "<p>{}</p><div class=\"icons\">",
                t("Встроенные иконки (имя для <code>name</code>), цвет — <code>color</code> или цвет текста темы:")
            );
            for (name, _) in schema::ICONS {
                let svg = schema::icon_svg(name).unwrap_or_default();
                let _ = write!(s, "<div class=\"icon\">{svg}<code>{name}</code></div>");
            }
            s += "</div>";
        }
        if !e.signals.is_empty() {
            let _ = write!(s, "<p>{}", t("Сигналы: "));
            let list: Vec<String> = e
                .signals
                .iter()
                .map(|g| {
                    let ps: Vec<String> = g.params.iter().map(|(n, t)| format!("{} {n}", t.name())).collect();
                    let h = format!("on{}{}", g.name[..1].to_uppercase(), &g.name[1..]);
                    format!("<code>{}({})</code> → <code>{h}</code> / <code>{}</code>", g.name, ps.join(", "), ru(&h))
                })
                .collect();
            s += &list.join(", ");
            s += "</p>";
        }
    }
    let _ = write!(s, "<h2 id=\"common\">{}</h2>", t("Общие свойства (у всех элементов)"));
    s += &props_table(schema::COMMON);
    let _ = write!(s, "<h2 id=\"functions\">{}</h2><p>", t("Встроенные функции"));
    let fns: Vec<String> = schema::FUNCTIONS.iter().map(|f| format!("<code>{}</code>", f.name)).collect();
    s += &fns.join(", ");
    s + "</p>"
}

// ---------- themes: the gallery in every built-in theme ----------

fn themes(root: &Path, out: &Path) -> Result<String, String> {
    let gallery = root.join("examples/gallery/main.weft");
    let mut s = format!(
        "<h1>{}</h1><p>{}</p>",
        t("Темы и каталог элементов"),
        t(
            "Тема задаёт вид всех встроенных элементов: цвета, скругления, обводки. Выбирается у окна: <code>Window { theme: \"material\" }</code>, или при запуске: <code>weft run app.weft --theme fluent-dark</code>. Ниже — каталог (<code>examples/gallery</code>) в каждой встроенной теме; картинки рисует сам Weft при сборке сайта."
        )
    );
    s += &code_block(
        "theme Brand: material {\n  primary: \"#0f766e\"\n  radius: 6\n}\n\nWindow {\n  theme: \"Brand\"\n}",
        "weft",
    );
    let _ = write!(
        s,
        "<p>{}</p><table><tr><th>{}</th><th>{}</th></tr>",
        t("Своя тема строится на встроенной и меняет только нужные значения:"),
        t("Значение"),
        t("Тип")
    );
    for (name, color) in schema::THEME_TOKENS {
        let _ =
            write!(s, "<tr><td><code>{name}</code></td><td>{}</td></tr>", if *color { t("цвет") } else { t("число") });
    }
    s += "</table>";
    for theme in schema::THEMES {
        let name = format!("img/theme-{theme}.png");
        if drawn_before(&out.join(&name)) {
            let _ = write!(s, "<h2 id=\"{theme}\">{theme}</h2><img class=\"shot\" src=\"{name}\" alt=\"{theme}\">");
            continue;
        }
        let (node, _) = weft_interp::load_file(&gallery)?;
        node.set("theme", *theme);
        let mut ui = Ui::new(node);
        let name = format!("img/theme-{theme}.png");
        ui.snapshot(1.0).save_png(out.join(&name)).map_err(|e| e.to_string())?;
        let _ = write!(s, "<h2 id=\"{theme}\">{theme}</h2><img class=\"shot\" src=\"{name}\" alt=\"{theme}\">");
    }
    Ok(s)
}

// ---------- page layout and search ----------

fn layout(p: &Page, pages: &[Page], examples: &[Example]) -> String {
    let mut nav = format!("<div class=\"navh\">{}</div>", t("Документация"));
    let cls = if p.slug == "index" { " class=\"on\"" } else { "" };
    let _ = write!(nav, "<a{cls} href=\"index.html\">{}</a>", t("Обзор"));
    for q in pages.iter().filter(|q| q.section == "docs" && q.slug != "index") {
        let cls = if q.slug == p.slug { " class=\"on\"" } else { "" };
        let _ = write!(nav, "<a{cls} href=\"{}.html\">{}</a>", q.slug, esc(&q.title));
    }
    let cls = if p.slug == "kit" { " class=\"on\"" } else { "" };
    let _ = write!(
        nav,
        "<div class=\"navh\">{}</div><a{cls} href=\"kit.html\">{}</a>",
        t("Компоненты"),
        t("Все компоненты")
    );
    for q in pages.iter().filter(|q| q.section == "kit" && q.slug != "kit") {
        let cls = if q.slug == p.slug { " class=\"on\"" } else { "" };
        let _ = write!(nav, "<a{cls} class=\"sub\" href=\"{}.html\">{}</a>", q.slug, esc(&q.title));
    }
    let cls = if p.slug == "examples" { " class=\"on\"" } else { "" };
    let _ = write!(
        nav,
        "<div class=\"navh\">{}</div><a{cls} href=\"examples.html\">{}</a>",
        t("Примеры"),
        t("Все примеры")
    );
    for ex in examples {
        let slug = format!("ex-{}", ex.slug);
        let cls = if slug == p.slug { " class=\"on\"" } else { "" };
        let _ = write!(nav, "<a{cls} class=\"sub\" href=\"{slug}.html\">{}</a>", esc(&ex.title));
    }
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
         <title>{t} — Weft</title><link rel=\"icon\" href=\"favicon.svg\"><link rel=\"stylesheet\" href=\"style.css\"></head><body>\
         <header><a class=\"logo\" href=\"index.html\">{mark}<span>Weft</span><span class=\"alt\">{alt}</span></a><span class=\"ver\">{ver}</span>\
         <a class=\"top\" href=\"{first}.html\">{docs}</a><a class=\"top\" href=\"kit.html\">{comps}</a><a class=\"top\" href=\"examples.html\">{exs}</a>\
         <select id=\"theme\" title=\"{theme}\">{opts}</select><select id=\"lang\" title=\"{langt}\" data-page=\"{slug}\">{langs}</select>\
         <input id=\"q\" placeholder=\"{search}\" autocomplete=\"off\"><div id=\"results\"></div></header>\
         <nav>{nav}</nav><main>{body}</main><script src=\"search.js\"></script></body></html>",
        t = esc(&p.title),
        mark = LOGO_MARK,
        ver = env!("CARGO_PKG_VERSION"),
        first = pages.iter().find(|q| q.section == "docs").map_or("index", |q| q.slug.as_str()),
        body = p.body,
        opts = schema::THEMES.iter().map(|t| format!("<option>{t}</option>")).collect::<String>(),
        lang = i18n::lang(),
        // the name in the reader's language: weft is «уток» / «arqoq», the cross thread of a cloth
        alt = match i18n::lang() {
            "ru" => " · Уток",
            "uz" => " · Arqoq",
            _ => "",
        },
        docs = t("Документация"),
        comps = t("Компоненты"),
        exs = t("Примеры"),
        theme = t("Тема"),
        langt = t("Язык"),
        search = t("Поиск…"),
        slug = p.slug,
        langs = i18n::LANGS
            .iter()
            .map(|(code, name)| {
                let sel = if *code == i18n::lang() { " selected" } else { "" };
                format!("<option value=\"{code}\"{sel}>{name}</option>")
            })
            .collect::<String>(),
    )
}

/// One entry per page and per heading: title, url, plain text.
fn search_index(pages: &[Page]) -> String {
    let mut out = Vec::new();
    for p in pages {
        let text = strip_tags(&p.body);
        out.push(format!("[{},{},{}]", json(&p.title), json(&format!("{}.html", p.slug)), json(&text)));
        let mut rest = p.body.as_str();
        while let Some(i) = rest.find("<h2 id=\"") {
            let after = &rest[i + 8..];
            let Some(q) = after.find('"') else { break };
            let id = &after[..q];
            let Some(close) = after.find("</h2>") else { break };
            let title = strip_tags(&after[q + 2..close]);
            out.push(format!(
                "[{},{},\"\"]",
                json(&format!("{} — {}", title, p.title)),
                json(&format!("{}.html#{id}", p.slug))
            ));
            rest = &after[close..];
        }
    }
    format!("[{}]", out.join(","))
}

fn strip_tags(s: &str) -> String {
    let mut o = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                o.push(' ');
            }
            c if !tag => o.push(c),
            _ => {}
        }
    }
    let o = o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '<' => o.push_str("\\u003c"),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o + "\""
}

// ---------- markdown ----------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Inline markdown on already-escaped text: `code`, **bold**, [link](url), ![img](src).
fn inline(s: &str) -> String {
    let mut o = String::new();
    let mut rest = s;
    while !rest.is_empty() {
        // ``code with a ` inside``
        if let Some(r) = rest.strip_prefix("``")
            && let Some(e) = r.find("``")
        {
            let _ = write!(o, "<code>{}</code>", r[..e].trim());
            rest = &r[e + 2..];
        } else if let Some(r) = rest.strip_prefix('`')
            && let Some(e) = r.find('`')
        {
            let _ = write!(o, "<code>{}</code>", &r[..e]);
            rest = &r[e + 1..];
        } else if let Some(r) = rest.strip_prefix("**")
            && let Some(e) = r.find("**")
        {
            let _ = write!(o, "<b>{}</b>", inline(&r[..e]));
            rest = &r[e + 2..];
        } else if let Some(r) = rest.strip_prefix('*')
            && let Some(e) = r.find('*')
            && e > 0
            && !r.starts_with(' ')
        {
            let _ = write!(o, "<i>{}</i>", &r[..e]);
            rest = &r[e + 1..];
        } else if let Some((alt, url, len)) = link(rest.strip_prefix('!').unwrap_or("x")) {
            let _ = write!(o, "<img src=\"{}\" alt=\"{alt}\">", md_url(url));
            rest = &rest[1 + len..];
        } else if let Some((text, url, len)) = link(rest) {
            let _ = write!(o, "<a href=\"{}\">{}</a>", md_url(url), inline(text));
            rest = &rest[len..];
        } else {
            let c = rest.chars().next().unwrap();
            o.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    o
}

/// `[text](url)` at the start of `s`: (text, url, length).
fn link(s: &str) -> Option<(&str, &str, usize)> {
    let r = s.strip_prefix('[')?;
    let e = r.find("](")?;
    let u = r[e + 2..].find(')')?;
    Some((&r[..e], &r[e + 2..e + 2 + u], 1 + e + 2 + u + 1))
}

/// Links between guide pages: `02-language.md#errors` -> `language.html#errors`.
fn md_url(u: &str) -> String {
    if let Some((page, at)) = u.split_once('#')
        && page.ends_with(".md")
    {
        return format!("{}#{at}", md_url(page));
    }
    // A file of `docs/`: the site has no `guide/` between.
    if let Some(file) = u.strip_prefix("../../") {
        return format!("../{file}");
    }
    if let Some(stem) = u.strip_suffix(".md") {
        let stem = stem.rsplit('/').next().unwrap_or(stem);
        let slug = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
        return format!("{slug}.html");
    }
    u.to_string()
}

/// As on GitHub, so that a link to a heading works in both places.
fn heading_id(title: &str) -> String {
    let kept = title.to_lowercase().replace(' ', "-");
    kept.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect()
}

fn markdown(text: &str, root: &Path, out: &Path) -> Result<String, String> {
    let mut o = String::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    let mut para: Vec<String> = Vec::new();
    let flush = |para: &mut Vec<String>, o: &mut String| {
        if !para.is_empty() {
            let _ = write!(o, "<p>{}</p>", inline(&para.join(" ")));
            para.clear();
        }
    };
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        if let Some(lang) = t.strip_prefix("```") {
            flush(&mut para, &mut o);
            let lang = lang.trim().to_string();
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1; // the closing ```
            }
            // An immediately-following ```out block becomes this block's output panel.
            let mut out: Option<String> = None;
            let mut j = i;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            if j < lines.len()
                && let Some(l2) = lines[j].trim().strip_prefix("```")
                && l2.trim() == "out"
            {
                let mut ocode = Vec::new();
                j += 1;
                while j < lines.len() && !lines[j].trim_start().starts_with("```") {
                    ocode.push(lines[j]);
                    j += 1;
                }
                if j < lines.len() {
                    j += 1;
                }
                out = Some(ocode.join("\n"));
                i = j;
            }
            o += &code_block_out(&code.join("\n"), &lang, out.as_deref());
            continue;
        } else if t.is_empty() {
            flush(&mut para, &mut o);
        } else if t.starts_with('#') {
            flush(&mut para, &mut o);
            let level = t.chars().take_while(|&c| c == '#').count().min(4);
            let title = t[level..].trim();
            let id = heading_id(title);
            let _ = write!(o, "<h{level} id=\"{id}\">{}</h{level}>", inline(&esc(title)));
        } else if t.starts_with('|') {
            flush(&mut para, &mut o);
            o += "<table>";
            let mut first = true;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                // `\|` is a bar inside a cell
                let row = lines[i].trim().trim_matches('|').replace("\\|", "\u{1}");
                if row.chars().all(|c| matches!(c, '-' | '|' | ':' | ' ')) {
                    i += 1;
                    continue;
                }
                let cell = if first { "th" } else { "td" };
                o += "<tr>";
                for c in row.split('|') {
                    let _ = write!(o, "<{cell}>{}</{cell}>", inline(&esc(&c.trim().replace('\u{1}', "|"))));
                }
                o += "</tr>";
                first = false;
                i += 1;
            }
            o += "</table>";
            continue;
        } else if t.starts_with("- ") || t.starts_with("* ") || ordered(t).is_some() {
            flush(&mut para, &mut o);
            let ol = ordered(t).is_some();
            o += if ol { "<ol>" } else { "<ul>" };
            while i < lines.len() {
                let t = lines[i].trim();
                let item = if ol { ordered(t) } else { t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) };
                let Some(mut item) = item.map(String::from) else { break };
                i += 1;
                // continuation lines (indented)
                while i < lines.len() && lines[i].starts_with("  ") && !lines[i].trim().is_empty() {
                    let n = lines[i].trim();
                    if n.starts_with("- ") || ordered(n).is_some() {
                        break;
                    }
                    item.push(' ');
                    item += n;
                    i += 1;
                }
                let _ = write!(o, "<li>{}</li>", inline(&esc(&item)));
            }
            o += if ol { "</ol>" } else { "</ul>" };
            continue;
        } else if let Some(q) = t.strip_prefix("> ") {
            flush(&mut para, &mut o);
            let _ = write!(o, "<blockquote>{}</blockquote>", inline(&esc(q)));
        } else {
            para.push(esc(t));
        }
        i += 1;
    }
    flush(&mut para, &mut o);
    // Images referenced from the guide are copied into img/.
    let mut fixed = String::new();
    let mut rest = o.as_str();
    while let Some(k) = rest.find("<img src=\"") {
        fixed += &rest[..k + 10];
        let after = &rest[k + 10..];
        let end = after.find('"').unwrap_or(0);
        let src = &after[..end];
        let from = root.join("docs/guide").join(src);
        if !src.starts_with("http") && from.is_file() {
            let name = format!("img/{}", from.file_name().unwrap().to_string_lossy());
            std::fs::copy(&from, out.join(&name)).map_err(|e| format!("{}: {e}", from.display()))?;
            fixed += &name;
        } else {
            fixed += src;
        }
        rest = &after[end..];
    }
    fixed += rest;
    let o = fixed;
    Ok(o)
}

fn ordered(t: &str) -> Option<&str> {
    let d = t.find(". ")?;
    if d > 0 && t[..d].chars().all(|c| c.is_ascii_digit()) { Some(&t[d + 2..]) } else { None }
}

// ---------- code highlighting ----------

fn code_block(code: &str, lang: &str) -> String {
    code_block_out(code, lang, None)
}

/// Highlight `code` for a fence language.
fn hl(code: &str, lang: &str) -> String {
    match lang {
        "weft" | "qml" => highlight(code, false, false),
        "weft-test" | "test" => highlight(code, false, true),
        "wgsl" => highlight(code, true, false),
        "sh" | "bash" | "shell" | "console" => highlight_sh(code),
        "json" => highlight_json(code),
        _ => esc(code),
    }
}

/// The short label shown above a code block (empty hides it).
fn lang_label(lang: &str) -> &'static str {
    match lang {
        "weft" | "qml" => "weft",
        "weft-test" | "test" => "weft · test",
        "wgsl" => "wgsl",
        "sh" | "bash" | "shell" | "console" => "shell",
        "json" => "json",
        "rust" | "rs" => "rust",
        "toml" => "toml",
        _ => "",
    }
}

/// A code block: a language label and a copy button above the code, and, when `out`
/// is given, the command's output below it.
fn code_block_out(code: &str, lang: &str, out: Option<&str>) -> String {
    let body = hl(code, lang);
    let label = lang_label(lang);
    let mut s = String::from("<div class=\"cw\"><div class=\"cwh\">");
    if !label.is_empty() {
        let _ = write!(s, "<span class=\"cwl\">{label}</span>");
    }
    s += "<button class=\"cwc\" type=\"button\" aria-label=\"Copy\">Copy</button></div>";
    let _ = write!(s, "<pre><code>{body}</code></pre>");
    if let Some(o) = out {
        let _ =
            write!(s, "<div class=\"cwo\"><span class=\"cwol\">output</span><pre><code>{}</code></pre></div>", esc(o));
    }
    s += "</div>";
    s
}

/// A shell transcript: comments, the `$` prompt, the command word, flags and strings.
fn highlight_sh(code: &str) -> String {
    let mut o = String::new();
    for (n, line) in code.split('\n').enumerate() {
        if n > 0 {
            o.push('\n');
        }
        let indent_len = line.len() - line.trim_start().len();
        o.push_str(&line[..indent_len]);
        let mut rest = &line[indent_len..];
        if rest.starts_with('#') {
            let _ = write!(o, "<span class=\"c\">{}</span>", esc(rest));
            continue;
        }
        if let Some(r) = rest.strip_prefix("$ ") {
            o.push_str("<span class=\"p\">$</span> ");
            rest = r;
        }
        let mut first = true;
        for tok in rest.split_inclusive(' ') {
            let (word, sp) = match tok.strip_suffix(' ') {
                Some(w) => (w, " "),
                None => (tok, ""),
            };
            if word.is_empty() {
                o.push_str(sp);
                continue;
            }
            if (word.starts_with('"') && word.ends_with('"') && word.len() > 1)
                || (word.starts_with('\'') && word.ends_with('\'') && word.len() > 1)
            {
                let _ = write!(o, "<span class=\"s\">{}</span>", esc(word));
            } else if word.starts_with('-') {
                let _ = write!(o, "<span class=\"t\">{}</span>", esc(word));
            } else if first {
                let _ = write!(o, "<span class=\"f\">{}</span>", esc(word));
            } else {
                o.push_str(&esc(word));
            }
            o.push_str(sp);
            first = false;
        }
    }
    o
}

/// A JSON document: keys, string values, numbers, and `true`/`false`/`null`.
fn highlight_json(code: &str) -> String {
    let b = code.as_bytes();
    let mut o = String::new();
    let mut i = 0;
    while i < b.len() {
        let rest = &code[i..];
        let c = b[i];
        if c == b'"' {
            let mut j = 1;
            while j < rest.len() && rest.as_bytes()[j] != b'"' {
                j += if rest.as_bytes()[j] == b'\\' { 2 } else { 1 };
            }
            let e = (j + 1).min(rest.len());
            let after = rest[e..].trim_start();
            let cls = if after.starts_with(':') { "p" } else { "s" };
            let _ = write!(o, "<span class=\"{cls}\">{}</span>", esc(&rest[..e]));
            i += e;
        } else if c.is_ascii_digit() || (c == b'-' && rest[1..].starts_with(|ch: char| ch.is_ascii_digit())) {
            let e = 1 + rest[1..]
                .find(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == 'e' || ch == '-' || ch == '+'))
                .unwrap_or(rest.len() - 1);
            let _ = write!(o, "<span class=\"n\">{}</span>", esc(&rest[..e]));
            i += e;
        } else if rest.starts_with("true") || rest.starts_with("false") || rest.starts_with("null") {
            let e = if rest.starts_with("false") { 5 } else { 4 };
            let _ = write!(o, "<span class=\"k\">{}</span>", esc(&rest[..e]));
            i += e;
        } else {
            let ch = rest.chars().next().unwrap();
            o += &esc(&ch.to_string());
            i += ch.len_utf8();
        }
    }
    o
}

const WEFT_KW: &[&str] = &[
    "import",
    "component",
    "preview",
    "property",
    "signal",
    "if",
    "else",
    "for",
    "in",
    "return",
    "true",
    "false",
    "id",
    "use",
    "controller",
    "model",
    "enum",
    "fn",
    "async",
    "await",
    "let",
    "var",
    "native",
    "try",
    "catch",
];
const WEFT_TY: &[&str] = &["int", "real", "bool", "string", "color", "list", "map", "date", "bytes"];
const WGSL_KW: &[&str] =
    &["fn", "let", "var", "const", "struct", "return", "if", "else", "for", "loop", "while", "true", "false"];
const WGSL_TY: &[&str] = &["f32", "i32", "u32", "bool", "vec2", "vec3", "vec4", "mat4x4", "ShadeIn"];
/// Commands used inside `test { ... }` blocks (`*.test.weft`).
const WEFT_TEST_KW: &[&str] = &[
    "test", "mount", "click", "type", "key", "scroll", "set", "expect", "snapshot", "theme", "size", "visible",
    "hidden",
];

/// A string literal (quotes included): interpolation `{ ... }` inside it is highlighted as code.
fn string_html(o: &mut String, raw: &str, wgsl: bool, test: bool) {
    if wgsl {
        let _ = write!(o, "<span class=\"s\">{}</span>", esc(raw));
        return;
    }
    let mut lit = String::new();
    let flush = |o: &mut String, lit: &mut String| {
        if !lit.is_empty() {
            let _ = write!(o, "<span class=\"s\">{}</span>", esc(lit));
            lit.clear();
        }
    };
    let mut chars = raw.char_indices().peekable();
    while let Some((idx, c)) = chars.next() {
        if c == '\\' {
            lit.push('\\');
            if let Some((_, n)) = chars.next() {
                lit.push(n);
            }
            continue;
        }
        if c == '{' {
            let start = idx + 1;
            let mut depth = 1i32;
            let mut end = None;
            for (j, cc) in raw[start..].char_indices() {
                if cc == '{' {
                    depth += 1;
                } else if cc == '}' {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + j);
                        break;
                    }
                }
            }
            if let Some(end) = end {
                flush(o, &mut lit);
                o.push_str("<span class=\"pi\">{</span>");
                o.push_str(&highlight(&raw[start..end], wgsl, test));
                o.push_str("<span class=\"pi\">}</span>");
                while let Some(&(k, _)) = chars.peek() {
                    if k <= end {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
        }
        lit.push(c);
    }
    flush(o, &mut lit);
}

/// A small highlighter for `.weft` and WGSL: comments, strings, numbers, colors, keywords,
/// types, element names and property names. `test` adds the `test { }` commands.
fn highlight(code: &str, wgsl: bool, test: bool) -> String {
    let (kw, ty) = if wgsl { (WGSL_KW, WGSL_TY) } else { (WEFT_KW, WEFT_TY) };
    let b = code.as_bytes();
    let mut o = String::new();
    let mut i = 0;
    let span = |o: &mut String, cls: &str, s: &str| {
        let _ = write!(o, "<span class=\"{cls}\">{}</span>", esc(s));
    };
    while i < b.len() {
        let c = b[i];
        let rest = &code[i..];
        if rest.starts_with("//") {
            let e = rest.find('\n').unwrap_or(rest.len());
            span(&mut o, "c", &rest[..e]);
            i += e;
        } else if let Some(body) = rest.strip_prefix("\"\"\"") {
            let e = body.find("\"\"\"").map_or(rest.len(), |n| n + 6);
            string_html(&mut o, &rest[..e], wgsl, test);
            i += e;
        } else if c == b'"' {
            let mut j = 1;
            while j < rest.len() && rest.as_bytes()[j] != b'"' && rest.as_bytes()[j] != b'\n' {
                j += if rest.as_bytes()[j] == b'\\' { 2 } else { 1 };
            }
            let e = (j + 1).min(rest.len());
            string_html(&mut o, &rest[..e], wgsl, test);
            i += e;
        } else if c == b'#' && !wgsl {
            let e = 1 + rest[1..].find(|ch: char| !ch.is_ascii_hexdigit()).unwrap_or(rest.len() - 1);
            span(&mut o, "n", &rest[..e]);
            i += e;
        } else if c.is_ascii_digit() {
            let e = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '.')).unwrap_or(rest.len());
            span(&mut o, "n", &rest[..e]);
            i += e;
        } else if rest.starts_with(|ch: char| ch.is_alphabetic() || ch == '_' || ch == '@') {
            let first = rest.chars().next().unwrap().len_utf8();
            let e = first
                + rest[first..].find(|ch: char| !(ch.is_alphanumeric() || ch == '_')).unwrap_or(rest.len() - first);
            let w = &rest[..e];
            let after = rest[e..].trim_start_matches(' ');
            // a Russian keyword is coloured like its English one
            let en = if wgsl { None } else { weft_syntax::lang::to_en(w) };
            let k = en.as_deref().unwrap_or(w);
            let upper = |x: &str| x.chars().next().is_some_and(char::is_uppercase);
            let block = weft_syntax::lang::OPEN_WORDS.contains(&w) || weft_syntax::lang::CLOSE_WORDS.contains(&w);
            if kw.contains(&k) || (!wgsl && block) || (test && WEFT_TEST_KW.contains(&k)) {
                span(&mut o, "k", w);
            } else if ty.contains(&k) || w.starts_with('@') {
                span(&mut o, "t", w);
            } else if upper(w) {
                span(&mut o, "e", w);
            } else if !wgsl && k.strip_prefix("on").is_some_and(upper) {
                span(&mut o, "f", w);
            } else if !wgsl && (after.starts_with(':') || after.starts_with("<=>")) && !after.starts_with("::") {
                span(&mut o, "p", w);
            } else if after.starts_with('(') {
                span(&mut o, "f", w);
            } else {
                o += &esc(w);
            }
            i += e;
        } else {
            let ch = rest.chars().next().unwrap();
            o += &esc(&ch.to_string());
            i += ch.len_utf8();
        }
    }
    o
}

const CSS: &str = r#"
:root { --fg: #1f2937; --mut: #6b7280; --line: #e5e7eb; --acc: #8b5cf6; --bg: #ffffff; --code: #f8f7fc; --panel: #ffffff; }
html.dark { --fg: #e5e7eb; --mut: #9ca3af; --line: #2e2b36; --acc: #a78bfa; --bg: #15131a; --code: #1d1a24; --panel: #1b1922; }
html.dark header, html.dark #results, html.dark th, html.dark #q, html.dark #theme, html.dark #lang { background: var(--panel) !important; color: var(--fg); }
html.dark blockquote { background: #221d2e; }
#theme, #lang { margin-left: 12px; padding: 5px 8px; border: 1px solid var(--line); border-radius: 8px; font: inherit; background: #fff; }
.card.kit .pic { display: flex; align-items: center; justify-content: center; height: 180px; overflow: hidden; border-radius: 8px; background: var(--code); }
.card.kit .pic img { max-height: 170px; max-width: 100%; object-fit: contain; }
.kitshot img { max-width: 100%; zoom: 0.5; border: 1px solid var(--line); border-radius: 10px; }
* { box-sizing: border-box; }
body { margin: 0; font: 15px/1.6 Inter, system-ui, -apple-system, "Segoe UI", sans-serif; color: var(--fg); background: var(--bg); }
header { position: sticky; top: 0; z-index: 2; display: flex; align-items: center; gap: 18px; padding: 10px 24px;
  background: #fff; border-bottom: 1px solid var(--line); }
.logo { font-weight: 800; font-size: 20px; color: var(--acc); text-decoration: none; display: inline-flex; align-items: center; gap: 8px; }
.logo svg { height: 26px; width: 26px; display: block; }
.ver { color: var(--mut); font-size: 12px; margin-left: -12px; }
.top { color: var(--fg); text-decoration: none; font-weight: 500; }
#q { margin-left: auto; width: 260px; padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; font: inherit; }
#results { position: absolute; right: 24px; top: 48px; width: 420px; background: #fff; border: 1px solid var(--line);
  border-radius: 10px; box-shadow: 0 8px 24px rgba(0,0,0,.08); display: none; max-height: 70vh; overflow: auto; }
#results a { display: block; padding: 8px 12px; color: var(--fg); text-decoration: none; border-bottom: 1px solid var(--line); }
#results a small { display: block; color: var(--mut); }
#results a:hover { background: var(--code); }
nav { position: fixed; top: 53px; bottom: 0; width: 240px; overflow: auto; padding: 16px 12px; border-right: 1px solid var(--line); }
nav a { display: block; padding: 4px 10px; border-radius: 6px; color: var(--fg); text-decoration: none; }
nav a.sub { padding-left: 18px; font-size: 14px; }
nav a.on { background: #f3effe; color: var(--acc); font-weight: 600; }
.navh { margin: 14px 10px 4px; font-size: 12px; text-transform: uppercase; letter-spacing: .06em; color: var(--mut); }
main { margin-left: 240px; padding: 24px 48px 80px; max-width: 980px; }
h1 { font-size: 30px; margin: 8px 0 16px; } h2 { margin-top: 36px; padding-top: 8px; border-top: 1px solid var(--line); }
h2.file { font-size: 15px; font-family: ui-monospace, Menlo, monospace; border: 0; margin: 24px 0 6px; color: var(--mut); }
code { font: 13.5px/1.4 ui-monospace, "JetBrains Mono", Menlo, Consolas, monospace; background: var(--code); padding: 1px 5px; border-radius: 4px; }
pre { background: var(--code); border: 1px solid var(--line); border-radius: 10px; padding: 14px 16px; overflow: auto; line-height: 1.45; }
pre code { background: none; padding: 0; }
.c { color: #8a8f98; font-style: italic; } .s { color: #15803d; } .n { color: #c2410c; } .k { color: #7c3aed; font-weight: 600; }
.t { color: #0e7490; } .e { color: #1d4ed8; font-weight: 600; } .p { color: #9f1239; } .f { color: #a16207; } .pi { color: #6b7280; }
html.dark .c { color: #7d8590; } html.dark .s { color: #7ee787; } html.dark .n { color: #ffa657; } html.dark .k { color: #d2a8ff; }
html.dark .t { color: #56d4dd; } html.dark .e { color: #79c0ff; } html.dark .p { color: #ff7b9c; } html.dark .f { color: #e3b341; } html.dark .pi { color: #8b949e; }
/* code block: label + copy button on top, optional output below */
.cw { margin: 14px 0; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
.cw pre { margin: 0; border: 0; border-radius: 0; }
.cwh { display: flex; align-items: center; gap: 8px; padding: 5px 10px; background: var(--code); border-bottom: 1px solid var(--line); }
.cwl { font: 11px/1 ui-monospace, Menlo, monospace; text-transform: uppercase; letter-spacing: .06em; color: var(--mut); }
.cwc { margin-left: auto; border: 1px solid var(--line); background: var(--bg); color: var(--mut); font: 11px/1 Inter, system-ui, sans-serif; padding: 4px 9px; border-radius: 6px; cursor: pointer; }
.cwc:hover { color: var(--acc); border-color: var(--acc); }
.cwc.ok { color: #15803d; border-color: #15803d; }
html.dark .cwc.ok { color: #7ee787; border-color: #7ee787; }
.cwo { border-top: 1px solid var(--line); }
.cwo .cwol { display: block; padding: 4px 11px; font: 11px/1 ui-monospace, Menlo, monospace; text-transform: uppercase; letter-spacing: .06em; color: var(--mut); background: var(--code); }
.cwo pre { background: #0f1117; color: #d6deeb; }
html.dark .cwo pre { background: #0b0d12; }
table { border-collapse: collapse; width: 100%; margin: 12px 0; font-size: 14px; }
th, td { text-align: left; padding: 6px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }
th { background: #fafafa; }
img { max-width: 100%; } .shot { border: 1px solid var(--line); border-radius: 10px; }
blockquote { margin: 12px 0; padding: 8px 14px; border-left: 3px solid var(--acc); background: #faf8ff; }
ul.toc { columns: 4; list-style: none; padding: 0; }
.icons { display: grid; grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); gap: 8px; margin: 12px 0; }
.icon { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 12px 4px; border: 1px solid var(--line, #e5e7eb); border-radius: 8px; }
.icon svg { width: 24px; height: 24px; }
.icon code { font-size: 11px; background: none; }
.cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 16px; }
.logo .alt { font-weight: 500; color: var(--mut); margin-left: 2px; }
.card { display: flex; flex-direction: column; gap: 4px; border: 1px solid var(--line); border-radius: 12px; padding: 10px;
  color: var(--fg); text-decoration: none; }
.card:hover { border-color: var(--acc); }
.card img { border-radius: 8px; aspect-ratio: 16/10; object-fit: cover; object-position: top; background: #f4f5f7; }
.card span { color: var(--mut); font-size: 13px; }
@media (max-width: 800px) { nav { display: none; } main { margin: 0; padding: 16px; } }
"#;

/// `<out>/index.html`: open the saved language, else the browser's, else English.
/// The Weft mark (woven monogram), inlined in the header. See `brand/`.
const LOGO_MARK: &str = include_str!("brand/mark.svg");
/// The favicon: the mark on an indigo tile.
const FAVICON: &str = include_str!("brand/favicon.svg");

const LANG_REDIRECT: &str = r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>Weft</title><link rel="icon" href="favicon.svg">
<script>
const saved = localStorage.getItem("weft-lang");
const nav = (navigator.language || "en").slice(0, 2);
const lang = saved || (["uz", "ru", "en"].includes(nav) ? nav : "en");
location.replace(lang + "/index.html");
</script></head><body><a href="uz/index.html">Özbekça</a> · <a href="ru/index.html">Русский</a> · <a href="en/index.html">English</a></body></html>
"#;

const SEARCH_JS: &str = r#"
// Copy button on every code block (copies the source, not the output).
document.querySelectorAll(".cwc").forEach((b) => {
  b.addEventListener("click", () => {
    const code = b.closest(".cw").querySelector("pre code");
    if (!code) return;
    navigator.clipboard.writeText(code.innerText).then(() => {
      const old = b.textContent;
      b.textContent = "Copied";
      b.classList.add("ok");
      setTimeout(() => { b.textContent = old; b.classList.remove("ok"); }, 1200);
    });
  });
});

// Language switch: the same page in another language.
(function () {
  const sel = document.getElementById("lang");
  if (!sel) return;
  localStorage.setItem("weft-lang", sel.value);
  sel.addEventListener("change", () => {
    localStorage.setItem("weft-lang", sel.value);
    location.href = "../" + sel.value + "/" + sel.dataset.page + ".html" + location.hash;
  });
})();

// Theme switch: recolors the site and swaps every themed picture.
(function () {
  const sel = document.getElementById("theme");
  const apply = (t) => {
    document.documentElement.classList.toggle("dark", t.endsWith("-dark"));
    document.querySelectorAll("img.themed").forEach((img) => { img.src = img.dataset.base + "-" + t + ".png"; });
    if (sel) sel.value = t;
  };
  const saved = localStorage.getItem("weft-theme") || "weft";
  apply(saved);
  if (sel) sel.addEventListener("change", () => { localStorage.setItem("weft-theme", sel.value); apply(sel.value); });
})();

(() => {
  const q = document.getElementById("q"), box = document.getElementById("results");
  const show = () => {
    const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) { box.style.display = "none"; return; }
    const hits = [];
    for (const [title, url, text] of WEFT_INDEX) {
      const hay = (title + " " + text).toLowerCase();
      if (words.every((w) => hay.includes(w))) {
        let snip = "";
        const at = text.toLowerCase().indexOf(words[0]);
        if (at >= 0) snip = text.slice(Math.max(0, at - 40), at + 80);
        hits.push([title.toLowerCase().includes(words[0]) ? 0 : 1, title, url, snip]);
      }
    }
    hits.sort((a, b) => a[0] - b[0]);
    box.innerHTML = hits.slice(0, 20).map(([, t, u, s]) => {
      const e = (x) => x.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);
      return `<a href="${u}">${e(t)}<small>${e(s)}</small></a>`;
    }).join("") || "<a>Ничего не найдено</a>";
    box.style.display = "block";
  };
  q.addEventListener("input", show);
  q.addEventListener("keydown", (e) => { if (e.key === "Enter") { const a = box.querySelector("a[href]"); if (a) location = a.href; } });
  document.addEventListener("click", (e) => { if (e.target !== q) box.style.display = "none"; });
})();
"#;

#[cfg(test)]
mod tests {
    #[test]
    fn markdown_for_the_site() {
        let html = |s: &str| super::markdown(s, "".as_ref(), "".as_ref()).unwrap();
        assert_eq!(html("[a](05-tools.md#vs-code)"), "<p><a href=\"tools.html#vs-code\">a</a></p>");
        assert_eq!(html("## English, Russian"), "<h2 id=\"english-russian\">English, Russian</h2>");
        assert_eq!(html("| `en\\|ru` | b |"), "<table><tr><th><code>en|ru</code></th><th>b</th></tr></table>");
        assert_eq!(html("``a `b` c``"), "<p><code>a `b` c</code></p>");
    }
}
