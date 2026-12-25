# Design: debugging — `Debug {}`, `Assert {}`, `// TODO:`

Status: implemented (0.2.35). Two uppercase element blocks (`Debug`, `Assert`) plus a `// TODO:` comment convention, in every backend. The earlier `dbg`/`todo`/`assert`/`print`/`log` set (0.2.34) is removed.

## The rule

Debugging is part of the **element tree**, not a side channel of function calls. You already know how to put a `Text` or a component on screen; debugging reuses that. Two blocks, both uppercase like any element, neither visible in a finished app:

- `Debug { … }` — a group whose children render **only in a debug/dev build**.
- `Assert { cond[, msg] }` — a dev-only **check** that renders nothing.

And one comment convention:

- `// TODO: …` — surfaced as a **build-time warning**.

This drops `print`/`log` entirely: to see a value, show it inside `Debug` as text; the live preview is already the place you are looking.

## `Debug { … }`

```weft
Column {
  Text { text: "Total: {total}" }
  Debug {
    Text { text: "price={price} qty={qty} total={total}" }
    PriceBreakdown { order: order }     // whole components, not just strings
  }
}
```

- Renders its children in the interpreter (`weft run/render`) and in the web preview — the paths you develop against — and in a native debug build.
- A native **release** binary drops them: it lowers to `if __debug { … }`, where `__debug` is `true` in the interpreter/web and `cfg!(debug_assertions)` in generated Rust, so the release compiler strips the branch.
- Transparent: the children lay out in place, so a `Debug` panel sits wherever you put it.

## `Assert { cond }` / `Assert { cond, "msg" }`

```weft
Assert { count >= 0 }
Assert { total == price * qty, "total out of sync" }
```

- Lowers to `if assert(cond, msg) { } else { }`: the `assert` builtin checks `cond`, warns when it is false, and always returns `false`, so nothing renders.
- Reactive in the interpreter: the check re-runs whenever the condition's inputs change.
- Default message is the **source text of the condition** (captured by the parser), so `Assert { count >= 0 }` reports `count >= 0`.
- Warning goes where people look: the terminal on desktop, the browser console on web (`console.error`). In generated Rust it maps to the `assert` builtin behind the dev path.

## `// TODO:`

A plain line comment, picked up at compile time:

```weft
// TODO: wire up checkout
Column { … }
```

- Every `// TODO[: …]` in a loaded file is printed as `warning: <file>:<line>: TODO: <text>` during `weft check/run/render/build/gen`. Never a failure.
- It stays a comment: it is stripped from the program, holds no code, and vanishes the moment you delete the line. (The earlier idea of a `Todo { }` block that could wrap code was dropped in favor of this — a comment is simpler and cannot accidentally ship behavior.)

## Why this shape

- One mental model: debugging is elements. No `!` macros, no second expression sublanguage.
- Nothing leaks into release by construction — `Debug` is gated on the build, `Assert` is a dev check, `// TODO:` is a comment.
- To print, you show; the preview is live, so a `Text` in `Debug` beats a console line you have to go find.

## Follow-ups

1. A visible chrome for `Debug` (a subtle bordered/striped panel) so debug content reads as debug at a glance, rather than rendering bare.
2. True dead-code elimination of `Debug` subtrees in native release (today the nodes are created but never attached; they render nothing but still exist in the binary).
3. `Assert` severity levels or an `@keep` form for invariants that must hold in release too.
