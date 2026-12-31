import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { duration } from './benchmark.mjs';
import { pcmWav, whisperFinal, ProfileSession } from './precision.mjs';
import { FRAME_BYTES, MAX_FRAMES } from './session.mjs';
const config={exe:'fixture',model:'fixture',threads:2,timeoutMs:2000};
const pcm=Buffer.alloc(FRAME_BYTES*2,3);
function fakeCli(code){
  return (exe,args,opts)=>{
    assert.equal(exe,'fixture');
    assert.deepEqual(args,['-m','fixture','-f','-','-l','ru','-t','2','-ng','-np','-nt','-otxt','-of','-']);
    assert.equal(opts.shell,false);
    return spawn(process.execPath,['-e',code],opts);
  };
}
test('WAV encodes bounded PCM, real pipe subprocess returns UTF-8 final text',async()=>{
  const wav=pcmWav(pcm);assert.equal(duration(wav),.04);assert.deepEqual(wav.subarray(44),pcm);
  assert.throws(()=>pcmWav(Buffer.alloc(FRAME_BYTES*(MAX_FRAMES+1))));
  const script="let p=[];process.stdin.on('data',b=>p.push(b));process.stdin.on('end',()=>{let b=Buffer.concat(p);if(b.toString('ascii',0,4)!=='RIFF'||b.length!==1324)process.exit(3);process.stdout.write('Привет мир');});";
  assert.equal(await whisperFinal(config,'ru',pcm,undefined,fakeCli(script)),'Привет мир');
});
test('precision process rejects empty, nonzero, wrong-language model and oversized output',async()=>{
  for(const [code,err] of [
    ["process.stdin.resume();",/empty/],
    ["process.stdin.resume();process.exitCode=2;",/engine failed/],
    ["process.stdin.resume();process.stderr.write('model is not multilingual');process.stdout.write('hello');",/engine failed/],
    ["process.stdin.resume();process.stdout.write('x'.repeat(300000));",/output limit/]
  ])await assert.rejects(whisperFinal(config,'ru',pcm,undefined,fakeCli(code)),err);
  await assert.rejects(whisperFinal(config,'de',pcm),/invalid precision options/);
});
test('deadline and cancellation kill real subprocess',async()=>{
  const cli=fakeCli("process.stdin.resume();setInterval(()=>{},1000)");
  await assert.rejects(whisperFinal({...config,timeoutMs:1000},'ru',pcm,undefined,cli),/timeout/);
  const a=new AbortController();const p=whisperFinal(config,'ru',pcm,a.signal,cli);
  a.abort();await assert.rejects(p,/cancelled/);
});
function primary(text='Диктовка'){
  let finished=false;
  return {ready:async()=>({state:'listening'}),push:async()=>({state:'listening',text:'часть'}),
    finish:async()=>{finished=true;return {state:'completed',text,frames:2};},
    cancel:()=>{},get finished(){return finished;}};
}
async function session(mode,fn,engine=primary()){
  const s=new ProfileSession(engine,{mode,maxFrames:2,whisper:config},'ru',fn);
  await s.ready();await s.push(pcm);return s;
}
test('fast mode preserves primary and retains no PCM; resource frame limit',async()=>{
  const s=await session('fast',()=>assert.fail('precision invoked'));
  assert.equal(s.chunks.length,0);await assert.rejects(s.push(pcm),/budget/);
  assert.equal((await s.finish()).text,'Диктовка');
});
test('secondary runs only after primary completion; input zeroed, fallback and silence',async()=>{
  const engine=primary();let retained;
  const s=await session('precision',async(c,l,b)=>{
    assert.equal(engine.finished,true);assert.equal(l,'ru');assert.deepEqual(b,pcm);retained=b;
    return 'Уточнённая диктовка';
  },engine);
  assert.deepEqual(await s.finish(),{state:'completed',text:'Уточнённая диктовка',frames:2,engine:'whisper.cpp',precision:'completed'});
  assert.ok(retained.every(v=>v===0));assert.equal(s.chunks.length,0);
  const fallback=await session('precision',async()=>{throw Error('offline');});
  assert.equal((await fallback.finish()).precision,'unavailable');
  const silent=await session('precision',()=>assert.fail('precision invoked'),primary(''));
  assert.equal((await silent.finish()).precision,'skipped-empty');
});
test('cancel during secondary discards result, no stale final',async()=>{
  let begin,release;const started=new Promise(r=>begin=r);
  const s=await session('precision',async(c,l,b,signal)=>{
    begin();await new Promise(r=>release=r);assert.equal(signal.aborted,true);return 'late';
  });
  const result=s.finish();await started;assert.equal(s.cancel().text,'');release();
  await assert.rejects(result,/cancelled/);
});

test('headless smoke reports timing/status only, precision fallback is not PASS',async()=>{
  const {runProfileWav}=await import('./profile-smoke.mjs');
  const p={mode:'precision',maxFrames:2};
  let cancelled=0;
  const start=()=>({ready:async()=>{},push:async()=>({text:'private partial'}),
    finish:async()=>({state:'completed',text:'private final',frames:2,precision:'unavailable',engine:'tinyasr'}),
    cancel:()=>cancelled++});
  const report=await runProfileWav(p,'ru',pcmWav(pcm),start);
  assert.equal(report.result,'FAIL');assert.equal(report.finalNonempty,true);
  assert.equal(JSON.stringify(report).includes('private'),false);assert.equal(cancelled,1);
  await assert.rejects(runProfileWav({...p,maxFrames:1},'ru',pcmWav(pcm),start),/frame budget/);
});

test('public fixture keywords must be present in precision final; no text in report',async()=>{
  const {runProfileWav}=await import('./profile-smoke.mjs');
  const start=()=>({ready:async()=>{},push:async()=>({text:'partial'}),
    finish:async()=>({state:'completed',text:'wrong final',frames:2,precision:'completed',engine:'whisper.cpp'}),
    cancel:()=>{}});
  const r=await runProfileWav({mode:'precision',maxFrames:2},'en',pcmWav(pcm),start,['country']);
  assert.equal(r.result,'FAIL');assert.equal(r.keywordsMatch,false);assert.equal(JSON.stringify(r).includes('wrong final'),false);
});
