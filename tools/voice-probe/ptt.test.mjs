import test from 'node:test';
import assert from 'node:assert/strict';
import { createLab } from './ptt.mjs';
test('loopback access, per-session lease, RU/EN, cancellation and draft only',async()=>{
  const token='a'.repeat(64);let cancelled=0,starts=0;
  const server=createLab(lang=>{
    starts++;return {ready:async()=>({state:'listening',text:'',frames:0}),push:async b=>({state:'listening',text:'Привет',frames:b.length/640}),finish:async()=>({state:'completed',text:'Привет мир',frames:1}),cancel:()=>cancelled++};
  },token);
  await new Promise(r=>server.listen(0,'127.0.0.1',r));
  const base='http://127.0.0.1:'+server.address().port;
  const post=(path,body,lease,origin=base,t=token)=>fetch(base+path,{method:'POST',headers:{Origin:origin,'X-Voice-Token':t,...(lease?{'X-Voice-Session':lease}:{})},body});
  try{
    const diagnosticAsset=await fetch(base+'/ptt-diagnostics.mjs');
    assert.equal(diagnosticAsset.status,200);
    assert.match(await diagnosticAsset.text(),/MIC_PERMISSION_DENIED/);
    const clientAsset=await fetch(base+'/ptt-client.mjs');
    assert.equal(clientAsset.status,200);
    assert.match(await clientAsset.text(),/classifyVoiceFailure/);
    assert.equal((await fetch(base+'/secrets.json')).status,403);
    assert.equal((await post('/start','ru',null,'https://other.invalid')).status,403);
    assert.equal((await post('/start','ru',null,base,'b'.repeat(64))).status,403);
    assert.equal((await post('/start','de')).status,400);
    const first=await (await post('/start','ru')).json();
    assert.equal(first.state,'listening');assert.equal(starts,1);
    assert.equal((await post('/pcm',Buffer.alloc(640),'wrong')).status,409);
    assert.equal((await (await post('/pcm',Buffer.alloc(640),first.lease)).json()).text,'Привет');
    assert.equal((await (await post('/stop',undefined,first.lease)).json()).text,'Привет мир');
    const second=await (await post('/start','en')).json();
    assert.notEqual(second.lease,first.lease);
    assert.equal((await post('/cancel',undefined,first.lease)).status,409);
    assert.equal((await post('/cancel',undefined,second.lease)).status,200);
    assert.equal(cancelled,1);
  }finally{server.closeAllConnections();await new Promise(r=>server.close(r));}
});
