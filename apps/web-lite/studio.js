import {defaults,validate,contrast,skinExport,imported,summary} from './config.js?v=studio-20261209-02';
const el=(tag,text=null,attrs={})=>{const e=document.createElement(tag);if(text!==null)e.textContent=text;for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);return e;};
const download=(name,data)=>{const u=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}));const a=el('a',null,{href:u,download:name});a.click();setTimeout(()=>URL.revokeObjectURL(u),1000);};
const fmt=v=>Number.isFinite(v)?v.toFixed(2):'—';
export function mount(root,api){
 root.replaceChildren();let draft=api.store.get(),undo=[],redo=[];
 const status=el('p','Черновик не изменяет сохранённые настройки.',{role:'status',class:'hint'}),editor=el('div');root.append(status,editor);
 function change(fn){undo.push(JSON.stringify(draft));undo=undo.slice(-30);redo=[];fn(draft);}
 function set(fn){change(fn);render();}
 function button(name,fn){const b=el('button',name,{type:'button'});b.addEventListener('click',async()=>{try{await fn();}catch(e){status.textContent=e.message;}});return b;}
 function card(title){const a=el('article');a.append(el('h2',title));editor.append(a);return a;}
 function field(p,label,type,value,fn,attrs={}){const l=el('label',label),i=el('input',null,{type,...attrs});if(type==='checkbox')i.checked=value;else i.value=value;l.append(i);p.append(l);i.addEventListener('change',()=>change(c=>fn(c,type==='checkbox'?i.checked:type==='number'?Number(i.value):i.value)));return i;}
 function select(p,label,options,value,fn){const l=el('label',label),s=el('select');for(const [v,t] of options)s.append(el('option',t,{value:v}));s.value=value;l.append(s);p.append(l);s.addEventListener('change',()=>change(c=>fn(c,s.value)));}
 function group(p,...nodes){const r=el('div',null,{class:'actions'});r.append(...nodes);p.append(r);}
 function sync(c){draft=c;undo=[];redo=[];api.apply();render();}
 function render(){
 editor.replaceChildren();
 const a=card('Skin Studio · .drmskin');
 field(a,'Имя','text',draft.skin.name,(c,v)=>c.skin.name=v,{maxlength:'64'});
 for(const k of Object.keys(draft.skin.colors))field(a,k,'color',draft.skin.colors[k],(c,v)=>c.skin.colors[k]=v);
 for(const [k,label,min,max,step] of [['radius','Радиус',0,24,1],['font','Шрифт, px',14,22,1],['density','Плотность',.8,1.3,.1]])field(a,label,'number',draft.skin[k],(c,v)=>c.skin[k]=v,{min,max,step});
 field(a,'Уменьшить движение','checkbox',draft.skin.reducedMotion,(c,v)=>c.skin.reducedMotion=v);
 group(a,button('Предпросмотр',()=>{api.preview(validate(draft));status.textContent='Предпросмотр; не сохранён.';}),button('Отменить preview',()=>api.apply()));
 group(a,button('Экспорт .drmskin',()=>download('mobile.drmskin',skinExport(draft))),button('Заводской скин',()=>set(c=>c.skin=defaults().skin)));
 const w=card('Workspace Composer');
 for(const [i,k] of draft.workspace.order.entries()){const r=el('div',null,{class:'studio-row'});r.append(el('strong',k));if(k!=='hero')field(r,'Скрыть','checkbox',draft.workspace.hidden.includes(k),(c,v)=>{c.workspace.hidden=c.workspace.hidden.filter(x=>x!==k);if(v)c.workspace.hidden.push(k);});const up=button('↑',()=>set(c=>{[c.workspace.order[i-1],c.workspace.order[i]]=[c.workspace.order[i],c.workspace.order[i-1]];}));up.disabled=i===0;up.setAttribute('aria-label','Переместить '+k+' вверх');const down=button('↓',()=>set(c=>{[c.workspace.order[i+1],c.workspace.order[i]]=[c.workspace.order[i],c.workspace.order[i+1]];}));down.disabled=i===3;down.setAttribute('aria-label','Переместить '+k+' вниз');r.append(up,down);w.append(r);}
 field(w,'Объединить быстрые действия и журнал','checkbox',draft.workspace.merge,(c,v)=>c.workspace.merge=v);
 const ce=card('Component Editor');for(const k of Object.keys(draft.components))field(ce,k+' · плотность','number',draft.components[k],(c,v)=>c.components[k]=v,{min:'.8',max:'1.2',step:'.1'});ce.append(el('p','Глобальная плотность × локальное переопределение.',{class:'hint'}));
 const b=card('Behavior Engine');
 for(const [k,label,min,max,step] of [['pairs','Пар контекста',0,8,1],['temperature','Temperature (0 = greedy)',0,1.5,.1],['topP','Top-p',.1,1,.1],['maxChars','Макс. символов запроса',200,4000,100]])field(b,label,'number',draft.behavior[k],(c,v)=>c.behavior[k]=v,{min,max,step});
 field(b,'Системная инструкция','text',draft.behavior.system,(c,v)=>c.behavior.system=v,{maxlength:1000});
 select(b,'Notification Policy',[['all','Все события'],['errors','Только ошибки']],draft.notifications,(c,v)=>c.notifications=v);
 const p=card('Встроенные плагины');
 for(const [k,t] of [['storage','Хранилище'],['audit','Visual Auditor'],['compare','Сравнение профилей']])field(p,t,'checkbox',draft.plugins[k],(c,v)=>c.plugins[k]=v);
 const active=api.store.get().plugins;
 if(active.storage)p.append(button('Диагностика хранилища',async()=>{status.textContent=await api.storage();}));
 if(active.audit)p.append(button('Аудит геометрии Studio',()=>{status.textContent=api.audit();}));
 if(active.compare){const q=card('Performance Inspector');const t=el('table');const h=el('tr');for(const x of ['Профиль','N','Первый фрагмент, с','Всего, с','Симв./с'])h.append(el('th',x));t.append(h);for(const r of summary(api.records())){const tr=el('tr');for(const x of [r.backend,r.n,fmt(r.first),fmt(r.total),fmt(r.speed)])tr.append(el('td',String(x)));t.append(tr);}q.append(t,el('p','Средние по разным запросам, не контролируемый benchmark.',{class:'hint'}));group(q,button('Экспорт замеров',()=>download('measurements.json',api.records())),button('Обновить',render));}
 const m=card('Configuration Manager');const file=el('input',null,{type:'file',accept:'.json,.drmskin,application/json','aria-label':'Импорт файла'});file.addEventListener('change',async()=>{try{const f=file.files[0];if(!f)return;if(f.size>100000)throw Error('Файл больше 100 КБ');const c=imported(JSON.parse(await f.text()),draft);set(x=>Object.assign(x,c));status.textContent='Импортирован черновик.';}catch(e){status.textContent=e.message;}});m.append(file);
 group(m,button('Экспорт JSON',()=>download('studio-config.json',validate(draft))),button('Сброс черновика',()=>set(c=>Object.assign(c,defaults()))));
 const n=el('input',null,{placeholder:'Имя профиля',maxlength:32,'aria-label':'Имя профиля'});m.append(n,button('Сохранить активный профиль',()=>{api.store.saveProfile(n.value);render();}));
 for(const k of Object.keys(api.store.profiles())){const r=el('div',null,{class:'studio-row'});r.append(el('span',k),button('Загрузить',()=>sync(api.store.loadProfile(k))),button('Удалить',()=>{if(confirm('Удалить профиль '+k+'?')){api.store.deleteProfile(k);render();}}));m.append(r);}
 const ctl=card('Применение');
 group(ctl,button('Undo',()=>{if(undo.length){redo.push(JSON.stringify(draft));draft=JSON.parse(undo.pop());render();}}),button('Redo',()=>{if(redo.length){undo.push(JSON.stringify(draft));draft=JSON.parse(redo.pop());render();}}));
 group(ctl,button('Аудит конфигурации',()=>{validate(draft);status.textContent='Схема и контраст проверены: '+contrast(draft.skin.colors.text,draft.skin.colors.panel).toFixed(2)+':1';}),button('Применить',()=>{sync(api.store.save(draft));status.textContent='Сохранено.';}));
 group(ctl,button('Откат',()=>{sync(api.store.rollback());status.textContent='Предыдущая конфигурация восстановлена.';}),button('Закрыть',api.close));
 }
 render();return ()=>{api.apply();root.replaceChildren();};
}
