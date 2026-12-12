import io
import unittest
from unittest.mock import patch
from api_collection_metrics import Metrics, activate, measure
from github_timing import fetch
from collect_ci_evidence import download


class MetricsTests(unittest.TestCase):
    def test_transport_counts_and_bytes(self):
        m = Metrics()
        with activate(m):
            with patch("github_timing.fail_closed_fetch", return_value=io.BytesIO(b'{"ok":true}')):
                self.assertEqual(fetch("/repos/a/b/actions/runs?x=1", "secret"), {"ok": True})
            with patch("collect_ci_evidence.urlopen", return_value=io.BytesIO(b"zip")):
                self.assertEqual(download("/repos/a/b/logs", "secret"), b"zip")
        rows = m.export()["categories"]
        self.assertEqual(rows["listing"]["body_bytes"], 11)
        self.assertEqual(rows["archive"]["body_bytes"], 3)
        self.assertEqual(rows["archive"]["success"], 1)
        self.assertNotIn("secret", str(m.export()))

    def test_errors_and_scope(self):
        m = Metrics()
        with activate(m):
            with self.assertRaises(ValueError):
                with measure("attempt") as received:
                    received(4)
                    raise ValueError("bad payload")
        with measure("attempt") as received:
            received(100)
        row = m.export()["categories"]["attempt"]
        self.assertEqual((row["calls"], row["errors"], row["body_bytes"]), (1, 1, 4))
        self.assertGreaterEqual(row["seconds"], 0)

    def test_invalid_json_is_counted(self):
        m = Metrics()
        with activate(m), patch("github_timing.fail_closed_fetch", return_value=io.BytesIO(b"bad")):
            with self.assertRaises(ValueError):
                fetch("/repos/a/b/actions/runs/1/attempts/1", "secret")
        self.assertEqual(m.export()["categories"]["attempt"]["errors"], 1)
