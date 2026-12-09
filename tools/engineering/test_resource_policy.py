import unittest
from resource_policy import Policy,backend

class PolicyTests(unittest.TestCase):
    def test_policy(self):
        self.assertEqual(Policy(1024,50,8,10).cpu_percent,50)
        for args in [(0,50,8,10),(1024,101,8,10),(1024,True,8,10),(1024,50,8,86401)]:
            with self.assertRaises(ValueError):
                Policy(*args)
        self.assertEqual(backend("win32"),"windows-job")
        self.assertEqual(backend("linux"),"cgroup-v2")
        with self.assertRaises(NotImplementedError):
            backend("darwin")
