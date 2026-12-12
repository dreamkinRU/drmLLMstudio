# Cross-branch ownership proposal

Proposed scope, not CODEOWNERS or authorization. Unknown paths require review. Shared paths require joint domain and integration approval. No unilateral changes to shared gates or trust contracts.

Domains: #157 CI evidence/preflight/cache policy; #154 RC1 integration; #158 cancellation lifecycle; #160 stacked R1 Windows trust/ACL acceptance; #153 session protocol; #152 P0 build fixes; #133 P0 integration/orchestration/recovery; #155 agent CAS/lease/backend. Each PR is forbidden to modify other domains without explicit approval. #157 must not modify product source, R1 docs, orchestration or agent leases.

## Frozen legacy #157 product paths
- apps/desktop/src-tauri/build.rs
- apps/desktop/src-tauri/src/main.rs
- tools/llama-native/examples/vulkan_probe.rs
- tools/llama-native/src/lib.rs
- tools/llama-native/src/reference.rs
- tools/sandbox-compat/src/bin/drm-sandbox-fixture.rs

## Shared paths (joint review)
- .github/workflows/core-candidate.yml: 157, 154, 153, 152
- .github/workflows/desktop-candidate.yml: 157, 154, 152
- .github/workflows/engineering-ab-cache.yml: 157, 154, 152
- .github/workflows/llama-native.yml: 157, 154
- .github/workflows/sandbox-compat.yml: 157, 154
- .github/workflows/vulkan-candidate.yml: 157, 154
- apps/desktop/src-tauri/build.rs: 157, 158
- apps/desktop/src-tauri/src/main.rs: 157, 154, 158, 133
- tools/llama-native/src/lib.rs: 157, 154, 133
- tools/llama-native/src/reference.rs: 157, 154, 160
- tools/sandbox-compat/src/bin/drm-sandbox-fixture.rs: 157, 154
- .github/workflows/engineering-main-smoke.yml: 154, 152
- .github/workflows/engineering-telemetry.yml: 154, 152
- .github/workflows/visual-browser.yml: 154, 152, 133
- crates/drm-composition/src/lib.rs: 154, 158, 153, 133
- crates/drm-composition/src/llm_session.rs: 154, 153
- crates/drm-llm/src/lib.rs: 154, 158, 153
- crates/drm-llm/src/protocol.rs: 154, 158, 153, 152, 133
- crates/drm-llm/src/session.rs: 154, 158, 153
- crates/drm-runtime/src/worker.rs: 154, 158, 153, 133
- docs/engineering/R1_AGENT_HANDOFF.md: 154, 160
- docs/engineering/R1_EVIDENCE_LEDGER.md: 154, 160
- docs/engineering/R1_NATIVE_ACCEPTANCE_PLAN.md: 154, 160
- crates/drm-composition/tests/durable_chat.rs: 158, 133
- scripts/check_core_architecture.py: 158, 152, 133
- tools/llama-native/Cargo.toml: 160, 133
- apps/desktop/src-tauri/Cargo.lock: 152, 133
- crates/drm-runtime/src/transport.rs: 152, 133

## Exclusive path candidates (observed PR diff, not blanket permission)
### PR #157
- .github/ci/check_environment.py
- .github/ci/preflight.py
- .github/workflows/engineering-cache-identity.yml
- .github/workflows/engineering-cache-observe.yml
- .github/workflows/engineering-ci-evidence.yml
- .github/workflows/engineering-ci-final.yml
- .github/workflows/engineering-compiled-cache-protocol.yml
- .github/workflows/engineering-compiled-cache-transport.yml
- .github/workflows/engineering-cross-revision-attestation.yml
- .github/workflows/engineering-native-abi-manifest.yml
- .github/workflows/engineering-native-dependency-experiment.yml
- .github/workflows/engineering-signed-provenance.yml
- docs/engineering/api-collection-metrics.md
- docs/engineering/ci-ab-evidence-registry.md
- docs/engineering/final-collector-optimization.md
- docs/engineering/native-abi-manifest.md
- docs/engineering/native-experiment-dispatch-policy.md
- docs/engineering/signed-provenance-abi.md
- tools/engineering/api_collection_metrics.py
- tools/engineering/cache_ab.py
- tools/engineering/cache_identity.py
- tools/engineering/ci_evidence.py
- tools/engineering/collect_cache_identity.py
- tools/engineering/collect_ci_evidence.py
- tools/engineering/compiled_cache_experiment.py
- tools/engineering/compiled_cache_transport.py
- tools/engineering/cross_revision_attestation.py
- tools/engineering/finalize_ci_evidence.py
- tools/engineering/github_http_diagnostics.py
- tools/engineering/github_timing.py
- tools/engineering/native_abi_manifest.py
- tools/engineering/native_dependency_cache.py
- tools/engineering/native_dispatch_probe.py
- tools/engineering/signed_provenance_policy.py
- tools/engineering/test_api_collection_metrics.py
- tools/engineering/test_cache_ab.py
- tools/engineering/test_cache_identity.py
- tools/engineering/test_ci_evidence.py
- tools/engineering/test_ci_preflight.py
- tools/engineering/test_collect_cache_identity.py
- tools/engineering/test_collect_ci_evidence.py
- tools/engineering/test_compiled_cache_experiment.py
- tools/engineering/test_compiled_cache_transport.py
- tools/engineering/test_cross_revision_attestation.py
- tools/engineering/test_finalize_ci_evidence.py
- tools/engineering/test_github_http_diagnostics.py
- tools/engineering/test_native_abi_manifest.py
- tools/engineering/test_native_dependency_cache.py
- tools/engineering/test_native_dispatch_probe.py
- tools/engineering/test_native_experiment_scheduler.py
- tools/engineering/test_signed_provenance_policy.py

### PR #154
- AGENTS.md
- crates/drm-llm/src/launcher_exchange.rs
- crates/drm-llm/src/pipe_transport.rs
- crates/drm-storage/src/lib.rs
- tools/llama-native/src/admission.rs
- tools/llama-native/src/bin/drm-llama-reference.rs
- tools/llama-native/src/request.rs
- tools/sandbox-compat/Cargo.lock
- tools/sandbox-compat/native_fixture.rs
- tools/sandbox-compat/prepare_native_fixture.py
- tools/sandbox-compat/production_launcher.rs
- tools/sandbox-compat/test_verify_components.py
- tools/sandbox-compat/verify_components.py

### PR #158
- .github/workflows/cancel-webview.yml
- apps/desktop/src-tauri/capabilities/diagnostics.json
- apps/desktop/src/main.tsx
- crates/drm-contracts/src/dto.rs
- crates/drm-contracts/tests/dto.rs
- crates/drm-llm/tests/session.rs
- crates/drm-platform/src/trust.rs
- crates/drm-platform/src/windows_acl.rs
- crates/drm-policy/src/lib.rs
- packages/contracts/enums.generated.ts
- tests/cancel-webview-probe.tsx

### PR #160
- .github/workflows/r1-native-acceptance.yml
- docs/engineering/R1_11_NATIVE_PATH_AND_DACL_REVIEW.md
- tools/llama-native/src/bin/drm-stdio-fixture-worker.rs
- tools/llama-native/src/bin/drm-stdio-real-worker.rs
- tools/sandbox-compat/acl_transaction.py
- tools/sandbox-compat/native_acl_transaction.rs
- tools/sandbox-compat/native_file_identity.rs
- tools/sandbox-compat/native_release_boundary.rs
- tools/sandbox-compat/prepare_production_stdio_fixture.py
- tools/sandbox-compat/prepare_upstream.py
- tools/sandbox-compat/production_stdio_acceptance.rs
- tools/sandbox-compat/production_stdio_acceptance_bin.rs
- tools/sandbox-compat/run_production_stdio_acceptance.ps1
- tools/sandbox-compat/stage_production_stdio.py
- tools/sandbox-compat/staging_preflight.py
- tools/sandbox-compat/test_acl_transaction.py
- tools/sandbox-compat/test_r1_native_contract_review.py
- tools/sandbox-compat/test_r1_native_integration.py
- tools/sandbox-compat/test_r1_teardown_contract.py
- tools/sandbox-compat/test_trust_staging.py
- tools/sandbox-compat/test_windows_staging.py
- tools/sandbox-compat/trust_binding.py
- tools/sandbox-compat/trust_manifest.py
- tools/sandbox-compat/windows_acl_backend.py
- tools/sandbox-compat/windows_staging.py

### PR #153


### PR #152


### PR #133
- .github/workflows/agent-diagnostic.yml
- .github/workflows/engineering-benchmark-report.yml
- Cargo.lock
- crates/drm-composition/Cargo.toml
- crates/drm-composition/src/durable_chat.rs
- crates/drm-contracts/src/lib.rs
- crates/drm-runtime/src/lib.rs
- diagnostics/agent-smoke/batch_runner.py
- diagnostics/agent-smoke/checkpoint_store.py
- diagnostics/agent-smoke/durable_cycle.py
- diagnostics/agent-smoke/probe.txt
- diagnostics/agent-smoke/test_batch_runner.py
- diagnostics/agent-smoke/test_checkpoint_store.py
- diagnostics/agent-smoke/test_cycle.py
- diagnostics/agent-smoke/test_durable_cycle.py
- docs/engineering/EXECUTION_RECOVERY.md
- tools/engineering/benchmark_journal.py
- tools/engineering/benchmark_summary.py
- tools/engineering/cas.py
- tools/engineering/cgroup_limits.py
- tools/engineering/execution_authorization.py
- tools/engineering/execution_host.py
- tools/engineering/execution_journal.py
- tools/engineering/execution_lock.py
- tools/engineering/execution_recovery.py
- tools/engineering/mcp_bridge.py
- tools/engineering/orchestrator.py
- tools/engineering/pr_report_guard.py
- tools/engineering/recovery_artifacts.py
- tools/engineering/scheduler.py
- tools/engineering/smoke_orchestrator.py
- tools/engineering/telemetry_meter.py
- tools/engineering/telemetry_store.py
- tools/engineering/telemetry_summary.py
- tools/engineering/test_authorization_audit_failure.py
- tools/engineering/test_authorization_overflow.py
- tools/engineering/test_benchmark_summary.py
- tools/engineering/test_cas.py
- tools/engineering/test_cgroup_limits.py
- tools/engineering/test_execution_authorization.py
- tools/engineering/test_execution_host_deadline.py
- tools/engineering/test_execution_host_shutdown.py
- tools/engineering/test_execution_journal.py
- tools/engineering/test_host_admission_state.py
- tools/engineering/test_host_approval_snapshot.py
- tools/engineering/test_host_dispatch_snapshot.py
- tools/engineering/test_mcp_bridge.py
- tools/engineering/test_mcp_diagnostic_failure.py
- tools/engineering/test_orchestrator.py
- tools/engineering/test_pr_report_guard.py
- tools/engineering/test_recovery_artifacts.py
- tools/engineering/test_report_publication.py
- tools/engineering/test_resource_orchestrator.py
- tools/engineering/test_scheduler.py
- tools/engineering/test_telemetry_batch.py
- tools/engineering/test_telemetry_error_note.py
- tools/engineering/test_telemetry_meter_result.py
- tools/engineering/test_telemetry_pagination.py
- tools/engineering/test_telemetry_store_init.py
- tools/engineering/test_telemetry_store_snapshot.py
- tools/engineering/test_telemetry_streaming.py
- tools/engineering/test_testing_center_import.py
- tools/engineering/testing-center.html
- tools/llama-native/Cargo.lock

### PR #155
- tools/engineering/CAS-PROBE.md
- tools/engineering/agent_cas_ledger.py
- tools/engineering/agent_github_backend.py
- tools/engineering/agent_lease.py
- tools/engineering/agent_lease_store.py
- tools/engineering/test_agent_cas_ledger.py
- tools/engineering/test_agent_github_backend.py
- tools/engineering/test_agent_lease.py
- tools/engineering/test_agent_lease_store.py

Guard must fail closed on unknown paths, renames, deletions and stale base/head. Existing frozen changes require separate review; no automatic revert.
