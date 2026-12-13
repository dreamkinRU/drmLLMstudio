"""Cross-file invariant checks for offline Rust candidate (NOT Windows tests)."""
from pathlib import Path
import unittest

HERE = Path(__file__).parent
PIN = (HERE / 'native_file_identity.rs').read_text(encoding='utf-8')
ACL = (HERE / 'native_acl_transaction.rs').read_text(encoding='utf-8')
INJECT = (HERE / 'prepare_production_stdio_fixture.py').read_text(encoding='utf-8')


class R1IntegrationTriggerReview(unittest.TestCase):
    def test_native_r1_acceptance_tracks_g3_integration(self):
        workflow = (HERE.parents[1] / '.github/workflows/r1-native-acceptance.yml').read_text(encoding='utf-8')
        self.assertIn('integration/first-console-g3', workflow)
        self.assertIn('main', workflow)
        self.assertIn('tools/sandbox-compat/**', workflow)
        self.assertIn('crates/drm-llm/**', workflow)
        self.assertIn('DRM_R1_DISPOSABLE_ACL_PROBE: approved', workflow)
        self.assertIn('GGML_CCACHE: "OFF"', workflow)


class NativeIdentitySourceReview(unittest.TestCase):
    def test_drive_ancestors_do_not_block_unrelated_writers(self):
        start = PIN.index('fn open_directory(')
        end = PIN.index('fn open_component(', start)
        source = PIN[start:end]
        self.assertIn('.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)', source)
        self.assertNotIn('FILE_SHARE_DELETE', source.split('.share_mode(')[1].split(')')[0])
        self.assertNotIn('writable_children', source)

    def test_reopened_paths_checked_as_well_as_retained_handles(self):
        start = PIN.index('pub(crate) fn check(&self)')
        check = PIN[start:]
        self.assertIn('open_directory(&directory.path)?', check)
        self.assertIn('identity(&by_path, &directory.path, true)? != directory.id', check)
        self.assertIn('open_component(&self.worker_path)?', check)
        self.assertIn('open_component(&self.model_path)?', check)
        self.assertIn('identity(&worker_by_path, &self.worker_path, false)? != self.worker_id', check)
        self.assertIn('identity(&model_by_path, &self.model_path, false)? != self.model_id', check)

    def test_final_win32_path_spelling_normalizes_slashes(self):
        self.assertIn('fn normalized_expected_path(path:', PIN)
        self.assertIn('normalized_expected_path(path)?', PIN)
        self.assertIn('fn normalizes_windows_slashes()', PIN)
        self.assertIn('opened final path differs from staging path', PIN)

    def test_acl_capture_rejects_identical_file_ids(self):
        start = ACL.index('pub(crate) fn capture(')
        end = ACL.index('pub(crate) fn check_inventory(', start)
        part = ACL[start:end]
        self.assertIn('existing.id == next.id', part)
        self.assertIn('return Err("aliased ACL targets', part)
        self.assertLess(part.index('existing.id == next.id'), part.index('snapshots.push(next)'))

    def test_restore_submits_original_descriptor(self):
        self.assertIn('SetKernelObjectSecurity(self.file.as_raw_handle()', ACL)
        self.assertIn('DACL_SECURITY_INFORMATION, self.descriptor.0', ACL)
        self.assertIn('control != self.control', ACL)
        self.assertIn('bytes != self.bytes', ACL)

    def test_native_external_alias_and_late_inventory_negative_scenarios(self):
        suite = (HERE / 'production_stdio_acceptance.rs').read_text(encoding='utf-8')
        self.assertIn('production_stdio.external_hardlink_rejection=pass', suite)
        self.assertIn('production_stdio.new_rw_inventory_rejection=pass', suite)
        self.assertIn('std::fs::hard_link(&target, &external)', suite)
        self.assertIn('let rejected_inventory = snapshot.arm();', suite)
        self.assertIn('std::fs::remove_file(&unexpected)', suite)

    def test_external_hardlinks_and_unarmed_drop_denied(self):
        self.assertIn('info.links != 1', ACL)
        self.assertIn('check_links(&file)?', ACL)
        self.assertIn('if self.armed && !self.restored', ACL)
        self.assertIn('armed: false', ACL)

    def test_acl_readback_checks_inheritance_control(self):
        self.assertIn('DACL_CONTROL_MASK: u16 = 0x150c', ACL)
        self.assertIn('control != self.control', ACL)
        self.assertIn('bytes != self.bytes', ACL)

    def test_checked_before_spawn_and_restored_after_job(self):
        self.assertIn('NativeAclTransaction::capture(', INJECT)
        self.assertIn('_file_pin.check()?;', INJECT)
        self.assertIn('_acl_snapshot.restore_or_abort()', INJECT)
        # Ordering of the rendered injection is tested by the existing
        # PreparedUpstreamInjection.test_exact_source_injection fixture.
        self.assertIn('let state = match build_state(identity, &plan)', INJECT)



class TrustedGGUFEvidenceContract(unittest.TestCase):
    def test_digest_source_is_verified_manifest_not_untrusted_request(self):
        binding = (HERE / 'trust_binding.py').read_text(encoding='utf-8')
        self.assertIn('worker_sha256=release.worker.sha256', binding)
        self.assertIn('model_sha256=release.model.sha256', binding)
        self.assertIn('for item in release.dlls', binding)
        self.assertIn('trusted_policy_sha256=trusted_policy_sha256', binding)
        self.assertIn('pin_inventory(stage.root, components, with_acl_identities=True)', binding)
        self.assertIn('No automatic deletion:', binding)


class ProtectedWorkerCompileContract(unittest.TestCase):
    def test_native_ci_compiles_protected_worker_without_launching_it(self):
        workflow = (HERE.parents[1] / '.github/workflows/r1-native-acceptance.yml').read_text(encoding='utf-8')
        self.assertIn('--features protected-worker --bin drm-stdio-protected-worker', workflow)
        self.assertIn('r1.authenticated_release_permit=not_implemented', workflow)
        worker = (HERE.parent / 'llama-native/src/bin/drm-stdio-protected-worker.rs').read_text(encoding='utf-8')
        self.assertIn('std::env::args_os().count() != 1', worker)
        self.assertIn('serve_protected_staged_cpu(', worker)


class RealStdioSourceReview(unittest.TestCase):
    def test_real_decode_uses_pinned_model_and_interruptible_protocol(self):
        real = (HERE.parent / 'llama-native/src/bin/drm-stdio-real-worker.rs').read_text(encoding='utf-8')
        reference = (HERE.parent / 'llama-native/src/reference.rs').read_text(encoding='utf-8')
        self.assertIn('PeekNamedPipe', real)
        self.assertIn('local control close', real)
        self.assertIn('closed.store(true, Ordering::Release)', real)
        self.assertIn('serve_real_stdio_reference(', real)
        self.assertIn('pub fn serve_real_stdio_reference<', reference)
        self.assertIn('engine.backend.void_logs();', reference)
        self.assertIn('super::serve_admitted_cpu(', reference)
        self.assertIn('"drm-real-stdio-r1"', reference)
        self.assertIn('model.gguf', reference)
        self.assertNotIn('TcpListener', real)


if __name__ == '__main__':
    unittest.main()
