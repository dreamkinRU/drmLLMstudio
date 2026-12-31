// Fixed non-private RU/EN sample. No audio/transcript file or automatic playback.
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { windowsSpeech, audioInfo } from './tts.mjs';
const phrases=Object.freeze({
  ru:'Проверка локального озвучивания. Ответ студии готов.',
  en:'Local speech output check. Studio response is ready.'
});
const request=(language,voice)=>({language,voice,text:phrases[language],rate:0,volume:70});
export async function speechSmoke(backend){
  const voices=await backend.list(),rows=[];
  for(const language of ['ru','en']){
    const candidates=voices.filter(v=>v.language===language).sort((a,b)=>a.name.localeCompare(b.name));
    if(!candidates.length){rows.push({language,result:'NOT_RUN',reason:'no installed voice'});continue;}
    const voice=candidates[0].name,started=performance.now();let audio;
    try{
      audio=await backend.synthesize(request(language,voice));
      rows.push({language,voice,result:'PASS',wallMs:performance.now()-started,...audioInfo(audio)});
    }catch{rows.push({language,voice,result:'FAIL'});}
    finally{audio?.fill(0);}
  }
  return {schema:1,engine:'windows-sapi-candidate',playback:'NOT_RUN',rows,
    result:rows.some(r=>r.result==='FAIL')?'FAIL':rows.every(r=>r.result==='PASS')?'PASS':'PARTIAL'};
}
if(process.argv[1]&&pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  try{
    const backend=windowsSpeech();
    const [mode,lang,voice]=process.argv.slice(2);
    if(mode==='list'&&process.argv.length===3)console.log(JSON.stringify(await backend.list(),null,2));
    else if(mode==='smoke'&&process.argv.length===3){
      const report=await speechSmoke(backend);console.log(JSON.stringify(report,null,2));
      if(report.result!=='PASS')process.exitCode=1;
    }else if(mode==='play'&&process.argv.length===5&&Object.hasOwn(phrases,lang)){
      const result=await backend.play(request(lang,voice));
      console.log(JSON.stringify({language:lang,playback:result.state,physicalAudibility:'NOT_VERIFIED'}));
    }else throw Error('usage');
  }catch{console.error('TTS candidate unavailable or failed. Usage: node tts-smoke.mjs list | smoke | play ru|en "voice name"');process.exitCode=1;}
}
