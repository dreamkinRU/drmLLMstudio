const KEY='drm-mobile-studio-v1';
const panels=['hero','metrics','quick','log'],colorKeys=['bg','panel','border','text','muted','accent'];
const initial={schema:1,skin:{name:'Industrial',colors:{bg:'#0c101b',panel:'#161d2e',border:'#36405a',text:'#eef1fa',muted:'#aab5cb',accent:'#9479ff'},radius:14,font:16,density:1,reducedMotion:false},workspace:{order:panels,hidden:[],merge:false},components:{hero:1,metrics:1,quick:1,log:1},behavior:{pairs:2,temperature:0,topP:.9,system:'',maxChars:2000},notifications:'all',plugins:{storage:true,audit:true,compare:true}};
const copy=x=>JSON.parse(JSON.stringify(x));
const range=(v,a,b)=>typeof v==='number'&&Number.isFinite(v)&&v>=a&&v<=b;
const exact=(x,keys)=>x&&typeof x==='object'&&!Array.isArray(x)&&Object.keys(x).length===keys.length&&keys.every(k=>Object.hasOwn(x,k));
const unique=(v,a)=>Array.isArray(v)&&v.every(x=>a.includes(x))&&new Set(v).size===v.length;
const bool=v=>typeof v==='boolean';
export function defaults(){return copy(initial);}
function lum(s){const c=s.match(/[0-9a-f]{2}/gi).map(x=>parseInt(x,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return c[0]*.2126+c[1]*.7152+c[2]*.0722;}
export function contrast(a,b){const x=lum(a),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);}
export function validate(c){
 if(!exact(c,['schema','skin','workspace','components','behavior','notifications','plugins'])||c.schema!==1)throw Error('Неизвестная схема');
 const s=c.skin,w=c.workspace,b=c.behavior;
 if(!exact(s,['name','colors','radius','font','density','reducedMotion'])||typeof s.name!=='string'||s.name.length>64||!exact(s.colors,colorKeys)||!colorKeys.every(k=>typeof s.colors[k]==='string'&&/^#[0-9a-f]{6}$/i.test(s.colors[k]))||!range(s.radius,0,24)||!range(s.font,14,22)||!range(s.density,.8,1.3)||!bool(s.reducedMotion))throw Error('Некорректный скин');
 for(const f of ['text','muted'])for(const bg of ['bg','panel'])if(contrast(s.colors[f],s.colors[bg])<4.5)throw Error('Контраст '+f+'/'+bg+' ниже 4.5:1');
 for(const bg of ['bg','panel'])if(contrast(s.colors.accent,s.colors[bg])<3)throw Error('Контраст акцента/'+bg+' ниже 3:1');
 if(!exact(w,['order','hidden','merge'])||!unique(w.order,panels)||w.order.length!==4||!unique(w.hidden,panels)||w.hidden.includes('hero')||!bool(w.merge))throw Error('Некорректная компоновка');
 if(!exact(c.components,panels)||!panels.every(k=>range(c.components[k],.8,1.2)))throw Error('Некорректный компонент');
 if(!exact(b,['pairs','temperature','topP','system','maxChars'])||!range(b.pairs,0,8)||!Number.isInteger(b.pairs)||!range(b.temperature,0,1.5)||!range(b.topP,.1,1)||typeof b.system!=='string'||b.system.length>1000||!range(b.maxChars,200,4000)||!Number.isInteger(b.maxChars))throw Error('Некорректные параметры генерации');
 if(!['all','errors'].includes(c.notifications)||!exact(c.plugins,['storage','audit','compare'])||!Object.values(c.plugins).every(bool))throw Error('Некорректная политика');
 return copy(c);
}
export function skinExport(c){return {kind:'drmskin',schema:1,skin:validate(c).skin};}
export function imported(v,base){if(v?.kind==='drmskin'){if(!exact(v,['kind','schema','skin'])||v.schema!==1)throw Error('Неизвестная схема скина');return validate({...base,skin:v.skin});}return validate(v);}
export function contextFor(messages,b){const a=messages.slice(-(2*b.pairs+1));while(a.length&&a[0].role!=='user')a.shift();if(b.system.trim())a.unshift({role:'system',content:b.system});return a;}
export function summary(records){return ['wasm','webgpu'].map(backend=>{const a=records.filter(r=>r.backend===backend&&Number.isFinite(r.total)&&r.total>0);const mean=k=>{const v=a.map(r=>r[k]).filter(Number.isFinite);return v.length?v.reduce((s,n)=>s+n,0)/v.length:null;};return {backend,n:a.length,total:mean('total'),first:mean('first'),speed:mean('speed')};});}
export function store(storage){
 let state=defaults(),previous=null,profiles={},warning='';
 const validName=n=>typeof n==='string'&&n.trim()===n&&n.length>=1&&n.length<=32&&/^[\p{L}\p{N} _-]+$/u.test(n)&&!['__proto__','constructor','prototype'].includes(n);
 try{const x=JSON.parse(storage.getItem(KEY)||'null');if(x){state=validate(x.current);previous=x.previous?validate(x.previous):null;for(const [k,v] of Object.entries(x.profiles||{}).slice(0,20))if(validName(k))profiles[k]=validate(v);}}catch{state=defaults();previous=null;profiles={};warning='Конфигурация недоступна; используются defaults.';}
 function persist(c,p,ps){const v=validate(c);storage.setItem(KEY,JSON.stringify({current:v,previous:p,profiles:ps}));state=v;previous=p;profiles=ps;return copy(v);}
 return {get:()=>copy(state),warning,profiles:()=>copy(profiles),save:c=>persist(c,copy(state),profiles),rollback:()=>{if(!previous)throw Error('Нет предыдущей конфигурации');return persist(previous,copy(state),profiles);},saveProfile:n=>{n=n.trim();if(!validName(n))throw Error('Имя профиля: 1–32 буквы/цифры/пробелы/_/-');if(!Object.hasOwn(profiles,n)&&Object.keys(profiles).length>=20)throw Error('Максимум 20 профилей');return persist(state,previous,{...profiles,[n]:copy(state)});},loadProfile:n=>{if(!Object.hasOwn(profiles,n))throw Error('Нет профиля');return persist(profiles[n],copy(state),profiles);},deleteProfile:n=>{const ps={...profiles};delete ps[n];return persist(state,previous,ps);}};
}
