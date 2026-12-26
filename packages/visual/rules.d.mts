import type {Config,Finding} from './runtime.mjs';
export const registry:readonly {id:string;tier:string;severity:Finding['severity'];fix:string}[];
export function runRules(config:Config,rects?:{id:string;width:number;scrollWidth:number}[]):Finding[];
export function validateRegistry(r?:unknown):boolean;
export const severities:readonly Finding['severity'][];
export function filterBySeverity<T extends {severity:Finding['severity']}>(items:readonly T[],severity?:'ALL'|Finding['severity']):T[];
