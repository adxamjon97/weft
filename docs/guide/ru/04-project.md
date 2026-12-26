# Проект из нескольких файлов

## Структура

Как в Flutter + GetX: у каждого компонента своя папка, внутри — его файлы.

```
my-app/
  main.weft                  // окно приложения
  components/                // подключается сама, без import
    stat_card/
      stat_card.weft         // интерфейс компонента
      stat_card.logic.weft   // логика (с версии 0.3)
      stat_card.style.weft   // стили (с версии 0.3)
    badge.weft               // маленький компонент — просто файл
  widgets/
    header.weft              // подключается через import
    layout.weft
  shaders/
    plasma.wgsl
```

## components/ подключается сама

Все компоненты из папки `components/` рядом с `main.weft` доступны без `import`. В папке-компоненте (`stat_card/`) берётся файл с тем же именем (`stat_card.weft`); файлы `*.logic.weft` и `*.style.weft` интерфейсом не считаются.

Файл внутри `components/` тоже видит все остальные компоненты проекта, поэтому его можно проверять и смотреть отдельно.

## import

```weft
import "widgets/header.weft"                          // всё из файла
import { Toolbar, Footer } from "widgets/layout.weft" // только эти компоненты
import { Sidebar as Menu } from "widgets/layout.weft"  // под другим именем
import "widgets"                                      // папка: см. ниже
import "../shared/buttons.weft"                       // путь — от текущего файла

Window {
  Header {
    title: "Dashboard"
  }
}
```

Путь пишется полностью, с `.weft`: так сразу видно, что подключается, а в VS Code по Ctrl+клику открывается сам файл (так же работают `file("shaders/x.wgsl")` и строки с путями к `.json`, `.toml`, `.yaml`, картинкам). Ctrl+клик по имени компонента (`StatCard`) переходит к его объявлению.

Что берётся из папки:

- если в папке есть файл с её именем (`card/card.weft`) — только он: это папка одного компонента;
- иначе — каждый `*.weft` в папке и каждая подпапка по тому же правилу;
- `*.logic.weft` и `*.style.weft` подключаются вместе со своим `*.weft` (с версии 0.3), отдельно как интерфейс не берутся.

С `{ ... }` в файле видны только перечисленные имена; остальные компоненты того файла недоступны (но сам файл пользуется ими как обычно). Нет такого имени — ошибка сборки с подсказкой: ``error: `layout.weft` has no component `Tolbar` (did you mean `Toolbar`?)``. Компоненты из `components/` видны везде без `import`. Два компонента с одним именем в проекте — ошибка; `as` даёт одному из них другое имя.

Отдельного слова `use` нет: логика, модели и функции (с версии 0.3) подключаются так же — `import { Users } from "users/users.logic.weft"`.

В импортируемом файле должны быть только компоненты (без корневого элемента). Циклические импорты допустимы. Ошибка в импортированном файле показывается с его именем и строкой.

## Шейдеры из файла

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

`file("...")` подставляет текст файла при сборке: в готовой программе отдельного файла не нужно. `weft run` следит и за `.wgsl`: после сохранения шейдер перекомпилируется. Ошибка в шейдере показывается на его месте в окне: `line 5: invalid field accessor 'tme'`.

## Просмотр одного компонента

```weft
// в конце components/stat_card/stat_card.weft
preview StatCard {
  label: "Visits"
  value: "1280"
  width: 220
}
```

```sh
weft run components/stat_card/stat_card.weft --component StatCard
```

Компонент открывается в отдельном окне с данными из блока `preview` и обновляется при сохранении. В обычной сборке блоки `preview` не участвуют. В VS Code над каждым `component` и `preview` есть кнопка «▶ Preview».
