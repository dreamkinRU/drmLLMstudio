import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import { loadVoiceProfile } from './voice-profile.mjs';

async function fixture(fn){
  const dir=await mkdtemp(join(tmpdir(),'drm-profile-'));
  try{
    async function file(name){
      const bytes=Buffer.from(name);await writeFile(join(dir,name),bytes);
      return {path:name,sha256:createHash('sha256').update(bytes).digest('hex'),
        source:'fixture',revision:'test-only',license:'test-only'};
    }
    const m={schema:1,mode:'fast',languages:['ru','en'],threads:2,maxSeconds:30,modelBudgetMiB:1,
      tiny:{exe:await file('tiny.exe'),model:await file('tiny.tzf'),vad:await file('vad.onnx')}};
    const path=join(dir,'profile.json');
    const load=async()=>{await writeFile(path,JSON.stringify(m));return loadVoiceProfile(path);};
    await fn(m,load,file,dir);
  }finally{await rm(dir,{recursive:true,force:true});}
}
test('verified manual import, explicit RU/EN and resource budget',()=>fixture(async(m,load)=>{
  const p=await load();assert.equal(p.mode,'fast');assert.equal(p.maxFrames,1500);
  assert.equal(p.whisper,undefined);assert.equal(p.identities.model.sha256,m.tiny.model.sha256);
  assert.equal(Object.isFrozen(p),true);
  m.languages.push('de');await assert.rejects(load(),/invalid voice profile/);
}));
test('rejects missing provenance, altered bytes, network paths and unknown config',()=>fixture(async(m,load,file,dir)=>{
  const saved=m.tiny.model;delete saved.license;await assert.rejects(load(),/provenance/);
  saved.license='test';await writeFile(join(dir,saved.path),'changed');
  await assert.rejects(load(),/hash mismatch/);
  m.tiny.model={...saved,path:'//server/model.tzf'};await assert.rejects(load(),/provenance/);
  m.tiny.model=await file('replacement.tzf');m.unexpected=true;
  await assert.rejects(load(),/invalid voice profile/);
}));
test('precision is opt-in, all model files fit one byte limit, CPU threads bounded',()=>fixture(async(m,load,file,dir)=>{
  m.whisper={exe:await file('whisper.exe'),model:await file('whisper.bin'),timeoutMs:2000};
  await assert.rejects(load(),/invalid voice profile/);
  m.mode='precision';const p=await load();assert.equal(p.whisper.timeoutMs,2000);
  m.threads=9;await assert.rejects(load(),/invalid voice profile/);m.threads=2;
  const bytes=Buffer.alloc(1024*1024);await writeFile(join(dir,'whisper.bin'),bytes);
  m.whisper.model.sha256=createHash('sha256').update(bytes).digest('hex');
  await assert.rejects(load(),/file size outside profile limit/);
}));
