# Step by step

This guide builds one small app from an empty folder to a tested program: a tip calculator. Every step adds one idea of the language. The finished project is in `examples/tips`, and its tests run with every check of Weft, so the code works as written.

The guide has two parts. Part one works in the language itself: files, a text editor and the `weft` command. Part two is the next step, working in the environment: [Weft Studio](07-studio.md), where the same files are edited visually and with an AI assistant.

## Part one: the language

### 1. A project and a window

A project is a folder with `main.weft`. Make one and start the live preview:

```sh
mkdir tips && cd tips
weft run main.weft
```

There is no `main.weft` yet, and the preview says so. Put a window into the file and save, and the preview updates by itself:

```weft
Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20
}
```

An element starts with a capital letter, like a sentence. Each property sits on its own line, indented by 2 spaces.

### 2. State and bindings

The app remembers three numbers. A `property` is a piece of state, and a binding (`{...}` inside a string, or any expression) is recomputed by itself when the state changes:

```weft
Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20

  property real bill: 40
  property real percent: 10
  property int people: 2

  Column {
    spacing: 14

    Slider {
      max: 500
      value <=> bill
    }
    Text {
      text: "Each pays {round(bill * (1 + percent / 100) / people)}"
    }
  }
}
```

`value <=> bill` is a two-way link: moving the slider changes `bill`, and changing `bill` moves the slider.

### 3. Handlers

Buttons change the state in `onClicked`. Add this row to the `Column`, below the `Slider`:

```weft
Row {
  spacing: 8
  align: center

  Text {
    text: "People: {people}"
    grow: 1
  }
  Button {
    text: "−"
    onClicked: people = people > 1 ? people - 1 : 1
  }
  Button {
    text: "+"
    primary: true
    onClicked: people += 1
  }
}
```

### 4. Your own component

The bill row and the tip row look the same: a label, a slider and a number. Repeated structure becomes a component. Put it in `components/amount_row.weft`. Files in `components/` are found by themselves, with no `import`:

```weft
component AmountRow: Row {
  property string label
  property real value
  property real max: 100

  spacing: 12
  align: center

  Text {
    text: label
    width: 90
  }
  Slider {
    grow: 1
    max: max
    value <=> value
  }
  Text {
    text: "{round(value)}"
    width: 40
  }
}
```

Now `main.weft` uses it twice:

```weft
AmountRow {
  label: "Bill"
  max: 500
  value <=> bill
}
AmountRow {
  label: "Tip, %"
  max: 30
  value <=> percent
}
```

Preview the component alone: `weft run main.weft --component AmountRow`.

### 5. A ready component from the Kit

The result looks better as a card. Take one from [Components](kit.html):

```sh
weft add stat-card
```

The file appears in `components/stat-card/`. It is yours, so you can change it. Use it in the window:

```weft
StatCard {
  label: "Each pays"
  value: "{round(bill * (1 + percent / 100) / people)}"
  change: percent >= 15 ? "generous" : ""
}
```

### 6. A theme

Your own theme changes only what it needs. Built-in elements and Kit components follow it:

```weft
theme Brand: weft {
  primary: "#0f766e"
  radius: 10
}

Window {
  theme: "Brand"
}
```

Try other themes without changing code: `weft run main.weft --theme material-dark`.

### 7. The whole app

```weft
theme Brand: weft {
  primary: "#0f766e"
  radius: 10
}

Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20
  theme: "Brand"

  property real bill: 40
  property real percent: 10
  property int people: 2

  Column {
    spacing: 14

    AmountRow {
      label: "Bill"
      max: 500
      value <=> bill
    }
    AmountRow {
      label: "Tip, %"
      max: 30
      value <=> percent
    }
    Row {
      spacing: 8
      align: center

      Text {
        text: "People: {people}"
        grow: 1
      }
      Button {
        text: "−"
        onClicked: people = people > 1 ? people - 1 : 1
      }
      Button {
        text: "+"
        primary: true
        onClicked: people += 1
      }
    }
    StatCard {
      label: "Each pays"
      value: "{round(bill * (1 + percent / 100) / people)}"
      change: percent >= 15 ? "generous" : ""
    }
  }
}
```

### 8. Tests

A test presses buttons and checks what is on screen, with no window. Save it as `tips.test.weft`:

```weft-test
test "two people split the bill" {
  mount "main.weft"
  expect visible "Each pays"
  expect visible "22"
  click "+"
  expect people == 3
  expect visible "15"
}

test "a big tip is marked" {
  mount "main.weft"
  set percent = 20
  expect visible "generous"
}
```

```sh
weft test
weft fmt . --check
```

```out
running 2 test(s) in ./tips.test.weft
test two people split the bill ... ok
test a big tip is marked ... ok

test result: ok. 2 passed; 0 failed
```

### 9. In Russian or Uzbek

The same app can be written in another language. `weft fmt --lang ru .` rewrites the files in Russian (`Окно Начало … Конец`), and `--lang en` rewrites them back. Your own names and strings stay as they are. See [Language](03-language.md#english-russian-and-uzbek).

### 10. A program

`weft render main.weft -o tips.png` draws the window into a picture. `weft build --native main.weft -o tips` makes a program of it and of everything it uses: one small executable (Rust has to be installed; until the first release `WEFT_PATH` says where the Weft folder is, see [Getting started](01-start.md#a-rust-program)). To add Rust code of your own, put the files into a Rust project (see [Rust](08-rust.md)).

### 11. With an AI assistant

`weft mcp` gives an assistant the same tools you have: check, render, press buttons, run tests and add Kit components. Connect it once (`claude mcp add weft -- weft mcp`), then ask in plain words: "add a currency switch and a test for it". See [Tools](05-tools.md#ai-assistants-mcp).

## Part two: the environment

Steps 1–11 use a text editor and a terminal. [Weft Studio](07-studio.md) is the next step. It opens the same folder: a project tree like the 1C Configurator, a visual editor, previews in every theme and language at once, and an AI panel. Everything done there is written back into the same `.weft` files, so you can switch between Studio, VS Code and the terminal at any moment.
