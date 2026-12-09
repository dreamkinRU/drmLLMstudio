// Owner-operated gateway; secrets are never delivered to the browser.
const PROVIDERS={openai:{key:'OPENAI_API_KEY',models:'OPENAI_MODELS'},anthropic:{key:'ANTHROPIC_API_KEY',models:'ANTHROPIC_MODELS'},gemini:{key:'GEMINI_API_KEY',models:'GEMINI_MODELS'}};
const MODEL=/^[A-Za-z0-9][A-Za-z0-9._:-]{0,159}$/;
const list=(env,p)=>String(env[PROVIDERS[p].models]||'').split(',').map(x=>x.trim()).filter(x=>MODEL.test(x)).slice(0,50);
const fail=(s,m)=>Object.assign(Error(m),{status:s});
export function validateChat(x,env){
 if(!x||typeof x!=='object'||!Object.hasOwn(PROVIDERS,x.provider)||typeof x.model!=='string'||!list(env,x.provider).includes(x.model)||!env[PROVIDERS[x.provider].key])throw fail(403,'Model is not enabled');
 if(!Array.isArray(x.messages)||x.messages.length<1||x.messages.length>7||!x.messages.every((m,i)=>m&&m.role===(i%2===0?'user':'assistant')&&typeof m.content==='string'&&m.content.trim()&&m.content.length<=16000)||x.messages.at(-1).role!=='user')throw fail(400,'Invalid conversation');
 if(typeof x.system!=='string'||x.system.length>2000||x.messages.reduce((n,m)=>n+m.content.length,0)+x.system.length>24000||!Number.isInteger(x.maxTokens)||x.maxTokens<256||x.maxTokens>2048)throw fail(400,'Request limits exceeded');
 return {provider:x.provider,model:x.model,messages:x.messages.map(({role,content})=>({role,content})),system:x.system,maxTokens:x.maxTokens};
}
export function upstream(x,env){
 const headers={'Content-Type':'application/json','Accept':'text/event-stream'};let url,body;
 if(x.provider==='openai'){url='https://api.openai.com/v1/responses';headers.Authorization='Bearer '+env.OPENAI_API_KEY;body={model:x.model,input:x.messages,...(x.system?{instructions:x.system}:{}),max_output_tokens:x.maxTokens,stream:true,store:false,...(x.model==='gpt-6-luna'?{reasoning:{effort:'none'}}:{})};}
 else if(x.provider==='anthropic'){url='https://api.anthropic.com/v1/messages';headers['x-api-key']=env.ANTHROPIC_API_KEY;headers['anthropic-version']='2023-06-01';body={model:x.model,messages:x.messages,...(x.system?{system:x.system}:{}),max_tokens:x.maxTokens,stream:true};}
 else{url='https://generativelanguage.googleapis.com/v1beta/models/'+encodeURIComponent(x.model)+':streamGenerateContent?alt=sse';headers['x-goog-api-key']=env.GEMINI_API_KEY;body={contents:x.messages.map(m=>({role:m.role==='assistant'?'model':'user',parts:[{text:m.content}]})),...(x.system?{systemInstruction:{parts:[{text:x.system}]}}:{}),generationConfig:{maxOutputTokens:x.maxTokens,candidateCount:1}};}
 return {url,init:{method:'POST',headers,body:JSON.stringify(body),redirect:'error'}};
}
async function boundedJSON(request){const reader=request.body?.getReader();if(!reader)throw fail(400,'Missing body');let n=0,parts=[];try{for(;;){const {done,value}=await reader.read();if(done)break;n+=value.length;if(n>65536)throw fail(413,'Request too large');parts.push(value);}}finally{try{await reader.cancel();}catch{}reader.releaseLock();}const data=new Uint8Array(n);let p=0;for(const b of parts){data.set(b,p);p+=b.length;}try{return JSON.parse(new TextDecoder().decode(data));}catch{throw fail(400,'Invalid JSON');}}
async function equalSecret(a,b){if(typeof a!=='string'||a.length>512||typeof b!=='string'||b.length<32||b.length>512)return false;const enc=new TextEncoder();const [x,y]=await Promise.all([crypto.subtle.digest('SHA-256',enc.encode(a)),crypto.subtle.digest('SHA-256',enc.encode(b))]);let diff=0;const m=new Uint8Array(x),n=new Uint8Array(y);for(let i=0;i<m.length;i++)diff|=m[i]^n[i];return diff===0;}
export async function handle(request,env,fetcher=fetch){
 const url=new URL(request.url),origin=request.headers.get('Origin');
 const allowed=String(env.ALLOWED_ORIGINS||'').split(',').map(s=>s.trim()).filter(s=>s.startsWith('https://')&&!s.includes('*'));
 const cors={'Cache-Control':'no-store','Vary':'Origin','X-Content-Type-Options':'nosniff'};
 if(origin&&allowed.includes(origin))cors['Access-Control-Allow-Origin']=origin;
 const json=(data,status=200)=>new Response(JSON.stringify(data),{status,headers:{...cors,'Content-Type':'application/json'}});
 if(origin&&!allowed.includes(origin))return json({error:'Origin not allowed'},403);
 if(!['/api/models','/api/chat'].includes(url.pathname)||url.search)return json({error:'Not found'},404);
 if(request.method==='OPTIONS'){if(!origin)return json({error:'Origin required'},403);return new Response(null,{status:204,headers:{...cors,'Access-Control-Allow-Methods':'GET, POST, OPTIONS','Access-Control-Allow-Headers':'Authorization, Content-Type','Access-Control-Max-Age':'600'}});}
 if(!env.GATEWAY_TOKEN||env.GATEWAY_TOKEN.length<32||!allowed.length||!env.RATE_LIMITER)return json({error:'Gateway not configured'},503);
 const auth=request.headers.get('Authorization')||'';if(!auth.startsWith('Bearer ')||!await equalSecret(auth.slice(7),env.GATEWAY_TOKEN))return json({error:'Unauthorized'},401);
 try{
 const limit=await env.RATE_LIMITER.limit({key:'private-owner'});if(!limit.success)return json({error:'Rate limit'},429);
 if(url.pathname==='/api/models'&&request.method==='GET')return json({models:Object.keys(PROVIDERS).flatMap(p=>env[PROVIDERS[p].key]?list(env,p).map(id=>({provider:p,id})):[])});
 if(url.pathname!=='/api/chat'||request.method!=='POST')return json({error:'Method not allowed'},405);
 if(!request.headers.get('Content-Type')?.toLowerCase().startsWith('application/json'))return json({error:'JSON required'},415);
 const x=validateChat(await boundedJSON(request),env),up=upstream(x,env);
 const r=await fetcher(up.url,{...up.init,signal:request.signal});
 if(!r.ok){try{await r.body?.cancel();}catch{}return json({error:'Provider rejected request',providerStatus:r.status},r.status===429?429:502);}
 if(!r.body||!r.headers.get('Content-Type')?.includes('text/event-stream')){try{await r.body?.cancel();}catch{}return json({error:'Provider did not return SSE'},502);}
 return new Response(r.body,{status:200,headers:{...cors,'Content-Type':'text/event-stream'}});
 }catch(e){return json({error:e.status?e.message:'Gateway request failed'},e.status||502);}
}
export default {fetch(request,env){return handle(request,env);}};
