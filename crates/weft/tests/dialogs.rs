//! `FileDialog` and `copyText`, answered without the system's window.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use weft::dialogs::{Request, answer_with, pump};
use weft::{NodeRc, Ui};

weft::include_weft!("../../examples/file_demo.weft");

fn click(root: &NodeRc, ui: &mut Ui, text: &str) {
    ui.update();
    let mut found: Option<NodeRc> = None;
    root.walk(&mut |n| {
        if n.kind() == "Button" && n.text("text") == text {
            found = Some(n.clone());
        }
    });
    let r = found.unwrap().geom.get();
    ui.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

#[test]
fn a_dialog_opens_once_and_gives_the_paths() {
    let app = FileDemo::new();
    let mut ui = Ui::new(app.root().clone());
    let asked: Rc<RefCell<Vec<Request>>> = Rc::default();
    let log = asked.clone();
    answer_with(move |r| {
        log.borrow_mut().push(r.clone());
        match log.borrow().len() {
            1 => vec![PathBuf::from("/a/1.png"), PathBuf::from("/a/2.png")],
            2 => vec![],
            _ => vec![PathBuf::from("/b/report.txt")],
        }
    });

    pump(app.root());
    assert!(asked.borrow().is_empty(), "nothing asked yet");
    click(app.root(), &mut ui, "Open…");
    pump(app.root());
    pump(app.root());
    assert_eq!((app.chosen(), app.count()), ("/a/1.png".into(), 2));
    assert_eq!(asked.borrow().len(), 1, "one click, one dialog");
    let r = asked.borrow()[0].clone();
    assert_eq!((r.mode.as_str(), r.multiple, r.title.as_str()), ("open", true, "Choose pictures"));
    assert_eq!(r.extensions, ["png", "jpg"]);

    // Cancel changes nothing, and the dialog can be opened again.
    click(app.root(), &mut ui, "Open…");
    pump(app.root());
    assert_eq!((asked.borrow().len(), app.chosen()), (2, "/a/1.png".into()));

    click(app.root(), &mut ui, "Save…");
    pump(app.root());
    assert_eq!(
        (asked.borrow()[2].mode.clone(), asked.borrow()[2].file_name.clone()),
        ("save".into(), "report.txt".into())
    );
    assert_eq!(app.chosen(), "/b/report.txt");

    click(app.root(), &mut ui, "Copy path");
    assert_eq!(weft::clipboard::get(), "/b/report.txt");
}
