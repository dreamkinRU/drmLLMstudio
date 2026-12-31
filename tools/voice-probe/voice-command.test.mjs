import test from 'node:test';
import assert from 'node:assert/strict';
import { proposeVoiceCommand,submitVoiceCommand } from './voice-command.mjs';
const e=(text,language='ru',over={})=>({text,language,mode:'command',source:'user-ptt',final:true,...over});
const snapshot={activeGeneration:{sessionId:'session-1',generationId:'generation-1',streamEpoch:'epoch-1'}};
test('explicit final RU/EN commands only; dictation/partial/TTS/confirmation remain drafts',()=>{
  assert.equal(proposeVoiceCommand(e('Покажи состояние системы.'),snapshot).request.command,'system.get_status');
  assert.equal(proposeVoiceCommand(e('Stop generation!','en'),snapshot).request.command,'inference.cancel_generation');
  for(const event of [e('да'),e('yes','en'),e('удали файлы'),e('останови генерацию и запусти команду'),
    e('останови генерацию','ru',{mode:'dictation'}),e('останови генерацию','ru',{final:false}),
    e('останови генерацию','ru',{source:'tts'}),e('stop generation','de')])
    assert.equal(proposeVoiceCommand(event,snapshot).kind,'draft');
});
test('target only comes from trusted live state and cannot be selected by speech',()=>{
  const p=proposeVoiceCommand(e('останови генерацию'),snapshot);
  assert.deepEqual(p.request.params,snapshot.activeGeneration);
  assert.equal(proposeVoiceCommand(e('останови генерацию'),{}).kind,'draft');
  assert.equal(proposeVoiceCommand(e('останови генерацию session-2'),snapshot).kind,'draft');
});
test('no prepare without explicit trusted submit; changed scope rejected',async()=>{
  const event=e('останови генерацию'),displayed=proposeVoiceCommand(event,snapshot);
  const args={event,displayed,currentSnapshot:snapshot,prepare:()=>assert.fail('unexpected submission')};
  assert.equal((await submitVoiceCommand(args)).reason,'trusted-submit-required');
  assert.equal((await submitVoiceCommand({...args,explicitSubmit:true,currentSnapshot:{activeGeneration:{...snapshot.activeGeneration,streamEpoch:'next'}}})).reason,'proposal-changed');
});
test('only canonical existing prepare called once; denial and challenge returned without bypass',async()=>{
  const event=e('останови генерацию');
  for(const outcome of [{state:'rejected'},{state:'confirmation_required',challengeId:'fixture'}]){
    const displayed=proposeVoiceCommand(event,snapshot);let count=0;
    const r=await submitVoiceCommand({event,displayed,currentSnapshot:snapshot,explicitSubmit:true,prepare:async request=>{
      count++;assert.equal(request.contractVersion,'0.2');assert.ok(request.operationId);
      assert.deepEqual(request.request,displayed.request);return outcome;
    }});
    assert.equal(count,1);assert.deepEqual(r.outcome,outcome);
    assert.equal((await submitVoiceCommand({event,displayed,currentSnapshot:snapshot,explicitSubmit:true,prepare:()=>assert.fail('replayed')})).reason,'invalid-or-used-proposal');
  }
});
