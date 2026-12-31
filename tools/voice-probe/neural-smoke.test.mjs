import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp,writeFile,rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { synthFixed,phrases,encodeArgvText } from './neural-smoke.mjs';
import { pcmWav } from './precision.mjs';
test('exact fixed phrase, CPU flags, distinct output and metadata only',async()=>{
  const dir=await mkdtemp(join(tmpdir(),'drm-neural-test-'));
  try{
    const c={exe:'fixture',model:'model',tokens:'tokens',dataDir:'data',output:join(dir,'sample.wav'),lang:'ru'};
    const r=await synthFixed(c,async(exe,args,timeout)=>{
      assert.equal(exe,'fixture');assert.ok(args.includes('--provider=cpu'));assert.ok(args.includes('--num-threads=2'));
      assert.equal(args.at(-1),phrases.ru);assert.equal(timeout,90000);
      await writeFile(c.output,pcmWav(Buffer.alloc(640)));return {elapsedMs:123};
    },{platform:'linux'});
    assert.equal(r.result,'PASS');assert.equal(r.physicalAudibility,'NOT_VERIFIED');
    assert.equal(JSON.stringify(r).includes(phrases.ru),false);
    await assert.rejects(synthFixed(c,()=>assert.fail('overwritten')),/output exists/);
    await assert.rejects(synthFixed({...c,lang:'de'},()=>assert.fail('unexpected'),{platform:'linux'}),/invalid/);
  }finally{await rm(dir,{recursive:true,force:true});}
});
test('Windows argv text round-trips through the ANSI code page; UTF-8 ACP and non-Windows pass through',async()=>{
  const dec=new TextDecoder('windows-1251');
  const table={};
  for(let b=0;b<256;b++)table[dec.decode(Buffer.from([b]))]=b;
  const utf8=Buffer.from(phrases.ru,'utf8');
  const encoded=encodeArgvText(phrases.ru,'win32',1251);
  assert.notEqual(encoded,phrases.ru);
  // Child CRT re-encodes the wide argv with ACP 1251 back to the identical UTF-8 bytes.
  assert.ok(Buffer.from([...encoded].map(ch=>table[ch])).equals(utf8));
  assert.equal(encodeArgvText(phrases.ru,'win32',65001),phrases.ru);
  assert.equal(encodeArgvText(phrases.ru,'linux',1251),phrases.ru);
  assert.throws(()=>encodeArgvText(phrases.ru,'win32',0),/invalid ANSI code page/);
  const dir=await mkdtemp(join(tmpdir(),'drm-neural-test-'));
  try{
    const c={exe:'fixture',model:'model',tokens:'tokens',dataDir:'data',output:join(dir,'sample.wav'),lang:'ru'};
    const seen=[];
    const r=await synthFixed(c,async(exe,args)=>{
      seen.push(args.at(-1));
      await writeFile(c.output,pcmWav(Buffer.alloc(640)));return {elapsedMs:1};
    },{platform:'win32',codePage:1251});
    assert.equal(r.result,'PASS');
    assert.equal(seen.length,1);assert.equal(seen[0],encoded);
    assert.ok(Buffer.from([...seen[0]].map(ch=>table[ch])).equals(utf8));
    await assert.rejects(synthFixed(c,()=>assert.fail('unexpected'),{platform:'win32',codePage:100000}),/invalid/);
  }finally{await rm(dir,{recursive:true,force:true});}
});
