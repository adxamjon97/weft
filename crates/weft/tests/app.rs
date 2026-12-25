//! `#[weft::app]`: signals become functions.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use weft::{NodeRc, Ui};

/// Comments and attributes before `impl` are fine.
#[weft::app("tests/tasks.weft", manual(clear))]
#[allow(clippy::new_without_default)]
impl Tasks {
    const DONE: fn(&TasksTask) -> bool = |t| t.done;

    fn add(&self, title: String) {
        self.tasks().push(TasksTask { title, done: false });
        self.set_draft("");
    }

    fn toggle(&self, index: i64) {
        if let Some(mut t) = self.tasks().get(index) {
            t.done = !t.done;
            self.tasks().set(index, t);
        }
    }

    pub fn saved_as(&self, task: TasksTask, names: Vec<String>) {
        self.set_draft(format!("{} {names:?} {}", task.title, self.left()));
    }

    /// Not a signal: an ordinary function.
    fn left(&self) -> usize {
        self.tasks().to_vec().iter().filter(|t| !Self::DONE(t)).count()
    }
}

fn click(app: &Tasks, ui: &mut Ui, text: &str) {
    ui.update();
    let mut found: Option<NodeRc> = None;
    app.root().walk(&mut |n| {
        if n.text("text") == text && n.kind() != "TextInput" {
            found = Some(n.clone());
        }
    });
    let r = found.unwrap_or_else(|| panic!("no {text}")).geom.get();
    ui.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

#[test]
fn signals_call_their_functions() {
    let app = Tasks::new();
    let mut ui = Ui::new(app.root().clone());
    for t in ["Bread", "Milk"] {
        app.set_draft(t);
        click(&app, &mut ui, "Add");
        assert_eq!(app.draft(), "");
    }
    click(&app, &mut ui, "Milk");
    assert_eq!(app.tasks().to_vec()[1], TasksTask { title: "Milk".into(), done: true });
    click(&app, &mut ui, "Save");
    assert_eq!(app.draft(), "Bread [\"a\", \"b\"] 1");

    // The row that takes the place of a ticked one is not ticked.
    app.tasks().push(TasksTask { title: "Tea".into(), done: false });
    app.tasks().remove(1);
    ui.update();
    let mut ticks = Vec::new();
    app.root().walk(&mut |n| {
        if n.kind() == "Checkbox" {
            ticks.push((n.text("text"), n.get("checked").as_bool()));
        }
    });
    assert_eq!(ticks, [("Bread".to_string(), false), ("Tea".to_string(), false)]);

    // `manual(clear)`: a closure with its own variables.
    let cleared = Rc::new(Cell::new(0));
    let c = cleared.clone();
    app.on_clear(move |ui| {
        ui.tasks().clear();
        c.set(c.get() + 1);
    });
    click(&app, &mut ui, "Clear");
    assert_eq!((app.tasks().len(), cleared.get()), (0, 1));
}

/// Private to this file, like a program's own types.
struct Store {
    log: Rc<RefCell<Vec<String>>>,
}

impl Drop for Store {
    fn drop(&mut self) {
        self.log.borrow_mut().push("closed".into());
    }
}

mod with_fields {
    use super::*;

    #[weft::app("tests/tasks.weft", store: Store, pub(super) counts: RefCell<HashMap<String, i64>>, show: fn(i64) -> String, manual(saved_as))]
    impl Tasks {
        fn add(&self, text: String) {
            self.store.log.borrow_mut().push(text.clone());
            *self.counts.borrow_mut().entry(text).or_default() += 1;
            self.set_draft((self.show)(self.counts.borrow().len() as i64));
        }
        fn toggle(&self, _: i64) {}
        fn clear(&self) {
            self.counts.borrow_mut().clear();
        }
    }
}

#[test]
fn own_fields_are_in_self() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let store = Store { log: log.clone() };
    let app = with_fields::Tasks::new(store, Default::default(), |n| format!("{n} different"));
    let app2 = app.clone();
    for t in ["a", "b", "a"] {
        app.emit_add(&[t.into()]);
    }
    assert_eq!(app2.draft(), "2 different");
    let logged = log.clone();
    app.on_saved_as(move |ui, _, _| logged.borrow_mut().push(format!("saved {}", ui.counts.borrow()["a"])));
    app.emit_saved_as(&[]);
    app.emit_clear(&[]);
    assert!(app2.counts.borrow().is_empty());

    // Closed with the last copy, although handlers can use it.
    drop(app);
    assert_eq!(*log.borrow(), ["a", "b", "a", "saved 2"]);
    drop(app2);
    assert_eq!(log.borrow().last().unwrap(), "closed");
}
