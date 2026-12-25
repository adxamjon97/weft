# Weft для VS Code

- Подсветка `.weft` и `.wgsl` (WGSL и внутри `"""..."""` в `.weft`).
- Ошибки прямо при наборе (`weft check --json`), в том числе в импортированных файлах.
- Подсказки: элементы, компоненты проекта, свойства текущего элемента, значения перечислений, функции.
- Подсказка при наведении: свойства элемента и их типы.
- Ctrl+клик по пути в `import "..."`, `file("...")` или строке с `.weft/.wgsl/.json/.toml/.yaml/...` открывает файл; по имени компонента — переход к `component Name`.
- Форматирование при сохранении (`weft fmt`): 2 пробела, одно свойство на строку.
- Над `Window {` — «▶ Run (hot reload)», над `component Card` и `preview Card` — «▶ Preview Card»:
  компонент открывается в отдельном окне (`weft run file.weft --component Card`).

Нужна программа `weft` в `PATH` (или путь в настройке `weft.path`).

Установка:

```
python3 scripts/package-vscode.py
code --install-extension target/weft-0.2.3.vsix
```
