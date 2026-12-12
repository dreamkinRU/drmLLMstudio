# R1.11 — offline native identity and ACL alias review

Repository: dreamkinRU/drmLLMstudio, PR #154, expected HEAD `57231a320393c2cbabccfe5b0c67e22af6432b5e`, base `cf6b3f1bbb39f11a63779ca747834334995f5edd`, Open/Draft. No GitHub writes and no CI runs authorized under prior explicit constraints.

## Independently identified source defects and local fixes

1. `native_file_identity.rs::open_directory()` previously opened **every ancestor of staging, including the drive root**, with `FILE_SHARE_READ` only (except `rw`). Denying `FILE_SHARE_WRITE` on broad ancestors could affect unrelated host file operations. It now uses `FILE_SHARE_READ | FILE_SHARE_WRITE` for all pinned directories and intentionally omits `FILE_SHARE_DELETE` to discourage path replacement. This does **not** make directory contents immutable; explicit inventory checks remain necessary. Win32 behavior has **not** been executed or proven.
2. `PinnedLaunchFiles::check()` previously checked retained handles and directory names, but did not open the current pathname again and compare the resulting File ID. Retained handles alone do not prove the name points to the object. It now reopens each directory and both components with no reparse traversal, compares Volume Serial Number + 128-bit File ID against pinned handles, and refuses mismatches. Existing RO/root inventory checks remain in place. The hash-gated launcher injection already calls `check` before spawn and after Job teardown.
3. `NativeAclTransaction::capture()` previously allowed the *same* Volume ID/File ID to occur under two distinct ACL snapshot paths (e.g., hard links or aliased entries), risking multiple restoration operations of the same security object. It now refuses duplicate identities before any grant.
4. Added `test_r1_native_contract_review.py` with four portable source-invariant tests; existing source-injection and Python mock tests retained.

## Evidence available in this environment

- Exact original Cargo baseline Git blob is `05995862d9979b57513da4fdd9c22ddf85aa0348`. Source patch validated relative to this baseline, **not** to the full 412-object GitHub repository.
- 89 Python tests passed before packaging. They validate Python behavior/source invariants and injection, NOT Win32 ABI, Rust typecheck, Windows ACL, actual Job, real DRMF stream, or inference.
- `cargo` and `rustc` absent; HTTPS download from `static.rust-lang.org` failed DNS resolution. No toolchain or Windows runner can be operated locally.
- Recorded historic GitHub CI critical path **418.534s**, total runner time **1602.924s**; new CI runs **0**.

## Remaining release blockers

1. Native policy verification, trusted code-signing/key anchor, source/build/SBOM/provenance and revocation freshness, authenticated DLL inventory, and unforgeable single-use LaunchPermit are **not implemented**. Current `native_release_boundary.rs` is an uninstantiable type skeleton. The `launch_verified` candidate still receives digests from its internal caller and is not authorized product API. **TRUST-01 partial.**
2. Upstream `build_state` uses recursive, pathname-based `rappct::acl::grant_to_package`; native DACL snapshots and best-effort rollback exist as offline candidate only. No Windows ACL inheritance/concurrent writes, object ownership, exact profile SID, all failure path and quarantine acceptance. **SEC-01 partial.**
3. Production DRMF worker in R1 candidate is synthetic, fixed text, not actual llama inference, and advertises Cancel without a demonstrated post-Generate cancellation implementation. Real GGUF generation and user history/admission checks are absent; cannot pass LLM/CHAT readiness.
4. Rust Windows compile/link and independent execution evidence are **NOT RUN**. Need controlled Windows test branch, explicit authorization for GitHub publication and CI, exact run/job/log/source commit, and full teardown evidence. Release stays **BLOCKED** and PR **Draft**.

## Explicit scope

Local-only R1.11 candidate. Do not merge PR, edit main or base branch, remove Draft, or assert release readiness. The new handle-sharing and pathname-reopening rules are provisional until they compile and run on Windows. The source-injection workflow still requires a disposable, uniquely owned staging area and explicit CI opt-in.
