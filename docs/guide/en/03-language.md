# Language

## File

A file has one root element (usually `Window`) and, if you like, your own components `component Name: Base { ... }`. Comments are `//` and `/* */`. Each property goes on its own line.

## Elements

Built-in elements:

- layout: `Window`, `Rectangle`, `Row`, `Column`, `Grid`, `Spacer`, `Divider`, `ScrollView`, `ListView`, `TabView` + `Tab`, `Dialog`, `Navigator` + `Screen`;
- text and input: `Text`, `TextInput`, `TextArea` (select text with mouse or keyboard — Shift+arrows/Home/End, with Ctrl by words, Shift+click, Ctrl/Cmd+A, copy/cut/paste with Ctrl/Cmd+C/X/V; typing or Backspace replaces the selection);
- program text: `CodeEditor` (line numbers, breakpoints, wavy marks, undo; colours come from `weft::code::set_highlighter` in Rust; keys with Ctrl and function keys that nothing took go to `Window.onShortcut(key)`);
- choice: `Button`, `Checkbox`, `RadioButton`, `Switch`, `ComboBox`, `Slider`, `ProgressBar`;
- graphics: `Image` (PNG, JPEG, WebP, SVG), `Svg`, `Icon`, `Canvas`, and with a GPU `Shader` and `Viewport3D`. Every property with its type and default is on the [Elements](elements.html) page.
- data & time: `Http` (fetch from a server), `WebSocket` (live two-way connection), `Timer` (periodic `onTick`);
- system: `FileDialog` (choose files with the system's own window).

Reading `width`/`height` in an expression gives the real size after layout (as in QML).

**Keyboard navigation.** `Tab` / `Shift+Tab` move focus between interactive elements (text fields, `Button`, `Checkbox`, `Switch`, `RadioButton`, `ComboBox`) in reading order, wrapping around and skipping disabled or hidden ones. On a control that is not a text field, `Space` or `Enter` triggers it (click a button, toggle a checkbox or switch, select a radio button, open a combo box) and `Escape` drops focus. A mouse click also focuses a control. Every element exposes a read-only `focused` property, and a keyboard-focused control draws a focus ring — a mouse click does not, like CSS `:focus-visible`.

## Layout

Plain words on top of Flexbox and Grid:

- `Column` goes top to bottom, `Row` left to right, `Grid { columns: 3 }` is a grid;
- `Window` and `Rectangle` stack their children top to bottom; `align: center` on them centers on both axes;
- `align` (across the direction): `start`, `center`, `end`, `stretch`;
- `justify` (along the direction): `start`, `center`, `end`, `between`, `around`;
- `grow: 1` takes the free space, `spacing` is the gap, `padding` and `margin` are the insets;
- `wrap: true` on a `Row`/`Column` lets children flow onto the next line when they run out of room (button groups, tag clouds);
- `aspectRatio` fixes the width-to-height ratio (e.g. `1.777` for 16:9); set one side and the other follows;
- `clip: true` masks children to the element's bounds (rounded when it has a `radius`) — image cards, avatars.

```weft
Row {
  spacing: 12
  align: center

  Text {
    text: "Speed"
  }
  Slider {
    grow: 1
  }
}
```

## Lists, tabs, choices

```weft
Window {
  property list<string> people: ["Ann", "Bob", "Carol"]
  property string city

  TabView {
    grow: 1

    Tab {
      title: "People"

      ListView {
        grow: 1                    // a long list scrolls with the wheel
        spacing: 8

        for person in people: Text {
          text: person
        }
      }
    }

    Tab {
      title: "Settings"
      spacing: 10

      ComboBox {
        options: ["Tashkent", "Samarkand", "Bukhara"]
        placeholder: "City"
        onActivated(index, text): city = text
      }
      RadioButton {
        text: "Light"
        checked: true
      }
      RadioButton {
        text: "Dark"                 // buttons of one parent (or one `group`) exclude each other
      }
      Switch {
        text: "Notifications"
      }
      ProgressBar {
        value: 0.4
      }
      TextArea {
        placeholder: "Notes"         // several lines: Enter starts a new line
      }
    }
  }
}
```

`ScrollView` is a `Column` that scrolls; `ListView` adds thin lines between items (`separators: false` removes them). An element with `grow` can also shrink, so a long list inside scrolls instead of pushing the window apart.

For a very long `ListView`, set `rowHeight` to turn on virtualization: every row is that tall, and only the rows in view are built and drawn, so a list of thousands of rows stays fast. Leave `rowHeight` at `0` (the default) to let rows keep their natural height. When the list holds just one `for` with one element, a row is created the first time it comes into view and kept from then on; rows with a `visible`, an `exit`, `onReady`, an `on...Changed` handler, a `@persist` property, a `Timer`, `Http`, `WebSocket` or `Dialog`, and a `for` with an `if` filter, are all created at once.

## Dialogs

`Dialog` is a modal overlay. While `open` is true it covers the window with a scrim and centers its content on top of everything; clicks on the scrim are swallowed, so nothing underneath reacts. When `open` is false it renders nothing and takes no space.

```weft
Window {
  property bool confirmOpen: false
  Button { text: "Delete…"; onClicked: confirmOpen = true }

  Dialog {
    open: confirmOpen
    Rectangle {
      width: 260; height: 140; color: "#ffffff"; radius: 12
      Column {
        padding: 18; spacing: 14
        Text { text: "This cannot be undone." }
        Row {
          spacing: 8; justify: "end"
          Button { text: "Cancel"; onClicked: confirmOpen = false }
          Button { text: "Delete"; primary: true; onClicked: confirmOpen = false }
        }
      }
    }
  }
}
```

- Put the dialog card (a `Rectangle`/`Column`) inside the `Dialog`; it is centered automatically.
- Close it from a button that sets `open: false`. `scrim` sets the overlay color.

## Choosing files

`FileDialog` opens the system's own window for choosing files. It draws nothing itself: set `open` to show it.

```weft
Window {
  property string chosen

  FileDialog {
    id: picker
    title: "Choose pictures"
    extensions: ["png", "jpg"]
    multiple: true
    onAccepted(path): chosen = path      // all of them: picker.paths
  }

  Button { text: "Open…"; onClicked: picker.open = true }
  Text { text: chosen }
}
```

- `mode`: `"open"` (default), `"save"` or `"folder"`. `fileName` suggests a name for saving, `directory` says where to start, `extensions` are written without the dot.
- When a choice is made, `path` and `paths` change and `onAccepted(path)` is called; if not, `onCancelled`. Either way `open` becomes false again. The program goes on working meanwhile.
- Weft gives paths; reading and writing the files is up to your Rust code.
- On Linux the dialog comes from the desktop portal (`xdg-desktop-portal`) or, without it, from `zenity`. With neither, `onCancelled` is called. On phones and in the live web the element does nothing; for a program in the browser see [Targets](06-web.md#a-program-in-the-browser).
- In Rust tests `weft::dialogs::answer_with(|request| vec!["/a.png".into()])` answers instead of the system, after `weft::dialogs::pump(app.root())`.
- The code for it, about 95 KB, is only in programs that use the element.

## Clipboard

Text fields and `CodeEditor` copy, cut and paste through the system clipboard, so text goes to other programs and back. In a one-line field, line breaks in pasted text become spaces. Ctrl+Z takes a change back, Ctrl+Shift+Z or Ctrl+Y makes it again (Cmd on macOS); a typed word is one step. A double click selects a word, and a drag after it goes on by words; a triple click takes all of a `TextInput` or a paragraph of a `TextArea`. A selection dragged past the edge of a field scrolls its text, faster further away; a `TextArea` also scrolls with the wheel. Home and End go to the ends of the line, with Ctrl/Cmd to the ends of the text. When the program puts another text into the field, its history starts anew. `copyText(text)` copies from any handler; in Rust there are `weft::clipboard::set` and `weft::clipboard::get`.

```weft
Button { text: "Copy path"; onClicked: copyText(chosen) }
```

In tests and in `weft render`, where there is no window, the clipboard stays inside the program.

## Navigation

`Navigator` shows one `Screen` at a time. It renders the screen whose `name` matches its `route` (and the first screen when nothing matches). Change `route` to navigate.

```weft
Window {
  property string page: "home"
  Navigator {
    route: page
    Screen {
      name: "home"
      Column { padding: 18; spacing: 12
        Text { text: "Home" }
        Button { text: "Open settings"; onClicked: page = "settings" }
      }
    }
    Screen {
      name: "settings"
      Column { padding: 18; spacing: 12
        Text { text: "Settings" }
        Button { text: "Back"; onClicked: page = "home" }
      }
    }
  }
}
```

- Keep the current route in a `string` property and set it to move between screens.
- For a back button, hold the previous route in another property and restore it.

## Shadows

A `Rectangle` can have two shadows, `shadow` and `shadow2`, each with `color`, `blur`, `x` and `y`. `shadow.inset: true` turns both inward, and the box looks pressed in. Light from one side and dark on the other give a soft relief:

```weft
Rectangle {
  width: 120; height: 60; radius: 14
  color: "#e3e7f1"
  shadow.inset: sunk    // raised or sunk; a click switches
  shadow.color: "#b4bed2"; shadow.blur: 10; shadow.x: 4; shadow.y: 4
  shadow2.color: "#ffffff"; shadow2.blur: 8; shadow2.x: -3; shadow2.y: -3
  property bool sunk: false
  onClicked: sunk = !sunk
}
```

- `blur` (up to 200) is the same as in CSS `box-shadow`. A shadow is drawn only around the box or only inside it, never behind it, so nothing shows through a transparent box.
- A shadow is too faint to be the only border of a button or a field: add `border` or a color of its own. A whole window: `examples/neumorphism_demo.weft`.
- Ready parts for this look: `weft add soft-card soft-button soft-field soft-stat`. They take the two colors from the theme: `theme.shadowLight` and `theme.shadowDark` are made from its background, or set them in a `theme` of your own.
- `flat: true` on a `Button` or a `TextInput` leaves out its background and outline, so the shape behind it shows.

## Animation

`animate <prop>: <ms>` eases a visual property to its new value over the given number of milliseconds. Whenever the property's value changes, the element glides to it instead of jumping.

```weft
Rectangle {
  property bool on: false

  width: 120; height: 70; radius: 10
  color: on ? "#2563eb" : "#e5e7eb"
  opacity: on ? 1.0 : 0.4
  animate color: 300
  animate opacity: 300 easeOut
  onClicked: on = !on
}
```

- Animatable (they do not affect layout): `opacity`, `color`, `background`, `border.color`, `border.width`, `gradient.from`, `gradient.to`, `shadow.color`, `shadow2.color`, `radius`.
- The duration is a constant in milliseconds. On the web it becomes a CSS transition; a static web export shows the resting value.
- An optional easing name follows the duration on the same line: `linear` (default), `easeIn`, `easeOut`, `easeInOut`. It shapes how the value accelerates. On the web it maps to the matching CSS curve.

### Enter / exit transitions

`enter: <kind> <ms>` animates an element in when it first appears; `exit: <kind> <ms>` animates it out when it is removed from a dynamic `if`/`for` slot. The kind is `fade`, `slide` (fade plus a short vertical slide) or `scale` (fade plus a grow from slightly smaller). Both take the same optional easing name as `animate`.

```weft
for item in items: Card {
  enter: fade 250 easeOut
  exit: fade 250 easeIn
}
```

- On exit, the native renderer keeps the element in the tree (still laid out and painted) until the fade finishes, then drops it. Bringing it back before the fade ends cancels the exit.
- `weft render --time <ms>` freezes the clock at that millisecond to capture a mid-`enter` frame; a plain `render` shows the resting (fully entered) state.
- `animations: false` on the `Window` turns all of this off: `animate`, `enter` and `exit` show the result at once. It can be bound to a setting of the program. A web page does the same by itself when the reader's system asks for less motion.
- On the web (`--web`), `enter` is a CSS animation on page load (fade, slide or scale). The live web (`--live`) plays both `enter` and `exit`; for people who asked their system for less motion it plays neither.

### Tooltips

Any element takes `tooltip`: a short text that appears beside the pointer after it has rested on the element for half a second. A press, a key or the wheel hides it.

```weft
Button {
  text: "Send"
  tooltip: "Ctrl+Enter"
}
```

The innermost element with a `tooltip` wins, `\n` starts a new line, and an empty string means no tooltip. On the web it is the browser's own `title`.

### Screen readers

A screen reader calls an element by its text; where it has none, by its `tooltip`, a field also by its `placeholder`. `accessibleName` comes before all of these: give it to buttons with only an icon, to sliders, pictures and charts, and where the text says too little by itself.

```weft
Slider {
  accessibleName: "Volume"
}
```

The elements that a person uses or looks at have it: buttons, fields, switches, `Image`, `Icon`, `Canvas`, `Rectangle`, `ListView` and others, but not `Text`, `Row` and `Column`. It is seen nowhere on the screen, so translate it like any other text. An empty string means no name of its own.

Pages know these names by themselves. A program in a window tells them to the system (UI Automation, NSAccessibility, AT-SPI) when it is built with the `accessibility` feature: `weft-ui = { version = "0.2", features = ["accessibility"] }`. It is off by default, because it makes a program larger: by about 1.5 MB on Linux and 230 KB on Windows. It works only after a screen reader has asked. Rows of a list that are out of sight are not told until the list is scrolled.

## Pictures and icons

```weft
Row {
  spacing: 12
  align: center

  Svg {
    source: "images/logo.svg"     // vector: sharp at any size and screen scale
    width: 48
    height: 48
  }
  Image {
    source: "images/photo.jpg"    // PNG, JPEG, WebP; .svg is drawn as a vector too
    width: 120
    height: 80
    fit: cover
    radius: 8                      // round the thumbnail; radius ≥ half the side makes a circle
  }                                // per-corner radius.topLeft/… works here too
  Icon {
    name: "search"                // the icon list is on the Elements page
    size: 20                      // the color is the theme's text color or `color`
  }
}
```

`currentColor` in an SVG comes from `color`, so one-color SVG icons follow the theme. An unknown icon name is a build error with a hint. Without the `svg` feature (for small devices) only PNG remains. Text inside an SVG (`<text>`) needs the `svg-text` feature (+≈1 MB); icons and ordinary drawings do not.

## English, Russian and Uzbek

Code can be written in English (the default), in Russian, like 1C, or in Uzbek. It is one language: every keyword, element, property, handler, theme token and function has a name in each.

```weft
Окно Начало
  заголовок: "Счётчик"
  свойство целое счёт: 0

  Кнопка Начало
    текст: "Счёт: {счёт}"
    основной: истина
    приНажатии: счёт += 1
  Конец
Конец
```

A block opens with `{`, `Начало` (`начало`) or `Begin` and closes with `}`, `Конец` (`конец`) or `End`, so on a Russian keyboard you do not have to switch layouts for braces. Inside strings `{счёт}` still inserts a value.

The same in Uzbek (new Latin alphabet: `Ö Ğ Ş Ç`), with `Boşlaş … Tugaş` blocks:

```weft
Oyna Boşlaş
  sarlavha: "Hisoblagiç"
  xossa butun hisob: 0

  Tugma Boşlaş
    matn: "Hisob: {hisob}"
    asosiy: ha
    bosilganda: hisob += 1
  Tugaş
Tugaş
```

Blocks also open with `Boşlaş` and close with `Tugaş`. Uzbek handlers are suffix-based: `bosilganda` = `onClicked`, a custom `onReset` = `resetDa`, a change of `hisob` = `hisobÖzgarganda`.

So that code reads naturally, a few keywords have synonyms, kept as you write them: `true` = `ha` / `rost` / `töğri`, `false` = `yöq` / `yolğon` / `notöğri`, `if` = `agar` / `qaçon` (and in Russian `истина` / `да` / `верно`, `если` / `когда`). `weft fmt` keeps the synonym you chose; `weft fmt --lang uz` writes the canonical one.

- `weft fmt --lang uz` rewrites a file in Uzbek (`Boşlaş … Tugaş`), `--lang ru` in Russian, `--lang en` back to braces. Strings, comments and your own names do not change.
- `weft add card --lang ru` copies a Kit component in Russian; without the flag, in the language of `main.weft`.
- Errors in an Uzbek file are in Uzbek: «`Tugma` xossasi yöq `tekst` (balki, `matn`?)»; in a Russian file, in Russian.
- VS Code completes and shows names in the file's language, and both names on hover.
- Handlers of your own signals: `приСброс` = `onСброс`; a change of your own property: `приИзмененииСчёт`.
- The full word table is on the [English, Russian and Uzbek](words.html) page.

## Properties and bindings

```weft
Window {
  property int count: 0          // int, real, bool, string, color, list<T>
  property string name: "Ann"
  property real volume: 0.5

  Text {
    width: parent.width / 2      // binding: recomputed by itself
    text: "Hello, {name}!"       // insertion in a string; \{ is a plain brace
    color: #2563eb               // #rgb, #rrggbb, #rrggbbaa, Color.red, or "white"
  }
  Slider {
    value <=> volume             // two-way link
  }
}
```

A `color` is written `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` (the `#` needs no quotes), as a
name (`Color.red`, or `"white"` in a string), or with `rgb(…)` / `rgba(…)`. In a `Json { }` a
color is serialized as its `"#rrggbbaa"` string. Derive one from another with `lighten(c, amt)`,
`darken(c, amt)`, `alpha(c, a)` and `mix(c1, c2, t)` (amounts are 0..1) — handy for hover states
and themes.

`Text` takes `font.size`, `font.bold`, `font.italic`, `font.mono` (letters and digits of one width, JetBrains Mono; it has no bold), `font.letterSpacing` (extra space between
letters, px) and `font.lineHeight` (line height, px; 0 keeps the size-derived default), plus
`wrap: true`, `maxLines` (clamp to N lines with an ellipsis) and `textAlign`.

With `selectable: true` the reader selects the text with the mouse and copies it: a drag, a double
click for a word (a drag then goes on by words), a triple click for all of it, Ctrl/Cmd+A and
Ctrl/Cmd+C. Shift+click and Shift+arrows/Home/End change a selection that is there. Dragged past the
edge of a `ScrollView` or `ListView`, it scrolls the view, faster further away. Escape or a click
elsewhere ends the selection. A selection stays inside one `Text`, Tab does not stop at it, and a
card with `onClicked` around it is still clicked.

`Rectangle` rounds corners with `radius`; round each corner on its own with `radius.topLeft`,
`radius.topRight`, `radius.bottomLeft` and `radius.bottomRight` (a corner left unset inherits
`radius`) — for chat bubbles, segmented controls and cards. Its border is `border.width` +
`border.color`, or set each side on its own with `border.top`, `border.right`, `border.bottom`
and `border.left` (a side left unset inherits `border.width`) — for tables and underlined fields.

A binding is recomputed only when something it depends on changes. Assigning in a handler (`count = 5`) removes the binding, as in QML. A control that the user changes (a tick, a slider, typed text) keeps its binding: `checked: task.done` follows the data again at the next change of `task`.

## Signals and handlers

```weft
Window {
  id: root

  property string name
  property int count: 0
  signal saved(string who, int times)

  onCountChanged: root.saved(name, count)   // react to a property change

  Button {
    text: "Save"
    onClicked: root.saved(name, 1)
  }
  TextInput {
    onEdited(text): {
      if text.length > 3 {
        root.name = text
      }
    }
  }
}
```

`onReady` runs once, right after an element is built — a place to set up initial state. It works on any element and takes no parameters.

```weft
Window {
  property int count: 0
  onReady: count = 10             // runs once at startup
}
```

Operators: `+ - * / %`, `== != < > <= >=`, `&& || !`, `?:`, `.length`, `list[i]`. Functions: `min`, `max`, `abs`, `round`, `floor`, `ceil`, `sqrt`, `sin`, `cos`, `tan`, `pow`, `atan2`, `sign`, `clamp`, `lerp`, `upper`, `lower`, `trim`, `contains`, `startsWith`, `endsWith`, `indexOf`, `replace`, `repeat`, `substring`, `split`, `fixed`, `range`, `sum`, `avg`, `sorted`, `reversed`, `append`, `without`, `join`, `len`, `first`, `last`, `print`, `log`, `copyText`, `dbg`, `rgb`, `rgba`, `lighten`, `darken`, `alpha`, `mix`; in a `Canvas`'s `onDraw`: `line`, `polyline`, `rect`, `circle`, `fill`, `stroke`.

`contains(list, x)` and `indexOf(list, x)` also work on a list (membership and position), not only on strings. `append(list, x)` and `without(list, x)` return a new list with `x` added or removed — enough to keep a set in a property (such as the open folders of a `TreeView`) without mutating in place: `open = contains(open, id) ? without(open, id) : append(open, id)`.

## Debugging

Two element blocks help while you build. Both are uppercase, like any element, and neither shows in a finished app:

```weft
Column {
  Assert { count >= 0 }                 // dev-only check; warns when false
  Debug {                               // renders only in a debug / dev build
    Text { text: "count = {count}" }    // print lines, show variables, drop in components
  }
}
```

- `Debug { … }` renders its children only in the live preview and in a debug build; a release binary drops them entirely. Put `Text` or whole components inside to print lines and watch live values while you work.
- `Assert { cond }` / `Assert { cond, "msg" }` checks a condition in dev and warns when it is false (to the terminal on desktop, the browser console on web). It renders nothing.
- A `// TODO:` comment is surfaced as a build-time warning, so unfinished work stays visible. It is a plain comment — remove it and the note is gone.

## Conditions and loops

```weft
Column {
  if count > 10 {
    Text {
      text: "Big!"
    }
  } else {
    Text {
      text: "small"
    }
  }

  for name, index in names: Text {
    text: "{index}: {name}"
  }
}
```

`for` takes a list or a number (`for i in 5`). An `id` inside `if`/`for` is not visible outside.

When the body is a single element, `:` replaces the braces — `for item in items: Text { text: item }` and `if ok: Text { text: "yes" }`. Use `{ }` for two or more children.

A `for` may end with an `if` filter — only the items for which the condition holds are shown, and each kept item keeps its original index:

```weft
for t in todos if t.done: Text { text: t.title }
```

When an `if` holds exactly one child, a `:` drops the braces:

```weft
if description != "": Text {
  text: description
  color: theme.muted
}
```

`else` follows the same shape (`if a: A else: B`, `else if` too). The same `:` works for a
one-statement `if` in a handler: `onClicked: if count < 10: count += 1`.

## Choosing a value: switch

`switch` picks a value by matching one against a set of cases. It is an expression, so it
drops straight into a binding — shorter and clearer than a chain of `? :`:

```weft
color: switch(kind) {
  error:   "#fef2f2"
  warning: "#fffbeb"
  success: "#f0fdf4"
  else:    "#eff6ff"
}
```

- Same `key: value` shape as a `{ }` object; `weft fmt` lines the values up.
- A bare key is an enum case, or — for a `string` value — that text (`error` = `"error"`).
- `else:` is the default. No fall-through, no `break`: each case gives one value.
- One arm can match several keys: `0, 1, 2: "baby"`.
- For an `enum`, the cases are checked for **exhaustiveness** at build time — the compiler
  names any case you forgot, so an `else:` is optional once every case is covered.

```weft
label: switch(justify) {
  start:  "left"
  center: "middle"
  end:    "right"
  between, around: "spread"   // without this line the build stops and names what is missing
}
```

## Enums

An `enum` is a named set of variants — a clean way to hold a state that is one of a few known values:

```weft
enum Status { todo doing done }

Window {
  property Status state: doing          // the type is the enum's name

  Text {
    text: "{state}"
    color: switch(state) {
      Status.todo:  theme.muted
      Status.doing: theme.primary
      Status.done:  "#16a34a"
    }
  }
  Button { onClicked: state = Status.done }
}
```

- Variants are listed by name, separated by spaces, newlines or commas.
- A value is written `Status.done`; inside a `switch` over that enum the bare name (`done:`) also works.
- `switch` over an enum must cover every variant (or add `else:`) — the compiler names any you miss, so adding a variant surfaces every place that needs updating.

## Maps

A `map<V>` holds string keys with values of type `V`:

```weft
property map<int> scores: { ann: 10, bob: 7 }

property int annScore: scores["ann"]   // 10 — look up by key
property int howMany:  scores.length   // 2
```

- Written as `{ key: value, ... }`; the context's type decides it is a map (not JSON text).
- Read a value with `map[key]`; the key is a string and can be a variable: `scores[who]`.
- `.length` is the number of entries.

(The same `{ ... }` is a JSON string where a `string` is expected — see below.)

## Models

A `model` is a named record: a fixed set of typed fields.

```weft
model User {
  string name
  int age
  bool admin
}

Window {
  property User u: { name: "Ann", age: 30, admin: true }

  Text { text: "{u.name}, {u.age}" }
  Text { text: u.admin ? "admin" : "user" }
}
```

- Declare it at the top of a file: `model Name { type field ... }` (fields one per line).
- A value is written as an object literal; **every** field must be present, and each is type-checked. Unknown or duplicate fields are errors.
- Read a field with `u.field` — its type is the declared one, so `u.age` is an `int` and `u.name` a `string`. An unknown field is caught at compile time.
- A model may use an earlier `model` or `enum` as a field type.
- Fields are read-only; to change one, rebuild the model (`u = { ...new values... }`).

Models are visible across the whole project (imports included), the same as enums.

## JSON

Two functions move values to and from JSON text, so a model, map or list can be stored, sent over `http`, or read back typed:

```weft
model User { string name  int age  bool admin }

Window {
  property User src: { name: "Ann", age: 30, admin: true }
  property string json: toJson(src)          // {"name":"Ann","age":30,"admin":true}
  property User back: fromJson(json)          // parsed back into a User

  Text { text: "{back.name}, {back.age}" }
}
```

- `toJson(value)` serializes any value (model, map, list, number, bool, string) to a JSON string.
- `fromJson(text)` parses a JSON string into the type its context asks for — a `model`, `map`, or `list`. Used elsewhere it is an error, because the result would be untyped. An invalid string yields an empty value.

(An object literal where a plain `string` is expected — not a model/map context — is written out as JSON text directly: `property string j: { a: 1 }`.)

## HTTP

`Http` fetches data from a server. Give it a `url` (and optionally `method` and `body`); it starts the request on its own and reports back through outputs and signals, so the UI never blocks.

```weft
model Repo { string name  int stargazers_count }

Window {
  property Repo repo: { name: "—", stargazers_count: 0 }

  Http {
    id: api
    url: "https://api.github.com/repos/rust-lang/rust"
    onLoaded(body): repo = fromJson(body)   // typed straight into the model
    onFailed(err):  { }
  }

  Text { text: api.loading ? "loading…" : repo.name }
  Text { text: "★ {repo.stargazers_count}" }
}
```

Inputs: `url`, `method` (default `"GET"`), `body`, `headers`.
`headers` is a list of `"Key: value"` lines — use it for auth tokens or content type:

```weft
Http {
  url: "https://api.example.com/me"
  headers: ["Authorization: Bearer {token}", "Accept: application/json"]
}
```

Outputs you can bind: `loading` (bool, true while in flight), `status` (int HTTP code), `response` (the body text), `ok` (bool, true for 2xx).
Signals: `onLoaded(response)` fires on success, `onFailed(error)` on a network error. Pair `onLoaded` with `fromJson` to read the body into a `model`, `map`, or `list`. A JSON array parses into a `list<Model>` you render with `for` — see `examples/http_list.weft`.

The request re-runs whenever `url` changes, so bind `url` to state to drive it. Native builds fetch on a background thread; web builds use the browser's `fetch`.

In a Rust project `Http` and `WebSocket` need the `net` feature: `cargo add weft-ui --features net`. Without it they stay idle. `weft run` and `weft build --native` turn it on by themselves.

## WebSocket

`WebSocket` keeps a live two-way connection. Give it a `url` (`ws://` or `wss://`) to connect; assign a new value to `send` to send a text message; read `connected` and `message`.

```weft
Window {
  property string log
  property string draft

  WebSocket {
    id: sock
    url: "wss://echo.websocket.org"
    onOpened:        log = "connected"
    onMessage(text): log = "{log}\n← {text}"
    onClosed:        log = "{log}\ndisconnected"
    onError(e):      log = "{log}\nerror: {e}"
  }

  TextInput { text <=> draft; placeholder: "Message" }
  Button { text: "Send"; onClicked: sock.send = draft }
  Text { text: sock.connected ? "online" : "offline" }
  Text { text: log }
}
```

Inputs: `url`, `send` (assign to send; each changed value is sent). Outputs: `connected` (bool), `message` (the last received text). Signals: `onOpened()`, `onMessage(text)`, `onClosed()`, `onError(error)`. Native builds run the socket (tungstenite) on a background thread; web builds use the browser's `WebSocket`. See `examples/websocket_demo.weft`. To send the same text twice in a row, vary it (the send fires when `send` changes).

## Timer

`Timer` fires `onTick` every `interval` milliseconds while `running` is true — for clocks, polling, or stepping an animation.

```weft
Window {
  property int seconds: 0
  property bool running: true

  Timer {
    interval: 1000
    running: running
    onTick(n): seconds = n      // n is the tick count
  }

  Text { text: "{seconds}s" }
  Button { text: running ? "Pause" : "Resume"; onClicked: running = !running }
}
```

Inputs: `interval` (ms, default 1000), `running` (default true). Output: `ticks` (int, total fired). Signal: `onTick(count)`. Setting `running` to false pauses it; setting it true starts a fresh interval. Native drives it from the window loop; web uses `setInterval`.

## Persistence

Mark a property `@persist` to save its value and restore it the next time the app opens:

```weft
Window {
  @persist property int count: 0
  @persist property string name: "friend"

  Text { text: "opened {count} times" }
  Button { text: "+1"; onClicked: count += 1 }
}
```

The value is saved whenever it changes and loaded at startup (overriding the declared default when a saved value exists). Any type persists — numbers, strings, `bool`, a `model`, `map`, or `list` — because it round-trips through the same JSON as `toJson`/`fromJson`. Native builds keep a `.weft-state.json` file next to the app; web builds use the browser's `localStorage`. Each property is keyed by its name, so give `@persist` properties distinct names.

## Components

```weft
component Card: Rectangle {
  property string title

  radius: 8
  padding: 12

  Text {
    text: title
    font.bold: true
  }
}

Window {
  Card {
    title: "Hi"
    radius: 4                    // instance properties override the component
  }
}
```

Names inside a component are not visible outside. Large components move to their own files and folders, see [Multi-file projects](04-project.md).

### Slots (children)

A component can accept children. By default the children an instance writes are appended after the component's own content. To place them somewhere specific, put a `Slot {}` there, at any depth:

```weft
component Card: Column {
  Rectangle { height: 40; /* header */ }
  Slot {}                               // the instance's children go here
  Rectangle { height: 30; /* footer */ }
}

Card {
  Text { text: "between header and footer" }
}
```

A `Slot` cannot be inside `if` or `for`. Without one, children are appended at the end. In what an instance puts into a slot, `parent` is still the instance.

## Platform conditions

`platform` keeps only the branch that matches the build target; the others are dropped entirely at compile time (like `#[cfg]` in Rust), so code for other platforms never reaches the binary:

```weft
platform windows {
  Button { text: "Open in Explorer" }
} else platform android or ios {
  Button { text: "Share" }
} else platform desktop {
  Button { text: "Open folder" }
} else {
  Text { text: "—" }
}
```

Names: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; groups `desktop` (windows/linux/macos), `mobile` (android/ios), `client` (anything but server). The target comes from `weft build --target <name>` or `--web`; for `include_weft!` cross-builds it is taken from the Cargo target. A preview or `weft render` uses the host (desktop).

## Stores (shared state)

A `store` is a global reactive singleton: declare it once at the top level, then read and write its properties from anywhere as `Name.prop`. It removes the need to pass state down through component properties.

```weft
store Cart {
  property int items: 0
  property real price: 4.50
}

component Badge: Text {
  text: "{Cart.items} items — {fixed(Cart.items * Cart.price, 2)}"   // reads the store
}

Window {
  Badge {}
  Button { text: "Add"; onClicked: Cart.items += 1 }                 // writes the store
}
```

A store holds only `property` declarations. Every read is reactive, so any binding that reads a store property updates when it changes, no matter where the write happens. Stores work the same in the interpreter, in native builds and on the web.

## Previews

`@preview` decorations sit above a component and give named examples of it — you read the
examples first, like a spec. `weft run --component Alert` (and Weft Studio) shows them all at
once, each labelled; they are dev-only and never reach a release build.

```weft
@preview "Error"   { kind: "error",   title: "Something broke" }
@preview "Warning" { kind: "warning", title: "Careful" }
@preview "Success" { kind: "success", title: "Saved" }
component Alert: Rectangle {
  property string kind: "info"
  property string title: "Note"
  // …
}
```

- A bare `@preview { … }` (no name) is the single default example.
- `@preview each k in ["error", "warning", "success"] { title: "Alert" }` spreads one
  parameter over several values — one card per value.
- Many variants, or a clean component file, can live in a sibling `alert.preview.weft`, where
  each names its component: `@preview "Error" Alert { kind: "error" }`.

## Themes

The window's theme sets the look of every built-in element: `weft` (the default), `material`, `fluent`, `cupertino`, each also with `-dark`.

```weft
theme Brand: material {
  primary: "#0f766e"
  radius: 6
}

Window {
  theme: Brand             // a bare name; also material, fluent, cupertino, …
}
```

A theme is named directly — `theme: Brand`, `theme: material` — no quotes (a string such as
`"fluent-dark"` still works, and is the way to pick a `-dark` variant). Your own theme builds on
a built-in one (or on another of yours) and changes only the values it needs. A mistake in a theme name or value stops the build with a hint. Every theme with the element catalog is on the [Themes and catalog](themes.html) page; you can switch the theme at start: `weft run app.weft --theme cupertino-dark`.

Your components can use theme values: `theme.primary`, `theme.surface`, `theme.border`, `theme.muted`, `theme.text`, `theme.radius` and others. They are read while drawing, so the component recolors itself when the theme changes:

```weft
Rectangle {
  color: theme.surface
  border.width: 1
  border.color: theme.border
  radius: theme.radius
}
```

A typo is a build error: "unknown theme token `primry` (did you mean `primary`?)". Ready components built on these values are in [Components](kit.html); add one to a project with `weft add card`.

## Shaders

A WGSL shader is best kept in its own file, see [Shaders from a file](04-project.md#shaders-from-a-file). A short one can go right into `.weft` inside `"""..."""` (no insertions or escapes):

```weft
Shader {
  grow: 1
  p1: speed
  source: """
    fn shade(in: ShadeIn) -> vec4<f32> {
      return vec4<f32>(in.uv, 0.5 + 0.5 * sin(in.time * in.params.x), 1.0);
    }
  """
}
```

## Errors

Errors are shown at build time (`cargo build`), in `weft check`, in the `weft run` window and in VS Code, with file, line, column and a hint:

```
error: `Text` has no property `txt` (did you mean `text`?)
  --> ui/app.weft:6:5
  |
6 |     txt: "Hi"
  |     ^^^
```
