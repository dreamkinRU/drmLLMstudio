# Local engineering baseline (Epic #25)

Python 3.10+ and Git; no additional dependencies. Run from a clean worktree.
Use an output directory outside the repository.

    python tools/engineering/measure.py --output ../engineering-results --phase warm --runs 5 -- cargo test --workspace --locked

For cold measurements, reset the relevant build/dependency state externally before each invocation, use --phase cold --runs 1, and retain each report. The phase is a user-supplied label, not a verified cache state. Record toolchain versions, hardware and reset procedure separately. Use at least 20 comparable observations for meaningful p95 estimates. Do not mix different commits, commands or environments.

Reports contain elapsed wall time, exit status, log bytes, commit and command digest. Failed or incomplete series have null percentiles. Full logs stay local and may contain sensitive output; do not upload them automatically.

This is a trusted local CLI, not a remote executor. It does not sandbox commands or guarantee descendant-process termination on timeout. CPU/RAM/GPU, disk, verified environment fingerprints, cache metrics and token accounting are future work. No test skipping or cache reuse is enabled by this PR.
