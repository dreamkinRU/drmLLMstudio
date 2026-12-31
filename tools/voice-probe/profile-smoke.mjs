// Dev-only offline smoke with explicit user-supplied WAV and existing binaries.
import { readFile, stat } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { duration, words } from './benchmark.mjs';
import { FRAME_BYTES, languages } from './session.mjs';
import { loadVoiceProfile } from './voice-profile.mjs';
import { startProfile } from './precision.mjs';

export async function runProfileWav(profile,lang,wav,start=startProfile,expected=[]){
  if(!languages.includes(lang)||wav.length>32*1024*1024)throw Error('invalid smoke input');
  const audioSeconds=duration(wav);let pcm;
  for(let p=12;p<wav.length;){
    const n=wav.readUInt32LE(p+4);
    if(wav.toString('ascii',p,p+4)==='data')pcm=wav.subarray(p+8,p+8+n);
    p+=8+n+n%2;
  }
  if(Math.ceil(pcm.length/FRAME_BYTES)>profile.maxFrames)throw Error('WAV exceeds frame budget');
  const started=performance.now(),session=start(profile,lang);
  let firstPartialMs=null;
  try{
    await session.ready();
    for(let i=0;i<pcm.length;i+=FRAME_BYTES*5){
      const chunk=pcm.subarray(i,i+FRAME_BYTES*5);
      const padded=Buffer.alloc(Math.ceil(chunk.length/FRAME_BYTES)*FRAME_BYTES);
      chunk.copy(padded);
      try{
        const result=await session.push(padded);
        if(firstPartialMs===null&&result.text.trim())firstPartialMs=performance.now()-started;
      }finally{padded.fill(0);}
    }
    const result=await session.finish();
    const finalNonempty=Boolean(result.text.trim());
    const keywordsMatch=expected.length?expected.every(term=>words(result.text).includes(term)):null;
    return {schema:1,lang,mode:profile.mode,frames:result.frames,audioSeconds,
      firstPartialMs,wallMs:performance.now()-started,finalNonempty,keywordsMatch,
      engine:result.engine??'tinyasr',precision:result.precision??'not-requested',
      result:result.state==='completed'&&finalNonempty&&keywordsMatch!==false&&
        (profile.mode!=='precision'||result.precision==='completed')?'PASS':'FAIL'};
  }finally{session.cancel();}
}
if(process.argv[1]&&pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  try{
    const [manifest,lang,path,fixture]=process.argv.slice(2);
    if(![5,6].includes(process.argv.length)||!languages.includes(lang)||(fixture!==undefined&&fixture!=='public-fixture'))throw Error('usage: node profile-smoke.mjs profile.json ru|en sample.wav');
    const profile=await loadVoiceProfile(manifest);
    const info=await stat(path);
    if(!info.isFile()||info.size>32*1024*1024)throw Error('invalid WAV size');
    const wav=await readFile(path);
    try{
      const report=await runProfileWav(profile,lang,wav,startProfile,fixture==='public-fixture'?(lang==='ru'?['здравствуйте','распознавания']:['ask','country']):[]);
      console.log(JSON.stringify(report,null,2));
      if(report.result!=='PASS')process.exitCode=1;
    }finally{wav.fill(0);}
  }catch{console.error('Voice smoke failed (check profile, audio and local engine files).');process.exitCode=1;}
}
