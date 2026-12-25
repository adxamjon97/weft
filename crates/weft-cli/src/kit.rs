//! Weft Kit: ready components you copy into your project (`weft add card`), like shadcn/ui.
//! Each is one `.weft` file; `///` comments document the component and its properties.

use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/kit.rs"));

pub struct Prop {
    pub name: String,
    pub ty: String,
    pub default: String,
    pub doc: String,
}

pub struct Item {
    /// Folder name: `card`, `media-card`.
    pub name: &'static str,
    /// Component name: `Card`, `MediaCard`.
    pub component: String,
    pub about: String,
    pub props: Vec<Prop>,
    /// (signature, doc)
    pub signals: Vec<(String, String)>,
    pub source: &'static str,
}

fn parse(name: &'static str, source: &'static str) -> Item {
    let mut item =
        Item { name, component: String::new(), about: String::new(), props: Vec::new(), signals: Vec::new(), source };
    let mut doc: Vec<String> = Vec::new();
    let mut depth = 0i32;
    for line in source.lines() {
        let t = line.trim();
        if let Some(d) = t.strip_prefix("///") {
            doc.push(d.trim().to_string());
            continue;
        }
        if depth == 0
            && let Some(rest) = t.strip_prefix("component ")
            && item.component.is_empty()
        {
            item.component = rest.split([':', ' ', '{']).next().unwrap_or("").to_string();
            item.about = doc.join(" ");
        } else if depth == 1 {
            if let Some(rest) = t.strip_prefix("property ") {
                // property <type> <name>[: default]
                let (decl, default) = rest.split_once(':').map_or((rest, ""), |(a, b)| (a, b.trim()));
                let mut words = decl.split_whitespace();
                let ty = words.next().unwrap_or("").to_string();
                let name = words.next().unwrap_or("").to_string();
                item.props.push(Prop { name, ty, default: default.to_string(), doc: doc.join(" ") });
            } else if let Some(rest) = t.strip_prefix("signal ") {
                item.signals.push((rest.to_string(), doc.join(" ")));
            }
        }
        doc.clear();
        depth += t.matches('{').count() as i32 - t.matches('}').count() as i32;
    }
    item
}

pub fn all() -> Vec<Item> {
    KIT.iter().map(|(n, s)| parse(n, s)).collect()
}

pub fn find(name: &str) -> Option<Item> {
    let lower = name.to_lowercase();
    all().into_iter().find(|i| i.name == lower || i.component.to_lowercase() == lower)
}

/// Copy kit component `name` into `<project>/components/<name>/<name>.weft`.
/// Copy a component into `components/`, written in `lang`; without it, in the language of
/// the project's `main.weft` or `app.weft` (English when there is none).
pub fn add(name: &str, project: &Path, force: bool, lang: Option<weft_syntax::lang::Lang>) -> Result<PathBuf, String> {
    use weft_syntax::lang::{Lang, detect, translate};
    let item = find(name).ok_or_else(|| {
        let hint = weft_compiler::suggest(name, KIT.iter().map(|(n, _)| *n));
        format!("no kit component `{name}`{hint}; see `weft add` for the list")
    })?;
    let dir = project.join("components").join(item.name);
    let file = dir.join(format!("{}.weft", item.name));
    if file.exists() && !force {
        return Err(format!("{} already exists (use --force to overwrite)", file.display()));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let main = || ["main.weft", "app.weft"].iter().find_map(|f| std::fs::read_to_string(project.join(f)).ok());
    let lang = lang.or_else(|| Some(detect(&main()?))).unwrap_or(Lang::En);
    let source = translate(item.source, lang).map_err(|d| d.message)?;
    std::fs::write(&file, source).map_err(|e| e.to_string())?;
    Ok(file)
}

/// `weft add` without names: the list.
pub fn print_list() {
    println!("Weft Kit components (weft add <name>):\n");
    for i in all() {
        println!("  {:<14} {:<12} {}", i.name, i.component, i.about);
    }
}

/// A Kit doc comment in the site's current language (`kit/i18n.txt`; English when missing).
pub fn tr(en: &str) -> String {
    const I18N: &str = include_str!(concat!(env!("WEFT_KIT"), "/i18n.txt"));
    let lang = crate::i18n::lang();
    if lang == "en" {
        return en.to_string();
    }
    let prefix = format!("{lang}: ");
    for block in I18N.split("\n\n") {
        let mut lines = block.lines().filter(|l| !l.starts_with('#'));
        if lines.clone().any(|l| l.strip_prefix("en: ") == Some(en))
            && let Some(t) = lines.find_map(|l| l.strip_prefix(prefix.as_str()))
        {
            return t.to_string();
        }
    }
    en.to_string()
}

#[cfg(test)]
mod tests {
    use weft_syntax::lang::{Lang, translate};

    /// Every Kit doc comment has Uzbek and Russian text for the site.
    #[test]
    fn docs_are_translated() {
        for lang in ["uz", "ru"] {
            crate::i18n::set(lang);
            for item in super::all() {
                let docs = std::iter::once(item.about.clone())
                    .chain(item.props.iter().map(|p| p.doc.clone()))
                    .chain(item.signals.iter().map(|s| s.1.clone()));
                for d in docs.filter(|d| !d.is_empty()) {
                    assert_ne!(super::tr(&d), d, "{lang}: no translation of {d:?} in kit/i18n.txt");
                }
            }
        }
        crate::i18n::set("ru");
    }

    /// Every Kit component reads the same in Russian: same picture, and back to the same text.
    #[test]
    fn kit_in_russian() {
        let dir = std::env::temp_dir().join(format!("weft-kit-ru-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for item in super::all() {
            let ru = translate(item.source, Lang::Ru).unwrap();
            assert_eq!(translate(&ru, Lang::En).unwrap(), item.source, "{} does not round-trip", item.name);
            let mut shots = Vec::new();
            for (tag, src) in [("en", item.source), ("ru", ru.as_str())] {
                let f = dir.join(format!("{}-{tag}.weft", item.name));
                std::fs::write(&f, src).unwrap();
                let c = weft_compiler::compile_component(&f, &item.component)
                    .unwrap_or_else(|e| panic!("{} ({tag}):\n{e}\n{src}", item.name));
                let root = weft_interp::instantiate(std::rc::Rc::new(c.program));
                shots.push(weft_runtime::Ui::new(root).snapshot(1.0).data().to_vec());
            }
            assert!(shots[0] == shots[1], "{}: Russian code draws differently", item.name);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
