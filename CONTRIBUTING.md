# Contributing / Как помочь проекту

Weft is developed in the open: tasks, decisions and code changes are in this repository.

1. Open an issue, or take one, before a large change. Small fixes can go straight to a pull request.
2. Branch from `main`: `feature/<name>` or `fix/<name>`. One change per pull request, with tests for the behaviour it changes.
3. Before the pull request: `scripts/test.sh`.
4. `main` always builds. A change gets there only through a pull request whose checks are green.

- The interpreter and the code generator must behave the same: a new feature gets a test in both.
- Contributions are accepted under MIT OR Apache-2.0 OR Zlib.

RU: разработка идёт открыто в этом репозитории: задача, ветка от `main`, pull request с тестами, зелёная проверка. Интерпретатор и генератор кода должны вести себя одинаково.
