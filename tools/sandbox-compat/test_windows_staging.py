import os
import unittest
from windows_staging import pin_component, pin_inventory

@unittest.skipIf(os.name == 'nt', 'non-Windows denial regression')
class PlatformDenial(unittest.TestCase):
    def test_component_denied(self):
        with self.assertRaises(OSError):
            with pin_component(None, None): self.fail('unexpected authorization')
    def test_inventory_denied(self):
        with self.assertRaises(OSError):
            with pin_inventory(None, ()): self.fail('unexpected authorization')


class PortablePinnedInventory(unittest.TestCase):
    """Simulate Win32 handles: validate inventory lifecycle, not OS semantics."""

    def setUp(self):
        from tempfile import TemporaryDirectory
        import hashlib
        self.tmp = TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = __import__('pathlib').Path(self.tmp.name) / 'drm-stage'
        self.root.mkdir()
        (self.root / 'ro').mkdir()
        (self.root / 'rw').mkdir()
        self.components = []
        for name, blob in [('drm-llama-worker.exe', b'worker'), ('model.gguf', b'model')]:
            (self.root / 'ro' / name).write_bytes(blob)
            self.components.append(__import__('types').SimpleNamespace(name=name, bytes=len(blob),
                            sha256=hashlib.sha256(blob).hexdigest()))
        self.handles = []
        self.closed = []

    def fake_api(self):
        test = self
        from windows_staging import FileIdentity
        class Fake:
            def open(self, path, directory, share=1, **_kw):
                path = __import__('pathlib').Path(path)
                if path.is_dir() != directory:
                    raise ValueError('type mismatch')
                handle = (str(path), len(test.handles))
                test.handles.append(handle)
                return handle, FileIdentity(1, __import__('hashlib').sha256(str(path).encode()).digest()[:16])
            def close(self, handle):
                test.closed.append(handle)
        return Fake()

    def fake_pin(self, api, path, component):
        from contextlib import contextmanager
        import hashlib
        from windows_staging import FileIdentity
        @contextmanager
        def own():
            data = path.read_bytes()
            if len(data) != component.bytes or hashlib.sha256(data).hexdigest() != component.sha256:
                raise ValueError('component digest mismatch')
            fid = FileIdentity(1, hashlib.sha256(str(path).encode()).digest()[:16])
            yield fid
        return own()

    def run_pinned(self, operation):
        from unittest.mock import patch
        import windows_staging as ws
        api = self.fake_api()
        with patch.object(ws, '_local_absolute', side_effect=lambda path: __import__('pathlib').Path(path)), \
             patch.object(ws, '_WindowsAPI', return_value=api), \
             patch.object(ws, '_pin_file', side_effect=self.fake_pin):
            return operation(ws)

    def test_inventory_handles_retained_then_closed(self):
        def operation(ws):
            with ws.pin_inventory(self.root, self.components) as identities:
                self.assertEqual(len(identities), 2)
                self.assertEqual(self.closed, [])
                self.assertEqual(len(self.handles), len(self.root.parents)+3)
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)

    def test_exact_acl_ids_share_lifetime_with_component_handles(self):
        from windows_acl_backend import validate_acl_identity_binding
        def operation(ws):
            with ws.pin_inventory(self.root, self.components, with_acl_identities=True) as pins:
                expected = pins.identities_for_acl()
                targets = {key: (key, key in ('ro', 'rw')) for key in expected}
                self.assertEqual(len(expected), 4)
                self.assertTrue(validate_acl_identity_binding(targets, expected, expected.copy()))
                self.assertEqual(self.closed, [])
                self.assertEqual(pins.component_identities,
                                 (expected['drm-llama-worker.exe'], expected['model.gguf']))
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)

    def test_wrong_digest_fails_and_all_directories_close(self):
        self.components[1].sha256 = 'f' * 64
        def operation(ws):
            with self.assertRaisesRegex(ValueError, 'digest mismatch'):
                with ws.pin_inventory(self.root, self.components):
                    self.fail('unexpected authorization')
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)

    def test_unexpected_root_entry_is_rejected(self):
        (self.root / 'outside').mkdir()
        def operation(ws):
            with self.assertRaisesRegex(ValueError, 'unexpected entries'):
                with ws.pin_inventory(self.root, self.components):
                    self.fail('unexpected authorization')
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)

    def test_unexpected_component_is_rejected(self):
        (self.root / 'ro' / 'shadow.dll').write_bytes(b'code')
        def operation(ws):
            with self.assertRaisesRegex(ValueError, 'component inventory'):
                with ws.pin_inventory(self.root, self.components):
                    self.fail('unexpected authorization')
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)

    def test_duplicate_casefold_names_are_rejected(self):
        extra = __import__('types').SimpleNamespace(name='MODEL.gguf', bytes=1, sha256='a'*64)
        def operation(ws):
            with self.assertRaisesRegex(ValueError, 'invalid inventory'):
                with ws.pin_inventory(self.root, self.components + [extra]):
                    self.fail('unexpected authorization')
            self.assertEqual(len(self.closed), len(self.handles))
        self.run_pinned(operation)
