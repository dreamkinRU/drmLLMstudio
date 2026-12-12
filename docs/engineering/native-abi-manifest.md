# Stage 7.1 — native ABI inventory, observation only

The Python collector `tools/engineering/native_abi_manifest.py` gathers
read-only Windows COFF/native library SHA256, MSVC dumpbin headers and
link-member digest, CRT default-library observations and relevant CMake cache
configuration from a freshly built CPU/Vulkan target. A separate experimental
workflow uses locked dependencies, pinned Rust, required SHA preflight,
GGML_CCACHE=OFF, GGML_NATIVE=OFF, and exports **JSON only**.

## Acceptance boundaries

* Each record binds the exact source SHA, run ID and attempt. Native files must
  be regular, not symlinks; the inventory has count and byte caps and must be
  consistent. Tampering, backend/source mismatch, duplicates, unknown fields,
  and approving a cache all fail closed.
* `dumpbin /HEADERS /DIRECTIVES` and `/LINKERMEMBER:1` attempt to
  observe COFF and CRT directives. Each file separately records OBSERVED or
  UNAVAILABLE, exit code, output-size and digest; complete coverage counts
  are validated against the manifest. Unsupported files or command failures
  are marked UNAVAILABLE rather than falsely certifying ABI compatibility.
  The parser does **not** claim an exhaustive symbol inventory or definite
  CRT ABI compatibility. Raw introspection text, environment paths and
  compiler arguments are **not** published; only hashes or allowlisted
  CMake ABI settings are retained.
* `CMakeCache.txt` identity is recorded, including CMake/GGML/LLAMA options.
  Full transitive compiler command lines, linker response files, MSVC ABI
  proof, actual cross-commit signed native subjects, reproducible binary
  equivalence, CPU instruction/runtime and Vulkan driver compatibility,
  independent trusted builder and clean cross-revision restore differential
  remain unverified.
* The signature in Stage 7 concerns only experimental JSON evidence. This
  Stage 7.1 manifest is a **separate observational JSON**, not a signed
  native library and not trusted cross-revision cache provenance.
* Production compiled cache **NOT APPROVED**. No compiled target restore,
  execution of restored binaries, cache allowlist or bypass of
  TRUST-01/SEC-01/CHAT-06. `GGML_CCACHE=OFF`.

The workflow is path-filtered to this collector, its tests and workflow
definition, to avoid triggering expensive native ABI builds on unrelated
commits. A successful CI on the code commit proves only that the instrumented
observations are collected, not that ABI equivalence is established.
