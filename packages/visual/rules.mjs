import {auditConfig,geometryAudit} from './runtime.mjs';
export const registry=Object.freeze([
 Object.freeze({id:'CORE-SCHEMA',tier:'core',severity:'CRITICAL',fix:'Восстановить допустимую конфигурацию'}),
 Object.freeze({id:'CORE-CONTRAST',tier:'core',severity:'CRITICAL',fix:'Настроить контраст семантического текста и фона'}),
 Object.freeze({id:'DEFAULT-OVERFLOW',tier:'default',severity:'ERROR',fix:'Увеличить доступную ширину или включить перенос текста'}),
 Object.freeze({id:'CUSTOM-CONTRAST',tier:'custom',severity:'WARNING',fix:'Повысить контраст до выбранного порога'})
]);
export function runRules(config,rects=[]){try{return [...auditConfig(config),...geometryAudit(rects)]}catch(e){return [{id:'CORE-SCHEMA',severity:'CRITICAL',message:e instanceof Error?e.message:'Недопустимая схема'}]}}
export function validateRegistry(r=registry){return Array.isArray(r)&&r.length===registry.length&&new Set(r.map(x=>x.id)).size===r.length&&registry.every(x=>r.some(y=>y.id===x.id&&y.tier===x.tier&&y.severity===x.severity&&typeof y.fix==='string'&&y.fix.length>0))}
export const severities=Object.freeze(['INFO','SUGGESTION','WARNING','ERROR','CRITICAL']);
export function filterBySeverity(items,severity='ALL'){
 if(!Array.isArray(items))throw Error('Rules must be an array');
 if(severity==='ALL')return [...items];
 if(!severities.includes(severity))throw Error('Unknown severity');
 return items.filter(item=>item&&item.severity===severity);
}
