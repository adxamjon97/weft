# Rust interop

## A function for every signal

The shortest way to connect a UI: write an `impl` with a function for each `signal` of the root. `#[weft::app]` creates the struct and connects them.

```rust
#[weft::app("ui/app.weft")]
impl App {
    fn add(&self, text: String) {
        self.tasks().push(text);
        self.set_draft("");
    }
    fn remove(&self, index: i64) {
        self.tasks().remove(index);
    }
}

fn main() {
    App::new().run();
}
```

```weft
Window {
  property list<string> tasks
  property string draft
  signal add(string text)
  signal remove(int index)
}
```

- The function has the name of the signal in Rust style (`savedAs` is `fn saved_as`) and its parameters in the same order. Other functions in the block are ordinary ones.
- A signal without a function is a build error that shows the line to add.
- A handler can stay a closure: `#[weft::app("ui/app.weft", manual(add))]`, then `ui.on_add(move |ui, text| ...)`.

### Your own data in `self`

List what the functions need after the file, as `name: Type`. `App::new` takes the values:

```rust
#[weft::app("ui/app.weft", db: Connection)]
impl App {
    fn add(&self, text: String) {
        self.db.insert(&text);
        self.tasks().push(text);
    }
}

fn main() {
    App::new(Connection::open("tasks.db")).run();
}
```

- The functions get `&self`, so a value that changes goes into `Cell` or `RefCell`: `count: Cell<u32>`.
- The values are dropped when `run` returns, so a connection or a file is closed properly.
- Other modules see a field only if it is written `pub db: Connection`.

Complete examples: `examples/apps/tasks` keeps tasks in a file, `examples/apps/tasks-sqlite` in an SQLite database.

## The generated API

`include_weft!("ui/app.weft")` creates `struct App`. Every `property` of the root gets `x()` and `set_x(v)`, every `signal` gets `on_x(...)` and `emit_x(...)`.

```weft
Window {
  property int count: 0
  signal reset()
}
```

```rust
weft::include_weft!("ui/app.weft");

fn main() {
    let ui = App::new();
    ui.set_count(5);
    ui.on_reset(|ui| ui.set_count(0));   // heavy work is done in Rust
    ui.run();
}
```

`root()` gives access to the whole tree: `find("id")`, `get`/`set` of any property. `include_weft!` follows `import`, `components/` and `file(...)`: when any of those files changes, cargo rebuilds the program.

## Lists and models

A list property is a `weft::List<T>` in Rust. Every change shows in the window at once:

```weft
model Task { string title; bool done }

Window {
  property list<Task> tasks
  signal add(string text)
  signal remove(int index)
}
```

```rust
let ui = App::new();
ui.on_add(|ui, text| ui.tasks().push(AppTask { title: text, done: false }));
ui.on_remove(|ui, i| {
    ui.tasks().remove(i);
});
```

- `push`, `extend`, `insert`, `set`, `remove`, `clear` change the list; `len`, `is_empty`, `get`, `to_vec` read it. A position outside the list changes nothing.
- `ui.set_tasks(...)` replaces the whole list and takes anything that yields items: `vec!["a", "b"]` for a `list<string>`, a slice, an iterator.
- A `model` becomes a struct named after the UI and the model: `App` + `Task` = `AppTask`. Signals bring models and lists as Rust types too (`AppTask`, `Vec<String>`).

## Your own GPU element

`Viewport3D { renderer: "spin" }` draws with your Rust code: `weft::gpu::register_renderer("spin", MyRenderer)` with `impl Renderer3D` (wgpu, your own render pass). Example: `examples/apps/spin`.

## Native functions (planned, 0.3)

When the language lacks something or a spot is slow, a function can be declared in `.weft` and written in Rust:

```weft
controller Users {
  var items: list<User> = []

  native fn parseCsv(text: string): list<User>
}
```

```rust
#[weft::native]
fn parse_csv(text: &str) -> Vec<User> { /* ... */ }
```


## A compact, fast build

`cargo build --release` already gives a small binary (the `tips` example is **6.6 MB**; the GPU features add about 3 MB). The recommended release profile — compact and fast by default:

```toml
[profile.release]
opt-level = "z"     # smallest code
lto = true          # whole-program optimization
codegen-units = 1
panic = "abort"     # no unwind tables
strip = true        # remove the symbol table

# What runs on every frame: speed over size (about 25% faster frames for 0.35 MB).
[profile.release.package.weft-ui-runtime]
opt-level = 3
[profile.release.package.tiny-skia]
opt-level = 3
[profile.release.package.tiny-skia-path]
opt-level = 3
```

`strip = true` both shrinks the binary and removes names: component, property and function names do not survive into native machine code anyway, so there is nothing readable left for static analysis. The only readable text is the interface strings, because they must appear on screen. Real obfuscation (control-flow flattening, string encryption) grows and slows the binary, so it is never the default; it will be an opt-in `weft build --hardened` (0.3). The default stays speed, size and optimization.
