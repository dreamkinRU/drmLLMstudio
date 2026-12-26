# Общий семантический контракт — v0.2 PROPOSED

[Specification](../SPECIFICATION.md) · [Integration](../INTEGRATION.md). Rust — источник истины; DTO отделены от внутренних типов; выбрать ts-rs/Specta после compatibility test. Это семантическая спецификация, не финальный Rust/TS код, byte layout или DDL. Владелец контрактов и ревьюеры Core/Visual/Platform/Security должны одобрить до зависимого кода.

## Идентичность и запрос

Оpaque IDs: ArtifactId, ModelId, EngineBuildId, ProviderId, DeploymentId, LoadedInstanceId, ContextId, SessionId, MessageId, GenerationId, OperationId, ProfileId, SubscriptionId, ChallengeId. IDs не являются полномочиями. Revision — opaque optimistic concurrency token. Sequence uint64 кодируется как каноническая десятичная строка, сравнивается численно (не лексически); ноль обозначает пустой watermark; первая принятая delta seq=1. Bytes, ms, tokens/s; UTC timestamps, monotonic clocks для duration, null/unknown != zero. Нет секретов или raw file paths в широкой телеметрии.

OperationRequest дискриминирован по command: {contractVersion, operationId, command, expectedRevision?, params: CommandSpecificParams}. Command-specific typed result и error, без произвольного executor или generic unchecked params. Caller выводится из аутентифицированного IPC, не из UI claim. Queries read-only. OperationStatus {operationId, state, revision, result?, error?}; StructuredError {code, category, operationId, message, retry: safe/manual/forbidden/unknown, stateImpact, suggestedAction?, diagnosticId?}; никогда raw secret. Различать accepted от succeeded; query status авторитетен.

## Подтверждение и state machine

prepare(request) — граница submission: валидирует schema/identity/permission/resource preconditions и возвращает rejected / accepted / confirmation_required {challengeId, operationId, human-readable exact action/scope, expiresAt, expectedRevision}. Challenge связывает caller/op/canonical params hash/scope/policy revision/expected state/expiry. Доверенное взаимодействие пользователя вызывает confirm(challengeId,decision); deny/expiry терминально rejected без effect; confirm выдаёт внутреннюю one-use authorization (opaque token если транспортируется, связан и никогда не логируется). После confirm Core внутренне потребляет authorization атомарно с локальным acceptance, перепроверяет policy/revision и параметры перед effect, и планирует ту же операцию. Нет второй UI execute command: принятый prepare или confirm поступает к owned scheduler; rejected/awaiting_confirmation не может выполняться. Повторный prepare/confirm только возвращает записанный статус. Любой будущий явный prepare-only preview должен быть отдельным read-only query, не этой границей submission. Challenge сам по себе не является полномочием, UI не может создавать authorization. Повторный confirm возвращает записанный outcome, изменённые params/new revision требуют нового challenge. Cancel waiting confirmation инвалидирует challenge. Если атомарный effect охватывает внешний side effect, journal pending и reconcile, без слепого retry.

States: awaiting_confirmation → accepted или rejected/cancelled; accepted→queued/running/failed/cancelled; queued→running/failed/cancelled; running→cancelling/succeeded/failed/outcome_unknown; cancelling→cancelled/succeeded/failed/outcome_unknown. Терминальные outcomes неизменяемы; outcome_unknown имеет отдельную reconciliation record, никогда не перезаписывает оригинальные доказательства. Completion winning cancel race возвращает succeeded; cancel request accepted != stopped. Нет искусственного success на GPU timeout; эскалация только owned worker после согласованного timeout.

Idempotency: caller+operationId+canonical request fingerprint. Тот же fingerprint возвращает известное state/result; изменённый fingerprint — conflict. Durable local record и local effect в одной SQLite транзакции где возможно; external/nontransactional effect journal + reconciliation. Сохраняется across restart для durable effects. Retention/tombstones согласуются до реализации; expired ID должен быть отклонён или явно новой операцией, не молчаливым replay старого durable effect. Неизвестный paid/external outcome никогда автоматически не повторяется.

Generation state отдельен от operation state: created/streaming/stopping/completed/cancelled/failed/interrupted, terminal data revision/watermarks. User generation только после durable prompt, verified context/profile snapshot, live instance, authorization и reservation. G2 smoke изолирован от user API. При restart Core помечает незавершённую локальную generation как interrupted и reconcile worker; не перезапускать prompt автоматически.

## Операции (семантические сигнатуры)

| Command | Input | Result |
|---|---|---|
| system.get_status / hardware.get_snapshot | none | contract/build/readiness или passport/evidence |
| operations.prepare / confirm / status / cancel | typed request / challenge decision / op ID | challenge/accepted/rejected/status |
| models.register / list / inspect | broker selection + mode / filter / ModelId | registry identity + verification; descriptors |
| engines.list / capabilities | filter / build | builds + supported/unsupported/unknown reason/constraints |
| profiles.resolve | model/build/overrides | effective params/provenance/snapshot preview |
| resources.plan | artifact/build/profile/context | estimated plan revision, evidence |
| inference.load / unload | artifact/build/profile/plan / instance ID | managed operation → instance / released |
| sessions.create / list / get | typed params / filter / session | history + revision |
| inference.generate | session/instance/input/expectedRevision/profile | accepted operation + generation ID (не завершённый ответ) |
| inference.cancel / status | generation ID | cancel status / авторитетная generation |
| inference.subscribe / unsubscribe | generationId,lastSeenSeq,epoch / subscription ID | subscription + replay/snapshot barrier / ack |
| inference.snapshot | generation ID | text throughSeq, persistedSeq, epoch, status/revision |
| metrics.get_snapshot / subscribe / unsubscribe | scope, requested cadence, descriptor IDs | sampled metrics/handle + negotiated cadence |
| settings.get / patch / apply / revert | scope / typed patch+base revision / draft+expected revision / prior approved revision | effective settings/origins, validation, new revision или error |

Discovery/catalog/download/provider extensions позже; нет UI arbitrary system command. Выбор файла через broker, paths scoped. Capability yes/no/unknown плюс reason/constraints/evidence; remote API может не exposing tokenize/load/unload/metrics/cancel, без имитации. Loaded instance states: stopped/starting/initializing/ready/busy/draining/stopping/failed/recovering. Worker Supervisor reconciles фактический процесс; домен владеет логическим state, restoration не подразумевает live context.

## Stream и storage

Delta {generationId,streamEpoch,seq,appendUtf8}; Snapshot {generationId,streamEpoch,throughSeq,text,persistedThroughSeq,status,revision}. Полный валидный UTF8, численный seq; generation/epoch предотвращает смешивание старых streams. Subscribe принимает last seen seq и epoch; Core атомарно регистрирует и возвращает replay если retained, иначе snapshot barrier (throughSeq) с последующими deltas buffered; duplicate <= watermark ignore, gap request replay/snapshot, epoch change reset. Unsubscribe освобождает ресурсы. Snapshot+status revision атомарны; terminal outcome reliable/queryable независимо от телеметрии и races; если потеряно terminal notification — query status и latest snapshot. UI effect exactly once по sequence, не transport exactly-once claim. Первый доступный текст без искусственной задержки, adaptive batching затем.

End-to-end limits: max frame/output/context, per-generation ring, aggregate active canonical texts/rings, storage queue, subscriptions и diagnostics budgets. Нет unbounded append или silent truncation. Slow UI получает coalesced snapshot; не может вызвать text loss. Когда storage queue приближается к cap, применить bounded backpressure где поддерживается, иначе остановить generation со structured error; disk full/DB unavailable -> unsaved state, retain bounded text для export/retry если разрешено; никогда не заявлять persisted. Durable prompt перед user execution; adaptive checkpoints транзакционно append новых fragments и watermark; terminal status persisted отдельно когда уместно. persistedThroughSeq<=throughSeq; подтверждённая durability должна пережить covered crash tests; uncommitted tail может быть потерян. UI показывает unsaved/partial/interrupted явно.

SQLite model/artifact/engine_build/provider_ref/profile/session/message/generation/checkpoint/measurement/schema_migration/durable operation records. Единый Storage Worker сериализует writes; domain rules, foreign keys/indexes, versioned migration, точные DDL/durability settings CORE-03. Нет raw secrets; vault refs. Recovery backup API не raw WAL copy.

## Worker и artifact boundary

Hybrid Framed Protocol: версионированный bounded JSON control, UTF8 data frames (generation ID, sequence, length), identity/version/capability handshake. Валидировать size перед allocating, encoding, truncated/oversize/duplicate/reorder. Control независим или имеет гарантированный priority так что flooding не может блокировать cancel; stdout protocol only, stderr bounded; allowlisted IPC handles. Header/endianness/magic/timeouts/bounds точные LLM-01. DPS JSON-RPC отдельно. Проверять точный binary/provenance и effective dependencies перед execution; model file trust отдельно. File identity + фактически открытый handle; когда backend reopens path или maps by name, проверять финальный открытый object или protected staging + restrict mutation/replace, reparse checks, invalidate stale evidence. Нет claim что hash alone предотвращает mutation. Если safe identity/containment не может быть установлена — reject. Нет обязательной giant model copy; использовать protected staging только когда нужно и одобрено.

## Settings, resources и telemetry

ExecutionSnapshot immutable: artifact identity/hash status, engine/build/backend, tokenizer/template rev, context budget, фактические params/provenance, placement, policy/profile revisions, seed если поддерживается; reproducible config != deterministic output. ResourcePlan estimates, observed snapshot, uncertainty, evidence, expiry/revision; ReservationId internal atomic перед effect. TelemetryDescriptor {metricId, scope, unit, source, supportedCadences, validity}; sample {value|null, sampledAt, status: measured/estimated/unknown/stale, evidenceRef?}; нет zero substitution. Core/Platform владеют observation, read-only UI. Subscribe с negotiated max cadence, lifecycle, bounded fanout; stop on hidden/unmounted где разрешено, coalesce metrics не errors/terminal. Render budget hint {revision, scope, maxUpdateCadence?, workloadPressure, measuredAt, freshness}; advisory, не authority для изменения inference. Visual владеет invisible optimization в рамках approved profile, без automatic visible changes или model settings. Settings get effective value+layer/origin/revision, typed patch to draft, validate policy/capability, apply с expected revision атомарно где возможно, revert к approved compatible version; conflicts возвращают current revision, без silent overwrite. Разделять Visual prefs и Core execution policy; только будущие requests, active snapshots не изменены.

G0 принимает semantic version, role sign-offs и golden fixture plan; G1/G2 implement/generated TS/byte wire/DDL tests. Точные numeric budgets и toolchain TBD перед зависимым кодом. Все runtime tests NOT RUN.

## Submission и fixture clarifications

Каждый read/status/replay/dedup/confirm/cancel авторизован для фактического caller перед раскрытием stored operation state. Владение OperationId не является permission доступа. Все mutating convenience entrypoints разделяют одну submission/policy boundary, без прямого bypass. Failed durable local commit не может вернуть success. Sequence — каноническое unsigned 64-bit decimal, нет leading zeros кроме zero; reject overflow; сравнивать точно, не JS Number. См. [golden fixture plan](FIXTURE_PLAN.md).
