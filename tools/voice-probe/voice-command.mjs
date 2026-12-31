// Dev-only command proposal adapter for the inspected Studio contract v0.2.
// This module has no executor, shell, confirmation API, permission grants or UI imports.
import { randomUUID } from 'node:crypto';
const issued=new WeakSet(),spent=new WeakSet();
const maps={
  ru:new Map([['покажи состояние системы','system.get_status'],['останови генерацию','inference.cancel_generation']]),
  en:new Map([['show system status','system.get_status'],['stop generation','inference.cancel_generation']])
};
const normalize=text=>text.normalize('NFC').trim().toLowerCase().replace(/\s+/gu,' ').replace(/[.!?]$/u,'');
const id=v=>typeof v==='string'&&v.length>0&&Buffer.byteLength(v)<=128&&!/[\p{Cc}\p{Cf}]/u.test(v);
const draft=reason=>Object.freeze({kind:'draft',reason});
function target(snapshot){
  const g=snapshot?.activeGeneration;
  if(!g||![g.sessionId,g.generationId,g.streamEpoch].every(id))return null;
  return {sessionId:g.sessionId,generationId:g.generationId,streamEpoch:g.streamEpoch};
}
export function proposeVoiceCommand(event,snapshot){
  // mode/final/source must come from an authenticated capture owner, never ASR text.
  if(event?.mode!=='command'||event.final!==true||event.source!=='user-ptt')return draft('not-explicit-final-command');
  if(!Object.hasOwn(maps,event.language)||typeof event.text!=='string'||event.text.length>256||
     /[\p{Cc}\p{Cf}]/u.test(event.text))return draft('invalid-command');
  const op=maps[event.language].get(normalize(event.text));
  if(!op)return draft('unknown-or-ambiguous');
  let request={command:op};
  if(op==='inference.cancel_generation'){
    const params=target(snapshot);if(!params)return draft('no-active-generation');
    request={command:op,params:Object.freeze(params)};
  }
  const proposal=Object.freeze({kind:'proposal',request:Object.freeze(request)});
  issued.add(proposal);return proposal;
}
// Caller provides the same event, the proposal displayed earlier and live target.
// The submit signal is an explicit trusted UI action; a spoken "yes" is never a signal.
// prepare is the sole typed submission boundary (may return accepted or challenge).
export async function submitVoiceCommand({event,displayed,currentSnapshot,explicitSubmit,prepare}){
  if(explicitSubmit!==true||typeof prepare!=='function'||displayed?.kind!=='proposal')
    return Object.freeze({kind:'not-submitted',reason:'trusted-submit-required'});
  if(!issued.has(displayed)||spent.has(displayed))return Object.freeze({kind:'not-submitted',reason:'invalid-or-used-proposal'});
  const fresh=proposeVoiceCommand(event,currentSnapshot);
  if(fresh.kind!=='proposal'||JSON.stringify(fresh.request)!==JSON.stringify(displayed.request))
    return Object.freeze({kind:'not-submitted',reason:'proposal-changed'});
  spent.add(displayed);
  const request={contractVersion:'0.2',operationId:randomUUID(),request:fresh.request};
  // No retry, no confirm invocation, no follow-up execute.
  return {kind:'submitted',outcome:await prepare(request)};
}
