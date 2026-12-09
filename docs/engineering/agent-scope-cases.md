# Scope guard acceptance cases

Parent #48; task #53. These are behavioral specifications, not executed tests. No dependency on manifest syntax.

Use temporary Git repositories with a pinned base and candidate commit. Compare the full candidate diff against the authorized base; reject unknown or stale base until reauthorized. Fail closed on missing manifest, malformed paths or incomplete diff. Never execute candidate code to determine authorization.

| Case | Expected |
|---|---|
| Exact authorized file modified | Allow |
| Adjacent unauthorized file modified | Reject |
| Authorized file deleted | Allow only if deletion explicitly authorized |
| Rename from authorized to unauthorized path | Reject |
| Rename from unauthorized to authorized path | Reject |
| Copy to unauthorized destination | Reject |
| Traversal, absolute path, ambiguous separator | Reject |
| Case-fold collision on Windows | Reject |
| Symlink or submodule mode change | Reject unless explicitly authorized and reviewed |
| Path with spaces or newline | Parse NUL-delimited Git output; reject ambiguous representation |
| Two active tasks share a write path | Block second claim |
| Stale or missing base | Reject pending reauthorization |
| Candidate changes guard, CI or manifest authorization | Reject unless separately authorized by trusted base/owner |
| Missing or failed mandatory checks | Block merge |
| Empty diff | Report no-op, not completed implementation |

## Evidence
Record fixture ID, base and candidate SHA, exact changed paths and modes, expected and actual decision, validator version and exit code. Include positive and negative controls. A passing scope guard is not a functional or security acceptance gate. Owner review remains required.
