import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {handle,validateChat,upstream} from './worker.mjs';
const source=await readFile(new URL('../cloud-protocol.js',import.meta.url),'utf8');
const {events,normalize,gatewayOrigin,catalogModels}=await import('data:text/javascript;base64,'+Buffer.from(source).toString('base64'));
const origin='https://dreamkinru.github.io',token='test-token-0123456789-abcdefghijklmno';
const env={GATEWAY_TOKEN:token,ALLOWED_ORIGINS:origin,OPENAI_API_KEY:'fake-openai',OPENAI_MODELS:'gpt-test',ANTHROPIC_API_KEY:'fake-anthropic',ANTHROPIC_MODELS:'claude-test',GEMINI_API_KEY:'fake-gemini',GEMINI_MODELS:'gemini-test',RATE_LIMITER:{limit:async()=>({success:true})}};
const payload={provider:'openai',model:'gpt-test',messages:[{role:'user',content:'hello'}],system:'',maxTokens:512};
const make=(path,body,headers={})=>new Request('https://gateway.example'+path,{method:body?'POST':'GET',headers:{Origin:origin,Authorization:'Bearer '+token,...(body?{'Content-Type':'application/json'}:{}),...headers},...(body?{body:JSON.stringify(body)}:{})});
const noFetch=()=>{throw Error('Unexpected upstream request');};
test('catalog requires auth, excludes secrets',async()=>{const unauth=await handle(make('/api/models',null,{Authorization:''}),env,noFetch);assert.equal(unauth.status,401);const ok=await handle(make('/api/models'),env,noFetch);assert.equal(ok.status,200);const d=await ok.json();assert.equal(d.models.length,3);assert.ok(!JSON.stringify(d).includes('fake-'));});
test('untrusted origin blocked, preflight allowed only trusted',async()=>{const no=await handle(make('/api/models',null,{Origin:'https://evil.example'}),env,noFetch);assert.equal(no.status,403);const yes=await handle(new Request('https://gateway.example/api/chat',{method:'OPTIONS',headers:{Origin:origin}}),env,noFetch);assert.equal(yes.status,204);assert.equal(yes.headers.get('Access-Control-Allow-Origin'),origin);});
test('missing configuration fails closed and rate limiting works',async()=>{assert.equal((await handle(make('/api/models'),{...env,GATEWAY_TOKEN:''},noFetch)).status,503);assert.equal((await handle(make('/api/models'),{...env,RATE_LIMITER:{limit:async()=>({success:false})}},noFetch)).status,429);});
test('allowlist, context and token caps',async()=>{for(const x of [{...payload,model:'other'},{...payload,provider:'__proto__'},{...payload,maxTokens:2049},{...payload,messages:[{role:'assistant',content:'bad'}]}])assert.throws(()=>validateChat(x,env));assert.equal((await handle(make('/api/chat',{...payload,model:'other'}),env,noFetch)).status,403);});
test('oversized UTF-8 request rejected',async()=>{const r=await handle(make('/api/chat',{...payload,messages:[{role:'user',content:'x'.repeat(70000)}]}),env,noFetch);assert.equal(r.status,413);});
test('official request shapes',()=>{const o=upstream(validateChat(payload,env),env);assert.equal(o.url,'https://api.openai.com/v1/responses');assert.equal(JSON.parse(o.init.body).store,false);const a=upstream(validateChat({...payload,provider:'anthropic',model:'claude-test'},env),env);assert.equal(a.init.headers['anthropic-version'],'2023-06-01');const g=upstream(validateChat({...payload,provider:'gemini',model:'gemini-test'},env),env);assert.match(g.url,/streamGenerateContent\?alt=sse$/);});
test('mock upstream streams and omits provider error details',async()=>{const ok=await handle(make('/api/chat',payload),env,async(url,init)=>{assert.equal(url,'https://api.openai.com/v1/responses');assert.equal(init.headers.Authorization,'Bearer fake-openai');return new Response('data: {"type":"response.output_text.delta","delta":"hi"}\n\n',{headers:{'Content-Type':'text/event-stream'}});});assert.equal(ok.status,200);assert.match(await ok.text(),/hi/);const bad=await handle(make('/api/chat',payload),env,async()=>new Response('secret detail',{status:401}));assert.equal(bad.status,502);assert.deepEqual(await bad.json(),{error:'Provider rejected request',providerStatus:401});});
test('SSE handles split UTF-8, CRLF, multiple lines',async()=>{const data=new TextEncoder().encode('data: {"x":"é"}\r\n\r\n:ping\ndata: a\ndata: b\n\n');const stream=new ReadableStream({start(c){for(const b of data)c.enqueue(Uint8Array.of(b));c.close();}});const values=[];for await(const s of events(stream))values.push(s);assert.deepEqual(values,['{"x":"é"}','a\nb']);});
test('provider events and gateway URL',()=>{assert.equal(normalize('openai',{type:'response.output_text.delta',delta:'x'}).text,'x');assert.equal(normalize('anthropic',{type:'message_stop'}).done,true);assert.equal(normalize('gemini',{candidates:[{content:{parts:[{thought:true,text:'hidden'},{text:'y'}]},finishReason:'STOP'}]}).text,'y');assert.throws(()=>normalize('openai',{type:'response.failed'}));assert.equal(gatewayOrigin('https://gateway.example'),'https://gateway.example');assert.throws(()=>gatewayOrigin('http://gateway.example'));assert.throws(()=>gatewayOrigin('https://user:pass@gateway.example'));});

test('клиент показывает все 150 разрешённых моделей из каталога шлюза', async () => {
 const config = {...env};
 for (const key of ['OPENAI_MODELS','ANTHROPIC_MODELS','GEMINI_MODELS']) {
   config[key] = Array.from({length:51}, (_,i) => 'model-'+i).join(',');
 }
 const response = await handle(make('/api/models'),config,noFetch);
 const {models} = await response.json();
 assert.equal(models.length,150);
 assert.deepEqual(catalogModels(models),models);
 for (const provider of ['openai','anthropic','gemini']) {
   assert.equal(models.filter(model=>model.provider===provider).length,50);
 }
});
