"""Exercise the actual offline import handler using Node and a minimal DOM."""
import pathlib
import shutil
import subprocess
import unittest

HTML = pathlib.Path(__file__).with_name("testing-center.html")

@unittest.skipUnless(shutil.which("node"), "Node.js required")
class BenchmarkImportTests(unittest.TestCase):
    def test_imports(self):
        script = HTML.read_text(encoding="utf-8").split("<script>")[1].split("</script>")[0]
        harness = r"""
const assert = require('node:assert/strict');
const elements = {};
global.document = {getElementById(id) {
  return elements[id] ||= {addEventListener(_, fn) {this.handler=fn;}};
}};
"""
        checks = r"""
const good = {schema:1,kind:'sequential-cold-warm',baseline_seconds:10,
 optimized_seconds:5,run_id:42,attempt:1,commit:'a'.repeat(40)};
const load = obj => el('file').handler({target:{files:[{
 size:100,text:async()=>JSON.stringify(obj)}]}});
(async()=>{
 await load(good);
 assert.equal(el('panel').hidden,false);
 for(const patch of [{run_id:undefined},{run_id:1.5},{attempt:0},
 {attempt:'1'},{commit:'bad'},{baseline_seconds:0},{schema:2}]){
  await load({...good,...patch});
  assert.equal(el('panel').hidden,true);
  assert.match(el('status').textContent,/Invalid/);
 }
 let resolve,reject;
 const pending=()=>el('file').handler({target:{files:[{size:100,
 text:()=>new Promise((yes,no)=>{resolve=yes;reject=no;})}]}});
 let old=pending();
 await load({...good,run_id:43});
 resolve(JSON.stringify(good)); await old;
 assert.match(el('status').textContent,/run 43/);
 old=pending(); await load(good); reject(Error('stale')); await old;
 assert.match(el('status').textContent,/run 42/);
 old=pending(); await el('file').handler({target:{files:[]}});
 resolve(JSON.stringify(good)); await old;
 assert.equal(el('panel').hidden,true);
 assert.equal(el('status').textContent,'No measurement loaded.');
})().catch(err=>{console.error(err);process.exitCode=1;});
"""
        result = subprocess.run(["node", "-e", harness + script + checks],
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_local_import(self):
        scripts = HTML.read_text(encoding="utf-8").split("<script>")[1:]
        script = "\n".join(s.split("</script>")[0] for s in scripts)
        harness = r"""
const assert=require('node:assert/strict');
const elements={};
global.document={getElementById(id){return elements[id] ||= {
 rows:[], addEventListener(_,fn){this.handler=fn;},
 replaceChildren(){this.rows=[];},
 insertRow(){const row=[];this.rows.push(row);return {insertCell(){const cell={};row.push(cell);return cell;}};}
};}};
"""
        checks = r"""
const good={schema:1,valid:true,commit:'a'.repeat(40),tasks:{a:{status:'passed'}}};
const load=obj=>el('local').handler({target:{files:[{size:100,text:async()=>JSON.stringify(obj)}]}});
(async()=>{
 await load(good);
 assert.equal(el('localrows').rows[0][1].textContent,'passed');
 await load({...good,valid:false});
 assert.equal(el('localrows').rows.length,0);
 assert.match(el('localstatus').textContent,/Inconsistent/);
 let resolve;
 const old=el('local').handler({target:{files:[{size:100,text:()=>new Promise(r=>resolve=r)}]}});
 await load({...good,tasks:{b:{status:'passed'}}});
 resolve(JSON.stringify(good));await old;
 assert.equal(el('localrows').rows[0][0].textContent,'b');
 await el('local').handler({target:{files:[]}});
 assert.equal(el('localrows').rows.length,0);
})().catch(err=>{console.error(err);process.exitCode=1;});
"""
        result=subprocess.run(["node","-e",harness+script+checks],capture_output=True,text=True,timeout=30)
        self.assertEqual(result.returncode,0,result.stdout+result.stderr)

if __name__ == "__main__":
    unittest.main()
