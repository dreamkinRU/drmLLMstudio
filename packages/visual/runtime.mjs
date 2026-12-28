import { contrast, validKeys, validateSkin, presetSkin } from "./skin/engine.mjs";
export { contrast, validKeys, validateSkin };
const defaults={"schema":1,"skin":{"name":"Industrial Glass","scheme":"industrial","palette":{"bg":"#0b1421","panel":"#142235","text":"#e5eef8","muted":"#a8bbce","accent":"#48b7ff","ok":"#63dcb0","warn":"#ffca72","error":"#ff9a9a"},"font":"system","fontSize":14,"density":"compact","motion":false},"workspace":{"order":["console","hardware","status","plugins"],"hidden":[],"mergeResources":false,"profile":"standard"},"notifications":{"minimum":"info","enabled":true},"behavior":{"autoRefresh":false,"interval":30},"render":{"profile":"adaptive"},"rules":{"minContrast":4.5,"custom":[]},"component":{"cardPadding":12,"cardRadius":6}};
export function fresh(){return JSON.parse(JSON.stringify(defaults))}

const ruleSeverities=["INFO","SUGGESTION","WARNING","ERROR","CRITICAL"];
const ruleForegrounds=["text","muted","accent","ok","warn","error"];
function validRuleText(value,max){return typeof value==="string"&&value.trim().length>0&&value.length<=max&& !/[\u0000-\u001f\u007f]/.test(value)}
export function validateCustomRules(value){
 if(!Array.isArray(value)||value.length>16)throw Error("Custom Rules: ожидается массив до 16 правил");
 const ids=new Set();
 return value.map(rule=>{
  if(!rule||!validKeys(rule,["version","id","enabled","severity","condition","message","fix"])||rule.version!==1||typeof rule.enabled!=="boolean"||!ruleSeverities.includes(rule.severity))throw Error("Некорректная схема Custom Rule");
  if(typeof rule.id!=="string"||rule.id.length>48||!/^CUSTOM-[A-Z0-9]+(?:-[A-Z0-9]+)*$/.test(rule.id)||rule.id==="CUSTOM-CONTRAST"||ids.has(rule.id))throw Error("Недопустимый или повторяющийся ID Custom Rule");
  ids.add(rule.id);
  const condition=rule.condition;
  if(!condition||!validKeys(condition,["type","foreground","background","minContrast"])||condition.type!=="contrast"||!ruleForegrounds.includes(condition.foreground)||!["bg","panel"].includes(condition.background)||!Number.isFinite(condition.minContrast)||condition.minContrast<4.5||condition.minContrast>7)throw Error("Неподдерживаемое условие Custom Rule");
  if(!validRuleText(rule.message,160)||!validRuleText(rule.fix,200))throw Error("Некорректный текст Custom Rule");
  return JSON.parse(JSON.stringify(rule));
 });
}

export function validateConfig(c){if(!validKeys(c,Object.keys(defaults))||c.schema!==1)throw Error("Версия конфигурации не поддерживается");const s=validateSkin(c.skin);const w=c.workspace;const ids=defaults.workspace.order;if(!validKeys(w,["order","hidden","mergeResources","profile"])||!Array.isArray(w.order)||w.order.length!==ids.length||new Set(w.order).size!==ids.length||w.order.some(x=>!ids.includes(x))||!Array.isArray(w.hidden)||new Set(w.hidden).size!==w.hidden.length||w.hidden.some(x=>!ids.includes(x)||x==="console")||typeof w.mergeResources!=="boolean"||!["standard","diagnostics","compact"].includes(w.profile))throw Error("Некорректное рабочее пространство");if(!validKeys(c.notifications,["minimum","enabled"])||!["info","warning","error"].includes(c.notifications.minimum)||typeof c.notifications.enabled!=="boolean")throw Error("Некорректная политика уведомлений");if(!validKeys(c.behavior,["autoRefresh","interval"])||typeof c.behavior.autoRefresh!=="boolean"||!Number.isInteger(c.behavior.interval)||c.behavior.interval<10||c.behavior.interval>300)throw Error("Интервал 10–300 с");if(!validKeys(c.render,["profile"])||!["quality","adaptive","economy"].includes(c.render.profile))throw Error("Некорректный профиль рендера");const custom=validateCustomRules(c.rules?.custom??[]);if(!validKeys(c.rules,["minContrast",...(c.rules?.custom===undefined?[]:["custom"])])||!Number.isFinite(c.rules.minContrast)||c.rules.minContrast<4.5||c.rules.minContrast>7)throw Error("Контраст: 4.5–7");if(!validKeys(c.component,["cardPadding","cardRadius"])||!Number.isInteger(c.component.cardPadding)||c.component.cardPadding<8||c.component.cardPadding>24||!Number.isInteger(c.component.cardRadius)||c.component.cardRadius<0||c.component.cardRadius>16)throw Error("Параметры компонента вне диапазона");const normalized=JSON.parse(JSON.stringify(c));normalized.rules={minContrast:c.rules.minContrast,custom};return {...normalized,skin:s}}

const auditPaletteNames={bg:"фон",panel:"поверхность",text:"текст",muted:"вторичный текст",accent:"акцент",ok:"успех",warn:"предупреждение",error:"ошибка"};
export function auditConfig(c){
 const x=validateConfig(c),out=[];
 for(const bg of ["bg","panel"])for(const fg of ["text","muted","accent","ok","warn","error"]){
  const ratio=contrast(x.skin.palette[fg],x.skin.palette[bg]);
  if(ratio<4.5)out.push({id:"CORE-CONTRAST",severity:"CRITICAL",message:auditPaletteNames[fg]+" / "+auditPaletteNames[bg]+": "+ratio.toFixed(2)+" < 4.5"});
  else if(ratio<x.rules.minContrast)out.push({id:"CUSTOM-CONTRAST",severity:"WARNING",message:auditPaletteNames[fg]+" / "+auditPaletteNames[bg]+": "+ratio.toFixed(2)+" < "+x.rules.minContrast});
 }
 for(const rule of x.rules.custom){
  if(!rule.enabled)continue;
  const condition=rule.condition;
  const ratio=contrast(x.skin.palette[condition.foreground],x.skin.palette[condition.background]);
  if(ratio<condition.minContrast)out.push({id:rule.id,severity:rule.severity,message:rule.message+": "+ratio.toFixed(2)+" < "+condition.minContrast});
 }
 return out;
}

export function applyPreset(c, id) {
  return validateConfig({ ...c, skin: presetSkin(c.skin, id) });
}

export function movePanel(c,id,delta){const order=[...c.workspace.order];const i=order.indexOf(id),j=i+delta;if(i<0||![-1,1].includes(delta)||j<0||j>=order.length)return c;[order[i],order[j]]=[order[j],order[i]];return validateConfig({...c,workspace:{...c.workspace,order}})}

export function setWorkspace(c,profile){const w={...fresh().workspace,profile};if(profile==="diagnostics")w.order=["hardware","status","console","plugins"];if(profile==="compact")w.hidden=["plugins"];return validateConfig({...c,workspace:w})}

export function exportConfig(c,kind){const x=validateConfig(c);if(kind==="skin")return JSON.stringify({format:"drmskin",version:1,skin:x.skin},null,2);if(kind==="workspace")return JSON.stringify({format:"drmworkspace",version:1,workspace:x.workspace},null,2);if(kind==="all")return JSON.stringify({format:"drmconfig",version:1,config:x},null,2);throw Error("Unknown export")}

export function importConfig(raw,current){if(typeof raw!=="string"||raw.length>65536)throw Error("Файл слишком большой");const x=JSON.parse(raw);if(!x||x.version!==1)throw Error("Версия не поддерживается");if(x.format==="drmskin"&&validKeys(x,["format","version","skin"]))return validateConfig({...current,skin:validateSkin(x.skin)});if(x.format==="drmworkspace"&&validKeys(x,["format","version","workspace"]))return validateConfig({...current,workspace:x.workspace});if(x.format==="drmconfig"&&validKeys(x,["format","version","config"]))return validateConfig(x.config);throw Error("Неизвестный формат")}

export function filterEvents(events,policy){const rank={info:0,warning:1,error:2};return events.filter(e=>e.level==="error"||(policy.enabled&&rank[e.level]>=rank[policy.minimum]))}
export function filterEventsByLevel(events,level="all"){if(level!=="all"&&!["info","warning","error"].includes(level))throw Error("Unknown notification level");return level==="all"?[...events]:events.filter(event=>event.level===level)}

export function geometryAudit(rects){return rects.filter(r=>Number.isFinite(r.width)&&Number.isFinite(r.scrollWidth)&&r.width>0&&r.scrollWidth>r.width+2).map(r=>({id:"DEFAULT-OVERFLOW",severity:"ERROR",message:r.id+": горизонтальное переполнение "+Math.round(r.scrollWidth-r.width)+" px"}))}

export function percentile(values,p){const a=values.filter(x=>Number.isFinite(x)&&x>=0).sort((a,b)=>a-b);return a.length?a[Math.min(a.length-1,Math.max(0,Math.ceil(p*a.length)-1))]:null}

export function createLatestQueue(){const pending=new Map();let received=0,coalesced=0;return {push(id,value){received++;if(pending.has(id))coalesced++;pending.set(id,value)},flush(fn){const batch=[...pending];pending.clear();for(const [id,value] of batch)fn(id,value);return batch.length},stats(){return {received,coalesced,pending:pending.size}}}}

export function evaluateCandidate(baseline,candidate){if(!Array.isArray(baseline)||!Array.isArray(candidate)||baseline.length!==candidate.length||baseline.length<7||[...baseline,...candidate].some(x=>!Number.isFinite(x)||x<=0))return {accepted:false,gain:0,wins:0};const gains=baseline.map((b,i)=>(b-candidate[i])/b);const sorted=[...gains].sort((a,b)=>a-b);const gain=sorted[Math.floor((sorted.length-1)/2)];const wins=gains.filter(g=>g>0).length;return {accepted:gain>=.05&&wins>=Math.ceil(baseline.length*6/7)&&gains.every(g=>g>=-.10),gain,wins}}
