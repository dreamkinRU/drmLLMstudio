# REF-BASE / fixed CPU reference fixture

This is a test-only milestone after the successful AppContainer canary in [PR 7](https://github.com/dreamkinRU/drmLLMstudio/pull/7). It is not approval for user-selected models, worker distribution or full SEC/TRUST acceptance.

- Model: [stories260K.gguf, exact published revision](https://huggingface.co/ggml-org/tiny-llamas/blob/def3e2dd70df35ecbf6403ea347de4c5977220c1/stories260K.gguf). Published pointer: 1,185,376 bytes; SHA256 047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b. Original [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas) model card MIT. GGUF conversion repository does not establish additional redistribution rights; no model redistribution.
- Fixture: fixed same-job worker, hash and copy evidence, temporary read-only model, AppContainer token/Job pre-resume checks, ordinary file canary first, job memory 512 MiB and max one process, fixed control pipe request, no arbitrary prompt/path accepted, bounded whole-scope exit and profile/directory cleanup.
- CPU profile: 256 context, 64 batch, two threads, 24 new tokens, greedy, prompt "Once upon a time", mmap disabled for the tiny fixture. Pre-start cancellation checked. Real model load and native decode, model unloaded before result. Host reads at most 8193 bytes and verifies counts/timing invariants and unchanged model bytes. Metrics separate model load from decode-candidate TTFT (includes tokenization/context creation), not a full app latency benchmark.
- Does not prove production executable/DLL provenance, no-admin owner hardware, arbitrary model registration, independent control/data streams, cancellation inside native calls, streaming, GPU compute, safe persistent grants or crash recovery. Reference model data is fixed and downloaded only in engineering CI, not shared compiled caches or releases.

CI must pass before any claim of actual generated text. No Linux, no change to shared CI cache security policy.
