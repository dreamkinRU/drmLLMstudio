# Golden contract fixture plan — proposed
[Contracts](CONTRACTS.md) · [Requirements](../REQUIREMENTS.md) · [Tasks](../product/TASKS.md) · [Acceptance](../quality/ACCEPTANCE.md).
32 stable case IDs, semantic scenarios and expected assertions. NOT RUN; not executable Rust/TS tests yet. Exact DTO/error codes, canonical fingerprint encoding and generator chosen in CORE-02; wire bytes in LLM-01; durable storage in CORE-03. Cases use synthetic identities/data, controlled clock and deterministic event ordering; concurrent cases also need real stress tests. No fixture may substitute for native Windows/GPU/inference evidence.

| Case | Family | Task | Requirement | Scenario | Expected |
|---|---|---|---|---|---|
| FX-OP-01 | T-OP | CORE-02 | REQ-003 | Same authorized caller, same operationId and fingerprint twice | One acceptance and at most one effect; repeat returns recorded status |
| FX-OP-02 | T-OP | CORE-02 | REQ-003 | Same operationId, different payload | Conflict; original effect unchanged |
| FX-OP-03 | T-OP | CORE-05 | REQ-030 | Caller B queries/confirms/cancels A operation without grant | Deny without revealing A's private operation details |
| FX-OP-04 | T-OP | CORE-05 | REQ-030 | Deny, expire or cancel confirmation | No effect; replay cannot authorize |
| FX-OP-05 | T-OP | CORE-05 | REQ-030 | Policy/state revision changes before confirmation | Stale challenge rejected; new submission required |
| FX-OP-06 | T-OP | CORE-02 | REQ-003 | Concurrent duplicate submission and confirmation | At most one durable acceptance and effect |
| FX-OP-07 | T-OP | CORE-02 | REQ-003 | Unknown version/command, missing field, direct mutation bypass | Typed reject; no effect or unguarded path |
| FX-OP-08 | T-OP | CHAT-06 | REQ-047 | Cancel races completion | Single terminal outcome; accepted cancellation is not stop proof |
| FX-OP-09 | T-DB | CORE-03 | REQ-010 | Crash after local durable mutation before reply | Recorded result recovered; effect once in covered transaction |
| FX-OP-10 | T-DOM | DOM-02 | REQ-045 | External paid response lost | outcome_unknown; no automatic retry |
| FX-ST-01 | T-STREAM | CHAT-01 | REQ-009 | Deltas 1,2,2,3; duplicate 2 | Text 1+2+3 exactly once |
| FX-ST-02 | T-STREAM | CHAT-01 | REQ-009 | Delta 3 with 2 absent | No blind append; replay/snapshot |
| FX-ST-03 | T-STREAM | CHAT-01 | REQ-009 | Reconnect after ring eviction while generation continues | Atomic snapshot barrier then ordered deltas |
| FX-ST-04 | T-STREAM | CHAT-01 | REQ-009 | Old epoch event after new authoritative snapshot | Old epoch ignored |
| FX-ST-05 | T-STREAM | CHAT-01 | REQ-009 | Sequences 9007199254740992 then 9007199254740993 | Exact uint64 ordering, no JS Number precision loss |
| FX-ST-06 | T-STREAM | CHAT-01 | REQ-009 | Terminal notification lost | Status/snapshot returns authoritative terminal result |
| FX-ST-07 | T-STREAM | CHAT-05 | REQ-047 | Slow UI/storage, queue cap, disk full | Bounded backpressure or stop; unsaved/partial visible |
| FX-ST-08 | T-DB | CHAT-05 | REQ-010 | Crash after persistedThroughSeq=2, displayed=3 | Durable 1..2 restored; tail may be lost, interrupted |
| FX-ST-09 | T-CHAT | CHAT-06 | REQ-047 | Missing durable prompt, invalid context or reservation denied | Reject before execution; no G2 user bypass |
| FX-ST-10 | T-CHAT | CHAT-04 | REQ-013 | Profile changed during active generation | Active snapshot unchanged |
| FX-CAP-01 | T-CROSS | LLM-02 | REQ-004 | Capability unknown/unsupported | Reason visible; no fake capability |
| FX-MET-01 | T-UI | VIS-INT-01 | REQ-048 | GPU metric unavailable/stale; unsubscribe | Not zero; freshness shown; resource released |
| FX-MET-02 | T-UI | VIS-REND | REQ-048 | Render budget pressure during inference | Advisory only; no unauthorized inference/visible changes |
| FX-CFG-01 | T-OP | CORE-02 | REQ-048 | Apply r1 draft after r2 committed | Revision conflict; no overwrite |
| FX-CFG-02 | T-OP | CORE-05 | REQ-030 | Visual/Evolution attempts protected setting change | Denied; policy cannot weaken |
| FX-CFG-03 | T-UI | VIS-BASE | REQ-027 | Invalid .drmskin/incompatible rollback | Draft error; active LKG retained |
| FX-WIR-01 | T-WIRE | LLM-01 | REQ-008 | Oversize/truncated/malformed UTF8/unsupported version | Bounded rejection before allocation |
| FX-WIR-02 | T-WIRE | LLM-01 | REQ-008 | Data flood while cancel pending | Bounded control priority |
| FX-ISO-01 | T-SUPPLY | TRUST-01 | REQ-006 | Unverified executable/effective dependency | No execution including isolation probe |
| FX-ISO-02 | T-ISO | SEC-01 | REQ-031 | Required policy unsupported/token/job proof fails | Fail closed; no downgrade |
| FX-ISO-03 | T-MODEL | LLM-03 | REQ-015 | Reparse/replace/reopen model after verification | Reject or reverify actual opened identity |
| FX-RES-01 | T-RES | CORE-07 | REQ-019 | Concurrent admissions exceed logical budget | At most allowed reservation, release once |

## Required fixture metadata
caseId, semanticContractVersion, initialState, ordered actions, expected authoritative state/effects/errors, test environment, actual evidence. Generated TS and Rust fixtures checked against same contract; exact enum/field compatibility and serialization fixed before dependent code. Sequence strings canonical uint64 decimal, no leading zeros except zero, reject overflow. Golden changes reviewed; no secrets/real paths. Runtime assertions, commands, test logs and independent sign-off recorded in linked Issues/PR.