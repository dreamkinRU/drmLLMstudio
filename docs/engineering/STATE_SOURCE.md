# Авторитетное состояние разработки

GitHub — единственный авторитетный источник для текущего `main`, открытых PR, issues, релизов и запусков Actions. Статические handoff'ы и checkpoint'ы — исторические доказательства, никогда текущие назначения.

В начале каждой сессии запрашивайте фактическое состояние перед выбором работы:

```bash
gh api repos/dreamkinRU/drmLLMstudio/commits/main --jq '.sha'
gh pr list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh issue list --repo dreamkinRU/drmLLMstudio --state open --limit 100
gh run list --repo dreamkinRU/drmLLMstudio --limit 30
```

Не копируйте эти значения в новый файл, помеченный как вечный или актуальный checkpoint. Фиксируйте доказательства в task PR или issue с прямыми ссылками на точный SHA и run. `docs/engineering/LEAD_MASTER_HANDOFF.md` и более старые checkpoint-документы — только история.

## Классы задач

- **Lightweight**: docs-only изменения, или PR с меткой `small`, чьи изменённые пути приняты `tools/engineering/scope_gate.py`. Запустите `Scope / Route` и применимые дешёвые проверки. Не запускайте полный Fast/Production и не создавайте checkpoint на каждый коммит.
- **Standard**: обычные изменения кода вне lightweight-маршрута. Запустите применимые Fast/targeted проверки и ревью; существующие full-route Production gates сохраняются, но Strict evidence packet не требуется. Маленькая правка, которая должна избежать полного CI, должна сначала квалифицироваться для Lightweight-маршрута через классификатор и метку `small`.
- **Strict**: release или security изменения. Полный Definition of Done, независимое ревью, exact-head evidence, принятие владельцем и применимые физические/native gates остаются обязательными.

Классификатор завершается отказом (fail closed) к полному CI, когда diff невозможно прочитать. Workflow'ы выполняют классификатор из base SHA, а не из PR head; во время начального bootstrap, когда base ещё не содержит его, маршрут намеренно полный. Метка `small` никогда не переопределяет sensitive paths, включая native runtime, trust/security, release files, contracts, lockfiles, engineering automation и определения workflow'ов. Docs-only Strict задачи сохраняют строгое ревью/evidence, но используют lightweight-проверки документации вместо бессмысленной компиляции.

Отчёты доказательств несут `route=lightweight` или `route=full`. Lightweight full gates — `NOT_APPLICABLE`, и `finalize_ci_evidence.py` принимает только `route=full`; используйте Scope run для lightweight-приёмки вместо ожидания полных gates.

После того как классификатор достигнет `main`, валидируйте trusted-base маршрут docs-only PR, чей base содержит `tools/engineering/scope_gate.py`. Зафиксируйте точный base/head и Scope run в этом PR; не создавайте статический checkpoint и не считайте bootstrap full run lightweight-доказательством.

CodeQL default setup и repository rulesets — это настройки GitHub, а не файлы в этом репозитории. Их path filters и mapping required-check должны быть отдельно пересмотрены владельцем при включении этой маршрутизации; не представляайте пропущенную полную проверку как полный PASS.

## Одноразовая настройка владельца

Создайте опциональную метку, используемую классификатором:

```bash
gh label create small --repo dreamkinRU/drmLLMstudio --color 0e8a16 --description "Lightweight route; sensitive paths still require full CI"
```

Сопоставьте `Scope / Route` как lightweight required gate, сохраняя существующие полные gates для Standard/Strict работы. Не удаляйте полные gates глобально: используйте aggregate или conditional required-check policy. Настройте CodeQL path filters отдельно для documentation-only изменений. Пока эти внешние настройки не изменены, пропущенная или отсутствующая обязательная полная проверка остаётся блокером merge, а не PASS.
