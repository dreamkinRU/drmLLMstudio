import unittest
from telemetry_contract import validate, total_tokens

def record():
    return dict(schema=1,parent_span_id=None,model="test-model",task_id="TEL-01",trace_id="trace",span_id="span",attempt=1,commit="a"*40,target="cloud",operation="review",duration_ms=100,status="success",tokens=dict(input=100,output=50,cached_input=80,reasoning=20,source="provider_usage"))

class ContractTests(unittest.TestCase):
    def test_no_double_count(self):
        self.assertEqual(total_tokens(record()),150)

    def test_unknown(self):
        r=record()
        r["tokens"]=dict(input=None,output=None,cached_input=None,reasoning=None,source="unavailable")
        self.assertIsNone(total_tokens(r))

    def test_invalid(self):
        for field,value in [("attempt",True),("duration_ms",-1),("commit","bad"),("target","unknown")]:
            r=record()
            r[field]=value
            with self.assertRaises(ValueError):
                validate(r)
        r=record()
        r["tokens"]["cached_input"]=101
        with self.assertRaises(ValueError):
            validate(r)

    def test_no_payload(self):
        r=record()
        r["prompt"]="secret"
        with self.assertRaises(ValueError):
            validate(r)

    def test_self_parent(self):
        r=record()
        r["parent_span_id"]=r["span_id"]
        with self.assertRaises(ValueError):
            validate(r)
