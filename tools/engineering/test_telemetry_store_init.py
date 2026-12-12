import sqlite3
import unittest
from unittest.mock import Mock, patch
from telemetry_store import Store


class StoreInitTests(unittest.TestCase):
    def test_schema_failure_closes_connection(self):
        db = Mock()
        db.execute.side_effect = sqlite3.OperationalError("schema failure")
        with patch("telemetry_store.sqlite3.connect", return_value=db):
            with self.assertRaises(sqlite3.OperationalError):
                Store(":memory:")
        db.close.assert_called_once_with()

    def test_cleanup_failure_preserves_schema_error(self):
        db = Mock()
        original = sqlite3.OperationalError("schema failure")
        db.execute.side_effect = original
        db.close.side_effect = RuntimeError("cleanup failure")
        with patch("telemetry_store.sqlite3.connect", return_value=db):
            with self.assertRaises(sqlite3.OperationalError) as caught:
                Store(":memory:")
        self.assertIs(caught.exception, original)
