import unittest
from acl_transaction import grant_transaction, RollbackFailed

class Backend:
    def __init__(self):
        self.state = {'a': 1, 'b': 2}
        self.fail_grant = self.fail_restore = None
    def snapshot(self, target): return self.state[target]
    def grant(self, target, grant):
        self.state[target] = grant
        if target == self.fail_grant: raise OSError('partial grant')
    def restore(self, target, snapshot):
        if target == self.fail_restore: raise OSError('restore failed')
        self.state[target] = snapshot

class Tests(unittest.TestCase):
    def test_success(self):
        b = Backend()
        self.assertEqual(grant_transaction(b, ['a','b'], 3, lambda: 7), 7)
        self.assertEqual(b.state, {'a':1,'b':2})
    def test_partial_grant(self):
        b = Backend(); b.fail_grant = 'b'
        with self.assertRaises(OSError): grant_transaction(b, ['a','b'], 3, lambda: self.fail())
        self.assertEqual(b.state, {'a':1,'b':2})
    def test_restore_failure(self):
        b = Backend(); b.fail_restore = 'b'
        with self.assertRaises(RollbackFailed): grant_transaction(b, ['a','b'], 3, lambda: None)
        self.assertEqual(b.state['a'], 1)
    def test_operation_failure(self):
        b = Backend()
        with self.assertRaises(ZeroDivisionError): grant_transaction(b, ['a','b'], 3, lambda: 1/0)
        self.assertEqual(b.state, {'a':1,'b':2})
