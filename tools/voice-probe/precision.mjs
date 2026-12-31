// Optional final-only CPU pass using pinned whisper-cli stdin/stdout. No temp files.
import { spawn } from 'node:child_process';
import { FRAME_BYTES, MAX_FRAMES, languages, startTiny } from './session.mjs';
const OUTPUT_LIMIT = 256 * 1024;

export function pcmWav(pcm) {
  if (!Buffer.isBuffer(pcm) || !pcm.length || pcm.length % FRAME_BYTES ||
      pcm.length > FRAME_BYTES*MAX_FRAMES) throw Error('invalid PCM');
  const wav = Buffer.alloc(44+pcm.length);
  wav.write('RIFF');wav.writeUInt32LE(wav.length-8,4);wav.write('WAVEfmt ',8);
  wav.writeUInt32LE(16,16);wav.writeUInt16LE(1,20);wav.writeUInt16LE(1,22);
  wav.writeUInt32LE(16000,24);wav.writeUInt32LE(32000,28);wav.writeUInt16LE(2,32);
  wav.writeUInt16LE(16,34);wav.write('data',36);wav.writeUInt32LE(pcm.length,40);
  pcm.copy(wav,44);return wav;
}

export async function whisperFinal(config, lang, pcm, signal, spawnFn=spawn) {
  if (!languages.includes(lang) || !Number.isInteger(config.threads) ||
      config.threads<1 || config.threads>8 || !Number.isInteger(config.timeoutMs) ||
      config.timeoutMs<1000 || config.timeoutMs>60000) throw Error('invalid precision options');
  if (signal?.aborted) throw Error('cancelled');
  const wav=pcmWav(pcm);
  try {
    return await new Promise((resolve,reject)=>{
      // Pinned CLI supports -f - (binary stdin) and -otxt -of - (stdout only).
      const args=['-m',config.model,'-f','-','-l',lang,'-t',String(config.threads),
        '-ng','-np','-nt','-otxt','-of','-'];
      const child=spawnFn(config.exe,args,{shell:false,windowsHide:true,stdio:['pipe','pipe','pipe']});
      const chunks=[];let size=0,failure;
      const fail=reason=>{if(!failure){failure=Error(reason);child.kill();}};
      const abort=()=>fail('cancelled');
      const timer=setTimeout(()=>fail('precision timeout'),config.timeoutMs);
      signal?.addEventListener('abort',abort,{once:true});
      const cleanup=()=>{clearTimeout(timer);signal?.removeEventListener('abort',abort);};
      child.stdout.on('data',chunk=>{
        size+=chunk.length;
        if(size>OUTPUT_LIMIT)fail('precision output limit');
        else if(!failure)chunks.push(chunk);
      });
      // Check the pinned CLI's non-multilingual warning without retaining diagnostics.
      let diagnosticTail='', wrongModel=false, stderrBytes=0;
      child.stderr.on('data',chunk=>{
        stderrBytes+=chunk.length;
        if(stderrBytes>OUTPUT_LIMIT){fail('precision diagnostic limit');return;}
        const part=diagnosticTail+chunk.toString('utf8');
        if(part.includes('model is not multilingual'))wrongModel=true;
        diagnosticTail=part.slice(-128);
      });
      child.stdin.on('error',()=>fail('precision input failed'));
      child.once('error',()=>{cleanup();reject(Error('precision launch failed'));});
      child.once('close',code=>{
        cleanup();
        if(failure||code!==0||wrongModel)return reject(failure??Error('precision engine failed'));
        try{
          const text=new TextDecoder('utf-8',{fatal:true}).decode(Buffer.concat(chunks)).trim();
          if(!text)throw Error('empty precision result');
          resolve(text);
        }catch(e){reject(e);}
      });
      if(signal?.aborted)abort();
      else try{child.stdin.end(wav);}catch{fail('precision input failed');}
    });
  }finally{wav.fill(0);}
}

// Single session, one engine at a time; no PCM retention in fast mode.
// Precision is opt-in and does not replace a nonempty result with an empty one.
export class ProfileSession {
  constructor(tiny,profile,lang,finalize=whisperFinal){
    this.tiny=tiny;this.profile=profile;this.lang=lang;this.finalize=finalize;
    this.frames=0;this.chunks=[];this.state='starting';this.abort=new AbortController();
  }
  async ready(){
    const result=await this.tiny.ready();
    if(this.abort.signal.aborted)throw Error('cancelled');
    this.state='listening';return result;
  }
  async push(pcm){
    if(this.state!=='listening'||!Buffer.isBuffer(pcm)||!pcm.length||
       pcm.length%FRAME_BYTES||this.frames+pcm.length/FRAME_BYTES>this.profile.maxFrames)
      throw Error('profile frame budget');
    const result=await this.tiny.push(pcm);
    if(this.abort.signal.aborted)throw Error('cancelled');
    this.frames+=pcm.length/FRAME_BYTES;
    if(this.profile.mode==='precision')this.chunks.push(Buffer.from(pcm));
    return result;
  }
  clear(){for(const b of this.chunks)b.fill(0);this.chunks=[];}
  async finish(){
    if(this.state!=='listening')throw Error('invalid stop');
    this.state='finalizing';let pcm;
    try{
      const primary=await this.tiny.finish();
      if(this.abort.signal.aborted)throw Error('cancelled');
      if(this.profile.mode==='fast'){this.state='completed';return primary;}
      // No speech from primary: do not invoke Whisper on silence.
      if(!primary.text.trim()){this.state='completed';return {...primary,engine:'tinyasr',precision:'skipped-empty'};}
      pcm=Buffer.concat(this.chunks);this.clear();
      try{
        const text=await this.finalize(this.profile.whisper,this.lang,pcm,this.abort.signal);
        if(this.abort.signal.aborted)throw Error('cancelled');
        this.state='completed';return {...primary,text,engine:'whisper.cpp',precision:'completed'};
      }catch{
        if(this.abort.signal.aborted)throw Error('cancelled');
        this.state='completed';return {...primary,engine:'tinyasr',precision:'unavailable'};
      }
    }finally{pcm?.fill(0);this.clear();}
  }
  cancel(){
    this.abort.abort();this.clear();this.state='cancelled';this.tiny.cancel();
    return {state:'cancelled',text:'',frames:this.frames};
  }
}
export function startProfile(profile,lang){
  return new ProfileSession(startTiny(profile,lang),profile,lang);
}
