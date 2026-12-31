// Dev-only TTS boundary. One local worker per request; no UI or production IPC.
// The Windows candidate uses installed SAPI voices, never silently falls back.
import { spawn } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { languages } from './session.mjs';
const script=fileURLToPath(new URL('./tts-probe.ps1',import.meta.url));
const MAX_AUDIO=16*1024*1024, MAX_LIST=128*1024;
const plain=v=>typeof v==='string'&&v.trim().length>0;
const bounded=(v,min,max)=>Number.isInteger(v)&&v>=min&&v<=max;

export function validateSpeech(request){
  if(!request||typeof request!=='object'||Array.isArray(request)||
      Object.keys(request).some(k=>!['language','voice','text','rate','volume'].includes(k))||
      !languages.includes(request.language)||!plain(request.voice)||request.voice.length>256||
      !plain(request.text)||request.text.length>600||
      !bounded(request.rate,-5,5)||!bounded(request.volume,0,100))throw Error('invalid speech request');
  return {...request};
}
export function audioInfo(wav){
  if(!Buffer.isBuffer(wav)||wav.length<44||wav.length>MAX_AUDIO||
      wav.toString('ascii',0,4)!=='RIFF'||wav.toString('ascii',8,12)!=='WAVE'||
      wav.readUInt32LE(4)!==wav.length-8)throw Error('invalid TTS WAV');
  let format,data;
  for(let p=12;p<wav.length;){
    if(p+8>wav.length)throw Error('truncated TTS WAV');
    const type=wav.toString('ascii',p,p+4),size=wav.readUInt32LE(p+4),start=p+8,end=start+size,next=end+size%2;
    if(next>wav.length)throw Error('truncated TTS WAV');
    if(type==='fmt '){
      if(format||size<16||wav.readUInt16LE(start)!==1)throw Error('non-PCM TTS WAV');
      const channels=wav.readUInt16LE(start+2),sampleRate=wav.readUInt32LE(start+4),
        byteRate=wav.readUInt32LE(start+8),align=wav.readUInt16LE(start+12),bits=wav.readUInt16LE(start+14);
      if(![1,2].includes(channels)||!bounded(sampleRate,8000,48000)||![8,16].includes(bits)||
          align!==channels*bits/8||byteRate!==sampleRate*align)throw Error('invalid PCM format');
      format={channels,sampleRate,bits,byteRate,align};
    }else if(type==='data'){
      if(data!==undefined||!size)throw Error('invalid PCM data');data=size;
    }
    p=next;
  }
  if(!format||data===undefined||data%format.align||data/format.byteRate>120)throw Error('invalid PCM duration');
  return {channels:format.channels,sampleRate:format.sampleRate,bits:format.bits,
    bytes:wav.length,seconds:data/format.byteRate};
}
function voicesFrom(bytes){
  const voices=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes));
  if(!Array.isArray(voices)||voices.length>128||voices.some(v=>!v||!plain(v.name)||
      v.name.length>256||!plain(v.culture)||v.culture.length>32||
      !languages.includes(v.language)||v.culture.toLowerCase().split('-')[0]!==v.language))
    throw Error('invalid voice inventory');
  return voices;
}
export function windowsSpeech({spawnFn=spawn,exe,platform=process.platform,timeoutMs=60000}={}){
  if(!bounded(timeoutMs,1000,120000))throw Error('invalid TTS deadline');
  function run(mode,request,signal){
    if(platform!=='win32')return Promise.reject(Error('Windows speech candidate unavailable'));
    if(signal?.aborted)return Promise.reject(Error('cancelled'));
    const path=exe??join(process.env.SystemRoot??'C:\\Windows','System32','WindowsPowerShell','v1.0','powershell.exe');
    const input=mode==='list'?Buffer.alloc(0):Buffer.from(JSON.stringify(validateSpeech(request)),'utf8');
    return new Promise((resolve,reject)=>{
      const child=spawnFn(path,['-NoLogo','-NoProfile','-NonInteractive','-File',script,'-Mode',mode],
        {shell:false,windowsHide:true,stdio:['pipe','pipe','pipe']});
      const chunks=[];let size=0,failure;
      const fail=reason=>{if(!failure){failure=Error(reason);child.kill();}};
      const abort=()=>fail('cancelled');
      const timer=setTimeout(()=>fail('TTS deadline exceeded'),timeoutMs);
      signal?.addEventListener('abort',abort,{once:true});
      const cleanup=()=>{clearTimeout(timer);signal?.removeEventListener('abort',abort);input.fill(0);};
      const wipe=()=>chunks.forEach(b=>b.fill(0));
      child.stdout.on('data',chunk=>{
        size+=chunk.length;
        if(size>(mode==='synthesize'?MAX_AUDIO:MAX_LIST)){chunk.fill(0);fail('TTS output limit');}
        else if(!failure)chunks.push(chunk);else chunk.fill(0);
      });
      // Diagnostics are deliberately not returned or logged.
      child.stderr.resume();
      child.stdin.on('error',()=>fail('TTS input failed'));
      child.once('error',()=>{cleanup();wipe();reject(Error('TTS launch failed'));});
      child.once('close',code=>{
        cleanup();
        if(failure||code!==0){wipe();return reject(failure??Error('TTS process failed'));}
        const bytes=Buffer.concat(chunks);wipe();
        try{
          if(mode==='synthesize'){audioInfo(bytes);return resolve(bytes);}
          const result=mode==='list'?voicesFrom(bytes):JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes));
          if(mode==='play'&&result?.state!=='completed')throw Error('invalid playback result');
          bytes.fill(0);resolve(result);
        }catch(e){bytes.fill(0);reject(e);}
      });
      if(signal?.aborted)abort();else try{child.stdin.end(input);}catch{fail('TTS input failed');}
    });
  }
  return Object.freeze({list:signal=>run('list',undefined,signal),
    synthesize:(request,signal)=>run('synthesize',request,signal),play:(request,signal)=>run('play',request,signal)});
}

// Integration reference: a capture lease is not granted until the active TTS worker closes.
// Does not activate the microphone; capture owner must call release after it actually stops.
export class AudioTurnGate {
  constructor(backend){this.backend=backend;this.active=null;this.capture=null;}
  async speak(request){
    if(this.capture||this.active)throw Error('audio busy');
    const input=validateSpeech(request),controller=new AbortController(),entry={controller};
    this.active=entry;
    try{
      entry.done=Promise.resolve().then(()=>this.backend.play(input,controller.signal));
      const result=await entry.done;
      if(controller.signal.aborted)throw Error('cancelled');
      return result;
    }finally{if(this.active===entry)this.active=null;}
  }
  async cancel(){
    const entry=this.active;
    if(!entry)return;
    entry.controller.abort();
    try{await entry.done;}catch{}
  }
  async beginCapture(){
    if(this.capture)throw Error('capture already leased');
    const lease={};this.capture=lease;
    await this.cancel();
    return ()=>{if(this.capture===lease)this.capture=null;};
  }
}
