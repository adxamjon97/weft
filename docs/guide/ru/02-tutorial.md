# Шаг за шагом

Здесь одно небольшое приложение собирается от пустой папки до проверенной программы: калькулятор чаевых. Каждый шаг добавляет одну идею языка. Готовый проект лежит в `examples/tips`, его тесты запускаются при каждой проверке Weft, так что код работает так, как написан.

В руководстве две части. Первая — работа в самом языке: файлы, текстовый редактор и команда `weft`. Вторая — следующий шаг, работа в среде: [Weft Studio](07-studio.md), где те же файлы правятся визуально и вместе с ИИ-помощником.

## Часть первая: язык

### 1. Проект и окно

Проект — это папка с `main.weft`. Создайте её и запустите живой предпросмотр:

```sh
mkdir tips && cd tips
weft run main.weft
```

Файла `main.weft` ещё нет, и предпросмотр об этом говорит. Положите в файл окно и сохраните — предпросмотр обновится сам:

```weft
Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20
}
```

Элемент начинается с заглавной буквы, как предложение. Каждое свойство — на своей строке, отступ 2 пробела.

### 2. Состояние и привязки

Приложение помнит три числа. `property` — это часть состояния, а привязка (`{...}` внутри строки или любое выражение) пересчитывается сама, когда состояние меняется:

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

`value <=> bill` — двусторонняя связь: ползунок меняет `bill`, а изменение `bill` двигает ползунок.

### 3. Обработчики

Кнопки меняют состояние в `onClicked`. Добавьте эту строку в `Column`, под `Slider`:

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

### 4. Свой компонент

Строка суммы и строка чаевых одинаковые: подпись, ползунок и число. Повторяющаяся структура становится компонентом. Положите его в `components/amount_row.weft`. Файлы из `components/` находятся сами, без `import`:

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

Теперь `main.weft` использует его дважды:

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

Компонент отдельно: `weft run main.weft --component AmountRow`.

### 5. Готовый компонент из Kit

Результат лучше смотрится карточкой. Возьмите её из [Компонентов](kit.html):

```sh
weft add stat-card
```

Файл появится в `components/stat-card/`. Он ваш, его можно менять. Используйте его в окне:

```weft
StatCard {
  label: "Each pays"
  value: "{round(bill * (1 + percent / 100) / people)}"
  change: percent >= 15 ? "generous" : ""
}
```

### 6. Тема

Своя тема меняет только то, что нужно. Встроенные элементы и компоненты Kit следуют ей:

```weft
theme Brand: weft {
  primary: "#0f766e"
  radius: 10
}

Window {
  theme: "Brand"
}
```

Другие темы — без правки кода: `weft run main.weft --theme material-dark`.

### 7. Всё приложение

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

### 8. Тесты

Тест нажимает кнопки и проверяет, что на экране, без окна. Сохраните его как `tips.test.weft`:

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

### 9. По-русски или по-узбекски

То же приложение можно написать на другом языке. `weft fmt --lang ru .` переписывает файлы по-русски (`Окно Начало … Конец`), `--lang en` — обратно. Ваши имена и строки не меняются. См. [Язык](03-language.md#английский-русский-и-узбекский).

### 10. Программа

`weft render main.weft -o tips.png` рисует окно в картинку. `weft build --native main.weft -o tips` делает программу из этого файла и всего, что он использует: один маленький исполняемый файл (нужен установленный Rust; до первого релиза `WEFT_PATH` указывает, где папка Weft, см. [Начало](01-start.md#программа-на-rust)). Чтобы добавить свой код на Rust, подключите файлы к Rust-проекту (см. [Rust](08-rust.md)).

### 11. С ИИ-помощником

`weft mcp` даёт помощнику те же инструменты, что у вас: проверку, отрисовку, нажатия, тесты и компоненты Kit. Подключите один раз (`claude mcp add weft -- weft mcp`) и просите обычными словами: «добавь переключатель валюты и тест к нему». См. [Инструменты](05-tools.md#ai-ассистенты-mcp).

## Часть вторая: среда

Шаги 1–11 используют текстовый редактор и терминал. [Weft Studio](07-studio.md) — следующий шаг. Она открывает ту же папку: дерево проекта, как в Конфигураторе 1С, визуальный редактор, предпросмотр сразу во всех темах и языках и панель ИИ. Всё, что сделано там, записывается в те же файлы `.weft`, так что между Studio, VS Code и терминалом можно переходить в любой момент.
