# Weft Studio

> **Planned for 0.3–0.4.** This page describes what Studio will be. Until then, use [VS Code and the `weft` command](05-tools.md).

Weft Studio is Weft's own environment, like the 1C Configurator and 1C EDT are for 1C. It is written in Weft itself, so it is a small fast program, and once the web target is ready it also opens in a browser. It works on the same project folder as VS Code and the terminal: every change in Studio is written into the same `.weft` files, so you can switch between them at any moment.

Studio takes the best ideas of other platforms:

| From | Idea |
|---|---|
| 1C Configurator | a project tree: windows, components, models, themes, resources; properties of the selected item in a panel |
| 1C EDT | checks while you type, quick fixes, search across the project, git |
| Qt Designer, Figma | drag elements onto the canvas, layout and spacing in an inspector |
| Xcode SwiftUI previews | one window shown at once in several sizes, themes and languages |
| Flutter DevTools | pick an element in the running app and its line opens in the code; hot reload |
| Claude Code, Cursor | an AI assistant that sees the project and changes it through the same tools |

## The window

- **Project** on the left: a tree of windows, components (`components/`), themes, pictures, shaders and tests. Errors are marked right in the tree.
- **Canvas** in the middle: the selected window or component, live. Click an element to select it, drag to move it.
- **Inspector** on the right: properties of the selected element with their types and defaults, theme tokens in a color picker, layout (`align`, `justify`, `spacing`, `padding`) as buttons.
- **Code** below or beside the canvas: the same file as text. A selection on the canvas selects the lines, and the cursor in the code selects the element.
- **Previews**: a strip with the same screen in several sizes (phone, tablet, desktop), themes (light and dark) and languages.
- **AI**: a chat panel tied to the selection.

## Visual editor

- Drag an element from the palette (built-in elements and [Components](kit.html)) onto the canvas or into the tree.
- Move, wrap ("put into a Row"), unwrap, duplicate and delete with the mouse or keys.
- Change a property in the inspector, and the line in the code changes too.
- **Two-way sync.** Studio writes the code the way `weft fmt` does: 2 spaces, one property per line. It keeps the language of the file (English, Russian or Uzbek), the words you chose (`ha`, `rost` or `töğri`) and your comments. A change in the code shows on the canvas at once, and a change on the canvas shows in the code.
- **Extract component.** Select a part of the tree and choose "Make a component": Studio creates `components/<name>.weft`, turns the changing values into properties and puts the component in place. It also suggests this by itself when a structure repeats or nests too deeply, in this project and across files.
- Bindings and handlers are edited as text inside the inspector, with completion and errors.

## Working with AI

The AI panel works on what is selected: an element, a component, a file or the whole project. It uses the same tools as `weft mcp` (check, render, press, test, Kit), so it sees the result as a picture and checks its own work.

- **Make a screen from words:** "a login form with an email, a password and a 'Remember me' switch".
- **Make a screen from a picture:** drop a sketch or a screenshot, and Studio makes Weft code from it with Kit components and theme tokens.
- **Change the selection:** "make this a card", "align these to the right", "add an empty state".
- **Explain and fix an error:** the error from the tree goes to the assistant with its file and line.
- **Extract and tidy up:** find repeated code and turn it into components.
- **Translate:** the code into Russian or Uzbek and back, the strings of the interface into three languages.
- **Write tests:** from what you did by hand in the preview ("record a test").
- **Design review:** contrast, spacing, sizes of touch targets, the same look in every theme, with the problems marked on the canvas.

Every AI change arrives as a diff of the `.weft` files. You can look at it on the canvas, accept it or undo it, as in git. The assistant is your choice: Claude or any other model through MCP, or a local one.

## Debugging

- **Inspector of the running app:** select an element in the running window and see its properties, the binding they come from, and the line in the code.
- **Hot reload** that keeps the state, as `weft run` does now.
- **Events:** which signal fired, which handler ran and which properties changed.
- In the web version every element carries its `file:line`, so the browser's DevTools lead to the `.weft` code too.

## Project and team

- Git: changes, history and comparison of `.weft` files, also as pictures (before and after).
- Checks and tests for the whole project, with quick fixes.
- Snapshots of the screens in every theme for review.

Next: the order of the work is on the [Roadmap](09-roadmap.md).
