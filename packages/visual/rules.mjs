import {auditConfig,geometryAudit} from './runtime.mjs';
export const registry=Object.freeze([
 Object.freeze({id:'CORE-SCHEMA',tier:'core',severity:'CRITICAL',fix:'Restore a valid configuration'}),
 Object.freeze({id:'CORE-CONTRAST',tier:'core',severity:'CRITICAL',fix:'Adjust semantic foreground/background'}),
 Object.freeze({id:'DEFAULT-OVERFLOW',tier:'default',severity:'ERROR',fix:'Increase available width or wrap text'}),
 Object.freeze({id:'CUSTOM-CONTRAST',tier:'custom',severity:'WARNING',fix:'Increase contrast to chosen threshold'})
]);
export function runRules(config,rects=[]){try{return [...auditConfig(config),...geometryAudit(rects)]}catch(e){return [{id:'CORE-SCHEMA',severity:'CRITICAL',message:e instanceof Error?e.message:'Invalid schema'}]}}
export function validateRegistry(r=registry){return Array.isArray(r)&&r.length===registry.length&&new Set(r.map(x=>x.id)).size===r.length&&registry.every(x=>r.some(y=>y.id===x.id&&y.tier===x.tier&&y.severity===x.severity&&typeof y.fix==='string'&&y.fix.length>0))}
export const severities=Object.freeze(['INFO','SUGGESTION','WARNING','ERROR','CRITICAL']);
export function filterBySeverity(items,severity='ALL'){
 if(!Array.isArray(items))throw Error('Rules must be an array');
 if(severity==='ALL')return [...items];
 if(!severities.includes(severity))throw Error('Unknown severity');
 return items.filter(item=>item&&item.severity===severity);
}
