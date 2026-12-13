"""Portable negative and source-contract tests; NOT native Windows acceptance."""
from datetime import datetime, timezone
from pathlib import Path
MOCK_LAUNCHER = (b'// mock production source\n'
                 b'fn verify_digest(path: &Path, expected: [u8; 32]) {}\n'
                 b'    let _model_guard = verify_digest(&model, model_sha256)?;\n'
                 b'    let state = build_state(identity, &plan).map_err(err)?;\n'
                 b'        let child = spawn::spawn(&sandbox, worker.into(), Vec::new(), true,\n'
                 b'    drop(live_child);\n    drop(sandbox);\n    let deleted = profile.delete().map_err(err);\n')
from tempfile import TemporaryDirectory
import hashlib
import os
import unittest
from unittest.mock import patch

from acl_transaction import RollbackFailed, grant_transaction
from windows_staging import _WindowsAPI, pin_inventory
from windows_acl_backend import WindowsAclBackend, validate_appcontainer_sid, validate_acl_scope
from trust_binding import verify_release_metadata, stage_and_pin_release
from prepare_production_stdio_fixture import prepare, _git_blob_sha, InjectionRollbackFailed
from test_trust_staging import COMMIT, NOW, SBOM, digest, manifest, encoded, policy_payload

HERE = Path(__file__).parent


class LocalSecurityContract(unittest.TestCase):
    def test_external_policy_anchor(self):
        m = encoded(manifest())
        policy = encoded(policy_payload(digest(m)))
        p, r = verify_release_metadata(policy, m, SBOM,
             trusted_policy_sha256=digest(policy), expected_source_commit=COMMIT, now_utc=NOW)
        self.assertEqual(p.policy_sha256, digest(policy))
        self.assertEqual(r.approved_manifest_sha256, digest(m))

    def test_external_policy_anchor_rejects_mutation(self):
        m = encoded(manifest()); original = encoded(policy_payload(digest(m)))
        bad = original + b' '
        with self.assertRaisesRegex(ValueError, 'unapproved policy'):
            verify_release_metadata(bad, m, SBOM,
                 trusted_policy_sha256=digest(original), expected_source_commit=COMMIT, now_utc=NOW)

    def test_external_policy_rejects_wrong_commit(self):
        m = encoded(manifest()); policy = encoded(policy_payload(digest(m)))
        with self.assertRaisesRegex(ValueError, 'source commit'):
            verify_release_metadata(policy, m, SBOM,
                 trusted_policy_sha256=digest(policy), expected_source_commit='b'*40, now_utc=NOW)

    def test_external_policy_rejects_tampered_sbom(self):
        m = encoded(manifest()); policy = encoded(policy_payload(digest(m)))
        with self.assertRaisesRegex(ValueError, 'SBOM'):
            verify_release_metadata(policy, m, b'tampered',
                 trusted_policy_sha256=digest(policy), expected_source_commit=COMMIT, now_utc=NOW)

    @unittest.skipIf(os.name == 'nt', 'non-Windows fail-closed test')
    def test_no_staging_without_native_windows(self):
        with self.assertRaises(OSError):
            with stage_and_pin_release(b'policy', b'manifest', b'sbom', {}, Path('/tmp/do-not-create'),
                  trusted_policy_sha256='0'*64, expected_source_commit=COMMIT, now_utc=NOW):
                self.fail('unexpected authorization')

    @unittest.skipIf(os.name == 'nt', 'non-Windows fail-closed test')
    def test_no_windows_acl_without_native_windows(self):
        with self.assertRaises(OSError):
            WindowsAclBackend({'ro': (Path('/tmp/ro'), True)})

    @unittest.skipIf(os.name == 'nt', 'non-Windows fail-closed test')
    def test_no_windows_file_pin_without_native_windows(self):
        with self.assertRaises(OSError):
            with pin_inventory(Path('/tmp/root'), []):
                self.fail('unexpected pin')

    def test_reject_broad_sids(self):
        for sid in ('S-1-15-2-1', 'S-1-15-2-2', 'S-1-1-0',
                    'S-1-15-2-x', 'S-1-15-2-9/evil', None):
            with self.subTest(sid=sid), self.assertRaises(ValueError):
                validate_appcontainer_sid(sid)
        sid = 'S-1-15-2-' + '-'.join(str(i) for i in range(1, 9))
        self.assertEqual(validate_appcontainer_sid(sid), sid)
        for malformed in ('S-1-15-2-123-456', 'S-1-15-2-' + '-'.join(['4294967296']*8),
                          'S-1-15-2-' + '-'.join(['01']*8)):
            with self.subTest(malformed=malformed), self.assertRaises(ValueError):
                validate_appcontainer_sid(malformed)


class PortableAclScope(unittest.TestCase):
    def test_allowed_staging_targets(self):
        targets = {
            'ro': (r'C:\temp\drm-test\ro', True),
            'rw': (r'C:\temp\drm-test\rw', True),
            'worker': (r'C:\temp\drm-test\ro\drm-llama-worker.exe', False),
            'model': (r'C:\temp\drm-test\ro\model.gguf', False),
        }
        self.assertEqual(str(validate_acl_scope(r'C:\temp\drm-test', targets)), r'C:\temp\drm-test')

    def test_rejects_target_outside_stage(self):
        for path in (r'C:\Windows\system32\shell32.dll', r'C:\temp\drm-test\..\Windows\x',
                     r'C:\temp\drm-test\outside\x', r'C:\temp\drm-test\ro\child\x'):
            with self.subTest(path=path), self.assertRaises(ValueError):
                validate_acl_scope(r'C:\temp\drm-test', {'x': (path, False)})

    def test_rejects_root_and_broad_directories(self):
        for path in (r'C:\temp\drm-test', r'C:\Windows', r'C:\temp\drm-test\ro\nested'):
            with self.subTest(path=path), self.assertRaises(ValueError):
                validate_acl_scope(r'C:\temp\drm-test', {'dir': (path, True)})

    def test_rejects_aliases(self):
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            validate_acl_scope(r'C:\temp\drm-test', {
                'first': (r'C:\temp\drm-test\ro\a.dll', False),
                'second': (r'c:\TEMP\drm-test\ro\A.DLL', False),
            })

    def test_rejects_non_dedicated_root(self):
        with self.assertRaises(ValueError):
            validate_acl_scope(r'C:\Windows', {'ro': (r'C:\Windows\ro', True)})


class PinnedAclIdentityContract(unittest.TestCase):
    def setUp(self):
        from windows_staging import FileIdentity
        self.a = FileIdentity(23, b'a' * 16)
        self.b = FileIdentity(23, b'b' * 16)
        self.targets = {'worker': ('worker.exe', False), 'model': ('model.gguf', False)}

    def check(self, expected, observed):
        from windows_acl_backend import validate_acl_identity_binding
        return validate_acl_identity_binding(self.targets, expected, observed)

    def test_exact_pinned_identities_pass(self):
        self.assertTrue(self.check({'worker': self.a, 'model': self.b},
                                   {'worker': self.a, 'model': self.b}))

    def test_missing_pinned_identity_denied(self):
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            self.check({'worker': self.a}, {'worker': self.a, 'model': self.b})

    def test_same_name_different_file_id_denied(self):
        from windows_staging import FileIdentity
        with self.assertRaisesRegex(ValueError, 'identity mismatch'):
            self.check({'worker': self.a, 'model': self.b},
                       {'worker': FileIdentity(23, b'c'*16), 'model': self.b})

    def test_aliased_identities_denied(self):
        with self.assertRaisesRegex(ValueError, 'aliased'):
            self.check({'worker': self.a, 'model': self.a},
                       {'worker': self.a, 'model': self.a})

class PreparedUpstreamInjection(unittest.TestCase):
    def template(self, path):
        (path/'src/backend/appcontainer').mkdir(parents=True)
        (path/'src/backend/appcontainer/mod.rs').write_text('#[cfg(windows)]\nmod drm_production_launcher;\n')
        (path/'src/backend/appcontainer/drm_production_launcher.rs').write_bytes(MOCK_LAUNCHER)
        (path/'src/lib.rs').write_text('pub fn drm_native_fixture() -> Result<(), String> { Ok(()) }\n')
        (path/'Cargo.toml').write_text('[package]\nname="sandboxrs-windows"\n[dependencies.drm-llm]\npath="../../../crates/drm-llm"\n')

    def test_exact_source_injection(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertTrue((root/'src/backend/appcontainer/drm_production_stdio_acceptance.rs').is_file())
            self.assertTrue((root/'src/bin/drm-production-stdio-acceptance.rs').is_file())
            self.assertTrue((root/'src/backend/appcontainer/drm_native_file_identity.rs').is_file())
            self.assertTrue((root/'src/backend/appcontainer/drm_native_acl_transaction.rs').is_file())
            self.assertIn('PinnedLaunchFiles::verify', (root/'src/backend/appcontainer/drm_production_launcher.rs').read_text())
            self.assertIn('_file_pin.check()?;', (root/'src/backend/appcontainer/drm_production_launcher.rs').read_text())
            launcher = (root/'src/backend/appcontainer/drm_production_launcher.rs').read_text()
            self.assertIn('pub(super) fn verify_digest(', launcher)
            self.assertLess(launcher.index('NativeAclTransaction::capture'), launcher.index('build_state(identity, &plan)'))
            # Path inventory can change with unchanged parent File IDs.
            self.assertEqual(launcher.count('_acl_snapshot.verify_profile_grants(&_acl_sid)?;'), 1)
            self.assertEqual(launcher.count('_acl_snapshot.arm()?;'), 1)
            self.assertLess(launcher.index('_acl_snapshot.bind_profile(identity)?;'), launcher.index('_acl_snapshot.arm()?;'))
            self.assertLess(launcher.index('_acl_snapshot.arm()?;'), launcher.index('build_state(identity, &plan)'))
            build_failure = launcher[launcher.index('Err(error) => {'):launcher.index('spawn::spawn(&sandbox')]
            self.assertLess(build_failure.index('_acl_snapshot.restore_or_abort();'), build_failure.index('return Err(err(error));'))
            self.assertLess(launcher.index('_acl_snapshot.verify_profile_grants(&_acl_sid)?;'),
                            launcher.index('spawn::spawn(&sandbox'))
            self.assertEqual(launcher.count('_acl_snapshot.restore_or_abort();'), 2)
            restore = launcher.rindex('_acl_snapshot.restore_or_abort();')
            self.assertLess(launcher.index('drop(live_child);'), restore)
            self.assertLess(restore, launcher.index('drop(sandbox);'))
            self.assertLess(launcher.index('let pin_status = _file_pin.check();'), restore)
            self.assertLess(restore, launcher.index('pin_status.and_then(|_| _file_pin.check())'))
            self.assertLess(restore, launcher.index('profile.delete()'))
            mod = (root/'src/backend/appcontainer/mod.rs').read_text()
            self.assertIn('pub(crate) mod drm_production_stdio_acceptance;', mod)
            self.assertEqual((root/'src/backend/appcontainer/mod.rs').read_bytes()[-2:], b';\n')
            self.assertFalse((root/'src/backend/appcontainer/mod.rs').read_bytes().endswith(b'\n\n'))
            self.assertIn('pub fn drm_production_stdio_acceptance(', (root/'src/lib.rs').read_text())
            self.assertIn('required-features = ["drm-native-fixture"]', (root/'Cargo.toml').read_text())

    def test_crlf_upstream_end_cannot_leave_trailing_blank_line(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            module = root/'src/backend/appcontainer/mod.rs'
            module.write_bytes(module.read_bytes().rstrip(b'\r\n') + b'\r\n\r\n')
            prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            result = module.read_bytes()
            self.assertTrue(result.endswith(b';\n'))
            self.assertFalse(result.endswith(b'\n\n'))
            self.assertFalse(result.endswith(b'\r\n\r\n'))

    def test_second_injection_refused(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            with self.assertRaises(ValueError):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))

    def test_mutated_launcher_source_refused(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            (root/'src/backend/appcontainer/drm_production_launcher.rs').write_text('modified')
            with self.assertRaisesRegex(ValueError, 'production launcher'):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))

    def test_unprepared_dependency_refused(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            (root/'Cargo.toml').write_text('[package]\nname="sandboxrs-windows"\n')
            with self.assertRaisesRegex(ValueError, 'dependency absent'):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))

    def test_refuses_preexisting_acceptance_source_without_mutating(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            dest = root/'src/backend/appcontainer/drm_production_stdio_acceptance.rs'
            dest.write_text('unreviewed', encoding='utf-8')
            previous_mod = (root/'src/backend/appcontainer/mod.rs').read_bytes()
            with self.assertRaisesRegex(ValueError, 'preexisting'):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual(dest.read_text(), 'unreviewed')
            self.assertEqual((root/'src/backend/appcontainer/mod.rs').read_bytes(), previous_mod)

    def test_missing_reviewed_acceptance_source_fails_before_mutation(self):
        with TemporaryDirectory() as temp, TemporaryDirectory() as source:
            root = Path(temp); self.template(root)
            previous_mod = (root/'src/backend/appcontainer/mod.rs').read_bytes()
            with self.assertRaisesRegex(ValueError, 'missing reviewed'):
                prepare(root, Path(source), expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual((root/'src/backend/appcontainer/mod.rs').read_bytes(), previous_mod)

    def test_injection_failure_restores_all_existing_sources(self):
        import prepare_production_stdio_fixture as inject
        for fail_at in range(1, 9):
            with self.subTest(fail_at=fail_at), TemporaryDirectory() as temp:
                root = Path(temp); self.template(root)
                original = {p: p.read_bytes() for p in (
                    root/'src/backend/appcontainer/mod.rs', root/'src/lib.rs', root/'Cargo.toml',
                    root/'src/backend/appcontainer/drm_production_launcher.rs')}
                actual_replace = inject._replace_atomic
                actual_create = inject._create_exclusive
                calls = [0]

                def replace_once(path, data):
                    calls[0] += 1
                    if calls[0] == fail_at:
                        raise OSError('injected replace failure')
                    return actual_replace(path, data)

                def create_once(path, data):
                    calls[0] += 1
                    if calls[0] == fail_at:
                        raise OSError('injected create failure')
                    return actual_create(path, data)
                with patch.object(inject, '_replace_atomic', side_effect=replace_once), \
                     patch.object(inject, '_create_exclusive', side_effect=create_once):
                    with self.assertRaisesRegex(OSError, 'injected'):
                        prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
                for path, original_bytes in original.items():
                    self.assertEqual(path.read_bytes(), original_bytes)
                self.assertFalse((root/'src/backend/appcontainer/drm_production_stdio_acceptance.rs').exists())
                self.assertFalse((root/'src/bin/drm-production-stdio-acceptance.rs').exists())
                self.assertFalse((root/'src/backend/appcontainer/drm_native_file_identity.rs').exists())
                self.assertFalse((root/'src/backend/appcontainer/drm_native_acl_transaction.rs').exists())

    def test_rollback_failure_quarantines_checkout(self):
        import prepare_production_stdio_fixture as inject
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            calls = [0]
            actual_replace = inject._replace_atomic
            def fail_rollback(path, data):
                calls[0] += 1
                if calls[0] in (3, 4):
                    raise OSError('simulated persistent storage failure')
                actual_replace(path, data)
            with patch.object(inject, '_replace_atomic', side_effect=fail_rollback):
                with self.assertRaises(InjectionRollbackFailed):
                    prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))

    def test_injection_collision_does_not_delete_other_file(self):
        import prepare_production_stdio_fixture as inject
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            actual_create = inject._create_exclusive
            collision = root/'src/backend/appcontainer/drm_production_stdio_acceptance.rs'
            def race(path, content):
                if path == collision:
                    path.write_bytes(content)  # simulated outsider after preflight
                actual_create(path, content)
            with patch.object(inject, '_create_exclusive', side_effect=race):
                with self.assertRaises(InjectionRollbackFailed):
                    prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertTrue(collision.exists())
            self.assertEqual(collision.read_bytes(), (HERE/'production_stdio_acceptance.rs').read_bytes())

    def test_same_bytes_foreign_new_file_is_never_deleted(self):
        import prepare_production_stdio_fixture as inject
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            destination = root/'src/backend/appcontainer/drm_production_stdio_acceptance.rs'
            create = inject._create_exclusive
            def foreign_replacement(path, content):
                identity = create(path, content)
                if path == destination:
                    outsider = path.with_name(path.name + '.outsider')
                    outsider.write_bytes(content)  # matching bytes, DIFFERENT object
                    outsider.replace(path)
                return identity
            with patch.object(inject, '_create_exclusive', side_effect=foreign_replacement):
                with self.assertRaises(InjectionRollbackFailed):
                    prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual(destination.read_bytes(), (HERE/'production_stdio_acceptance.rs').read_bytes())

    def test_same_bytes_foreign_existing_source_is_never_overwritten(self):
        import prepare_production_stdio_fixture as inject
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            destination = root/'src/backend/appcontainer/mod.rs'
            original = inject._replace_atomic
            def foreign_replacement(path, content):
                identity = original(path, content)
                if path == destination:
                    outsider = path.with_name(path.name + '.outsider')
                    outsider.write_bytes(content)
                    outsider.replace(path)
                return identity
            with patch.object(inject, '_replace_atomic', side_effect=foreign_replacement):
                with self.assertRaises(InjectionRollbackFailed):
                    prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertIn(b'drm_production_stdio_acceptance', destination.read_bytes())

    def test_existing_symlink_source_rejected_without_writes(self):
        with TemporaryDirectory() as temp:
            root = Path(temp); self.template(root)
            original = (root/'Cargo.toml').read_bytes()
            link = root/'src/backend/appcontainer/mod.rs'
            link.unlink()
            link.symlink_to(root/'src/lib.rs')
            with self.assertRaisesRegex(ValueError, 'redirected source'):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual((root/'Cargo.toml').read_bytes(), original)

    def test_source_uses_production_entrypoint(self):
        code = (HERE/'production_stdio_acceptance.rs').read_text()
        worker = (HERE.parent/'llama-native/src/bin/drm-stdio-fixture-worker.rs').read_text()
        self.assertIn('drm_production_launcher::launch_verified(', code)
        self.assertIn('production_stdio.scope_exit=pass', code)
        self.assertIn('production_stdio.precancel_rejection=pass', code)
        self.assertIn('production_stdio.build_rejection=pass', code)
        self.assertIn('component SHA-256 mismatch', code)
        self.assertIn('read_frame(&mut input, Channel::Control)', worker)
        self.assertIn('write_frame(&mut control, Channel::Control', worker)
        self.assertIn('write_frame(&mut text, Channel::Text', worker)
        self.assertNotIn('LlamaModel', worker)  # transport only, not inference

    def test_source_requires_expected_build(self):
        worker = (HERE.parent/'llama-native/src/bin/drm-stdio-fixture-worker.rs').read_text()
        harness = (HERE/'production_stdio_acceptance.rs').read_text()
        self.assertIn('"drm-stdio-fixture-r1"', worker)
        self.assertIn('"drm-stdio-fixture-r1"', harness)



class NativeInventorySourceContract(unittest.TestCase):
    """Portable audit: source structure, NOT Windows FFI execution."""

    def test_pinned_check_reenumerates_ro_names(self):
        source = (HERE / 'native_file_identity.rs').read_text()
        guard = source[source.index('pub(crate) fn check(&self)'):]
        self.assertIn('self.verify_names()?;', guard)
        names = source[source.index('fn verify_names(&self)'):source.index('pub(crate) fn check(&self)')]
        self.assertIn('fs::read_dir(root)', names)
        self.assertIn('fs::read_dir(root.join("ro"))', names)
        self.assertIn('unreviewed RO component added or removed', names)

    def test_acl_rollback_detects_path_rebinding(self):
        source = (HERE / 'native_acl_transaction.rs').read_text()
        assertion = source[source.index('fn assert_same_object(&self)'):source.index('fn restore(&self)')]
        self.assertIn('file_id(&self.file)? != self.id', assertion)
        self.assertIn('file_id(&open_acl(&self.path)?)? != self.id', assertion)

    def test_acl_rollback_restores_even_when_rw_inventory_drifts(self):
        source = (HERE / 'native_acl_transaction.rs').read_text()
        restore = source[source.index('pub(crate) fn restore(&mut self)'):source.index('impl Drop for NativeAclTransaction')]
        self.assertIn('self.check_inventory()', restore)
        self.assertLess(restore.index('self.check_inventory()'), restore.index('snapshot.restore()'))
        self.assertLess(restore.index('snapshot.verify_restored()'), restore.rindex('self.check_inventory()'))
        self.assertIn('DACL rollback unresolved', restore)

    def test_snapshots_capture_all_rw_before_grant(self):
        source = (HERE / 'native_acl_transaction.rs').read_text()
        capture = source[source.index('pub(crate) fn capture(root:'):source.index('pub(crate) fn check_inventory(&self)')]
        self.assertIn('let rw_at_capture = rw_inventory(root)?;', capture)
        self.assertIn('paths.extend(rw_at_capture.iter().cloned());', capture)
        self.assertIn('rw_inventory(root)? != rw_at_capture', capture)


class ProductionStagingTests(unittest.TestCase):
    def make_sources(self, temp):
        repo = Path(temp)/'repo'; stage = Path(temp)/'reference'; runner = Path(temp)/'temp'
        worker = repo/'tools/llama-native/target/debug/drm-stdio-fixture-worker.exe'
        worker.parent.mkdir(parents=True)
        worker.write_bytes(b'CI-ONLY-WORKER')
        stage.mkdir()
        (stage/'reference.gguf').write_bytes(b'CI-ONLY-MODEL')
        runner.mkdir()
        return repo, stage, runner

    def test_disposable_staging_with_digest_recheck(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            with patch.object(fixture, 'MODEL_SIZE', len(b'CI-ONLY-MODEL')), \
                 patch.object(fixture, 'MODEL_SHA', digest(b'CI-ONLY-MODEL')), \
                 patch.dict('sys.modules', {'verify_components': self._verified_components()}):
                output = fixture.stage_for_ci(repo, reference, runner, '123', '1')
                self.assertEqual(output['worker_sha256'], digest(b'CI-ONLY-WORKER'))
                root = Path(output['stage'])
                self.assertEqual((root/'ro/drm-llama-worker.exe').read_bytes(), b'CI-ONLY-WORKER')
                self.assertTrue((root/'rw').is_dir())
                self.assertEqual((root/'rw/nested/baseline.txt').read_bytes(),
                                 b'R1 pre-existing RW descendant')

    @staticmethod
    def _verified_components():
        import types
        module = types.ModuleType('verify_components')
        def verify_stage(root, worker_sha, model_sha):
            assert digest((root/'ro/drm-llama-worker.exe').read_bytes()) == worker_sha
            assert digest((root/'ro/model.gguf').read_bytes()) == model_sha
        module.verify_stage = verify_stage
        return module

    def test_empty_worker_rejected_before_stage_creation(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            (repo/'tools/llama-native/target/debug/drm-stdio-fixture-worker.exe').write_bytes(b'')
            with self.assertRaisesRegex(ValueError, 'missing or oversized test worker'):
                fixture.stage_for_ci(repo, reference, runner, '123', '1')
            self.assertEqual(list(runner.iterdir()), [])

    def test_redirected_runner_directory_rejected(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            link = Path(temp)/'redirected-runner'
            link.symlink_to(runner, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, 'redirected source/staging directory'):
                fixture.stage_for_ci(repo, reference, link, '123', '1')
            self.assertEqual(list(runner.iterdir()), [])

    def test_existing_stage_never_reused(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            (runner/'drm-protected-stdio-123-1').mkdir()
            with patch.object(fixture, 'MODEL_SIZE', len(b'CI-ONLY-MODEL')), \
                 patch.object(fixture, 'MODEL_SHA', digest(b'CI-ONLY-MODEL')):
                with self.assertRaises(FileExistsError):
                    fixture.stage_for_ci(repo, reference, runner, '123', '1')

    def test_wrong_model_does_not_create_stage(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            with self.assertRaisesRegex(ValueError, 'model'):
                fixture.stage_for_ci(repo, reference, runner, '123', '1')
            self.assertEqual(list(runner.iterdir()), [])

    def test_untrusted_run_id_does_not_create_stage(self):
        import stage_production_stdio as fixture
        with TemporaryDirectory() as temp:
            repo, reference, runner = self.make_sources(temp)
            with patch.object(fixture, 'MODEL_SIZE', len(b'CI-ONLY-MODEL')), \
                 patch.object(fixture, 'MODEL_SHA', digest(b'CI-ONLY-MODEL')):
                with self.assertRaisesRegex(ValueError, 'run identity'):
                    fixture.stage_for_ci(repo, reference, runner, '../escape', '1')
            self.assertEqual(list(runner.iterdir()), [])

if __name__ == '__main__':
    unittest.main()


class NativeWindowsFilePinSourceContract(unittest.TestCase):
    def test_native_windows_identity_uses_live_handles_and_fails_closed(self):
        source = (HERE / 'native_file_identity.rs').read_text(encoding='utf-8')
        for marker in ('GetFileInformationByHandleEx', 'GetFinalPathNameByHandleW',
                       'FILE_ID_INFO_CLASS', 'FILE_FLAG_OPEN_REPARSE_POINT',
                       'FILE_SHARE_READ', 'PinnedLaunchFiles', 'pub(crate) fn check(&self)',
                       'opened final path differs', 'unreviewed RO component/DLL inventory'):
            self.assertIn(marker, source)
        self.assertNotIn('pub fn mint', source)

    def test_injected_launcher_checks_identity_before_spawn(self):
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as temp:
            root = Path(temp)
            # Reuse the same pinned source fixture layout as integration tests.
            PreparedUpstreamInjection().template(root)
            prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            launcher = (root/'src/backend/appcontainer/drm_production_launcher.rs').read_text()
            self.assertLess(launcher.index('PinnedLaunchFiles::verify'), launcher.index('_file_pin.check()?;'))
            self.assertLess(launcher.index('_file_pin.check()?;'), launcher.index('spawn::spawn'))
            self.assertIn('mod drm_native_file_identity;', (root/'src/backend/appcontainer/mod.rs').read_text())


class RustAclSourceReview(unittest.TestCase):
    """Portable source-order regressions. Win32 APIs and Rust are NOT executed."""

    def test_native_snapshot_retains_original_os_descriptor(self):
        source = (HERE / 'native_acl_transaction.rs').read_text()
        for symbol in ('GetSecurityInfo(', 'SetKernelObjectSecurity(',
                       'GetSecurityDescriptorControl(', 'GetSecurityDescriptorDacl(',
                       'LocalFree(', 'impl Drop for NativeAclTransaction',
                       'std::process::abort()', 'FileIdInfo', 'MAX_ENTRIES'):
            self.assertIn(symbol, source)

    def test_snapshot_is_taken_before_grant_and_restored_before_profile_delete(self):
        script = (HERE / 'prepare_production_stdio_fixture.py').read_text()
        self.assertIn('NativeAclTransaction::capture', script)
        self.assertIn('_acl_snapshot.restore_or_abort()', script)
        self.assertIn('std::process::abort();', script)
        self.assertIn('mod drm_native_acl_transaction;', script)

class AclInjectorPreconditions(unittest.TestCase):
    def test_existing_acl_source_is_not_overwritten(self):
        fixture = PreparedUpstreamInjection()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            fixture.template(root)
            existing = root / 'src/backend/appcontainer/drm_native_acl_transaction.rs'
            existing.write_bytes(b'foreign-content')
            previous = (root / 'src/backend/appcontainer/mod.rs').read_bytes()
            with self.assertRaisesRegex(ValueError, 'preexisting'):
                prepare(root, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual(existing.read_bytes(), b'foreign-content')
            self.assertEqual((root / 'src/backend/appcontainer/mod.rs').read_bytes(), previous)

    def test_missing_acl_source_is_rejected_before_mutating(self):
        fixture = PreparedUpstreamInjection()
        with TemporaryDirectory() as tmp, TemporaryDirectory() as src:
            root, source = Path(tmp), Path(src)
            fixture.template(root)
            for name in ('production_stdio_acceptance.rs', 'production_stdio_acceptance_bin.rs',
                         'native_file_identity.rs'):
                (source / name).write_bytes((HERE / name).read_bytes())
            previous = (root / 'src/backend/appcontainer/mod.rs').read_bytes()
            with self.assertRaisesRegex(ValueError, 'missing reviewed'):
                prepare(root, source, expected_launcher_blob=_git_blob_sha(MOCK_LAUNCHER))
            self.assertEqual((root / 'src/backend/appcontainer/mod.rs').read_bytes(), previous)
