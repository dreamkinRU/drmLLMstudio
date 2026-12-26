# G0 handoff и review packet — prepatch #1

Статус **OPEN**. Сверка документов со стороны Core завершена; независимое role acceptance, решение Owner и permissions ожидаются. Источники: [MTS](../SPECIFICATION.md), [integration](../INTEGRATION.md), [contracts](../contracts/CONTRACTS.md), [rules](../quality/RULES.md), [G0 review](../quality/G0_REVIEW.md), [task registry](TASKS.md), [Visual Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2). Существует один [PR #3, prepatch #1](https://github.com/dreamkinRU/drmLLMstudio/pull/3); новых PR/merge нет.

## 1. Review и decision packet

| Запись gate | Предлагаемая ответственная роль | Требуемый результат | Текущий статус |
|---|---|---|---|
| PREP-04 role appointments | Owner/PM | Идентичность PM, delegate scope, один accountable owner на задачу, independent reviewers с фактическими правами | OPEN |
| PREP-04 GitHub protection | Owner/admin/CI | Protected main, scope-based required checks, independent review, без unauthorized merge; фактический read-back | FAIL: на момент чтения main unprotected, checks off; rulesets вернули пустой список |
| PREP-04 Projects setup | PM | Project, issue status/fields/ownership, scoped access, dependency view | OPEN, не создан |
| PREP-01 draft registry | Core | 109 decisions, requirement IDs и DAG, исторические open IDs сохранены | Draft published; только structural checks |
| PREP-02 Core/Visual joint review | Visual + Core | Сверка CC/SI и rendering boundaries, применимость rules, conflict dispositions | Core-side comparison complete; Visual approval pending |
| PREP-03 contracts | Contracts | Принятая semantic revision, fixtures и compatibility plan; security/policy review | Draft, pending |
| PREP-05 Owner acceptance | PM/Owner | Точная reviewed revision, все critical document dispositions, принятый rule/test plan, evidence links и role sign-offs | OPEN |
| Permission to implement | Owner | Явные scope/authorization после G0 | Not granted |

Для подписания документального G0 физический GPU или OS benchmark не требуется; проверенные native results обязательны позже, перед заявленной feature/operation. Применимые protections не ослаблять. Повтор собственной проверки не является independent review.

## 2. Конкретный review request — Visual

Проверить PR #3 против Issue #2 и текущей Visual specification; ответить APPROVE / CHANGES REQUIRED с точным file/section и evidence. Подтвердить transcription CC-01…08/10 и SI-01…09, unknown status CC-09/SI-10, S11-09 release supersession, путь `.drmskin` и prototype. Проверить command authorization/challenge, stream snapshots, telemetry и render budget, settings revision/ownership, runtime/studio boundary и полную VIS-01…08 traceability. Предоставить drmRender source artifact/hash/test commands/logs и scope; независимо воспроизвести browser tests при доступности; явно отметить native/GPU/LLM **NOT RUN**. Без assignment не изменять Core/Contracts; merge запрещён.

## 3. Другие reviewers

- **Contracts:** проверить внутреннюю семантику prepare/confirm/execute, operation/generation states, idempotency, stream epoch/replay/snapshot, типизированные settings и capability DTO; до принятия общего контракта подготовить golden fixture plan.
- **Platform/Security:** exact executable trust до isolation probes, backend-specific policy proofs, реальные Windows и GPU constraints, filesystem identity, Tauri IPC boundary; различать proposed и verified.
- **QA/CI:** test case mapping, DAG и фактический branch protection; acceptance thresholds и reproducibility. Runtime evidence не выдумывать.
- **PM:** через Owner назначить фактические identities, настраивать Projects/Issues только с permission, записывать sign-offs и эскалировать unresolved conflicts.

## 4. Owner/admin decision packet (не authorization implementation)

Подтвердить фактических PM и delegated role assignments; при желании authorize administrative configuration. Настроить protected main с required PR/review, запретом unauthorized direct writes/force/deletes, применимыми required checks и independent reviewers. Конкретные options зависят от фактического GitHub plan/rights и CI definitions; определить и проверить required check names до назначения mandatory, а не использовать это как обход pending work. Read-only проверка репозитория 2026-12-09: `protected=false`, required checks off, accessible `rulesets=[]`; workflow enumeration через connector недоступен. Фактическая config не изменялась.

Принимать/merge reviewed documentation revision только после применимых checks и отдельного permission; merge сам по себе не является release или доказательством G0.

## 5. Pending evidence и unknowns

Точная историческая формулировка CC-09/SI-10 недоступна; для First Console это не blockers, если явно dispositioned без выдумывания scope. Точные original individual rule ID texts и Visual/Contracts/Platform/Security sign-off ожидаются. Renderer browser prototype author-reported, artifact/logs здесь не проверены. Hardware passport, concrete reference models, точные dependency versions/wire/DDL/limits и runner safety — task-level prerequisites; новый technology vote не требуется.

## Fast-track PM kickoff packet (предлагается, appointments нет)

До настройки Projects использовать PR #3 Conversation как единый review ledger. Параллельный PR не начинать. PM записывает точный head SHA и использует [этот PR](https://github.com/dreamkinRU/drmLLMstudio/pull/3) в каждой handoff. Параллельные review requests: Visual (CC/SI и оба alpha artifacts, auto-apply boundary); Contracts (semantic DTO review/fixture plan); Security/Platform (trust/isolation и automation authority); QA/CI (traceability и фактические required checks); Owner/admin (named PM/delegation и branch protection). Каждый отвечает APPROVE или CHANGES REQUIRED с точными revision, file/line, evidence и residual risk. PM consolidates dispositions; self-approval запрещён. Owner получает только unresolved material product decisions. До G0 PM явно принимает task-level deferrals, подтверждает prerequisites и записывает independent sign-offs. Затем требуются отдельные merge и implementation permission. Документ никого не назначил и не запустил.

## Параллельная подготовка без ожидания review

Core подготовил [карточки задач первого slice](FIRST_SLICE_CARDS.md) и [32 сценария golden fixture](../contracts/FIXTURE_PLAN.md), пока независимая приёмка ожидается. CORE-02 теперь следует за CORE-01, чтобы избежать concurrent workspace ownership. Это не permanent PM appointment и не отменяет protected main/G0 requirements. Продолжать non-executing preparation и сверять новые findings; self-approval запрещён. Обязательные sign-offs закрывают только фактические записи reviewer/owner.
