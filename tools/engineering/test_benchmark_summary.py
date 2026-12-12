import unittest
from benchmark_summary import summarize

class BenchmarkTests(unittest.TestCase):
    def test_pair(self):
        r={"run_id":1,"commit":"abc","attempt":1,"jobs":[{"id":"2","steps":[
            {"name":"Baseline - fresh target","conclusion":"success","seconds":20},
            {"name":"Optimized - reuse target","conclusion":"success","seconds":5}]}]}
        self.assertEqual(summarize(r)["speedup"],4)
        r["jobs"][0]["steps"][1]["conclusion"]="failure"
        with self.assertRaises(ValueError):
            summarize(r)


    def test_invalid_and_ambiguous_timings(self):
        a={"name":"Baseline - fresh target","conclusion":"success","seconds":20}
        b={"name":"Optimized - reuse target","conclusion":"success","seconds":5}
        def report(steps):
            return {"run_id":1,"commit":"abc","attempt":1,"jobs":[{"id":"2","steps":steps}]}
        for value in (True, "5", float("nan"), float("inf"), -1, 0, None):
            with self.subTest(value=value), self.assertRaises(ValueError):
                summarize(report([a,dict(b,seconds=value)]))
        with self.assertRaises(ValueError):
            summarize(report([a,b,b]))
