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
