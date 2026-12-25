# Design: `switch`, map lookups, and line length

Status: `switch(x) { … }` and the single-child `if cond:` shortcut are **implemented**
(0.2.29); the 120-char line lint is **implemented** (0.2.31, a `weft fmt` warning).
Map lookups and range/guard keys are still draft. Replaces long `?:` chains; keeps lines short.

## The problem

A chain of ternaries is hard to read and runs long:

```weft
color: kind == "error" ? "#fef2f2" : kind == "warning" ? "#fffbeb" : kind == "success" ? "#f0fdf4" : "#eff6ff"
```

## `switch(x) { … }` — the pretty form (recommended)

The body is a `key: value` block, like the `{ }` object literal, matched against
the switched value. `else:` is the default. It is an **expression**, so it drops
straight into a binding:

```weft
color: switch(kind) {
  error:   "#fef2f2"
  warning: "#fffbeb"
  success: "#f0fdf4"
  else:    "#eff6ff"
}
```

- Consistent with `{ }`: same `key: value` shape, same formatting (`weft fmt`
  lines the values up).
- Keys are **enum cases** (`error` = `.error`) or plain values; for a `string`
  value a bare `error` key means `"error"`.
- **No fall-through, no `break`** (unlike C's `switch`): each case gives one
  value, so it is safe by construction.
- If `x` is an `enum`, the cases are checked for **exhaustiveness** at build
  time — add an enum value and the compiler reminds you here.
- Short lines: the whole thing fits well under 120 columns.

It also works for side effects (statement position):

```weft
switch(status) {
  loading: spinner.start()
  done:    spinner.stop()
  else:    {}
}
```

### Patterns, for more than equality

Keys may be more than one value, a range, or a guard:

```weft
label: switch(age) {
  0..12:    "child"
  13..17:   "teen"
  when > 65: "senior"
  else:     "adult"
}
risk: switch(code) {
  "error", "fatal": "high"
  else:             "low"
}
```

(The `->` arrow form `error -> "#fef2f2"` is an equivalent spelling; `:` wins for
matching the `{ }` look. Name bikeshed: `switch` vs `match` — `switch` as you
suggested, made safe with no fall-through.)

## Map lookup — when it is pure data

If the cases are literally a table and never change by logic, you can also index
the `{ }` literal directly:

```weft
color: { error: "#fef2f2", warning: "#fffbeb", success: "#f0fdf4" }[kind] else "#eff6ff"
```

`switch` is nicer for anything with ranges, guards or side effects; the map form
is handy when the table is data you might also store or send.

## `if cond:` — one child, no extra braces

When an `if` in the element tree holds exactly one child, a `:` drops the inner
block, the same way `switch` uses `:`:

```weft
// before
if description != "" {
  Text { text: description; color: theme.muted; wrap: true }
}

// after
if description != "": Text {
  text: description
  color: theme.muted
  wrap: true
}
```

- `if cond: <one element>` — the `:` means "then this one element". For two or
  more children, keep `if cond { … }`.
- `else` follows the same shape: `if cond: A else: B`, and `else if` chains:
  `if a: A else if b: B else: C`.
- `weft fmt` normalizes the spacing to `if cond:` (no space before the colon,
  like a property). This also works for a one-statement `if` in a handler.

The `:` now reads consistently across the language as "then / maps to": property
values (`text:`), `switch` arms (`error:`), and a single-child `if` (`if cond:`).

## Line length

`weft fmt` recommends **≤ 120 characters** per line — a soft lint (a warning,
not a hard wrap). The ternary chain above is the usual offender, and `switch`
fixes both the length and the readability at once. Open question: should `fmt`
auto-wrap a long binding, or only warn (proposal: warn only; `switch` is the
fix).
