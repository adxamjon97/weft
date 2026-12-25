//! A task list in SQLite: `cargo run -p tasks-sqlite-app [tasks.db]`.

// Windows: no console beside the window of a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::{Connection, Result, params};

#[weft::app("ui/app.weft", db: Connection)]
impl App {
    fn add(&self, title: String) {
        if self.run_sql("INSERT INTO tasks (title) VALUES (?1)", params![title]) {
            self.set_draft("");
        }
    }

    fn set_done(&self, id: i64, done: bool) {
        self.run_sql("UPDATE tasks SET done = ?2 WHERE id = ?1", params![id, done]);
    }

    fn remove(&self, id: i64) {
        self.run_sql("DELETE FROM tasks WHERE id = ?1", params![id]);
    }

    /// Run one statement and show what the table holds now. False if it failed.
    fn run_sql(&self, sql: &str, params: impl rusqlite::Params) -> bool {
        self.show(self.db.execute(sql, params).and_then(|_| tasks(&self.db)))
    }

    fn show(&self, tasks: Result<Vec<AppTask>>) -> bool {
        match tasks {
            Ok(tasks) => {
                self.set_left(tasks.iter().filter(|t| !t.done).count() as i64);
                self.set_tasks(tasks);
                self.set_error("");
                true
            }
            Err(e) => {
                self.set_error(format!("Baza xatosi: {e}"));
                false
            }
        }
    }
}

fn open(path: &str) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY,
            title TEXT NOT NULL,
            done INTEGER NOT NULL DEFAULT 0
        )",
    )?;
    Ok(db)
}

fn tasks(db: &Connection) -> Result<Vec<AppTask>> {
    db.prepare_cached("SELECT id, title, done FROM tasks ORDER BY id")?
        .query_map([], |row| Ok(AppTask { id: row.get(0)?, title: row.get(1)?, done: row.get(2)? }))?
        .collect()
}

fn main() -> Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "tasks.db".into());
    let ui = App::new(open(&path)?);
    ui.show(tasks(&ui.db));
    ui.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(ui: &App) -> Vec<String> {
        ui.tasks().to_vec().into_iter().map(|t| t.title).collect()
    }

    #[test]
    fn tasks_are_in_the_database() {
        let ui = App::new(open(":memory:").unwrap());
        ui.set_draft("x");
        ui.emit_add(&["Non olish".into()]);
        ui.emit_add(&["O'qish'); DROP TABLE tasks; --".into()]);
        assert_eq!((ui.draft().as_str(), ui.left()), ("", 2));

        let first = ui.tasks().get(0).unwrap().id;
        ui.emit_set_done(&[first.into(), true.into()]);
        assert_eq!(ui.left(), 1);
        assert!(tasks(&ui.db).unwrap()[0].done);

        ui.emit_remove(&[first.into()]);
        assert_eq!(titles(&ui), ["O'qish'); DROP TABLE tasks; --"]);
        assert_eq!(ui.tasks().to_vec(), tasks(&ui.db).unwrap());
    }

    #[test]
    fn errors_are_shown() {
        let ui = App::new(open(":memory:").unwrap());
        ui.db.execute_batch("DROP TABLE tasks").unwrap();
        ui.set_draft("kept");
        ui.emit_add(&["kept".into()]);
        assert!(ui.error().contains("no such table"), "{}", ui.error());
        assert_eq!(ui.draft(), "kept");
    }
}
