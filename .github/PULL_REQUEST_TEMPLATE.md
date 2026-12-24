## Краткое описание

- Видимый пользователю или инженерный результат.

## Класс задачи

- [ ] **Lightweight** — docs-only или label `small`, подтверждённый `tools/engineering/scope_gate.py`.
- [ ] **Standard** — обычные code changes вне lightweight route.
- [ ] **Strict** — release или security changes; раздел ниже обязателен.

## Issue и точная область изменений

- **Issue:** #НОМЕР или причина отсутствия.
- **Base / Head SHA:** ОБЯЗАТЕЛЬНО.
- **Изменённые пути:** ОБЯЗАТЕЛЬНО.
- **Classifier:** `full=true/false`, `class=docs/small/full`, `dod=lite/standard/strict`; ссылка на Scope run.
- **Исключения:** native / security / release / CI / ruleset / migrations, по применимости.

## Проверки

| Проверка | Команда или доказательство | Результат | SHA, run или лог |
| --- | --- | --- | --- |
| Diff | `git diff --check` | NOT RUN | ОБЯЗАТЕЛЬНО |
| Scope | `Scope / Route` и применимые cheap checks | NOT RUN | ОБЯЗАТЕЛЬНО |
| Regression | применимые Fast/targeted/Production checks | NOT RUN | указать NOT APPLICABLE с причиной |

Используйте `PASS` только для фактически выполненной успешной проверки. `SKIPPED` full job не является full PASS. Для Lightweight достаточно Scope и применимых cheap checks; для Standard добавляются применимые regression checks.

## Release / security only

Для Strict обязательно заполнить этот раздел; для Lightweight и Standard он NOT APPLICABLE.

- Полные применимые Fast и Production для code/native/release candidate на exact Head SHA: ссылки. Для docs-only Strict приложить Scope run и отметить compile-only checks NOT APPLICABLE по classifier.
- Independent review и owner acceptance: ссылки и дата.
- Физические Windows/Vulkan/native gates: результат или UNAVAILABLE с причиной.
- Разрешение на merge/publish и проверка итогового `main`: ссылки.
- Checkpoint/evidence: записать в PR или Issue с прямыми ссылками, не создавать статический handoff.

## Ревью и готовность

- Ревью, требуемое ruleset и классом задачи: ссылка.
- Неразрешённые замечания: нет или ссылки.
- Merge/publish: только после явного разрешения владельца и выполнения применимых gates.

## Риски и откат

- **Риски:** ОБЯЗАТЕЛЬНО.
- **Откат:** точная процедура revert или восстановления.
- **После merge:** применимая проверка `main`; для Lightweight достаточно Scope/result readback.
