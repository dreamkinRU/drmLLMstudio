import copy
import unittest
from discover import discover

def fixture():
    src=[]
    snap={}
    for i, stage in enumerate(("CLOSED","ACTIVE","ACTIVE")):
        name=f"wave-{i}"
        src.append({"id":name,"type":"cas","stage":stage,"priority":i,"manifest_ref":name+"-m","state_ref":name+"-s","manifest_path":"wave.json","state_path":"state.json","readme_path":"README.md","wave":name,"base":"1"*40})
        cards=[{"id":f"{i}-{j}","profile":v,"goal":v} for j,v in enumerate(("Python","Visual"))]
        snap[(name+"-m","wave.json")] = ("m"+str(i),{"wave":name,"base":"1"*40,"cards":cards})
        snap[(name+"-s","state.json")] = ("s"+str(i),{"wave":name,"slots":{c["id"]:{"status":"DONE" if i==0 else "OPEN","session":"old-"+c["id"] if i==0 else ""} for c in cards}})
    src.append({"id":"issues","type":"issues","stage":"DISCOVERY_ONLY","priority":10})
    return {"schema":1,"sources":src},snap

class TestDiscovery(unittest.TestCase):
    def go(self, reg,snap,**kw):
        return discover(reg, lambda r,p:snap[(r,p)], **kw)
    def test_all_active_sources_and_profiles(self):
        r,s=fixture()
        out=self.go(r,s,prefer_profile="Visual")
        self.assertEqual(out["status"],"OPEN_FOUND")
        self.assertEqual([x["task"] for x in out["candidates"]],["1-1","1-0","2-1","2-0"])
        self.assertEqual(len(out["references"]),1)
    def test_closed_open_is_not_claimable(self):
        r,s=fixture();s[("wave-0-s","state.json")][1]["slots"]["0-0"]={"status":"OPEN","session":""}
        self.assertNotIn("0-0",[x["task"] for x in self.go(r,s)["candidates"]])
    def test_active_full_other_open(self):
        r,s=fixture()
        for k in s[("wave-1-s","state.json")][1]["slots"]:
            s[("wave-1-s","state.json")][1]["slots"][k]={"status":"REVIEW","session":"other-"+k}
        self.assertEqual([x["source"] for x in self.go(r,s)["candidates"]],["wave-2","wave-2"])
    def test_unavailable_is_not_empty(self):
        r,s=fixture();del s[("wave-1-s","state.json")]
        out=self.go(r,s)
        self.assertEqual(out["status"],"PARTIAL_UNKNOWN")
        self.assertEqual(len(out["candidates"]),2)
    def test_own_resume(self):
        r,s=fixture();s[("wave-2-s","state.json")][1]["slots"]["2-0"]={"status":"CLAIMED","session":"me"}
        out=self.go(r,s,session="me")
        self.assertEqual(out["status"],"RESUME_OWNED")
        self.assertEqual(out["candidates"],[])
        self.assertEqual(out["owned"][0]["task"],"2-0")
    def test_mismatch_refused(self):
        r,s=fixture();s[("wave-1-m","wave.json")][1]["base"]="2"*40
        self.assertEqual(self.go(r,s)["status"],"PARTIAL_UNKNOWN")
    def test_full_checks_issues_not_project_empty(self):
        r,s=fixture()
        for i in (1,2):
            for k in s[(f"wave-{i}-s","state.json")][1]["slots"]:
                s[(f"wave-{i}-s","state.json")][1]["slots"][k]={"status":"REVIEW","session":"other-"+k}
        self.assertEqual(self.go(r,s)["status"],"NO_OPEN_IN_REGISTERED_CAS_SOURCES_CHECK_ISSUES_AND_RESERVE")
if __name__=="__main__":
    unittest.main()
