import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp,writeFile,rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { synthFixed,phrases } from './neural-smoke.mjs';
import { pcmWav } from './precision.mjs';
test('exact fixed phrase, CPU flags, distinct output and metadata only',async()=>{
  const dir=await mkdtemp(join(tmpdir(),'drm-neural-test-'));
  try{
    const c={exe:'fixture',model:'model',tokens:'tokens',dataDir:'data',output:join(dir,'sample.wav'),lang:'ru'};
    const r=await synthFixed(c,async(exe,args,timeout)=>{
      assert.equal(exe,'fixture');assert.ok(args.includes('--provider=cpu'));assert.ok(args.includes('--num-threads=2'));
      assert.equal(args.at(-1),phrases.ru);assert.equal(timeout,90000);
      await writeFile(c.output,pcmWav(Buffer.alloc(640)));return {elapsedMs:123};
    });
    assert.equal(r.result,'PASS');assert.equal(r.physicalAudibility,'NOT_VERIFIED');
    assert.equal(JSON.stringify(r).includes(phrases.ru),false);
    await assert.rejects(synthFixed(c,()=>assert.fail('overwritten')),/output exists/);
    await assert.rejects(synthFixed({...c,lang:'de'},()=>assert.fail('unexpected')),/invalid/);
  }finally{await rm(dir,{recursive:true,force:true});}
});
