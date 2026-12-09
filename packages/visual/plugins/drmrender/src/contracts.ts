export type Priority = 0|1|2|3; // lower is more urgent
export type BackendId = 'dom'|'svg'|'canvas'|'offscreen-worker'|'native-cpu'|'native-gpu'|`custom:${string}`;
export type SurfaceKind = 'text'|'chart'|'svg';
export interface Point {x:number;y:number}
export type RenderData = {kind:'text';text:string}|{kind:'chart';points:readonly Point[];label:string}|{kind:'svg';points:readonly Point[];label:string};
export interface SurfaceSpec {id:string; kind:SurfaceKind; element:HTMLElement; priority:Priority; backend?:BackendId; background?:boolean;}
export interface RenderSurface {render(data:RenderData):void|Promise<void>; dispose():void;}
export interface Backend {id:BackendId; supports(kind:SurfaceKind):boolean; available():boolean; mount(spec:SurfaceSpec):RenderSurface;}
export interface Profile {mode:'quality'|'adaptive'|'economy'; allowVisibleChanges:boolean; worker:boolean; frameBudgetMs:number; backgroundHz:number; cacheBytes:number; maxPending:number;}
export interface Pressure {cpu?:number;gpu?:number;ram?:number;vram?:number;modelLoading?:boolean;generating?:boolean; timestamp:number;}
export interface Policy {level:0|1|2|3; backgroundHz:number; frameBudgetMs:number; effects:'full'|'reduced'; cacheBytes:number;}
export interface Clock {now():number; request(cb:()=>void):unknown; cancel(handle:unknown):void;}
export interface MetricSnapshot {samples:number; p50:number;p95:number;p99:number;max:number; errors:number;coalesced:number;dropped:number; pending:number;}
export interface BenchmarkResult {id:string; samples:number[]; median:number;p95:number;valid:boolean;reason?:string;}
export const DEFAULT_PROFILE:Readonly<Profile>=Object.freeze({mode:'adaptive',allowVisibleChanges:false,worker:false,frameBudgetMs:6,backgroundHz:20,cacheBytes:8*1024*1024,maxPending:1024});
export const browserClock:Clock={now:()=>performance.now(),request:cb=>requestAnimationFrame(cb),cancel:h=>cancelAnimationFrame(h as number)};
export const percentile=(xs:readonly number[],q:number):number=>{const a=[...xs].sort((a,b)=>a-b);return a.length?a[Math.max(0,Math.ceil(q*a.length)-1)]!:0;};
export function validData(d:RenderData):boolean {return d.kind==='text'?typeof d.text==='string'&&d.text.length<=1_000_000: (d.kind==='chart'||d.kind==='svg')&&typeof d.label==='string'&&d.points.length<=100_000&&d.points.every(p=>Number.isFinite(p.x)&&Number.isFinite(p.y));}
