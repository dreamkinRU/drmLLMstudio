"""Static source regressions only; not PowerShell or Windows execution."""
from pathlib import Path
import unittest

class TeardownContract(unittest.TestCase):
    def test_unverified_acl_probe_requires_explicit_disposable_runner_opt_in(self):
        source = Path(__file__).with_name('run_production_stdio_acceptance.ps1').read_text()
        self.assertIn("$env:RUNNER_ENVIRONMENT -ne 'github-hosted'", source)
        self.assertIn("$env:DRM_R1_DISPOSABLE_ACL_PROBE -ne 'approved'", source)
        self.assertLess(source.index('DRM_R1_DISPOSABLE_ACL_PROBE'),
                        source.index('Pre-injected native candidate missing'))

    def test_transport_success_does_not_delete_unverified_stage(self):
        source = Path(__file__).with_name('run_production_stdio_acceptance.ps1').read_text()
        self.assertNotIn('Remove-Item', source)
        self.assertIn('production_stdio.acl_rollback=not_run', source)
        self.assertIn('Retained stage:', source)

    def test_independent_os_acl_readback_covers_staged_objects(self):
        source = Path(__file__).with_name('run_production_stdio_acceptance.ps1').read_text()
        for name in ("'ro'", "'rw'", "'ro\\drm-llama-worker.exe'", "'ro\\model.gguf'"):
            self.assertIn(name, source)
        self.assertIn('Get-Acl -LiteralPath', source)
        self.assertIn('production_stdio.acl_known_target_readback=pass', source)
        self.assertLess(source.index('Get-Acl -LiteralPath'), source.index('Start-Process'))

    def test_runtime_requires_one_time_source_injection_and_hash_binding(self):
        source = Path(__file__).with_name('run_production_stdio_acceptance.ps1').read_text()
        self.assertNotIn('python tools/sandbox-compat/prepare_production_stdio_fixture.py', source)
        self.assertIn('Pre-injected native candidate missing', source)
        self.assertIn('Pre-injected native source differs from reviewed source', source)
        self.assertIn('NativeAclTransaction::capture', source)
        self.assertIn("cargo +1.100.1 build --locked --offline", source)
