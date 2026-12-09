import {events,normalize,gatewayOrigin} from './cloud-protocol.js?v=studio-20261209-03';
export function mount(root){
 const el=(tag,text='',attrs={})=>{const e=document.createElement(tag);e.textContent=text;for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);return e;};
 const card=(title)=>{const a=el('article');a.append(el('h2',title));root.append(a);return a;};
 const field=(p,label,tag='input',attrs={})=>{const l=el('label',label),i=el(tag,'',attrs);l.append(i);p.append(l);return i;};
 const button=(p,t,fn)=>{const b=el('button',t,{type:'button'});b.addEventListener('click',fn);p.append(b);return b;};
 root.replaceChildren();
 let closed=false,busy=false,controller=null,origin='',token='',history=[],catalog=[],connected=false;
 const connection=card('Подключение к личному API-шлюзу');
 const address=field(connection,'HTTPS адрес шлюза','input',{type:'url',placeholder:'https://ваш-шлюз.workers.dev',autocomplete:'off'});
 const secret=field(connection,'Токен доступа к шлюзу (не ключ провайдера)','input',{type:'password',autocomplete:'off',spellcheck:'false'});
 connection.append(el('p','Токен хранится только в памяти этого экрана. Ключи OpenAI, Claude и Gemini — на вашем сервере. Не вводите их здесь.',{class:'hint'}));
 const status=el('p','Не подключено',{role:'status'});connection.append(status);
 const connect=button(connection,'Подключить / получить список моделей',()=>connectNow());
 const disconnect=button(connection,'Отключить',()=>{resetConnection();secret.value='';status.textContent='Отключено';controls();});
 const chat=card('Cloud Chat · запросы могут тарифицироваться');
 const models=field(chat,'Провайдер и модель','select',{'aria-label':'Облачная модель'});
 const system=field(chat,'Системная инструкция','textarea',{rows:'2',maxlength:'2000'});
 const max=field(chat,'Лимит выходных токенов','select');
 for(const n of [256,512,1024,2048])max.append(el('option',String(n),{value:String(n)}));max.value='512';
 const transcript=el('div','',{class:'cloud-transcript',role:'log','aria-live':'polite'});chat.append(transcript);
 const prompt=field(chat,'Сообщение','textarea',{rows:'3',maxlength:'8000'});
 const consent=field(chat,'Я согласен отправлять текст в выбранный облачный API и понимаю, что возможна оплата','input',{type:'checkbox'});
 const metrics=el('p','Замеры: —',{class:'hint',role:'status'});chat.append(metrics);
 const send=button(chat,'Отправить в облако',()=>generate());
 const stop=button(chat,'Стоп',()=>controller?.abort());
 const clear=button(chat,'Новый облачный диалог',()=>{history=[];transcript.replaceChildren();metrics.textContent='Замеры: —';});
 function controls(){connect.disabled=busy;disconnect.disabled=busy||!connected;address.disabled=busy;secret.disabled=busy;models.disabled=busy||!connected;system.disabled=busy;max.disabled=busy;prompt.disabled=busy||!connected;send.disabled=busy||!connected||!consent.checked||!models.value;stop.disabled=!busy;clear.disabled=busy;}
 function resetConnection(){connected=false;origin='';token='';catalog=[];history=[];models.replaceChildren();transcript.replaceChildren();metrics.textContent='Замеры: —';}
 function request(path,init={}){return fetch(origin+path,{...init,headers:{Authorization:'Bearer '+token,...init.headers},cache:'no-store',credentials:'omit',redirect:'error',signal:controller.signal});}
 const httpError=r=>Error('HTTP '+r.status+(r.status===401?' · проверьте токен шлюза':r.status===403?' · доступ запрещён':r.status===429?' · лимит запросов':r.status===503?' · шлюз не настроен':''));
 async function connectNow(){if(busy)return;busy=true;controller=new AbortController();resetConnection();controls();try{origin=gatewayOrigin(address.value);token=secret.value.trim();secret.value='';if(token.length<32)throw Error('Нужен токен шлюза длиной от 32 символов');status.textContent='Подключение…';const r=await request('/api/models');if(!r.ok)throw httpError(r);const d=await r.json();if(!Array.isArray(d.models))throw Error('Неизвестный формат каталога');catalog=d.models.filter(x=>['openai','anthropic','gemini'].includes(x.provider)&&typeof x.id==='string'&&x.id.length<=160).slice(0,100);for(const [i,x] of catalog.entries())models.append(el('option',x.provider+' · '+x.id,{value:String(i)}));if(!catalog.length)throw Error('На шлюзе нет разрешённых моделей');connected=true;status.textContent='Подключено. Моделей в конфигурации шлюза: '+catalog.length+' (доступ у провайдера проверяется запросом).';}catch(e){resetConnection();status.textContent=e.name==='AbortError'?'Отменено':e.message;}finally{busy=false;controller=null;if(!closed)controls();}}
 function message(role,text){const m=el('div','',{class:'cloud-message'});m.append(el('strong',role==='user'?'Вы':'Модель'));const content=el('p',text);m.append(content);transcript.append(m);return content;}
 models.addEventListener('change',()=>{history=[];transcript.replaceChildren();metrics.textContent='Замеры: —';controls();});consent.addEventListener('change',controls);
 async function generate(){if(busy||!connected||!consent.checked)return;const model=catalog[Number(models.value)],text=prompt.value.trim();if(!model||!text)return;const input=[...history.slice(-6),{role:'user',content:text}];if(input.reduce((n,m)=>n+m.content.length,0)+system.value.length>24000){status.textContent='Контекст слишком длинный. Начните новый диалог.';return;}busy=true;controller=new AbortController();controls();const start=performance.now();let first=null,answer='',usage={},done=false,reason='';message('user',text);const output=message('assistant','');prompt.value='';status.textContent='Генерация…';
 try{const r=await request('/api/chat',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({provider:model.provider,model:model.id,messages:input,system:system.value,maxTokens:Number(max.value)})});if(!r.ok){const d=await r.json().catch(()=>({}));if(Number.isInteger(d.providerStatus))throw Error('Провайдер отклонил запрос · HTTP '+d.providerStatus);throw httpError(r);}if(!r.headers.get('content-type')?.includes('text/event-stream'))throw Error('Шлюз не вернул SSE');
 for await(const raw of events(r.body)){if(raw==='[DONE]')continue;const n=normalize(model.provider,JSON.parse(raw));if(n.text){if(first===null)first=(performance.now()-start)/1000;answer+=n.text;output.textContent=answer;}for(const [k,v] of Object.entries(n.usage))if(Number.isFinite(v))usage[k]=v;if(n.reason)reason=n.reason;if(n.done)done=true;}
 if(!done)throw Error('Поток оборвался до завершения');if(!answer.trim())throw Error('Модель не вернула текст');history=[...input,{role:'assistant',content:answer}].slice(-6);const elapsed=(performance.now()-start)/1000;metrics.textContent='Первый текст: '+(first===null?'—':first.toFixed(2)+' с')+' · всего '+elapsed.toFixed(2)+' с · вход '+(usage.input??'—')+' · выход '+(usage.output??'—')+' · всего токенов '+(usage.total??'—')+(usage.thinking!==undefined?' · thinking '+usage.thinking:'');status.textContent='Завершено'+(reason?' · '+reason:'');}
 catch(e){output.textContent=(answer?answer+'\n':'')+'['+(e.name==='AbortError'?'Остановлено':e.message)+']';status.textContent=e.name==='AbortError'?'Запрос остановлен; уже использованные токены могут тарифицироваться.':'Ошибка облачного запроса. Повтор автоматически не выполняется.';metrics.textContent='Неполный ответ; итоговое использование неизвестно.';}
 finally{busy=false;controller=null;if(!closed)controls();}}
 controls();return ()=>{closed=true;controller?.abort();token='';origin='';secret.value='';history=[];root.replaceChildren();};
}
