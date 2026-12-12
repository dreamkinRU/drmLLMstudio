# Agent execution protocol — diagnostic candidate

Observed: 20 connector calls in one execution block succeeded; call 21 terminated the block. A new block resumed successfully. This is not a GitHub permission failure.

- Budget at most 10 connector calls per block, including verification and checkpoint writes. Continue in another block in the same turn when available.
- Persist completed IDs, pending IDs, branch and last verified commit after each mutation or bounded batch. On restart, read the checkpoint and actual branch head; reconcile ambiguous writes before retrying.
- Catch ordinary API errors per operation. Do not retry permanent 404/422 blindly. For transient failures use bounded retries. A host-level termination may bypass catch.
- Atomic writes: GET /repos/{owner}/{repo}/git/commits/{sha}; parse result.content JSON; validate tree.sha; create tree with base_tree_sha; create commit with verified parent; update only the diagnostic branch with expected_sha and force=false; verify diff and ref.
- Never use main as a write target in diagnostics. Never merge PR 115.
- CI: distinguish successful API reads, absent runs, pending runs and actual successful tests.
- No guarantee of multi-minute or cross-session execution. Report unresolved work and last checkpoint explicitly.

Evidence: D16 30/30 across two blocks; D17 404/422 recovery; D18 tree SHA recovered; D19 ed93cc4 atomic commit; D20 existing run 48496319696 logs retrieved; D21 checkpoint dba8098 read back. D22 wall-clock limit not isolated. D23 this candidate protocol is documentation, not a change to ChatGPT runtime.
