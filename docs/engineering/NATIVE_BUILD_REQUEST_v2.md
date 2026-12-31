# Native Build Request contract v2 — release & working sources, tests on/off (#354, Builder #45)

Дата: 2026-12-30 · Status: **design proposal, docs-only** · Дополняет `RUNTIME_SHADER_CANDIDATE_CONTRACT.md` (v1, integrity-only, merged в #355). Ничего не меняет в main, тегах, релизах, Shader Freeze — это diseño для отдельного Draft PR.

## Ответ на вопрос «нужно ли исправлять запреты»

Нет. «Не менять main, тег 745, принятые бинарники, релизы, Shader Freeze» — это не баги, а guardrails issue #354: они защищают историю и принятые артефакты, пока контракт не доказан. «Исправлению» подлежит не main, а **недостаток контракта** — в v1 нет явного запроса сборки, поэтому Builder не может легально инициировать сборку. Ниже — схема, закрывающая этот пробел.

## Зачем Builder'у матрица режимов

Builder должен собирать: **(a)** release-теги (иммутабельные, для воспроизводимого аудита релиза) и **(b)** текущий working main (для превью/кандидатов), в каждом случае **с тестами и без** (быстрый smoke без полного набора). v1 даёт только `plan/inspect/seal/verify` над фиксированным source SHA.

## Схема запроса `drm.native-build-request.v2`

```json
{
  "schema": "drm.native-build-request.v2",
  "requestId": "uuid",
  "source": {
    "kind": "release-tag | commit | branch-head",
    "value": "v0.1.47 | <40-hex sha> | main",
    "resolvedSha": "<40-hex, resolución obligatoria antes de build>",
    "immutability": "release-tag|commit => read-only; branch-head => snapshot SHA at request time"
  },
  "scope": {
    "components": ["runtime-shader-group"],
    "note": "Runtime+Shader — одна coupled группа (v1); Frontend независим, Desktop зависит от обоих"
  },
  "tests": "full | smoke | off",
  "mode": "dry-run | build",
  "outputs": { "budgetBytes": 49901568, "assets": "7 runtime + 1 shader pack" }
}
```

### Матрица режимов

| source.kind | tests | mode | Сценарий Builder |
|---|---|---|---|
| release-tag | full | build | аудит релиза: воспроизводимая сборка тега + полный набор проверок (contract, PE, pack, hermetic worker) |
| release-tag | off | build | быстрая верификация артефактов релиза без долгих тестов |
| commit | smoke | build | проверка конкретного коммита (PR-ветка) |
| branch-head (main) | smoke | build | превью рабочего main |
| branch-head (main) | off | dry-run | осмотр плана без компиляции (как v1 `plan`) |
| любой | любой | dry-run | inspection контракта без компиляции, без записи в source tree |

## Инварианты (fail-closed)

1. `resolvedSha` вычисляется **до** qualquer действия; для release-tag/commit он обязан совпадать с запрошенным (тег иммутабелен). branch-head фиксирует SHA на момент запроса — «скользящий main» не допускается внутри одного запроса.
2. Запись — только в изолированную копию (`git archive` / worktree), никогда в checkout Studio, Cargo registry или tracked files. Запрет symlink'ов на артефакты.
3. `tests=off` ослабляет **проверки**, но не ослабляет **манифест**: всегда 8 assets, SHA-256 каждого, budget, group identity, `status` в receipt.
4. Receipt всегда содержит `trust: CANDIDATE_UNVERIFIED`, `launchAuthorized: false` — сборка не даёт разрешения на запуск (см. R1).
5. Ничего не публикуется: артефакты только в изолированную директорию/Actions artifact; без записи в shared cache, без релиза.
6. Budget и состав assets — из v1 (49 901 568 байт, 7 runtime + 1 pack); изменение = новый Release Scope Manifest.

## Как это ложится на существующие инструменты

- `plan` → расширяется до `build-request`: принимает `source/tests/mode`, эмитит `drm.runtime-shader-hermetic-plan.v1` + секцию `request`.
- `inspect-candidate` / `seal-candidate` / `verify-candidate` — без изменений; `tests=off` = их синтетический набор не запускается, но seal/verify манифеста обязателен.
- Hermetic Windows compile (#475 workflow / ветка `engineering/runtime-shader-candidate-354`) — запускается только при `mode=build` и `tests!=off` для полной матрицы; для smoke — только compile worker без Vulkan.
- Выход Builder'у: `source-build.json` (v1) + новый `build-receipt.json` с echo запроса (source.kind/resolvedSha, tests, mode) и PASS/FAIL/NOT RUN по каждой проверке.

## Что это НЕ даёт

Не размораживает Shader Freeze, не делает кандидат доверенным, не запускает на GPU, не закрывает #354 и Builder #45 — это prerequisite-контракт. Real Windows/Vulkan приёмка — отдельный owner-approved gate.

## Handoff

Draft PR с этим документом; code+tests (schema валидация запроса, negative cases) — отдельным Draft PR после одобрения схемы. Main не изменяется.
