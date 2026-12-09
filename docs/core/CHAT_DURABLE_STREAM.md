# Chat stream candidate — durable prefix and wire v2

Native reference generation already passed in PR #10. This change builds the next trusted-host state path without enabling user inference or changing Visual source.

- Worker framing v2 carries the required terminal sequence watermark. Version 1 fails negotiation rather than silently accepting completion without text. No deployed worker uses the earlier DRMF v1 (fixed reference fixture uses DRMREF1). The external DTO contract remains unchanged.
- Core composition durable chat accepts the existing normalized Delta and terminal control after trusted worker authentication. Exact generation/epoch/sequence, bounded text and 65,536 checkpoints. SQLite StartGeneration/Checkpoint/Finish receipts are required before publishing a new durable prefix or terminal status. Independent terminal can arrive early, cancellation races preserve the actual result, verified interruption keeps committed text. Storage uncertainty seals the coordinator; no blind retry.
- Tests use actual SQLite worker and synthetic frames, not a model or live UI. The coordinator is synchronous and must run off UI thread. No new dependency or changed permissions, no Visual edits, no network/SDK changes.
- Remaining integration: protected production worker transport, wire-to-DTO mapping, actual live streamed tokens, generation authorization, durable epoch recovery, automatic crash recovery, UI and real device validation. The fixed reference engineering model is not a user model load permit.
