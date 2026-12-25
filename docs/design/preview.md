# Design: `preview` — above the component, many variants

Status: implemented (0.2.33) — inline `@preview` above a component, `@preview each`, and a sibling `*.preview.weft` file, rendered as a gallery by `weft run/render --component`. Auto-discovery of the sibling file from the component file, and Studio integration, are follow-ups.

## What we want

- The preview sits **above** the component (you read the examples first, like a
  spec / Storybook story), or reads as a **decoration** on it.
- **Several variants** at once, each with different parameters, so you see every
  state side by side (error / warning / success, empty / full, …).

## The shape: `@preview` decorations stacked above

Each `@preview` is a named variant; its parameters are a `{ }` object literal
(the one we just built). They stack above the `component`:

```weft
@preview "Error"   { kind: "error",   title: "Something broke" }
@preview "Warning" { kind: "warning", title: "Careful" }
@preview "Success" { kind: "success", title: "Saved" }
component Alert: Rectangle {
  property string kind
  property string title
  // …
}
```

- Reads top-down: the examples, then the definition.
- Each variant has a name (shown as a label) and a set of parameters; a missing
  property uses the component's default.
- The editor / Weft Studio shows all variants together (a small gallery), and
  `weft run --component Alert` shows them side by side (or cycles them); the
  current `--component` preview keeps working with the first variant.
- Only in dev: `@preview` never reaches a release build (like `Debug { }`), so sample
  data never ships.

### One-liner when there is a single example

```weft
@preview { title: "Hello", kind: "info" }
component Alert: Rectangle { … }
```

A bare `@preview { … }` (no name) is the single default example — the common
case stays short.

### A matrix, when variants differ on one axis

To avoid repeating near-identical lines, one `@preview` may spread a property
over several values:

```weft
@preview each kind in ["error", "warning", "success", "info"] { title: "Alert" }
component Alert: Rectangle { … }
```

generates one variant per `kind` — a quick way to see the whole set.

## Or a separate file — `*.preview.weft`

When there are many variants, or you want the component file kept clean, the
previews can live in a sibling file (the same idea as `*.logic.weft` and
`*.style.weft`): `alert.preview.weft` next to `alert.weft`.

```weft
// alert.preview.weft
import { Alert } from "alert.weft"

@preview "Error"   Alert { kind: "error",   title: "Something broke" }
@preview "Warning" Alert { kind: "warning", title: "Careful" }
@preview "Success" Alert { kind: "success", title: "Saved" }
```

- The editor links the two: open `alert.weft` and its previews come from
  `alert.preview.weft`; `weft run --component Alert` finds them automatically.
- It is only loaded in dev, so sample data never reaches a release build.
- Inline `@preview` (above the component) and a `*.preview.weft` file are the
  same decoration — use inline for a quick example, a file for a full set.

## Why a decoration, not a block below

- Decorations keep the examples next to the thing they describe and read as
  metadata, not as part of the UI tree.
- They compose: `@preview` sits with other decorations (`@derive`, `@only`) in
  one place above the declaration.

Open questions:
1. `@preview "Name" { … }` vs a `preview Alert { "Name": { … } }` block — the
   decoration is proposed; a block is better if there are very many variants.
2. Should a variant also set the theme/size for its tile
   (`@preview "Dark" theme "material-dark" { … }`)? Proposal: yes, optional.
