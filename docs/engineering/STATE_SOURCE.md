# Авторитетный источник состояния разработки

GitHub — единственный авторитетный источник для текущего `main`, открытых PR, issues, релизов и запусков Actions. Статические документы передачи работ и контрольные точки — исторические доказательства, но никогда текущие назначения.

В начале каждой сессии запрашивайте фактическое состояние перед выбором работы:

```bash
gh api repos/dreamkinRU/drmLLMstudio/commits/main --jq '.sha'
gh pr list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh issue list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh run list --repo dreamkinRU/drmLLMstudio --limit 30
```

Не копируйте эти значения в новый файл, помеченный как вечная или актуальная контрольная точка. Фиксируйте доказательства в task PR или issue с прямыми ссылками на точный SHA и run. `docs/engineering/LEAD_MASTER_HANDOFF.md` и более старые документы контрольных точек — только история.

## Классы задач

- **Lightweight**: изменения только документации или PR с меткой `small`, чьи изменённые пути приняты `tools/engineering/scope_gate.py`. Запустите `Scope / Route` и применимые недорогие проверки. Не запускайте полный Fast/Production и не создавайте контрольную точку на каждый коммит.
- **Standard**: обычные изменения кода вне lightweight-маршрута. Запустите применимые Fast/targeted-проверки и ревью; существующие full-route Production gates сохраняются, но Strict evidence packet не требуется. Небольшая правка, которая должна избежать полного CI, сначала должна получить квалификацию Lightweight через классификатор и метку `small`.
- **Strict**: изменения release или security. Полный Definition of Done, независимое ревью, доказательства exact head, принятие владельцем и применимые физические/native gates остаются обязательными.

При невозможности прочитать diff классификатор отказывает по принципу fail closed и направляет работу на полный CI. Workflow-процессы выполняют классификатор из base SHA, а не из PR head; во время начального bootstrap, когда base ещё не содержит его, маршрут намеренно полный. Метка `small` никогда не переопределяет sensitive paths, включая native runtime, trust/security, release files, contracts, lockfiles, engineering automation и определения workflow-процессов. Задачи Strict только с документацией сохраняют строгое ревью и доказательства, но используют облегчённые проверки документации вместо бессмысленной компиляции.

Отчёты доказательств содержат `route=lightweight` или `route=full`. Для lightweight полные gates — `NOT_APPLICABLE`, и `finalize_ci_evidence.py` принимает только `route=full`; для lightweight-приёмки используйте Scope run вместо ожидания полных gates.

После попадания классификатора в `main` валидируйте маршрут docs-only PR с trusted base, чей base содержит `tools/engineering/scope_gate.py`. Зафиксируйте точный base/head и Scope run в этом PR; не создавайте статическую контрольную точку и не считайте bootstrap full run доказательством lightweight-маршрута.

CodeQL default setup и repository rulesets — это настройки GitHub, а не файлы репозитория. Их path filters и mapping required-check должны быть отдельно пересмотрены владельцем при включении этой маршрутизации; нельзя представлять пропущенную полную проверку как полный PASS.

## Одноразовая настройка владельца

Создайте необязательную метку, используемую классификатором:

```bash
gh label create small --repo dreamkinRU/drmLLMstudio --color 0e8a16 --description "Lightweight route; sensitive paths still require full CI"
```

Сопоставьте `Scope / Route` как обязательный lightweight gate, сохраняя существующие полные gates для работы Standard/Strict. Не удаляйте полные gates глобально: используйте aggregate или conditional required-check policy. Отдельно настройте CodeQL path filters для изменений только документации. Пока эти внешние настройки не изменены, пропущенная или отсутствующая обязательная полная проверка остаётся блокером merge, а не PASS.
