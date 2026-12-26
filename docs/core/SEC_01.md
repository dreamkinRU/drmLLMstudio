# SEC-01 — аудит совместимости sandboxrs и исходников

[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). PARTIAL / NOT ACCEPTED. Исходники проверены на [81e14e5567fab1b88236e0b89c6741e8aa5f8f58](https://github.com/TarunKurella/sandboxrs-windows/tree/81e14e5567fab1b88236e0b89c6741e8aa5f8f58), версия 0.1.1. Минимальный toolchain Core остаётся 1.85.0; отдельный compile-only compatibility workspace использует 1.90.0. Это build experiment, не runtime service и не решение обновить всё приложение.

## Наблюдаемые находки в исходниках

| ID | Источник | Наблюдаемое поведение | Диспозиция |
|---|---|---|---|
| ISO-A01 | [compile.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/compile.rs) | baseline рекурсивно выдаёт права SystemRoot, ProgramFiles и CommonProgramFiles | candidate correction удаляет широкие baseline ACL mutations; совместимость может не пройти |
| ISO-A02 | тот же | ошибки вложенного grant отбрасываются даже в явных user roots | candidate correction пропагирует ошибки; reject обнаруженных reparse points; не устраняет races или восстановление ранних grants |
| ISO-A03 | [child.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/child.rs) | terminate_tree отбрасывает ошибку Job::terminate затем возвращает Ok | candidate correction возвращает фактический результат |
| ISO-A04 | [job.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/job.rs) | max_memory — это per-process limit, не aggregate tree | candidate correction использует JobMemoryLimit/JOB_OBJECT_LIMIT_JOB_MEMORY |
| ISO-A05 | [probe.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/probe.rs) | helper выбирается из environment или self-copy; default branch не запускает отдельный outside-write probe | runtime blocked до тех пор пока probe не использует verified fixed artifact, bounded execution, valid positive/negative controls |
| ISO-A06 | [spawn.rs](https://github.com/TarunKurella/sandboxrs-windows/blob/81e14e5567fab1b88236e0b89c6741e8aa5f8f58/src/backend/appcontainer/spawn.rs) | suspended launch и Job assignment существуют; нет независимого pre-resume token/job policy proof | runtime blocked |
| ISO-A07 | child.rs / appcontainer/mod.rs | root try_wait не является tree exit; Drop best-effort profile deletion не является ACL rollback journal | runtime blocked до проверки фактического tree cleanup и owned ACL revocation |

Эти находки касаются поведения исходников и отсутствующих гарантий, не продемонстрированных sandbox escapes. Четыре предлагаемых source corrections применяются только в чистом pinned checkout через [prepare_upstream.py](../../tools/sandbox-compat/prepare_upstream.py); upstream repository не изменяется. CI компилирует patched candidate и narrow API signatures без вызова Sandbox::builder().build(), probe, spawn или native model. Build scripts pinned dependencies всё ещё запускаются на disposable hosted CI; это не полная supply-chain приёмка. Patch не делает upstream production safe. Нет native sandbox execution или ACL changes запрошено.

## Supervisor integration

WorkerSupervisor теперь принимает owned-process adapter с явным scope-exit contract. Direct Child остаётся только trusted fixture path. Termination request не может освободить resource reservation до наблюдаемого scope exit. Три synthetic теста покрывают termination request, kill failure и poll failure. Не добавлена реализация, заявляющая что SandboxChild root status равен Job exit. Требуется normal explicit shutdown; unresolved destruction всё ещё не доказан безопасным.

## Следующие native evidence

Нужен fixed verified probe helper, безопасные dedicated test directories, pre-resume effective token/profile/Job/handle verification, transactional ACL grant/rollback, bounded job exit proof, фактические read-only/RW/denied canary controls, network/handle и GPU тесты. Тестировать на disposable Windows сначала и отдельно на машине владельца со standard-user. Нет plain process fallback. REF-BASE/LLM-02/04/05 остаются blocked для фактического model execution.

## Фактические hosted evidence

[Windows compatibility run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48208472943/job/147978316284) для `8efb387`: pinned fetch, точные source modifications, Rust 1.90.0 install, dependency resolution и cargo check --lib PASS. Захвачен фактический 42-package lock file. Sandbox не инициализирован. [Ubuntu Core job](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48208472759/job/147978316822): 80 tests passed, 0 failed, build/TS/Clippy PASS, formatting FAIL; применён 1 runner-provided rustfmt hunk после точной context verification. Требуется перепроверка финальной ревизии. Дополнительная source issue ISO-A08: spawn.rs логирует первые environment entries в CreateProcessW failure diagnostic; redact values перед любым runtime use. Остаётся открытым, наряду с pre-resume token/Job proof, rollback и bounded cleanup. Нет production trust или native isolation claim.

## Следующий compile-only hardening candidate

Точные pinned-source corrections добавляют pre-resume checks эффективного TokenIsAppContainer, ожидаемого SID equality, zero capability groups, и IsProcessInJob для owned job. ResumeThread должен сообщить previous suspend count 1. CreateProcessW errors больше не exposing environment entries. `try_wait_scope` требует root exit плюс JobObjectBasicAccountingInformation.ActiveProcesses == 0; failed queries возвращают errors, не completion. Runtime launch не включён. Это candidate checks, не native evidence: bounded failure cleanup, trusted probe, ACL rollback, executable identity и no-admin runtime controls остаются открытыми. Существующие upstream `wait`/`wait_with_output` и destruction не приняты как production APIs.

## Native canary candidate (следующий шаг)

Выделенный feature-gated CI executable копирует только себя в новый temporary read-only root, выдаёт права на отдельный writable root, и оставляет третьего sibling недоступным. Host positive controls и child read/write/denial checks используют только fixed marker files. Parent проверяет что pre-resume checks прошли, Job-wide exit, marker contents, profile deletion и удаление owned directory. Automatic upstream probe disabled; нет environment-selected helper. Narrowed writable ACEs, bounded failed-spawn cleanup и outer deadline; unresolved cleanup прерывает только disposable engineering process. Нет system ACL grants, model parsing, arbitrary paths/commands, или fallback. Это тестирует реальный patched AppContainer spawn path, но не является production trust, race-proof rollback, network/handle/GPU isolation или standard-user acceptance. Не распространять fixture. Требуется фактический Windows run.
