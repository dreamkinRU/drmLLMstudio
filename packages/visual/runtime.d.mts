export type PanelId="console"|"hardware"|"status"|"plugins";
export type Scheme="industrial"|"minimal"|"custom";
export type Level="info"|"warning"|"error";
export type Profile="standard"|"diagnostics"|"compact";
export type Palette=Record<"bg"|"panel"|"text"|"muted"|"accent"|"ok"|"warn"|"error",string>;
export interface Skin {name:string;scheme:Scheme;palette:Palette;font:"system"|"sans"|"mono";fontSize:number;density:"compact"|"comfortable"|"spacious";motion:boolean}
export interface CustomRule {version:1;id:string;enabled:boolean;severity:Finding["severity"];condition:{type:"contrast";foreground:Exclude<keyof Palette,"bg"|"panel">;background:"bg"|"panel";minContrast:number};message:string;fix:string}
export interface Config {schema:1;skin:Skin;workspace:{order:PanelId[];hidden:PanelId[];mergeResources:boolean;profile:Profile};notifications:{minimum:Level;enabled:boolean};behavior:{autoRefresh:boolean;interval:number};render:{profile:"quality"|"adaptive"|"economy"};rules:{minContrast:number;custom?:CustomRule[]};component:{cardPadding:number;cardRadius:number}}
export interface Finding {id:string;severity:"INFO"|"SUGGESTION"|"WARNING"|"ERROR"|"CRITICAL";message:string}
export function contrast(a:string,b:string):number;
export function fresh():Config;
export function validateSkin(s:unknown):Skin;
export function validateConfig(c:unknown):Config;
export function validateCustomRules(rules:unknown):CustomRule[];
export function auditConfig(c:Config):Finding[];
export function applyPreset(c:Config,id:Exclude<Scheme,"custom">):Config;
export function movePanel(c:Config,id:PanelId,delta:-1|1):Config;
export function setWorkspace(c:Config,profile:Profile):Config;
export function exportConfig(c:Config,kind:"skin"|"workspace"|"all"):string;
export function importConfig(raw:string,current:Config):Config;
export function filterEvents<T extends {level:Level}>(events:T[],policy:Config["notifications"]):T[];
export function filterEventsByLevel<T extends {level:Level}>(events:readonly T[],level?:"all"|Level):T[];
export function geometryAudit(rects:{id:string;width:number;scrollWidth:number}[]):Finding[];
export function percentile(values:number[],p:number):number|null;
export function createLatestQueue<T>():{push(id:string,value:T):void;flush(fn:(id:string,value:T)=>void):number;stats():{received:number;coalesced:number;pending:number}};
export function evaluateCandidate(baseline:number[],candidate:number[]):{accepted:boolean;gain:number;wins:number};
