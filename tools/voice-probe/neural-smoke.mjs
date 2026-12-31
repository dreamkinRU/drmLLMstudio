// Fixed non-private audition phrases; never feed chat or microphone content to a CLI.
// Call with manually verified native sherpa-onnx binary and model archive contents.
// Output is a new fixed-phrase WAV under a caller-created private temp directory.
import { readFile,stat } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { run } from './benchmark.mjs';
import { audioInfo } from './tts.mjs';
export const phrases=Object.freeze({ru:'Проверка локального озвучивания. Ответ студии готов.',en:'Local speech output check. Studio response is ready.'});
export async function synthFixed({exe,model,tokens,dataDir,output,lang},invoke=run){
  if(!Object.hasOwn(phrases,lang)||![exe,model,tokens,dataDir,output].every(p=>typeof p==='string'&&p.length))
    throw Error('invalid audition config');
  try{await stat(output);throw Error('output exists');}catch(e){if(e.code!=='ENOENT')throw e;}
  const args=[`--vits-model=${model}`,`--vits-tokens=${tokens}`,`--vits-data-dir=${dataDir}`,
    '--provider=cpu','--num-threads=2',`--output-filename=${output}`,phrases[lang]];
  const r=await invoke(exe,args,90000);
  const info=await stat(output);
  if(!info.isFile()||info.size>16*1024*1024)throw Error('invalid neural audio output');
  const bytes=await readFile(output);
  try{return {schema:1,lang,engine:'sherpa-onnx-vits-candidate',wallMs:r.elapsedMs,
    ...audioInfo(bytes),result:'PASS',physicalAudibility:'NOT_VERIFIED'};}
  finally{bytes.fill(0);}
}
if(process.argv[1]&&pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  try{
    const [exe,model,tokens,dataDir,output,lang]=process.argv.slice(2);
    if(process.argv.length!==8)throw Error('usage');
    console.log(JSON.stringify(await synthFixed({exe,model,tokens,dataDir,output,lang})));
  }catch{console.error('Neural TTS smoke failed. Check archived model, phonemizer data and local executable.');process.exitCode=1;}
}
