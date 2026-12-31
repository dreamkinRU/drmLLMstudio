import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { VoiceSession, FRAME_BYTES, startTiny } from './session.mjs';
function child(mode='ok'){
  const program=`let bytes=0,n=0;console.log('ready');process.stdin.on('data',b=>{bytes+=b.length;while(bytes>=640){bytes-=640;n++;console.log('partial\\t'+Buffer.from('Привет '+n).toString('hex'));console.log('ack\\t'+(${mode==='bad'?'n+1':'n'}));}});process.stdin.on('end',()=>{console.log('final\\t'+Buffer.from('Привет мир').toString('hex'));});`;
  return spawn(process.execPath,['-e',program],{stdio:['pipe','pipe','pipe']});
}
test('real child framing, partial snapshot, final and closed process',async()=>{
  const s=new VoiceSession(child(),3000);
  assert.equal((await s.ready()).state,'listening');
  assert.equal((await s.push(Buffer.alloc(FRAME_BYTES*2))).text,'Привет 2');
  const end=await s.finish();assert.deepEqual(end,{state:'completed',text:'Привет мир',frames:2});
  assert.equal(s.didClose,true);
  await assert.rejects(s.push(Buffer.alloc(FRAME_BYTES)));
});
test('invalid input, explicit cancellation, rejects stale input',async()=>{
  const s=new VoiceSession(child(),3000);await s.ready();
  await assert.rejects(s.push(Buffer.alloc(639)));
  assert.equal(s.cancel().state,'cancelled');
  await assert.rejects(s.push(Buffer.alloc(FRAME_BYTES)));
  assert.equal(s.snapshot().text,'');
});
test('bad ack fails closed; only RU/EN accepted',async()=>{
  const s=new VoiceSession(child('bad'),3000);await s.ready();
  await assert.rejects(s.push(Buffer.alloc(FRAME_BYTES)),/protocol error/);
  assert.equal(s.snapshot().state,'failed');
  assert.throws(()=>startTiny({},'de'),/unsupported language/);
});
