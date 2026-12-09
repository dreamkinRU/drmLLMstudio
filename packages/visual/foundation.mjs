import {validateConfig,auditConfig,movePanel} from './runtime.mjs';
export const panelIds=Object.freeze(['console','hardware','status','plugins']);
export const componentGroups=Object.freeze({console:'work',hardware:'diagnostics',status:'diagnostics',plugins:'tools'});
export const emptyOverrides=()=>({groups:{},items:{}});
export function validateOverrides(value){
 if(!value||typeof value!=='object'||Array.isArray(value)||Object.keys(value).sort().join(',')!=='groups,items')throw Error('Invalid overrides');
 const result=emptyOverrides();
 for(const [section,allowed] of [['groups',['work','diagnostics','tools']],['items',panelIds]]){
  const source=value[section];if(!source||typeof source!=='object'||Array.isArray(source))throw Error('Invalid override map');
  for(const [key,patch] of Object.entries(source)){
   if(!allowed.includes(key)||!patch||typeof patch!=='object'||Array.isArray(patch))throw Error('Unknown component');
   const safe={};for(const [k,v] of Object.entries(patch)){
    if(!Number.isInteger(v)||!(k==='cardPadding'&&v>=8&&v<=24||k==='cardRadius'&&v>=0&&v<=16))throw Error('Invalid override');safe[k]=v;
   }result[section][key]=safe;
  }
 }return result;
}
export function resolveComponent(global,overrides,id){
 if(!panelIds.includes(id))throw Error('Unknown panel');const o=validateOverrides(overrides);
 return {...global,...o.groups[componentGroups[id]],...o.items[id]};
}
export function reorderPanel(config,id,target){
 let c=validateConfig(config);if(!panelIds.includes(id)||!panelIds.includes(target))throw Error('Unknown panel');
 const index=c.workspace.order.indexOf(target);
 while(c.workspace.order.indexOf(id)!==index)c=movePanel(c,id,c.workspace.order.indexOf(id)<index?1:-1);
 return c;
}
export function validateVisualSnapshot(value){
 if(!value||value.version!==1||Object.keys(value).sort().join(',')!=='config,overrides,version')throw Error('Unsupported snapshot');
 return {version:1,config:validateConfig(value.config),overrides:validateOverrides(value.overrides)};
}
export function safeSnapshot(value){
 const result=validateVisualSnapshot(value);
 if(auditConfig(result.config).some(x=>x.severity==='CRITICAL'||x.severity==='ERROR'))throw Error('Snapshot fails audit');
 return result;
}
export function createHistory(initial,limit=20){
 if(!Number.isInteger(limit)||limit<1||limit>100)throw Error('Invalid history limit');
 let current=structuredClone(initial),undo=[],redo=[];
 return {get:()=>structuredClone(current),commit(next){undo.push(current);if(undo.length>limit)undo.shift();current=structuredClone(next);redo=[];return this.get()},undo(){if(!undo.length)return this.get();redo.push(current);current=undo.pop();return this.get()},redo(){if(!redo.length)return this.get();undo.push(current);current=redo.pop();return this.get()},canUndo:()=>undo.length>0,canRedo:()=>redo.length>0};
}
export const componentCatalog=Object.freeze([
 {id:'panel',group:'container',roles:['region'],effects:['border','shadow']},
 {id:'metric',group:'telemetry',roles:['article','progressbar'],effects:['border']},
 {id:'button',group:'input',roles:['button'],effects:['focus']},
 {id:'event',group:'notification',roles:['article'],effects:['semantic-border']},
 {id:'console',group:'work',roles:['log'],effects:[]}
]);
