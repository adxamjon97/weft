# Multi-file projects

## Layout

As in Flutter + GetX: every component has its own folder with its files inside.

```
my-app/
  main.weft                  // the app window
  components/                // picked up by itself, no import
    stat_card/
      stat_card.weft         // the component's interface
      stat_card.logic.weft   // logic (from 0.3)
      stat_card.style.weft   // styles (from 0.3)
    badge.weft               // a small component is just a file
  widgets/
    header.weft              // used through import
    layout.weft
  shaders/
    plasma.wgsl
```

## components/ is picked up by itself

Every component in the `components/` folder next to `main.weft` is available without `import`. In a component folder (`stat_card/`) the file with the same name (`stat_card.weft`) is used; `*.logic.weft` and `*.style.weft` files are not treated as interface.

A file inside `components/` also sees every other component of the project, so it can be checked and previewed on its own.

## import

```weft
import "widgets/header.weft"                          // everything in the file
import { Toolbar, Footer } from "widgets/layout.weft" // only these components
import { Sidebar as Menu } from "widgets/layout.weft"  // under another name
import "widgets"                                      // a folder: see below
import "../shared/buttons.weft"                       // the path is relative to this file

Window {
  Header {
    title: "Dashboard"
  }
}
```

The path is written in full, with `.weft`: you see at once what is imported, and in VS Code Ctrl+click opens the file itself (the same works for `file("shaders/x.wgsl")` and for strings with paths to `.json`, `.toml`, `.yaml` and pictures). Ctrl+click on a component name (`StatCard`) jumps to its declaration.

What is taken from a folder:

- if the folder has a file named like the folder (`card/card.weft`), only that file: it is a one-component folder;
- otherwise every `*.weft` in the folder and every subfolder by the same rule;
- `*.logic.weft` and `*.style.weft` come along with their `*.weft` (from 0.3) and are never taken as interface on their own.

With `{ ... }` only the listed names are visible from the file; its other components are not (but the file itself uses them as usual). A name that is not there is a build error with a hint: ``error: `layout.weft` has no component `Tolbar` (did you mean `Toolbar`?)``. Components from `components/` are visible everywhere without `import`. Two components with one name in a project are an error; `as` gives one of them another name.

There is no separate `use` word: logic, models and functions (from 0.3) are imported the same way, `import { Users } from "users/users.logic.weft"`.

An imported file must hold only components (no root element). Circular imports are allowed. An error in an imported file is shown with its name and line.

## Shaders from a file

```weft
Shader {
  grow: 1
  p1: speed
  source: file("shaders/plasma.wgsl")
}
```

```wgsl
// shaders/plasma.wgsl
fn shade(in: ShadeIn) -> vec4<f32> {
    let t = in.time * in.params.x;      // in.uv, in.size, in.time, in.params = p1..p4
    let v = sin(in.uv.x * 10.0 + t) + sin(in.uv.y * 12.0 - t);
    return vec4<f32>(0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + v), 1.0);
}
```

`file("...")` puts the file's text in at build time: the finished program needs no separate file. `weft run` watches `.wgsl` too: after a save the shader is recompiled. A shader error is shown in its place in the window: `line 5: invalid field accessor 'tme'`.

## Preview one component

```weft
// at the end of components/stat_card/stat_card.weft
preview StatCard {
  label: "Visits"
  value: "1280"
  width: 220
}
```

```sh
weft run components/stat_card/stat_card.weft --component StatCard
```

The component opens in its own window with the data from the `preview` block and updates on save. `preview` blocks take no part in a normal build. In VS Code every `component` and `preview` has a "▶ Preview" button above it.
