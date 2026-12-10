# Execution recovery

The local engineering orchestrator accepts `--resume <plan-directory>` with the original plan, repository revision, worker count and resource policy. The directory must be a direct child of the output directory.

Recovery validates configuration, transaction records and SHA-256 artifact manifests. Only verified successful tasks are reused. An uncertain task directory, torn record or changed artifact causes recovery to fail closed. Do not delete these records to bypass validation.

A source is claimed once. If interrupted after claiming, inspect its `resume-claimed` file for the successor directory and resume that successor after the active process has exited. Keep the output directory private to trusted local operators.

The journal is flushed before dependent tasks are released. POSIX directory metadata is synchronized; equivalent Windows directory durability and physical power-loss guarantees are not established. Tool fingerprints cover executable paths and contents, not every transitive toolchain dependency.

Run engineering tests with `python -m unittest discover -s tools/engineering -p "test_*.py" -v`. The journal benchmark is `python tools/engineering/benchmark_journal.py`; its synthetic measurements are not end-to-end application benchmarks.
