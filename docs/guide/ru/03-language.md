# Язык

## Файл

В файле один корневой элемент (обычно `Window`) и, по желанию, свои компоненты `component Name: Base { ... }`. Комментарии — `//` и `/* */`. Каждое свойство пишется с новой строки.

## Элементы

Встроенные элементы:

- раскладка: `Window`, `Rectangle`, `Row`, `Column`, `Grid`, `Spacer`, `Divider`, `ScrollView`, `ListView`, `TabView` + `Tab`, `Dialog`, `Navigator` + `Screen`;
- текст и ввод: `Text`, `TextInput`, `TextArea` (выделение текста мышью и клавиатурой — Shift+стрелки/Home/End, с Ctrl по словам, Shift+щелчок, Ctrl/Cmd+A, копирование/вырезание/вставка через Ctrl/Cmd+C/X/V; печать или Backspace заменяет выделение);
- текст программы: `CodeEditor` (номера строк, точки останова, волнистые подчёркивания, отмена; цвета даёт `weft::code::set_highlighter` из Rust; сочетания с Ctrl и функциональные клавиши, которые никто не взял, приходят в `Window.onShortcut(key)`);
- выбор: `Button`, `Checkbox`, `RadioButton`, `Switch`, `ComboBox`, `Slider`, `ProgressBar`;
- графика: `Image` (PNG, JPEG, WebP, SVG), `Svg`, `Icon`, `Canvas`, а с GPU — `Shader` и `Viewport3D`. Все свойства с типами и значениями по умолчанию — на странице [Элементы](elements.html).
- данные и время: `Http` (запрос к серверу), `WebSocket` (живое двустороннее соединение), `Timer` (периодический `onTick`);
- система: `FileDialog` (выбор файлов в окне самой системы).

Чтение `width`/`height` в выражении даёт реальный размер после раскладки (как в QML).

**Навигация с клавиатуры.** `Tab` / `Shift+Tab` перемещают фокус между интерактивными элементами (текстовые поля, `Button`, `Checkbox`, `Switch`, `RadioButton`, `ComboBox`) в порядке чтения, по кругу, пропуская выключенные и скрытые. На элементе, который не является текстовым полем, `Space` или `Enter` выполняют его действие (нажать кнопку, переключить флажок или свитч, выбрать радиокнопку, открыть список), а `Escape` снимает фокус. Клик мышью тоже ставит фокус. У каждого элемента есть read-only свойство `focused`, и элемент, сфокусированный с клавиатуры, рисует кольцо фокуса — а клик мышью нет, как CSS `:focus-visible`.

## Раскладка

Понятные слова поверх Flexbox и Grid:

- `Column` — сверху вниз, `Row` — слева направо, `Grid { columns: 3 }` — сетка;
- `Window` и `Rectangle` складывают детей сверху вниз, `align: center` у них центрирует по обеим осям;
- `align` (поперёк направления): `start`, `center`, `end`, `stretch`;
- `justify` (вдоль направления): `start`, `center`, `end`, `between`, `around`;
- `grow: 1` — занять свободное место, `spacing` — промежуток, `padding` и `margin` — отступы;
- `wrap: true` на `Row`/`Column` переносит детей на новую строку, когда им не хватает места (группы кнопок, облака тегов);
- `aspectRatio` фиксирует отношение ширины к высоте (например `1.777` для 16:9); задайте одну сторону — вторая вычислится;
- `clip: true` обрезает детей по границам элемента (скруглённым при наличии `radius`) — карточки с картинками, аватары.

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

## Списки, вкладки, выбор

```weft
Window {
  property list<string> people: ["Ann", "Bob", "Carol"]
  property string city

  TabView {
    grow: 1

    Tab {
      title: "People"

      ListView {
        grow: 1                    // длинный список прокручивается колёсиком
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
        text: "Dark"                 // кнопки одного родителя (или одного `group`) исключают друг друга
      }
      Switch {
        text: "Notifications"
      }
      ProgressBar {
        value: 0.4
      }
      TextArea {
        placeholder: "Notes"         // несколько строк: Enter — новая строка
      }
    }
  }
}
```

`ScrollView` — то же, что `Column`, но с прокруткой; `ListView` добавляет тонкие линии между элементами (`separators: false` — без них). Элемент с `grow` может и сжиматься, поэтому длинный список внутри прокручивается, а не раздвигает окно.

Для очень длинного `ListView` задайте `rowHeight`, чтобы включить виртуализацию: все строки такой высоты, а строятся и рисуются только видимые, поэтому список из тысяч строк остаётся быстрым. `rowHeight = 0` (по умолчанию) — строки сохраняют свою естественную высоту. Если в списке только один `for` с одним элементом, строка создаётся, когда впервые попадает в видимую область, и дальше сохраняется. Сразу создаются все строки, если в них есть `visible`, `exit`, `onReady`, обработчик `on...Changed`, свойство `@persist`, `Timer`, `Http`, `WebSocket` или `Dialog`, а также если у `for` есть фильтр `if`.

## Диалоги

`Dialog` — модальный слой поверх окна. Пока `open` истинно, он затемняет окно подложкой и центрирует своё содержимое над всем; клики по подложке поглощаются, поэтому ничего под ней не срабатывает. Когда `open` ложно — не рисуется и не занимает места.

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

- Карточку диалога (`Rectangle`/`Column`) кладут внутрь `Dialog`; она центрируется автоматически.
- Закрывают кнопкой, которая ставит `open: false`. `scrim` задаёт цвет подложки.

## Выбор файлов

`FileDialog` открывает системное окно выбора файлов. Сам он ничего не рисует: чтобы показать окно, задайте `open`.

```weft
Window {
  property string chosen

  FileDialog {
    id: picker
    title: "Выберите картинки"
    extensions: ["png", "jpg"]
    multiple: true
    onAccepted(path): chosen = path      // все сразу: picker.paths
  }

  Button { text: "Открыть…"; onClicked: picker.open = true }
  Text { text: chosen }
}
```

- `mode`: `"open"` (по умолчанию), `"save"` или `"folder"`. `fileName` предлагает имя при сохранении, `directory` — папка, с которой начать, `extensions` пишутся без точки.
- После выбора меняются `path` и `paths` и вызывается `onAccepted(path)`, при отмене — `onCancelled`. В обоих случаях `open` снова становится ложным. Программа тем временем продолжает работать.
- Weft отдаёт пути; читает и пишет файлы ваш код на Rust.
- В Linux окно показывает портал рабочего стола (`xdg-desktop-portal`), а без него — `zenity`. Если нет ни того ни другого, вызывается `onCancelled`. На телефонах и в живом вебе элемент ничего не делает; о программе в браузере см. [Цели сборки](06-web.md#программа-в-браузере).
- В тестах на Rust вместо системы отвечает `weft::dialogs::answer_with(|request| vec!["/a.png".into()])`, после чего нужен `weft::dialogs::pump(app.root())`.
- Код этого окна, около 95 КБ, попадает только в программы, где есть такой элемент.

## Буфер обмена

Поля ввода и `CodeEditor` копируют, вырезают и вставляют через системный буфер обмена, поэтому текст переходит в другие программы и обратно. В однострочном поле переводы строк во вставленном тексте становятся пробелами. Ctrl+Z отменяет правку, Ctrl+Shift+Z или Ctrl+Y возвращает её (на macOS — Cmd); набранное слово — один шаг. Двойной щелчок выделяет слово, и протяжка после него идёт по словам; тройной — весь `TextInput` или абзац в `TextArea`. Если протянуть выделение за край поля, текст прокручивается сам: чем дальше мышь, тем быстрее; `TextArea` прокручивается и колесом. Home и End ведут к краям строки, с Ctrl/Cmd — к краям текста. Если программа сама записала в поле другой текст, история начинается заново. `copyText(text)` копирует из любого обработчика; в Rust есть `weft::clipboard::set` и `weft::clipboard::get`.

```weft
Button { text: "Скопировать путь"; onClicked: copyText(chosen) }
```

В тестах и в `weft render`, где окна нет, буфер остаётся внутри программы.

## Навигация

`Navigator` показывает по одному `Screen`. Он рисует экран, чьё `name` совпадает с `route` (и первый экран, если совпадения нет). Чтобы перейти, меняют `route`.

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

- Текущий маршрут держат в свойстве `string` и присваивают его, чтобы переключать экраны.
- Для кнопки «назад» храните предыдущий маршрут в другом свойстве и восстанавливайте его.

## Тени

У `Rectangle` может быть две тени, `shadow` и `shadow2`, у каждой `color`, `blur`, `x` и `y`. `shadow.inset: true` поворачивает обе внутрь, и элемент выглядит вдавленным. Свет с одной стороны и тень с другой дают мягкий рельеф:

```weft
Rectangle {
  width: 120; height: 60; radius: 14
  color: "#e3e7f1"
  shadow.inset: sunk    // выпуклый или вдавленный, меняется щелчком
  shadow.color: "#b4bed2"; shadow.blur: 10; shadow.x: 4; shadow.y: 4
  shadow2.color: "#ffffff"; shadow2.blur: 8; shadow2.x: -3; shadow2.y: -3
  property bool sunk: false
  onClicked: sunk = !sunk
}
```

- `blur` (до 200) — то же, что в CSS `box-shadow`. Тень рисуется только вокруг элемента или только внутри, но не под ним: сквозь прозрачный элемент её не видно.
- Тень слишком бледная, чтобы быть единственной границей кнопки или поля: добавьте `border` или свой цвет. Окно целиком: `examples/neumorphism_demo.weft`.
- Готовые части для такого вида: `weft add soft-card soft-button soft-field soft-stat`. Оба цвета они берут из темы: `theme.shadowLight` и `theme.shadowDark` получаются из её фона, или задайте их в своей `theme`.
- `flat: true` у `Button` и `TextInput` убирает их фон и рамку: видно то, что под ними.

## Анимация

`animate <свойство>: <мс>` плавно переводит визуальное свойство к новому значению за указанное число миллисекунд. Как только значение свойства меняется, элемент переходит к нему плавно, а не скачком.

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

- Анимируются (не влияют на раскладку): `opacity`, `color`, `background`, `border.color`, `border.width`, `gradient.from`, `gradient.to`, `shadow.color`, `shadow2.color`, `radius`.
- Длительность — константа в миллисекундах. В вебе превращается в CSS-переход; статический веб-экспорт показывает конечное значение.
- После длительности на той же строке можно указать кривую сглаживания: `linear` (по умолчанию), `easeIn`, `easeOut`, `easeInOut`. Она задаёт, как значение ускоряется. В вебе транслируется в соответствующую CSS-кривую.

### Enter / exit переходы

`enter: <вид> <ms>` анимирует появление элемента; `exit: <вид> <ms>` — его удаление из динамического слота `if`/`for`. Вид — `fade`, `slide` (затухание плюс короткий вертикальный сдвиг) или `scale` (затухание плюс рост из чуть меньшего). Оба принимают тот же необязательный easing, что и `animate`.

```weft
for item in items: Card {
  enter: fade 250 easeOut
  exit: fade 250 easeIn
}
```

- При уходе нативный рендерер удерживает элемент в дереве (он всё ещё раскладывается и рисуется), пока не закончится затухание, затем отбрасывает его. Возврат до конца затухания отменяет уход.
- `weft render --time <ms>` замораживает часы на указанной миллисекунде, чтобы снять кадр в середине `enter`; обычный `render` показывает устоявшееся (полностью проявленное) состояние.
- `animations: false` у `Window` выключает всё это: `animate`, `enter` и `exit` сразу показывают итог. Свойство можно привязать к настройке программы. Веб-страница делает так сама, если система читателя просит меньше движения.
- В вебе (`--web`) `enter` — это CSS-анимация при загрузке страницы (fade, slide или scale). Живой веб (`--live`) показывает и `enter`, и `exit`; тем, кто просил систему уменьшить движение, — ни то, ни другое.

### Всплывающие подсказки

У любого элемента есть `tooltip`: короткий текст, который появляется рядом с указателем, когда тот полсекунды стоит на элементе. Нажатие, клавиша или колесо его убирают.

```weft
Button {
  text: "Отправить"
  tooltip: "Ctrl+Enter"
}
```

Показывается подсказка самого внутреннего элемента, `\n` начинает новую строку, пустая строка значит «подсказки нет». В вебе это обычный `title` браузера.

### Программы экранного доступа

Программа для незрячих называет элемент его текстом; где текста нет — по `tooltip`, поле ещё и по `placeholder`. `accessibleName` главнее всего этого: дайте его кнопкам с одной иконкой, ползункам, картинкам и графикам, а также там, где один текст мало что говорит.

```weft
Slider {
  accessibleName: "Громкость"
}
```

Оно есть у элементов, которыми пользуются или на которые смотрят: у кнопок, полей, переключателей, `Image`, `Icon`, `Canvas`, `Rectangle`, `ListView` и других, но не у `Text`, `Row` и `Column`. На экране его не видно, поэтому не забудьте его перевести. Пустая строка значит «своего имени нет».

Страницы знают эти имена сами. Программа в окне сообщает их системе (UI Automation, NSAccessibility, AT-SPI), если собрана с фичей `accessibility`: `weft-ui = { version = "0.2", features = ["accessibility"] }`. По умолчанию фича выключена, потому что увеличивает программу: примерно на 1,5 МБ в Linux и на 230 КБ в Windows. Работать она начинает, только когда о ней спросит программа экранного доступа. О строках списка, которых не видно, не сообщается, пока список не прокрутят.

## Картинки и иконки

```weft
Row {
  spacing: 12
  align: center

  Svg {
    source: "images/logo.svg"     // вектор: чёткий при любом размере и масштабе экрана
    width: 48
    height: 48
  }
  Image {
    source: "images/photo.jpg"    // PNG, JPEG, WebP; .svg тоже рисуется как вектор
    width: 120
    height: 80
    fit: cover
    radius: 8                      // скругление; radius ≥ половины стороны даёт круг
  }                                // radius.topLeft/… по углам тоже работает
  Icon {
    name: "search"                // список иконок — на странице «Элементы»
    size: 20                      // цвет — цвет текста темы или `color`
  }
}
```

`currentColor` в SVG берётся из `color`, поэтому одноцветные SVG-иконки сами перекрашиваются под тему. Неизвестное имя иконки — ошибка сборки с подсказкой. Без функции `svg` (для маленьких устройств) остаётся только PNG. Текст внутри SVG (`<text>`) рисуется с функцией `svg-text` (+≈1 МБ); иконкам и обычным рисункам она не нужна.

## Английский, русский и узбекский

Код можно писать по-английски (по умолчанию), по-русски, как в 1С, или по-узбекски. Это один язык: у каждого ключевого слова, элемента, свойства, обработчика, значения темы и функции есть имя на каждом из них.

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

Блок можно открыть `{`, `Начало` (`начало`) или `Begin` и закрыть `}`, `Конец` (`конец`) или `End` — на русской раскладке не нужно переключаться ради скобок. Внутри строк `{счёт}` — это по-прежнему вставка значения.

То же по-узбекски (новый латинский алфавит: `Ö Ğ Ş Ç`), блоки `Boşlaş … Tugaş`:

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

Блоки также открываются `Boşlaş` и закрываются `Tugaş`. Узбекские обработчики — с суффиксом: `bosilganda` = `onClicked`, свой `onReset` = `resetDa`, изменение `hisob` = `hisobÖzgarganda`.

Чтобы код читался естественно, у нескольких слов есть синонимы, и они сохраняются как написаны: `true` = `ha` / `rost` / `töğri`, `false` = `yöq` / `yolğon` / `notöğri`, `if` = `agar` / `qaçon` (и по-русски `истина` / `да` / `верно`, `если` / `когда`). `weft fmt` сохраняет выбранный синоним; `weft fmt --lang uz` пишет канонический.

- `weft fmt --lang uz` переводит файл на узбекский (`Boşlaş … Tugaş`), `--lang ru` — на русский, `--lang en` — обратно к скобкам. Строки, комментарии и ваши имена не меняются.
- `weft add card --lang ru` кладёт компонент Kit по-русски; без флага — на языке `main.weft`.
- Ошибки в узбекском файле — по-узбекски: «`Tugma` xossasi yöq `tekst` (balki, `matn`?)»; в русском — по-русски.
- VS Code подсказывает и показывает имена на языке файла, при наведении — оба имени.
- Обработчики своих сигналов: `приСброс` = `onСброс`, изменение своего свойства: `приИзмененииСчёт`.
- Полная таблица слов — на странице [English, русский и özbek](words.html).

## Свойства и привязки

```weft
Window {
  property int count: 0          // int, real, bool, string, color, list<T>
  property string name: "Ann"
  property real volume: 0.5

  Text {
    width: parent.width / 2      // привязка: пересчитывается сама
    text: "Hello, {name}!"       // подстановка в строке; \{ — обычная скобка
    color: #2563eb               // #rgb, #rrggbb, #rrggbbaa, Color.red или "white"
  }
  Slider {
    value <=> volume             // двусторонняя связь
  }
}
```

`color` пишется как `#rgb`, `#rgba`, `#rrggbb` или `#rrggbbaa` (`#` без кавычек), именем
(`Color.red` или `"white"` в строке) либо через `rgb(…)` / `rgba(…)`. В `Json { }` цвет
сериализуется как строка `"#rrggbbaa"`. Один цвет из другого дают `lighten(c, amt)`,
`darken(c, amt)`, `alpha(c, a)` и `mix(c1, c2, t)` (числа от 0 до 1): удобно для наведения и тем.

`Text` принимает `font.size`, `font.bold`, `font.italic`, `font.mono` (буквы и цифры одной ширины, JetBrains Mono; жирного у него нет), `font.letterSpacing` (межбуквенный интервал, px) и `font.lineHeight` (высота строки, px; 0 — значение по размеру), а также `wrap: true`, `maxLines` (обрезка до N строк с многоточием) и `textAlign`.

С `selectable: true` текст можно выделить мышью и скопировать: протяжка, двойной щелчок — слово (протяжка после него идёт по словам), тройной — весь текст, Ctrl/Cmd+A и Ctrl/Cmd+C. Shift+щелчок и Shift+стрелки/Home/End меняют уже сделанное выделение. Если протянуть его за край `ScrollView` или `ListView`, содержимое прокручивается само: чем дальше мышь, тем быстрее. Escape или щелчок в другом месте снимает выделение. Выделение не выходит за один `Text`, Tab на нём не останавливается, а карточка с `onClicked` вокруг него по-прежнему нажимается.

`Rectangle` скругляет углы через `radius`; каждый угол можно задать отдельно — `radius.topLeft`, `radius.topRight`, `radius.bottomLeft`, `radius.bottomRight` (незаданный угол наследует `radius`) — для чат-пузырей, сегментов и карточек. Граница — `border.width` + `border.color`, либо по сторонам: `border.top`, `border.right`, `border.bottom`, `border.left` (незаданная сторона наследует `border.width`) — для таблиц и подчёркнутых полей.

Привязка пересчитывается только тогда, когда меняется то, от чего она зависит. Присваивание в обработчике (`count = 5`) снимает привязку, как в QML. Элемент, который изменил пользователь (флажок, ползунок, введённый текст), привязку сохраняет: `checked: task.done` снова следует за данными при следующем изменении `task`.

## Сигналы и обработчики

```weft
Window {
  id: root

  property string name
  property int count: 0
  signal saved(string who, int times)

  onCountChanged: root.saved(name, count)   // реакция на изменение свойства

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

`onReady` выполняется один раз, сразу после построения элемента — место для начальной настройки. Работает на любом элементе и не принимает параметров.

```weft
Window {
  property int count: 0
  onReady: count = 10             // выполняется один раз при запуске
}
```

Операторы: `+ - * / %`, `== != < > <= >=`, `&& || !`, `?:`, `.length`, `list[i]`. Функции: `min`, `max`, `abs`, `round`, `floor`, `ceil`, `sqrt`, `sin`, `cos`, `tan`, `pow`, `atan2`, `sign`, `clamp`, `lerp`, `upper`, `lower`, `trim`, `contains`, `startsWith`, `endsWith`, `indexOf`, `replace`, `repeat`, `substring`, `split`, `fixed`, `range`, `sum`, `avg`, `sorted`, `reversed`, `append`, `without`, `join`, `len`, `first`, `last`, `print`, `log`, `copyText`, `dbg`, `rgb`, `rgba`, `lighten`, `darken`, `alpha`, `mix`; в `onDraw` у `Canvas`: `line`, `polyline`, `rect`, `circle`, `fill`, `stroke`.

`contains(list, x)` и `indexOf(list, x)` работают и со списком (принадлежность и позиция), не только со строкой. `append(list, x)` и `without(list, x)` возвращают новый список с добавленным/удалённым элементом — этого хватает, чтобы вести множество (например, открытые папки `TreeView`) без мутаций на месте: `open = contains(open, id) ? without(open, id) : append(open, id)`.

## Отладка

Два блока-элемента помогают во время разработки. Оба пишутся с заглавной буквы, как любой элемент, и ни один не виден в готовом приложении:

```weft
Column {
  Assert { count >= 0 }                 // проверка только в dev; ругается, если ложно
  Debug {                               // рисуется только в debug / dev сборке
    Text { text: "count = {count}" }    // печать строк, показ переменных, вставка компонентов
  }
}
```

- `Debug { … }` рисует своих детей только в живом превью и в debug-сборке; релизный бинарь выбрасывает их полностью. Кладите внутрь `Text` или целые компоненты, чтобы печатать строки и следить за живыми значениями во время работы.
- `Assert { cond }` / `Assert { cond, "msg" }` проверяет условие в dev и ругается, когда оно ложно (в терминал на десктопе, в консоль браузера на вебе). Ничего не рисует.
- Комментарий `// TODO:` показывается как предупреждение во время сборки, чтобы незаконченное оставалось на виду. Это обычный комментарий — уберите его, и заметка исчезнет.

## Условия и циклы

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

`for` принимает список или число (`for i in 5`). `id` внутри `if`/`for` не видно снаружи.

Когда тело — один элемент, `:` заменяет фигурные скобки: `for item in items: Text { text: item }` и `if ok: Text { text: "да" }`. Для двух и более детей используйте `{ }`.

У `for` может быть фильтр `if` — показываются только элементы, для которых условие истинно, и каждый оставшийся элемент сохраняет свой исходный индекс:

```weft
for t in todos if t.done: Text { text: t.title }
```

Когда в `if` ровно один потомок, `:` убирает фигурные скобки:

```weft
if description != "": Text {
  text: description
  color: theme.muted
}
```

`else` следует той же форме (`if a: A else: B`, и `else if`). Тот же `:` работает для
`if` с одним оператором в обработчике: `onClicked: if count < 10: count += 1`.

## Выбор значения: switch

`switch` выбирает значение, сопоставляя одно с набором случаев. Это выражение, поэтому
его можно подставить прямо в привязку — короче и яснее цепочки `? :`:

```weft
color: switch(kind) {
  error:   "#fef2f2"
  warning: "#fffbeb"
  success: "#f0fdf4"
  else:    "#eff6ff"
}
```

- Та же форма `ключ: значение`, что и у объекта `{ }`; `weft fmt` выравнивает значения.
- Голый ключ — это случай перечисления или — для значения `string` — этот текст
  (`error` = `"error"`).
- `else:` — значение по умолчанию. Без «проваливания» и `break`: каждый случай даёт одно значение.
- Одна ветвь может сопоставлять несколько ключей: `0, 1, 2: "baby"`.
- Для `enum` случаи проверяются на **полноту** при сборке — компилятор назовёт забытый
  случай, так что `else:` не обязателен, когда покрыты все случаи.

```weft
label: switch(justify) {
  start:  "left"
  center: "middle"
  end:    "right"
  between, around: "spread"   // без этой строки сборка остановится и назовёт, чего не хватает
}
```

## Перечисления (enum)

`enum` — именованный набор вариантов, удобный способ хранить состояние, которое равно одному из немногих известных значений:

```weft
enum Status { todo doing done }

Window {
  property Status state: doing          // тип — имя перечисления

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

- Варианты перечисляются по имени через пробел, перенос строки или запятую.
- Значение пишется как `Status.done`; внутри `switch` по этому перечислению работает и короткое имя (`done:`).
- `switch` по перечислению должен покрыть все варианты (или добавить `else:`) — компилятор назовёт пропущенные.

## Словари (map)

`map<V>` хранит строковые ключи со значениями типа `V`:

```weft
property map<int> scores: { ann: 10, bob: 7 }

property int annScore: scores["ann"]   // 10 — поиск по ключу
property int howMany:  scores.length   // 2
```

- Записывается как `{ ключ: значение, ... }`; тип из контекста решает, что это словарь (а не JSON-текст).
- Значение читается через `map[key]`; ключ — строка и может быть переменной: `scores[who]`.
- `.length` — число записей.

(Те же `{ ... }` дают строку JSON там, где ожидается `string` — см. ниже.)

## Модели (model)

`model` — именованная запись: фиксированный набор типизированных полей.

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

- Объявляется вверху файла: `model Name { тип поле ... }` (по одному полю на строку).
- Значение пишется объектным литералом; должны присутствовать **все** поля, каждое проверяется по типу. Неизвестные и повторяющиеся поля — ошибки.
- Поле читается через `u.field`, его тип — объявленный (`u.age` — `int`, `u.name` — `string`). Неизвестное поле ловится при компиляции.
- Полем модели может быть ранее объявленная `model` или `enum`.
- Поля только для чтения; чтобы изменить одно, пересоберите модель (`u = { ...новые значения... }`).

Модели видны по всему проекту (включая импорты), как и перечисления.

## JSON

Две функции переводят значения в JSON-текст и обратно, чтобы модель, словарь или список можно было сохранить, отправить через `http` или прочитать обратно типизированно:

```weft
model User { string name  int age  bool admin }

Window {
  property User src: { name: "Ann", age: 30, admin: true }
  property string json: toJson(src)          // {"name":"Ann","age":30,"admin":true}
  property User back: fromJson(json)          // разобрано обратно в User

  Text { text: "{back.name}, {back.age}" }
}
```

- `toJson(значение)` сериализует любое значение (модель, словарь, список, число, bool, строку) в JSON-строку.
- `fromJson(текст)` разбирает JSON-строку в тип, который требует контекст — `model`, `map` или `list`. В другом месте это ошибка, иначе результат был бы без типа. Некорректная строка даёт пустое значение.

(Объектный литерал там, где ожидается обычная `string` — не модель/словарь — выводится как JSON-текст напрямую: `property string j: { a: 1 }`.)

## HTTP

`Http` загружает данные с сервера. Задайте `url` (и при необходимости `method` и `body`); запрос стартует сам, а результат приходит через выходы и сигналы, так что интерфейс не блокируется.

```weft
model Repo { string name  int stargazers_count }

Window {
  property Repo repo: { name: "—", stargazers_count: 0 }

  Http {
    id: api
    url: "https://api.github.com/repos/rust-lang/rust"
    onLoaded(body): repo = fromJson(body)   // сразу в модель
    onFailed(err):  { }
  }

  Text { text: api.loading ? "загрузка…" : repo.name }
  Text { text: "★ {repo.stargazers_count}" }
}
```

Входы: `url`, `method` (по умолчанию `"GET"`), `body`, `headers`.
`headers` — список строк вида `"Ключ: значение"`; для токенов авторизации или типа содержимого:

```weft
Http {
  url: "https://api.example.com/me"
  headers: ["Authorization: Bearer {token}", "Accept: application/json"]
}
```

Выходы для привязки: `loading` (bool, истина пока идёт запрос), `status` (int код HTTP), `response` (текст ответа), `ok` (bool, истина для 2xx).
Сигналы: `onLoaded(response)` при успехе, `onFailed(error)` при сетевой ошибке. Соедините `onLoaded` с `fromJson`, чтобы прочитать ответ в `model`, `map` или `list`. JSON-массив разбирается в `list<Model>` и рисуется через `for` — см. `examples/http_list.weft`.

Запрос повторяется при изменении `url`, поэтому привяжите `url` к состоянию. Нативная сборка загружает в фоновом потоке, веб — через браузерный `fetch`.

В Rust-проекте для `Http` и `WebSocket` нужна фича `net`: `cargo add weft-ui --features net`. Без неё они ничего не делают. `weft run` и `weft build --native` включают её сами.

## WebSocket

`WebSocket` держит живое двустороннее соединение. Задайте `url` (`ws://` или `wss://`) для подключения; присвойте новое значение `send`, чтобы отправить текстовое сообщение; читайте `connected` и `message`.

```weft
Window {
  property string log
  property string draft

  WebSocket {
    id: sock
    url: "wss://echo.websocket.org"
    onOpened:        log = "подключено"
    onMessage(text): log = "{log}\n← {text}"
    onClosed:        log = "{log}\nотключено"
    onError(e):      log = "{log}\nошибка: {e}"
  }

  TextInput { text <=> draft; placeholder: "Сообщение" }
  Button { text: "Отправить"; onClicked: sock.send = draft }
  Text { text: sock.connected ? "онлайн" : "офлайн" }
  Text { text: log }
}
```

Входы: `url`, `send` (присвоение отправляет; шлётся каждое изменённое значение). Выходы: `connected` (bool), `message` (последний принятый текст). Сигналы: `onOpened()`, `onMessage(text)`, `onClosed()`, `onError(error)`. Нативная сборка ведёт сокет (tungstenite) в фоновом потоке, веб — через браузерный `WebSocket`. Пример `examples/websocket_demo.weft`. Чтобы отправить один и тот же текст дважды подряд, измените его (отправка срабатывает при изменении `send`).

## Timer

`Timer` вызывает `onTick` каждые `interval` миллисекунд, пока `running` истинно — для часов, опроса или шагов анимации.

```weft
Window {
  property int seconds: 0
  property bool running: true

  Timer {
    interval: 1000
    running: running
    onTick(n): seconds = n      // n — число тиков
  }

  Text { text: "{seconds}s" }
  Button { text: running ? "Pause" : "Resume"; onClicked: running = !running }
}
```

Входы: `interval` (мс, по умолчанию 1000), `running` (по умолчанию true). Выход: `ticks` (int, всего тиков). Сигнал: `onTick(count)`. `running` в false ставит на паузу; true запускает новый интервал. Нативно управляется из оконного цикла, в вебе — через `setInterval`.

## Сохранение (persistence)

Пометьте свойство `@persist`, чтобы его значение сохранялось и восстанавливалось при следующем открытии приложения:

```weft
Window {
  @persist property int count: 0
  @persist property string name: "friend"

  Text { text: "открыто {count} раз" }
  Button { text: "+1"; onClicked: count += 1 }
}
```

Значение сохраняется при каждом изменении и загружается при запуске (перекрывая значение по умолчанию, если сохранённое есть). Сохраняется любой тип — число, строка, `bool`, `model`, `map` или `list` — так как проходит через тот же JSON, что `toJson`/`fromJson`. Нативная сборка держит файл `.weft-state.json` рядом с приложением, веб — использует `localStorage` браузера. Каждое свойство ключуется по имени, поэтому давайте `@persist`-свойствам разные имена.

## Компоненты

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
    radius: 4                    // свойства экземпляра перекрывают компонент
  }
}
```

Имена внутри компонента снаружи не видны. Большие компоненты выносятся в свои файлы и папки — см. [Проект из нескольких файлов](04-project.md).

### Место для вложенных элементов (`Slot`)

Элементы, которые пишут внутри экземпляра компонента, по умолчанию встают после его собственных. Чтобы они оказались в другом месте, поставьте там `Slot {}`, на любой глубине:

```weft
component Card: Column {
  Rectangle { height: 40; /* шапка */ }
  Slot {}                               // сюда встанет содержимое экземпляра
  Rectangle { height: 30; /* подвал */ }
}

Card {
  Text { text: "между шапкой и подвалом" }
}
```

`Slot` нельзя поставить внутрь `if` или `for`. Для того, что попало в `Slot`, `parent` по-прежнему сам экземпляр.

## Условия по платформе

`platform` оставляет только ветку той платформы, для которой идёт сборка; остальные отбрасываются при компиляции (как `#[cfg]` в Rust), и код для других платформ в программу не попадает:

```weft
platform windows {
  Button { text: "Открыть в Проводнике" }
} else platform android or ios {
  Button { text: "Поделиться" }
} else platform desktop {
  Button { text: "Открыть папку" }
} else {
  Text { text: "—" }
}
```

Имена: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; группы `desktop` (windows/linux/macos), `mobile` (android/ios), `client` (всё, кроме сервера). Платформу задаёт `weft build --target <name>` или `--web`; в `include_weft!` она берётся из цели Cargo. Предпросмотр и `weft render` используют этот компьютер (desktop).

## Хранилища (общее состояние)

`store` — одно на всю программу хранилище состояния: объявите его один раз на верхнем уровне, а потом читайте и меняйте его свойства откуда угодно как `Name.prop`. Не нужно передавать состояние вниз через свойства компонентов.

```weft
store Cart {
  property int items: 0
  property real price: 4.50
}

component Badge: Text {
  text: "{Cart.items} шт. — {fixed(Cart.items * Cart.price, 2)}"   // читает хранилище
}

Window {
  Badge {}
  Button { text: "Добавить"; onClicked: Cart.items += 1 }            // меняет хранилище
}
```

В хранилище бывают только объявления `property`. Любая привязка, которая читает его свойство, обновляется при изменении, где бы оно ни произошло. Хранилища одинаково работают в интерпретаторе, в нативной сборке и в вебе.

## Превью

Декорации `@preview` стоят над компонентом и дают его именованные примеры — сначала читаются
примеры, как спецификация. `weft run --component Alert` (и Weft Studio) показывает их все сразу,
каждый с подписью; они только для разработки и не попадают в релизную сборку.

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

- Голый `@preview { … }` (без имени) — единственный пример по умолчанию.
- `@preview each k in ["error", "warning", "success"] { title: "Alert" }` разворачивает один
  параметр по нескольким значениям — по карточке на значение.
- Много вариантов или чистый файл компонента можно держать в соседнем `alert.preview.weft`, где
  каждый называет свой компонент: `@preview "Error" Alert { kind: "error" }`.

## Темы

Вид всех встроенных элементов задаёт тема окна: `weft` (по умолчанию), `material`, `fluent`, `cupertino`, и каждая — с `-dark`.

```weft
theme Brand: material {
  primary: "#0f766e"
  radius: 6
}

Window {
  theme: Brand             // голое имя; также material, fluent, cupertino, …
}
```

Тема называется напрямую — `theme: Brand`, `theme: material` — без кавычек (строка вроде
`"fluent-dark"` тоже работает и нужна для выбора варианта `-dark`). Своя тема строится на
встроенной (или на другой своей) и меняет только нужные значения. Ошибка в имени темы или значения останавливает сборку с подсказкой. Все темы с каталогом элементов — на странице [Темы и каталог](themes.html); при запуске тему можно сменить: `weft run app.weft --theme cupertino-dark`.

Значения темы можно брать в своих компонентах — `theme.primary`, `theme.surface`, `theme.border`, `theme.muted`, `theme.text`, `theme.radius` и другие. Они берутся при рисовании, поэтому компонент сам перекрашивается при смене темы:

```weft
Rectangle {
  color: theme.surface
  border.width: 1
  border.color: theme.border
  radius: theme.radius
}
```

Опечатка — ошибка сборки: «unknown theme token `primry` (did you mean `primary`?)». Готовые компоненты на этих значениях — в разделе [Компоненты](kit.html), добавить в проект: `weft add card`.

## Шейдеры

Шейдер на WGSL лучше держать в своём файле — см. [Шейдеры из файла](04-project.md#шейдеры-из-файла). Короткий можно написать прямо в `.weft` в `"""..."""` (без подстановок и экранирования):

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

## Ошибки

Ошибки показываются при сборке (`cargo build`), в `weft check`, в окне `weft run` и в VS Code — с файлом, строкой, колонкой и подсказкой:

```
error: `Text` has no property `txt` (did you mean `text`?)
  --> ui/app.weft:6:5
  |
6 |     txt: "Hi"
  |     ^^^
```
