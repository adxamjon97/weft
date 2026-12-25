//! A task list kept in a file: `cargo run -p tasks-app [tasks.txt]`.

// Windows: no console beside the window of a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

/// One task per line. A database connection would be used the same way.
struct Store {
    path: PathBuf,
}

impl Store {
    fn load(&self) -> Vec<String> {
        let text = std::fs::read_to_string(&self.path).unwrap_or_default();
        text.lines().map(String::from).collect()
    }

    fn save(&self, tasks: &[String]) {
        if let Err(e) = std::fs::write(&self.path, tasks.join("\n")) {
            eprintln!("cannot write {}: {e}", self.path.display());
        }
    }
}

#[weft::app("ui/app.weft", store: Store)]
impl App {
    fn add(&self, text: String) {
        self.tasks().push(text);
        self.set_draft("");
        self.store.save(&self.tasks().to_vec());
    }

    fn remove(&self, index: i64) {
        self.tasks().remove(index);
        self.store.save(&self.tasks().to_vec());
    }
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "tasks.txt".into()).into();
    let ui = App::new(Store { path });
    ui.set_tasks(ui.store.load());
    ui.run();
}
