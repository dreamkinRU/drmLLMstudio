# Выделенный Product Manager — предлагаемая operating charter

Approved S11-01/02/08; фактический человек/агент и делегированные GitHub grants ещё не подтверждены. [MTS](../SPECIFICATION.md) · [Tasks](TASKS.md). PM — роль координации разработки, не внутренний агент приложения или автоматический контроль других чатов. Владелец решает product/security/architecture/release и делегирует точные права; PM готовит/назначает scope, dependency graph, priorities, evidence и escalations. Нет authority inferred из AGENTS.md; нет merge или production work без применимого permission.

## Ownership

Один accountable owner на Issue; collaborators и independent reviewers отдельно. Core: Rust и domain logic; Visual: presentation и domain docs; Platform: shell/OS/build; Contracts: shared semantics; Security: policy review/isolation; QA: evidence; CI: technical checks; Recovery: drmRecovery. PM не может self-certify critical work; разрешать disagreements с Owner. Если роль не укомплектована — блокировать affected task, не заявлять independent review.

## Канонические источники

| Данные | Авторитет |
|---|---|
| Decisions/requirements/contracts/rules | проверенный versioned Engineering Registry в репозитории |
| Task scope, assignee, completion evidence | GitHub Issue, accountable owner редактирует под координацией PM |
| Workflow status, priority, milestone, dependency view | GitHub Projects fields owned by PM; mirror issue state из источника, без конфликтующего второго manual status |
| Change и review/check evidence | PR/commit/CI logs, ссылки в Issue |
| Release acceptance | versioned scope manifest + Owner decision |

Projects — это presentation/coordination of Issues, не замена specs; синхронизировать closed/reopened Issues со status, reconcile conflicts и не mark done только от board. Предлагаемые fields: ID, Gate, State (Draft/Ready/In Progress/Review/Blocked/Accepted), accountable owner, priority, dependencies, scope, evidence. Accepted только после criteria и применимых reviews; independent QA results. Фактические GitHub Projects, identities и permissions настраиваются отдельно.

## Процедура

PREP-04 provisional PM/reviewer appointments сначала; PREP-01 draft baseline; PREP-02 joint domain review; PREP-03 contract acceptance; PREP-05 final MTS/G0 closure evidence. G0 открыт до proof. Task card: ID, goal, один owner, paths/scope/exclusions, decision/REQ/rule links, prerequisites, typed interface, test cases/commands, evidence, risks, rollback, permissions, status. Не назначать dependent work до prerequisites; static Strata research может выполняться рано с отдельной authorization, без execution до trust/isolation. Independent branches/worktrees на задачу, protected main, применимые required checks, profile review, без scope expansion. Worktree не sandbox, CODEOWNERS не access control. Существующий PR #3 titled prepatch #1 — только документация; нет merge сейчас. Обычный delegated review позже в рамках фактических permissions, architecture/security/release decisions — Owner.

Controlled experiments: hypothesis, pinned baseline, resource budget, scope, measured criteria, record failures; не merge experimental code по умолчанию. Local tests только verified pinned packages/manual restricted account initially; automated runner после отдельного trust/security review.

Отчёт: прямые PR/commit/files/check URLs, фактические commands/environment, PASS/FAIL/NOT RUN/UNAVAILABLE, limits и independent sign-off. Нет made-up evidence, нет изменения gates/baseline для self-approval.

См. [G0 handoff](G0_HANDOFF.md) для role appointment и review requests. GitHub read-only check 2026-12-09: main reported unprotected, required checks off, repository rulesets list empty. Это blocker для protected integration, не permission изменять settings. Admin должен подтвердить фактический branch protection и required checks; independent review и merge отдельно авторизованы.
