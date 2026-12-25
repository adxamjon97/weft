# Design: foreign-syntax blocks (`Query`, `Sql`, `Html`, …)

Status: draft (0.4 target). Captures the direction agreed in discussion.

## The idea

No `!` macros for the user. A foreign language lives inside a **block whose name
starts with an uppercase letter**, exactly like an element — so it reads as part
of Weft, not as a Rust macro:

```weft
Sql { ... }      // a database query (1C-style query language)
Html { ... }     // HTML with interpolation
Css { ... }      // styles
Wgsl { ... }     // shaders (already exists via """...""" today)
```

The block body is a **raw-text island**: the lexer switches to raw mode at the
opening `{`, reads until the matching `}` (counting `{`/`}` nesting), and never
parses the inside as Weft. Weft values enter through **double braces**,
`{{ expr }}`; single `{ }` belong to the foreign language.

`!`-forms (`sql!`, `html!`) are dropped from the surface language. On the Rust
side, a `native` block registers a user's own foreign language (e.g. 1C's query
language, a DSL) — this is the internal mechanism, invisible to Weft authors.

## Two kinds of block

Not every block is a raw-text island. There are two kinds, told apart by whether
the body is written in Weft or in another language:

1. **Raw-text islands** — `Sql`, `Html`, `Css`, `Wgsl`. The inside is a different
   language; the lexer reads it raw and Weft values enter through `{{ expr }}`.

2. **Native-expression blocks** — `Json` (and map/record literals). The body *is*
   Weft: `key: value` pairs whose values are ordinary Weft expressions,
   type-checked directly. No raw mode, no `{{ }}` — because JSON's `key: value`
   shape already matches Weft's own property syntax.

```weft
let x = Json {
  test: 5
  name: user.name              // a real Weft expression, checked
  items: [1, 2, 3]
  nested: { ok: true }         // bare { } — the keyword is only needed at the top
}
```

A bare `{ key: value }` in an **expression position** is an object/record
literal — so nested objects, list elements and property values drop the keyword:

```weft
let user = { name: "Ali", age: 30, roles: ["admin"] }
items: [{ id: 1 }, { id: 2 }]
```

`{ }` is a literal only where a value is expected (after `=`, a property value, a
list element, a function argument, inside another literal); in a child or
statement position it is still a block, so there is no ambiguity — the parser
knows the position. `Json { }` is the same literal with the keyword making the
intent explicit, useful at the top when no type is annotated.

The result builds a JSON/record value (for `http`, `storage`, a response body).
Assigned to a typed `model` it is checked against that model's fields; on its own
it infers an anonymous record type (`{ test: int, name: string, … }`). This is
the nicest case — it reads like Weft because it *is* Weft.

## Queries: 1C-style

The query language follows 1C's: field lists written one per line, `AS`
aliases, and **dot-navigation that adds joins by itself**
(`Client.Manager.Name` joins `Client → Manager` automatically).

### Named query — used like an ordinary function

```weft
Query clientSales(from: date, to: date) {
  SELECT
    Client.Name          AS client,
    Client.Manager.Name  AS manager,     // auto-join to Manager
    sum(Sale.Total)      AS total
  FROM Sale
  WHERE Sale.Date BETWEEN &from AND &to
  GROUP BY Client, Client.Manager
  ORDER BY total DESC
}
```

Called as a plain function (no `!`, no special call form):

```weft
for row in clientSales(start, end) {
  Text { text: "{row.client}: {row.total}" }
}
```

The result row type comes from the query: `row.client`, `row.manager`,
`row.total` are typed, and a wrong field name is a build error.

### Inline query — an expression

```weft
let clients = Sql {
  SELECT Client.Name, Client.Phone
  FROM Client
  WHERE Client.active = true
}
```

## Our conventions apply here too

The query/HTML/… islands are still Weft, so the language's standing rules hold:

- **Keywords in three languages** (en / ru / uz), like the rest of Weft:
  `SELECT` / `ВЫБРАТЬ` / `TANLA`, `FROM` / `ИЗ` / `DAN`, `WHERE` / `ГДЕ` / `QAYERDA`,
  `GROUP BY`, `ORDER BY`, `AS` … (final Uzbek/Russian words TBD). `weft fmt --lang`
  rewrites a query with the rest of the file.
- **`weft fmt` aligns the columns**: one field per line, the `AS` aliases line up
  in a column (as it already aligns `model` fields).
- **Editor (VS Code)**: after a field, completion offers `AS <name>`; after
  `Client.` it lists that table's fields and related tables (from `model`); the
  island is highlighted as SQL / HTML; errors (unknown field or table, unclosed
  tag, bad `{{ }}`) are underlined as you type.
- **Build-time checks**: field/table names checked against `model`; one `Query`
  compiles to each configured dialect (Postgres / SQLite / MySQL / ClickHouse).
- **Parameters**: `&from` references a Weft binding inside the query (open
  question: keep `&from`, or unify on `{{ from }}`).

## How it is built

Two very different amounts of work, and this is the point:

### `Json { }` and object literals — a built-in literal, **not** a macro

**Status: a first version is implemented** (0.2.27). `Json { … }` and bare
`{ … }` build a **JSON string** through the existing `Concat`: object and list
literals nest, Weft values (`string`/`int`/`real`/`bool`) are spliced in, and
constant strings are escaped. It works in every target (run, render, native,
web). Not yet: reading fields back (`x.name`) and typed records — those arrive
with `model`, as the table below describes. Dynamic-string escaping at runtime
is still TODO (constant strings are escaped).

Because the body is already Weft (`key: value` with Weft expressions), there is
no foreign language and no macro. It is a literal baked straight into the
compiler, through the normal pipeline:

| Stage | Crate | Change |
|---|---|---|
| Lexer | `weft-syntax` | none — `Json { test: 5 }` already tokenizes as `Ident "{" …` |
| Parser | `weft-syntax` | in **expression position**, `{` → an object literal; `Json {`/`TypeName {` → the same, type-tagged. Reuse the existing `key: value` parsing. |
| AST | `weft-syntax` | add `Expr::Object(Vec<(String, Expr)>, tag)` |
| Types | `weft-compiler` (`check.rs`) | add `T::Record(fields)` (and a `Json` value type); check against the expected `model` when there is one, else infer the record type |
| IR | `weft-compiler` (`ir.rs`) | lower to `Expr::Object` |
| Codegen | `weft-codegen` | a typed target builds the struct; an untyped one builds a `json`/map value |
| Interp | `weft-interp` | evaluate to a `Value::Object` |
| Runtime | `weft-runtime` | add a `Value::Object`/map variant |

The one real design task is the type system: a record type `T::Record` and how
it unifies with `model`. The parser change is small because element bodies are
already `key: value`.

### Raw islands (`Sql`, `Html`) — this is where a macro lives

Here the body is a foreign language, so there is more:

1. **Lexer** switches to **raw mode** at `Sql {` / `Html {` and returns the body
   as one text token (tracking `{`/`}` nesting, and `{{ }}` for interpolation) —
   the same mechanism shaders already use for `"""…"""`.
2. A **transform** for that language takes the raw text + the spans of the
   `{{ }}` holes + the `model`, checks it at build time (unknown field, unclosed
   tag), and returns IR (the compiled query/HTML plus the Weft expressions for
   the holes). Built-ins (`Sql`, `Html`) ship with Weft; a user adds their own
   with a `native` transform in Rust (`#[weft::foreign]`), which is the only
   "macro" and is invisible to Weft authors.
3. For `Sql`, the transform also runs the **advisor** (below) and emits the
   per-dialect SQL.

So: `Json`/`{ }` is a literal to implement now; the island + macro machinery is
the bigger 0.4 piece that `Sql`/`Html` need.

## Performance: the query advisor and temp tables

Dot-navigation (`Client.Manager.Name`) is convenient but it compiles to implicit
`LEFT JOIN`s. For a single reference field over an indexed FK that is cheap. The
trap — well known from 1C — is **aggregates or filters that pull a dot-chain
across large tables**: the planner can produce a slow plan (repeated joins to
big tables, joins to subqueries). The classic 1C fix is a **query in steps**:
pre-aggregate into a temporary table, then join the small result.

So the language supports both convenience and control:

- **Dot-navigation** stays for the easy, fast case (one FK hop).
- **Explicit `JOIN`** when you want to say exactly how tables meet.
- **Temp-table steps** (1C's временные таблицы / ВТ) for heavy work:

```weft
Query report(from: date, to: date) {
  TEMP sales {                              // step 1: aggregate once, into a small table
    SELECT Sale.Client AS client, sum(Sale.Total) AS total
    FROM Sale
    WHERE Sale.Date BETWEEN &from AND &to
    GROUP BY Sale.Client
  }
  SELECT                                     // step 2: join the small temp table
    Client.Name  AS client,
    sales.total  AS total
  FROM sales
  JOIN Client ON Client = sales.client
  ORDER BY total DESC
}
```

### The tool suggests the optimal shape

The compiler knows the `model`: which fields are references, cardinality hints,
and indexes. A **build-time advisor** flags an expensive pattern and offers the
better one, instead of silently compiling a slow query:

- A dot-chain or aggregate reaching through a large table → a hint:
  *"this joins `Sale` (large) inside a `GROUP BY`; materialize it into a `TEMP`
  first"* — with a one-click VS Code quick-fix that rewrites it into the
  temp-table form above.
- Joining on a non-indexed column → *"no index on `Sale.Client`; add `@index`
  to the model or join on the key"*.
- A `LEFT JOIN` whose right side is never read → drop it.

The advisor is a lint (warning, never a silent rewrite): the author stays in
control, and the quick-fix just writes the optimized query they would have
written by hand. The same model metadata drives the per-dialect compile, so the
advice fits the chosen database.

## Open questions

1. Parameter form: `&from` (1C/SQL-native) vs `{{ from }}` (same as HTML interpolation).
2. Inline form name: `Sql { }` for the island expression, `Query name(...) { }` for
   the named declaration — keep both, or one?
3. Uzbek/Russian keyword words for the query language (incl. `TEMP` / `ВТ`).
4. How the model declares cost hints for the advisor: table-size class, `@index`,
   reference cardinality — minimum needed to flag a slow dot-chain.
