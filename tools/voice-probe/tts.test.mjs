import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { windowsSpeech, audioInfo, validateSpeech, AudioTurnGate } from './tts.mjs';
import { pcmWav } from './precision.mjs';
import { speechSmoke } from './tts-smoke.mjs';

const request={language:'ru',voice:'Fixture Russian',text:'Пример <speak> текста',rate:0,volume:70};
const voices=[{name:'Fixture Russian',culture:'ru-RU',language:'ru'},
  {name:'Fixture English',culture:'en-US',language:'en'}];
const wav=pcmWav(Buffer.alloc(640));
function worker(code,mode){
  return (exe,args,opts)=>{
    assert.equal(exe,'fixture');
    assert.deepEqual(args.slice(0,4),['-NoLogo','-NoProfile','-NonInteractive','-File']);
    assert.deepEqual(args.slice(-2),['-Mode',mode]);
    assert.ok(!args.some(a=>a.includes(request.text)));
    assert.equal(opts.shell,false);
    return spawn(process.execPath,['-e',code],opts);
  };
}
const candidate=(code,mode,timeoutMs=2000)=>windowsSpeech({spawnFn:worker(code,mode),exe:'fixture',platform:'win32',timeoutMs});
test('strict request language, voice, plain text, budget',()=>{
  assert.deepEqual(validateSpeech(request),request);
  for(const obj of [{...request,language:'de'},{...request,text:'a'.repeat(601)},
    {...request,voice:''},{...request,rate:6},{...request,volume:101},{...request,ssml:true}])
    assert.throws(()=>validateSpeech(obj),/invalid speech request/);
});
test('validates PCM audio and rejects malformed/empty output',()=>{
  assert.deepEqual(audioInfo(wav),{channels:1,sampleRate:16000,bits:16,bytes:684,seconds:.02});
  assert.throws(()=>audioInfo(Buffer.from('not WAV')),/invalid/);
  const x=Buffer.from(wav);x.writeUInt32LE(1234,28);assert.throws(()=>audioInfo(x),/format/);
});
test('real fixture process: filtered inventory, text via stdin, PCM stdout, explicit play',async()=>{
  const listing=candidate("process.stdout.write("+JSON.stringify(JSON.stringify(voices))+")",'list');
  assert.deepEqual(await listing.list(),voices);
  const invalid=candidate("process.stdout.write('[{\"name\":\"X\",\"culture\":\"de-DE\",\"language\":\"de\"}]')",'list');
  await assert.rejects(invalid.list(),/inventory/);
  const code="let s='';process.stdin.setEncoding('utf8');process.stdin.on('data',c=>s+=c);process.stdin.on('end',()=>{if(JSON.parse(s).text!=="+JSON.stringify(request.text)+")process.exit(2);process.stdout.write(Buffer.from('"+wav.toString('base64')+"','base64'));});";
  assert.deepEqual(await candidate(code,'synthesize').synthesize(request),wav);
  const play=candidate("process.stdin.resume();process.stdin.on('end',()=>process.stdout.write('{\"state\":\"completed\"}'));",'play');
  assert.deepEqual(await play.play(request),{state:'completed'});
});
test('process cancellation/timeout, nonwindows and invalid WAV fail closed',async()=>{
  const slow="process.stdin.resume();setInterval(()=>{},1000)";
  await assert.rejects(candidate(slow,'play',1000).play(request),/deadline/);
  const ac=new AbortController(),pending=candidate(slow,'play').play(request,ac.signal);
  ac.abort();await assert.rejects(pending,/cancelled/);
  await assert.rejects(windowsSpeech({platform:'linux'}).list(),/unavailable/);
  await assert.rejects(candidate("process.stdin.resume();process.stdout.write('x')",'synthesize').synthesize(request),/invalid TTS WAV/);
});
test('capture lease awaits actual playback worker close; no simultaneous output',async()=>{
  let begin,release,aborted=false;
  const started=new Promise(r=>begin=r);
  const gate=new AudioTurnGate({play:async(_,signal)=>{
    signal.addEventListener('abort',()=>{aborted=true;},{once:true});begin();
    await new Promise(r=>release=r);return {state:'completed'};
  }});
  const played=gate.speak(request);const rejected=assert.rejects(played,/cancelled/);await started;
  let granted=false;const capture=gate.beginCapture().then(r=>{granted=true;return r;});
  await Promise.resolve();assert.equal(aborted,true);assert.equal(granted,false);
  await assert.rejects(gate.speak(request),/audio busy/);
  release();await rejected;const stop=await capture;assert.equal(granted,true);
  await assert.rejects(gate.speak(request),/audio busy/);stop();
});
test('smoke does not play, reports missing language honestly and clears supplied buffer',async()=>{
  const sample=Buffer.from(wav);
  const result=await speechSmoke({list:async()=>[voices[0]],synthesize:async()=>sample,
    play:()=>assert.fail('automatic playback')});
  assert.equal(result.result,'PARTIAL');assert.equal(result.rows[0].result,'PASS');
  assert.equal(result.rows[1].result,'NOT_RUN');assert.equal(result.playback,'NOT_RUN');
  assert.ok(sample.every(x=>x===0));
  const failed=await speechSmoke({list:async()=>voices,synthesize:async()=>{throw Error('fixture');}});
  assert.equal(failed.result,'FAIL');
});
