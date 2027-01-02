import { classifyVoiceFailure } from './ptt-diagnostics.mjs';
const $=id=>document.getElementById(id);
const token=document.querySelector('meta[name="voice-token"]').content;
let ctx,media,source,worklet,lease,queue=[],pending=null,active=false,serial=0,frames=0;
const state=s=>{$('state').textContent=s;};
function buttons(on){$('start').disabled=on;$('lang').disabled=on;$('stop').disabled=!active;$('cancel').disabled=!on;$('draft').readOnly=on;}
async function call(path,body,session=lease){
  const res=await fetch(path,{method:'POST',headers:{'X-Voice-Token':token,...(session?{'X-Voice-Session':session}:{})},body,cache:'no-store'});
  if(!res.ok)throw Error('voice request failed');return res.json();
}
function detach(){
  active=false;worklet?.disconnect();source?.disconnect();media?.getTracks().forEach(t=>t.stop());
  if(ctx)void ctx.close().catch(()=>{});ctx=media=source=worklet=null;
}
async function cancel(message='Отменено.'){
  serial++;const current=lease;lease=null;detach();queue=[];$('draft').value='';buttons(false);state(message);
  if(current)try{await call('/cancel',undefined,current);}catch{}
}
async function pump(epoch){
  if(pending||!queue.length||!lease||epoch!==serial)return;
  const parts=queue.splice(0,10),chunk=new Uint8Array(parts.length*640);
  for(let i=0;i<parts.length;i++)chunk.set(new Uint8Array(parts[i]),i*640);
  const old=lease;
  pending=call('/pcm',chunk,old).then(r=>{if(epoch===serial)$('draft').value=r.text;});
  try{await pending;}catch{if(epoch===serial)await cancel('Ошибка распознавания.');}
  finally{pending=null;}
  if(epoch===serial&&queue.length)void pump(epoch);
}
$('start').onclick=async()=>{
  const epoch=++serial;frames=0;queue=[];$('draft').value='';buttons(true);state('Подготовка микрофона…');
  let phase='capture';
  try{
    const captured=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1},video:false});
    if(epoch!==serial){captured.getTracks().forEach(t=>t.stop());return;}media=captured;
    phase='audio-context';
    ctx=new AudioContext({sampleRate:16000});
    phase='audio-rate';
    if(ctx.sampleRate!==16000)throw Error('unsupported capture rate');
    phase='worklet';
    await ctx.audioWorklet.addModule('/pcm-worklet.mjs');
    phase='engine';
    const r=await call('/start',$('lang').value,null);
    if(epoch!==serial){if(r.lease)await call('/cancel',undefined,r.lease);return;}lease=r.lease;
    phase='graph';
    source=ctx.createMediaStreamSource(media);worklet=new AudioWorkletNode(ctx,'voice-pcm');
    // Keep graph active without audible loopback.
    const muted=ctx.createGain();muted.gain.value=0;source.connect(worklet);worklet.connect(muted);muted.connect(ctx.destination);
    active=true;buttons(true);state('Слушаю…');media.getTracks().forEach(t=>t.addEventListener('ended',()=>{if(epoch===serial)void cancel('Микрофон отключён.');},{once:true}));
    worklet.port.onmessage=e=>{
      if(!active||epoch!==serial)return;
      if(++frames>3000||queue.length>=100){void cancel('Лимит записи или отставание обработки.');return;}
      queue.push(e.data);void pump(epoch);
    };
    phase='resume';
    await ctx.resume();
  }catch(error){
    if(epoch===serial){
      const failure=classifyVoiceFailure(phase,error);
      // Persist only the code across a page refresh, never browser error text or device information.
      try{sessionStorage.setItem('voice-ptt-last-error-v1',failure.code);}catch{}
      console.warn('VOICE_CAPTURE_DIAGNOSTIC',failure.code);
      await cancel(failure.message);
    }
  }
};
$('stop').onclick=async()=>{
  if(!active)return;const epoch=serial;detach();$('stop').disabled=true;state('Завершение…');
  try{
    while(epoch===serial&&(pending||queue.length)){if(pending)await pending;else await pump(epoch);}
    if(epoch!==serial)return;
    const r=await call('/stop');if(epoch!==serial)return;
    lease=null;$('draft').value=r.text;buttons(false);state('Готово. Текст можно редактировать.');
  }catch{if(epoch===serial)await cancel('Не удалось завершить распознавание.');}
};
$('cancel').onclick=()=>void cancel();
window.addEventListener('pagehide',()=>{const current=lease;detach();if(current)void fetch('/cancel',{method:'POST',headers:{'X-Voice-Token':token,'X-Voice-Session':current},keepalive:true}).catch(()=>{});});
try{
  const previous=sessionStorage.getItem('voice-ptt-last-error-v1');
  if(previous&&/^MIC_[A-Z_]{3,48}$/.test(previous))state('Последняя ошибка захвата: '+previous+' (без аудиоданных)');
}catch{}
