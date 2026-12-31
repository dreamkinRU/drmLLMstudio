import { readFile } from 'node:fs/promises';
import { duration, words } from './benchmark.mjs';
import { startTiny, FRAME_BYTES } from './session.mjs';
const [exe,model,vad,en,ru] = process.argv.slice(2);
if (!ru) throw Error('usage: stream-smoke.mjs exe model vad en.wav ru.wav');
for (const [lang,path,expected] of [['en',en,['ask','country']],['ru',ru,['здравствуйте','распознавания']]]) {
  const wav=await readFile(path);duration(wav);
  let pcm;
  for(let p=12;p<wav.length;){const n=wav.readUInt32LE(p+4);if(wav.toString('ascii',p,p+4)==='data')pcm=wav.subarray(p+8,p+8+n);p+=8+n+n%2;}
  if(!pcm)throw Error('missing PCM');
  const session=startTiny({exe,model,vad,threads:2},lang);
  try {
    await session.ready();let partial=false;
    for(let i=0;i<pcm.length;i+=FRAME_BYTES*5){
      const data=pcm.subarray(i,i+FRAME_BYTES*5);
      const padded=Buffer.alloc(Math.ceil(data.length/FRAME_BYTES)*FRAME_BYTES);data.copy(padded);
      const result=await session.push(padded);if(result.text)partial=true;
    }
    const result=await session.finish();
    if(result.state!=='completed'||!partial||!expected.every(x=>words(result.text).includes(x)))throw Error('stream speech smoke failed: '+lang);
    console.log('Real PCM streaming smoke PASS: '+lang+', frames='+result.frames+', partial=true, final=true');
  } finally {session.cancel();}
}
