import unittest
from batch_runner import Operation, run_cycle

class CycleTests(unittest.TestCase):
    def test_fairness_and_limit(self):
        remote=set(); state={}; attempts=[]
        ops=[Operation('a',lambda:attempts.append(1),lambda:False),Operation('b',lambda:remote.add('b'),lambda:'b' in remote)]
        for _ in range(8):
            state,calls=run_cycle(ops,state,lambda _:None,5,max_attempts=2)
            self.assertLessEqual(calls,5)
        self.assertEqual(state['completed'],['b'])
        self.assertEqual(len(attempts),2)
        self.assertIn('a',state['failed'])
    def test_interruption(self):
        remote=set(); saved={}; mutations=[]
        def apply():
            mutations.append(1); remote.add('a'); raise KeyboardInterrupt()
        def persist(s):
            saved.clear(); saved.update(s)
        op=Operation('a',apply,lambda:'a' in remote)
        with self.assertRaises(KeyboardInterrupt):
            run_cycle([op],saved,persist,5)
        state,calls=run_cycle([op],saved,persist,5)
        self.assertEqual(state['completed'],['a'])
        self.assertEqual(len(mutations),1)
    def test_persistence_failure_prevents_mutation(self):
        mutations=[]
        def fail(_): raise RuntimeError('disk')
        with self.assertRaisesRegex(Exception,'checkpoint persistence failed'):
            run_cycle([Operation('a',lambda:mutations.append(1),lambda:False)],{},fail,5)
        self.assertEqual(mutations,[])


class RetryAccountingTests(unittest.TestCase):
    def test_post_mutation_verify_failure_counts_once(self):
        calls = []
        def verify():
            calls.append(1)
            if len(calls) == 2:
                raise TimeoutError('lost verification')
            return False
        state, used = run_cycle([Operation('a', lambda: None, verify)], {}, lambda _: None, 5, max_attempts=2)
        self.assertEqual(state['attempts']['a'], 1)
        self.assertNotIn('a', state['failed'])
        self.assertEqual(used, 5)


class ReconciliationTests(unittest.TestCase):
    def test_late_remote_success_is_reconciled_without_mutation(self):
        mutations = []
        remote = set()
        op = Operation('a', lambda: mutations.append(1), lambda: 'a' in remote)
        state, _ = run_cycle([op], {}, lambda _: None, 5, max_attempts=1)
        self.assertIn('a', state['failed'])
        remote.add('a')
        state, used = run_cycle([op], state, lambda _: None, 5, max_attempts=1)
        self.assertEqual(state['completed'], ['a'])
        self.assertNotIn('a', state['failed'])
        self.assertEqual(mutations, [1])
        self.assertEqual(used, 2)


class BudgetTests(unittest.TestCase):
    def test_terminal_reconciliation_uses_remaining_budget(self):
        ops = [Operation('a', lambda: None, lambda: False),
               Operation('b', lambda: None, lambda: True)]
        state, used = run_cycle(ops, {'failed': {'b': 'uncertain'}},
                                lambda _: None, 7, max_attempts=1)
        self.assertEqual(used, 7)
        self.assertIn('b', state['completed'])
        self.assertIn('a', state['failed'])


class InvalidCheckpointTests(unittest.TestCase):
    def test_invalid_state_rejected_before_mutation(self):
        for checkpoint in ({'cursor': -1}, {'attempts': {'a': -1}},
                           {'completed': ['a'], 'failed': {'a': 'uncertain'}}):
            with self.subTest(checkpoint=checkpoint):
                def unexpected():
                    self.fail('unexpected remote call')
                with self.assertRaisesRegex(ValueError, 'invalid checkpoint'):
                    run_cycle([Operation('a', unexpected, unexpected)],
                              checkpoint, lambda _: None)
