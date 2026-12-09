# Local executor v1 (Epic #25)

Create a JSON task file outside the clean repository worktree:

    {"schema":1,"task":"core-tests","runs":1,"timeout_seconds":900}

Run from the worktree:

    python tools/engineering/executor.py ../task.json --output ../engineering-results

Supported task IDs: core-tests (cargo test --workspace --locked) and web-gateway-tests (node --test apps/web-lite/gateway/gateway.test.mjs).
The protocol accepts no arbitrary commands, environment overrides or working directories.
Exit codes: 0 passed, 1 execution/measurement failure, 2 rejected task. The result is JSON; detailed logs remain local.

Trust boundary: manually invoked CLI for trusted code and trusted PATH only. An allowlist does not sandbox Cargo build scripts, tests or Node code. Do not expose this CLI as a remote service or execute untrusted PRs on the host. Process-tree containment, resource accounting, isolated worktrees, authentication, cancellation, and cache are follow-up requirements. Timeout currently inherits the baseline runner's direct-child limitation.

CI inherits the baseline telemetry workflow; it discovers test_executor.py automatically.
