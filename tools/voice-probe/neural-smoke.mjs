// Fixed non-private audition phrases; never feed chat or microphone content to a CLI.
// Call with manually verified native sherpa-onnx binary and model archive contents.
// Output is a new fixed-phrase WAV under a caller-created private temp directory.
import { readFile,stat } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { run } from './benchmark.mjs';
import { audioInfo } from './tts.mjs';
export const phrases=Object.freeze({ru:'Проверка локального озвучивания. Ответ студии готов.',en:'Local speech output check. Studio response is ready.'});
// The native CLI receives argv through the child CRT, which re-encodes the wide command
// line with the system ANSI code page. On Windows with ACP != 65001 (e.g. 1251) a UTF-8
// phrase arrives as mojibake bytes and sherpa-onnx warns "Non UTF8 encoded string is
// received", producing unintelligible speech from a healthy WAV. Decoding the UTF-8 bytes
// through the ANSI code page makes the CRT round-trip them back to the identical bytes.
// The console code page (chcp.com) can differ from the system ANSI code page that the
// child CRT uses for argv conversion (e.g. console 65001 with ACP 1251), so prefer the
// registry ACP value and keep chcp.com only as a fallback.
function detectAnsiCodePage(){
  const reg=spawnSync('reg.exe',['query','HKLM\\SYSTEM\\CurrentControlSet\\Control\\Nls\\CodePage','/v','ACP'],{encoding:'utf8',windowsHide:true,stdio:['ignore','pipe','ignore']});
  const m=/\bACP\s+REG_SZ\s+(\d+)/i.exec(String(reg.stdout??''));
  if(m)return Number(m[1]);
  const r=spawnSync('chcp.com',[],{encoding:'utf8',windowsHide:true,stdio:['ignore','pipe','ignore']});
  const c=/Active code page:\s*(\d+)/i.exec(String(r.stdout??''));
  const cp=c?Number(c[1]):NaN;
  if(!Number.isInteger(cp)||cp<1||cp>99999)throw Error('ANSI code page detection failed');
  return cp;
}
export function encodeArgvText(text,platform=process.platform,codePage){
  if(codePage===undefined)codePage=platform==='win32'?detectAnsiCodePage():65001;
  if(!Number.isInteger(codePage)||codePage<1||codePage>99999)throw Error('invalid ANSI code page');
  if(platform!=='win32'||codePage===65001)return text;
  return new TextDecoder(`windows-${codePage}`).decode(Buffer.from(text,'utf8'));
}
export async function synthFixed({exe,model,tokens,dataDir,output,lang},invoke=run,env={}){
  if(!Object.hasOwn(phrases,lang)||![exe,model,tokens,dataDir,output].every(p=>typeof p==='string'&&p.length))
    throw Error('invalid audition config');
  if(typeof env!=='object'||env===null||Array.isArray(env)||Object.keys(env).some(k=>!['platform','codePage'].includes(k))||
      (env.platform!==undefined&&typeof env.platform!=='string')||
      (env.codePage!==undefined&&(!Number.isInteger(env.codePage)||env.codePage<1||env.codePage>99999)))
    throw Error('invalid argv environment');
  try{await stat(output);throw Error('output exists');}catch(e){if(e.code!=='ENOENT')throw e;}
  const args=[`--vits-model=${model}`,`--vits-tokens=${tokens}`,`--vits-data-dir=${dataDir}`,
    '--provider=cpu','--num-threads=2',`--output-filename=${output}`,
    encodeArgvText(phrases[lang],env.platform,env.codePage)];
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
    if(process.argv.length!==8)throw Error('usage: node neural-smoke.mjs <exe> <model> <tokens> <dataDir> <output.wav> <ru|en> (env DRM_TTS_ANSI_CP overrides auto-detected ANSI code page)');
    const codePage=process.env.DRM_TTS_ANSI_CP===undefined?undefined:Number(process.env.DRM_TTS_ANSI_CP);
    console.log(JSON.stringify(await synthFixed({exe,model,tokens,dataDir,output,lang},run,{codePage})));
  }catch(e){console.error('Neural TTS smoke failed: '+e.message);process.exitCode=1;}
}
