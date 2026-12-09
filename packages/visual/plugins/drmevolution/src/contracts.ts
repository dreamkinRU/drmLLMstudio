export type Value=string|number|boolean;
export type Config=Readonly<Record<string,Value>>;
export type Snapshot={config:Config;revision:string;transaction?:string};
export type Metric={id:string;unit:string;direction:'min'|'max';maxRegression:number};
export type Sample={valid:boolean;quality:number;metrics:Record<string,number>;detail?:string};
export type Parameter={id:string;values:readonly Value[];auto:boolean};
export type Pressure={idle:boolean;generating:boolean;modelLoading:boolean;fraction:number};
export type Environment={hardware:string;software:string;workload:string};
export interface Adapter {
 id:string; environment():Promise<Environment>; parameters:readonly Parameter[]; metrics:readonly Metric[]; primary:string;
 snapshot():Promise<Snapshot>; validate(config:Config):boolean;
 /** Must be isolated from production, cooperate with AbortSignal, and release resources on close. */
 openExperiment(config:Config,signal:AbortSignal):Promise<Experiment>;
 /** Atomic revision CAS; must persist transaction ownership and return actual new snapshot. */
 compareAndSet(expectedRevision:string,config:Config,transaction:string):Promise<Snapshot|null>;
 /** Verify active configuration and domain invariants, not just an isolated candidate. */
 health(expected:Snapshot,signal:AbortSignal):Promise<boolean>;
 /** Optional deterministic, trusted domain rules. */
 suggest?(baseline:Config):readonly Config[];
}
export interface Experiment {run(seed:number,signal:AbortSignal):Promise<Sample>;close():Promise<void>}
export interface Store {getItem(key:string):string|null;setItem(key:string,value:string):void}
export type Policy={repeats:number;warmups:number;maxCandidates:number;maxCycleMs:number;maxPressure:number;minGain:number;minWinFraction:number;minQuality:number;maxQualityLoss:number;intervalMs:number;historyLimit:number;autoApply:boolean};
export const DEFAULT_POLICY:Readonly<Policy>=Object.freeze({repeats:7,warmups:1,maxCandidates:4,maxCycleMs:15000,maxPressure:.5,minGain:.05,minWinFraction:.85,minQuality:1,maxQualityLoss:0,intervalMs:60000,historyLimit:200,autoApply:true});
export type Comparison={accepted:boolean;reason:string;gain:number;wins:number;metrics:Record<string,{baseline:number;candidate:number;gain:number;baselineTail:number;candidateTail:number}>;baseline:Sample[];candidate:Sample[]};
export type Status='rejected'|'verified'|'applied'|'rolled-back'|'interrupted'|'conflict'|'error';
export type RecordEntry={id:string;at:string;domain:string;environment:Environment;baseline:Config;candidate:Config;status:Status;reason:string;comparison?:Comparison;verification?:Comparison};
export type Journal={domain:string;transaction:string;before:Snapshot;candidate:Config};
