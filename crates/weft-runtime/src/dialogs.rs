//! The `FileDialog` element: the system's own window for choosing files.
//!
//! The choice is waited for on another thread, so the program goes on drawing. `pump`, which the
//! window calls each time round, opens what was asked for and brings the answers.

use crate::node::NodeRc;
use crate::value::Value;
use std::cell::RefCell;
use std::path::PathBuf;

/// What a `FileDialog` asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// `open`, `save` or `folder`.
    pub mode: String,
    /// More than one file can be chosen.
    pub multiple: bool,
    /// Title of the dialog; empty: the usual one.
    pub title: String,
    /// Where to start; empty: where the system likes.
    pub directory: String,
    /// The name offered when saving.
    pub file_name: String,
    /// Without the dot: `png`. Empty: every file.
    pub extensions: Vec<String>,
}

type Answer = dyn FnMut(&Request) -> Vec<PathBuf>;

thread_local! {
    static ANSWER: RefCell<Option<Box<Answer>>> = const { RefCell::new(None) };
}

/// For tests: `f` answers in place of the system's window; an empty list is "Cancel".
pub fn answer_with(f: impl FnMut(&Request) -> Vec<PathBuf> + 'static) {
    ANSWER.with(|a| *a.borrow_mut() = Some(Box::new(f)));
}

/// The dialogs that were opened since the last time (`open` became true).
fn asked(root: &NodeRc) -> Vec<(NodeRc, Request)> {
    let mut out = Vec::new();
    root.walk_kinds(&["FileDialog"], &mut |n| {
        let open = n.get("open").as_bool();
        if open && !n.state.borrow().dialog_open {
            out.push((
                n.clone(),
                Request {
                    mode: n.text("mode"),
                    multiple: n.get("multiple").as_bool(),
                    title: n.text("title"),
                    directory: n.text("directory"),
                    file_name: n.text("fileName"),
                    extensions: n
                        .get("extensions")
                        .as_list()
                        .iter()
                        .map(|e| e.as_str().trim_start_matches(['*', '.']).to_string())
                        .filter(|e| !e.is_empty())
                        .collect(),
                },
            ));
        }
        n.state.borrow_mut().dialog_open = open;
    });
    out
}

/// Tell `n` what was chosen.
fn deliver(n: &NodeRc, chosen: Vec<PathBuf>) {
    let paths: Vec<Value> = chosen.iter().map(|p| Value::str(p.to_string_lossy())).collect();
    n.state.borrow_mut().dialog_open = false;
    n.set_by_user("open", false);
    match paths.first().cloned() {
        Some(first) => {
            n.set_internal("path", first.clone());
            n.set_internal("paths", crate::ops::list(paths));
            n.emit("accepted", &[first]);
        }
        None => n.emit("cancelled", &[]),
    }
    crate::flush();
}

/// Answer what `answer_with` can answer. The rest is left for the system.
fn answered(asked: Vec<(NodeRc, Request)>) -> Vec<(NodeRc, Request)> {
    let Some(mut f) = ANSWER.take() else { return asked };
    for (n, request) in &asked {
        let chosen = f(request);
        deliver(n, chosen);
    }
    ANSWER.with(|a| {
        a.borrow_mut().get_or_insert(f);
    });
    Vec::new()
}

/// Open the dialogs that were asked for, without a window to put them over.
pub fn pump(root: &NodeRc) {
    answered(asked(root));
}

/// Let `FileDialog` use the system's window. Whatever creates the element calls this, so the code
/// for it is left out of programs without one (about 400 KB).
pub fn use_system() {
    #[cfg(all(feature = "dialogs", desktop))]
    system::SHOW.set(Some(system::pump_over));
}

/// Like `pump`, with the system's dialogs in front of `window`.
#[cfg(all(feature = "window", not(browser)))]
pub(crate) fn pump_over(root: &NodeRc, window: &winit::window::Window) {
    #[cfg(all(feature = "dialogs", desktop))]
    if let Some(show) = system::SHOW.get() {
        show(root, window);
    }
    #[cfg(not(all(feature = "dialogs", desktop)))]
    let _ = (root, window);
}

/// A page: the browser shows the dialog and gives what is in the files, not where they are.
#[cfg(browser)]
mod on_page {
    use super::*;
    use crate::node::Node;
    use std::cell::Cell;
    use std::rc::{Rc, Weak};

    struct Dialog {
        id: u32,
        node: Weak<Node>,
        done: bool,
        files: Vec<(String, Rc<[u8]>)>,
    }

    thread_local! {
        static DIALOGS: RefCell<Vec<Dialog>> = const { RefCell::new(Vec::new()) };
        static LAST: Cell<u32> = const { Cell::new(0) };
    }

    pub(crate) fn pump_page(root: &NodeRc) {
        for (n, request) in answered(asked(root)) {
            match request.mode.as_str() {
                // The browser asks where to save when `page::save` gives it the file.
                "save" => {
                    let name = if request.file_name.is_empty() { "file" } else { &request.file_name };
                    deliver(&n, vec![name.into()]);
                }
                "folder" => deliver(&n, Vec::new()),
                _ => {
                    let id = LAST.get() + 1;
                    LAST.set(id);
                    let dialog = Dialog { id, node: Rc::downgrade(&n), done: false, files: Vec::new() };
                    DIALOGS.with_borrow_mut(|d| d.push(dialog));
                    let kinds: Vec<String> = request.extensions.iter().map(|e| format!(".{e}")).collect();
                    crate::window::pick(id, request.multiple, &kinds.join(","));
                }
            }
        }
        while let Some((node, names)) = finished() {
            if let Some(n) = node {
                deliver(&n, names);
            }
        }
    }

    /// A dialog that is done, with the names of its files. Only the last choice of an element stays.
    fn finished() -> Option<(Option<NodeRc>, Vec<PathBuf>)> {
        DIALOGS.with_borrow_mut(|all| {
            let i = all.iter().position(|d| d.done)?;
            all[i].done = false;
            let (id, node) = (all[i].id, all[i].node.clone());
            let names: Vec<PathBuf> = all[i].files.iter().map(|f| f.0.clone().into()).collect();
            let gone = |d: &Dialog| match names.is_empty() {
                true => d.id == id,
                false => d.id != id && d.node.ptr_eq(&node),
            };
            all.retain(|d| !gone(d) && d.node.strong_count() > 0);
            Some((node.upgrade(), names))
        })
    }

    pub(crate) fn add_file(id: u32, name: String, data: &[u8]) {
        DIALOGS.with_borrow_mut(|all| {
            if let Some(d) = all.iter_mut().find(|d| d.id == id) {
                d.files.push((name, data.into()));
            }
        });
    }

    pub(crate) fn done(id: u32) {
        DIALOGS.with_borrow_mut(|all| all.iter_mut().filter(|d| d.id == id).for_each(|d| d.done = true));
    }

    /// The newest chosen file of this name.
    pub(crate) fn chosen(name: &str) -> Option<Rc<[u8]>> {
        DIALOGS.with_borrow(|all| {
            let mut files = all.iter().rev().flat_map(|d| &d.files);
            files.find(|f| f.0 == name).map(|f| f.1.clone())
        })
    }
}
#[cfg(browser)]
pub(crate) use on_page::{add_file, chosen, done, pump_page};

#[cfg(all(feature = "dialogs", desktop))]
mod system {
    use super::*;
    use crate::node::Node;
    use rfd::FileHandle;
    use std::cell::Cell;
    use std::pin::Pin;
    use std::rc::Weak;
    use std::sync::Mutex;

    /// Finished dialogs: number and choice.
    static DONE: Mutex<Vec<(u64, Vec<PathBuf>)>> = Mutex::new(Vec::new());

    type Pump = fn(&NodeRc, &winit::window::Window);

    thread_local! {
        pub(super) static SHOW: Cell<Option<Pump>> = const { Cell::new(None) };
        static WAITING: RefCell<Vec<(u64, Weak<Node>)>> = const { RefCell::new(Vec::new()) };
        static LAST: Cell<u64> = const { Cell::new(0) };
    }

    pub(super) fn pump_over(root: &NodeRc, window: &winit::window::Window) {
        for (n, request) in answered(asked(root)) {
            let id = LAST.get() + 1;
            LAST.set(id);
            WAITING.with_borrow_mut(|w| w.push((id, std::rc::Rc::downgrade(&n))));
            // macOS wants the dialog made on this thread; the answer can be waited for on any.
            let answer = show(&request, window);
            std::thread::spawn(move || {
                let files = pollster::block_on(answer).unwrap_or_default();
                let chosen = files.iter().map(|f| f.path().to_path_buf()).collect();
                DONE.lock().unwrap_or_else(|e| e.into_inner()).push((id, chosen));
                crate::window::wake();
            });
        }
        let done = std::mem::take(&mut *DONE.lock().unwrap_or_else(|e| e.into_inner()));
        for (id, chosen) in done {
            let node = WAITING.with_borrow_mut(|w| {
                let i = w.iter().position(|(x, _)| *x == id)?;
                w.remove(i).1.upgrade()
            });
            // Nobody to tell if the element has gone meanwhile.
            if let Some(n) = node {
                deliver(&n, chosen);
            }
        }
    }

    type Answer = Pin<Box<dyn Future<Output = Option<Vec<FileHandle>>> + Send>>;

    /// The systems take only a whole path, and Windows only one with `\`.
    fn whole(directory: &str) -> PathBuf {
        std::path::absolute(directory).unwrap_or_else(|_| directory.into())
    }

    fn show(r: &Request, window: &winit::window::Window) -> Answer {
        let mut d = rfd::AsyncFileDialog::new().set_parent(window);
        if !r.title.is_empty() {
            d = d.set_title(&r.title);
        }
        if !r.directory.is_empty() {
            d = d.set_directory(whole(&r.directory));
        }
        if !r.file_name.is_empty() {
            d = d.set_file_name(&r.file_name);
        }
        if !r.extensions.is_empty() && r.mode != "folder" {
            let name: Vec<String> = r.extensions.iter().map(|e| format!("*.{e}")).collect();
            d = d.add_filter(name.join(", "), &r.extensions);
        }
        fn one(f: impl Future<Output = Option<FileHandle>> + Send + 'static) -> Answer {
            Box::pin(async move { f.await.map(|f| vec![f]) })
        }
        match (r.mode.as_str(), r.multiple) {
            ("save", _) => one(d.save_file()),
            ("folder", false) => one(d.pick_folder()),
            ("folder", true) => Box::pin(d.pick_folders()),
            (_, false) => one(d.pick_file()),
            (_, true) => Box::pin(d.pick_files()),
        }
    }

    #[test]
    fn directory_is_a_whole_path() {
        assert_eq!(whole("sub/dir"), std::env::current_dir().unwrap().join("sub").join("dir"));
        if cfg!(windows) {
            assert_eq!(whole("C:/a/b").to_string_lossy(), r"C:\a\b");
        }
    }
}
