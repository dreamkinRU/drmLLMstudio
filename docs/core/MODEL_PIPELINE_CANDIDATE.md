# Model pipeline core candidate

Parallel source preparation while fixed isolated reference inference runs. Three bounded primitives, not new UI endpoints:

- LLM model registry: existing trusted read-only File, 24-byte header recognition, streaming SHA-256 up to 512 GiB, cooperative cancellation, 256 registered references, content deduplication and explicit revalidation. Synthetic tests only; does not establish full model validity, file path trust, immutable staging, durable catalog or actual load authorization. Caller must hold a protected broker handle; no arbitrary UI path is accepted.
- Hybrid placement: uses explicit per-layer footprint and known available RAM/backend GPU budget, manual last-N layers, headroom and existing ResourceGovernor; never treats total DXGI dedicated VRAM as free, software adapter as compute, or silently changes requested layers. Conservatively reserves all host weights until measured staging evidence exists.
- Generation transcript: bounded ordered UTF-8 frames, exact generation/sequence, terminal watermark and cancellation race. Current v1 terminal lacks final watermark; integration needs a versioned transport contract and SQLite checkpoint receipts. No synthetic chat exposed to user.

No changes to Visual, trust permissions, or shared cache policy. Windows CI validates the existing Core plus new tests. Actual model, worker and native GPU tests tracked separately. The lock adds the already resolved sha2 0.10.9 to drm-llm; no dependency version change.
