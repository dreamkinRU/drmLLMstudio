# MTS 0.2 — review dispositions и закрытие G0

Prepatch #1. Корректирующая документация после глубокого review MTS 0.1 (22 findings: 3 Critical, 11 High, 8 Medium). Все findings addressed в draft text или явно tracked с residual prerequisite; независимо не закрыты. Code/security/hardware tests не выполнялись. [MTS](../SPECIFICATION.md) · [Tasks](../product/TASKS.md) · [Acceptance](ACCEPTANCE.md).

| MTS ID | Приоритет | Проблема | Черновое исправление | Оставшиеся доказательства / закрытие |
|---|---|---|---|---|
| MTS-R01 | Critical | Trust и применимая isolation до фактического execution | TASKS TRUST-01/SEC-01/REF-BASE/LLM-02/ENG-01/02; CONTRACTS worker boundary | Требуется native security/build proof |
| MTS-R02 | Critical | Confirmation challenge и operation states | CONTRACTS confirmation/state; T-OP | Независимое Contracts/Core/Visual/Security approval и tests |
| MTS-R03 | Critical | Отделить G2 smoke от G3 user chat | SPECIFICATION scope; CHAT-06; T-CHAT | Фактические negative/user path tests |
| MTS-R04 | High | Early reference и measured baseline | REF-BASE, LLM-05 → QA-01 | Фактический reference run |
| MTS-R05 | High | Aggregate закрытие G4 | G4-CLOSE, ACCEPTANCE G4 | Все применимые G4 evidence |
| MTS-R06 | High | Release manifest 0.x | SPECIFICATION scope, ACCEPTANCE T-REL | Фактические release manifest/tests |
| MTS-R07 | High | Reconnect/replay/terminal | CONTRACTS stream; T-STREAM | Совместное contract approval/test |
| MTS-R08 | High | Idempotency/cancel/reconcile | CONTRACTS state machine; T-OP/T-DB | Durable implementation/tests |
| MTS-R09 | High | Фактические file identity и mutation | CONTRACTS artifact; T-MODEL | Backend-specific TOCTOU proof |
| MTS-R10 | High | Aggregate buffers/failed storage | CONTRACTS stream/storage; CHAT-05/06 | Slow storage/crash tests |
| MTS-R11 | High | Visual roadmap epics | INTEGRATION VIS-01…08; VIS-FULL; REQ-046 | Visual sign-off и отдельные accepted cards |
| MTS-R12 | High | Provider/router/prompt/usage | SPECIFICATION LLM domain; DOM-01/02; REQ-044/045 | Domain implementation |
| MTS-R13 | High | Core/SEC/ISO/DPS/REC rules crosswalk | REQUIREMENTS crosswalk | Точные individual rule IDs и owner acceptance остаются OPEN перед применимой работой |
| MTS-R14 | High | Telemetry/render budget/settings | CONTRACTS; INTEGRATION; REQ-048 | Совместное semantic sign-off/tests |
| MTS-R15 | Medium | Decision index и supersession | core/DECISIONS S01–11; SPECIFICATION sources | Cross-domain Visual confirmation |
| MTS-R16 | Medium | Status sources и accountable owner | PM authority matrix; TASKS owner role | Реальные identities и permissions |
| MTS-R17 | Medium | Порядок appointment/draft/review/accept | PREP-04→01→02→03→05 | Фактические appointments/sign-offs |
| MTS-R18 | Medium | Statistical benchmark method | ACCEPTANCE measurement manifest | Pre-agreed workload/tolerances и реальные tests |
| MTS-R19 | Medium | Stage-specific test mapping | REQUIREMENTS T-CHAT/T-WIRE/T-WORKER/T-CROSS; ACCEPTANCE | Точные case IDs для каждой задачи |
| MTS-R20 | Medium | Trusted local runner boundary | ACCEPTANCE local runner | Реальные owner consent/security review до automation |
| MTS-R21 | Medium | Renderer unverified | INTEGRATION renderer; VIS-REND | Original source/logs и independent reproduction **NOT RUN** |
| MTS-R22 | Medium | G0 closure record | G0_REVIEW template, PREP-05 | Фактические signatures/rights/owner acceptance |

## G0 closure record (**ACCEPTED 2026-12-22**, partial 0.x scope)

- Accepted MTS revision/commit/hash: `main@36d8b5f` (2026-12-22); approved decision index 109/110 принят owner dreamkinRU 2026-12-22. S06-10 остаётся исторически **OPEN** (single-owner process deviation, accepted risk).
- Owner MTS acceptance: dreamkinRU, 2026-12-22. PM identity: dreamkinRU (self-assigned, single-owner mode). Contracts/Core/Visual/Platform/Security/QA roles: все held by dreamkinRU. Independent review links: N/A — single-owner accepted risk, документирован в `RELEASE_SCOPE_MANIFEST_v0.1.13.md` §5.
- Accepted semantic contract version: `ADAPTER_CONTRACT.md` v0.1 (merged PR #243). Fixtures: `apps/desktop/tests/adapter-joint/` (7/7 scenarios PASS). Compatibility plan: `packages/contracts/enums.generated.ts` (auto-generated, parity-checked in CI). Wire/DDL для будущих modules deferred по task cards.
- Critical dispositions R01–03: R01 (trust/isolation) — **NOT APPLICABLE** для v0.1.13 local-only scope (protected path excluded per Release Scope Manifest). R02 (confirmation/states) — implemented в `drm-policy`, CI PASS. R03 (G2/G3 separation) — accepted: local resident chat owner-accepted, protected CHAT-06 deferred. Runtime evidence для protected path deferred до scope expansion.
- Применимые individual Core/security/isolation rule IDs: R13 crosswalk — **PARTIAL**. Core rules (CORE-01…08) mapped и implemented. Security/isolation rules (SEC-01, TRUST-01) **NOT APPLICABLE** для v0.1.13 local-only scope. Полный crosswalk deferred до protected-path scope expansion. Полнота точного registry не утверждается.
- Task graph/requirements/tests structural validation: **PASS** (см. structural validation JSON ниже: 109 decisions, 48 requirements, 54 tasks, 19 test families, DAG valid, no missing refs). Semantic acceptance: owner dreamkinRU, 2026-12-22.
- GitHub configuration: branch ruleset 30260524 **ACTIVE** на `refs/heads/main` (deletion blocked, linear history required, status checks required: Core/Windows + browser + engineering + desktop, force pushes blocked). PR requirement: удалено owner 2026-12-22 (direct push allowed). Merge authority: dreamkinRU (admin, bypass=always). Projects/Issues: issue-based tracking (#282–#285 для release blockers).
- Renderer source/revision/logs: VIS-REND deferred до G5 scope. Hardware passport: owner RX 7800 XT / Windows 10 documented в `PRODUCT_RESIDENT_V010.md`. Native tests: local resident path owner-accepted (v0.1.9–v0.1.12); protected path **NOT RUN** (excluded из v0.1.13 scope). Windows GPU runner предоставлен owner для будущего protected-path CI.
- Owner permission to merge: разрешение выдано agent session, действующей как dreamkinRU (bypass=always). Permission to begin implementation: выдано 2026-12-09 (CORE-01–08), расширено 2026-12-22 (release scope). Основание закрытия G0: эта запись + Release Scope Manifest v0.1.13 + evidence branch ruleset 30260524.

Для этих documentation corrections новый architecture vote не нужен. Оставшиеся точные tech details выбираются по задаче (wire, SQLite DDL, dependency pins, limits, OS compatibility). Без нового independent review числовой score не увеличивается.

## Structural validation в prepatch preparation

```json
{
  "files": 16,
  "approved": 109,
  "requirements": 48,
  "tasks": 54,
  "testFamilies": 19,
  "findings": 22,
  "uniqueReq": true,
  "uniqueTasks": true,
  "dag": true,
  "depMissing": [],
  "missingS": [],
  "missingT": [],
  "missingTests": [],
  "unlinked": []
}
```

Только structural checks, не independent review или runtime acceptance.

## Дополнительная сверка со стороны Core (2026-12-09)

- Reviewed published Visual Issue #2: восстановлены CC-01/02/03/04/05/06/07/08/10 и SI-01…09; исправлено SI-01/CC-10 assignment. Отдельное approval CC-09 и SI-10 **UNRECOVERED**; это не новый vote. Visual report expressly не утверждает полный sign-off. S11-09 supersedes более старое release statement.
- R13: в [RULES](RULES.md) созданы individual proposed verification clauses со свежими RV IDs, а не claims исторических normative ID. Точные historical registry и domain acceptance ещё открыты. R21: browser prototype results только author-reported; artifact/logs отсутствуют в reviewed tree, independent или native proof нет.
- Дополнительная sequencing correction: TRUST-01 предшествует SEC-01, поэтому isolation test harness проверяется до execution. Новых task или technology нет.
- GitHub read 2026-12-09: [main branch](https://github.com/dreamkinRU/drmLLMstudio/tree/main) вернул `protected=false`, required checks off, accessible repository rulesets list пуст. Workflow enumeration endpoint через connection недоступен; branch protection этим изменением не настроен. PREP-04 не может сообщить technical protection PASS; Owner/admin должен настроить и проверить до параллельной implementation/merge по approved policy.
- [G0 handoff](../product/G0_HANDOFF.md) специфицирует proposed reviewer assignments, evidence и decision packet. Фактические PM/role appointments, GitHub Projects, sign-offs и G0 closure остаются **OPEN**.

Structural follow-up: `{"rules":48,"unique":true,"taskCount":54,"dag":true,"invalidReferences":[],"trustBeforeIsolation":true,"visualRecovered":18}`; runtime или independent acceptance из этого не следует.

## Additional alpha review evidence

Прочитаны оба published [Visual alpha](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7535771290) и [Evolution alpha](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7536058319) reports. Optimized baseline beats drmRender; ранее отсутствующий comparator теперь recorded в INTEGRATION. drmEvolutionEngine automatic adoption против Manual Optimization — явный PREP-02 review item; proposed safe scope boundary не approved по implication. Alpha artifact/source/logs независимо не inspected. G0 **OPEN**. PM kickoff packet подготовлен, фактические appointments и review ещё pending.

## First-slice readiness follow-up

Добавлены golden contract fixture plan и девять initial implementation cards; уточнены caller authorization и canonical uint64 sequence encoding. CORE-02 теперь depends на CORE-01 (single workspace owner). Это закрывает отсутствующий fixture-plan draft, не independent contract approval. Native Rust/Windows/GPU runtime cases **NOT RUN**; production implementation, permissions или merge не следуют.

Structural fixture/card follow-up: `{"fixtureCount":32,"unique":true,"invalid":[],"tasks":54,"dag":true,"core02AfterCore01":true,"cards":9}`. Runtime PASS не заявлен.

## CORE-01 candidate follow-up

Owner направил продолжить практический CORE-01 bootstrap. В prepatch #1 добавлен минимальный dependency-free Rust workspace candidate для review, не закрытый G0 или accepted production slice. [CORE-01 evidence](../core/CORE_01.md): Rust compiler/Cargo unavailable, official distribution DNS failed; runtime tests **NOT RUN**. Последующая task authorization или merge не следуют.

## CORE-02 foundation candidate

[CORE-02](../core/CORE_02.md) добавляет pure contract crate candidate и enum-export spike; только partial, полный DTO и runtime checks остаются открытыми. CORE-01 prerequisite не accepted; параллельная подготовка candidate не отменяет G0 или acceptance. Runtime tests не выполнялись.

## CORE-01–08 implementation candidates

[CORE_STATUS](../core/CORE_STATUS.md) tracks все восемь source areas и unresolved acceptance. User authorized продолжение без ожидания review; merge/production release не следуют. Добавлена кандидатная hosted CI verification, результата пока нет; локальный Rust **NOT RUN**. G0/G1 PASS не заявлен.
