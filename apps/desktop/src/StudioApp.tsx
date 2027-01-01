import { SkinStudio } from "../../../packages/visual/skin/SkinStudio";
import { applySkinProfile } from "../../../packages/visual/skin/profiles.mjs";
import { SkinProfiles } from "./visual/SkinProfiles";
import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { presentReply, replyCompletion, metricFields, mergeMetricReport, measuredVram, mergeDialoguePage, continuationProjection, continuationQuestion, continuationPrefix, sessionErrorMessage } from "./chatPresentation";
import type { DisconnectStream, LocalDelta, LocalTerminal, NativeMetrics } from "./localStream";
import type { CancelGenerationParams, HistoryEntry, HistoryPage, HistoryRecord, StatusResult, HardwarePassport } from "../../../packages/contracts/enums.generated";
import { PerformanceInspector } from "./components/PerformanceInspector";
import { ObsPanel } from "./components/ObsPanel";
import { freshLayout, toggleLock, exportLayout, importLayout, placeBlockAt, moveSelection, alignSelection, distributeSelection, autoArrange, reorderMetric, metricOrder, rectsOverlap, type LayoutState, type LayoutRect } from "../../../packages/visual/skin/layout.mjs";
import { closeWindow, minimizeWindow, toggleMaximizeWindow } from "./adapters/window-controls";
import { fresh, validateConfig, geometryAudit, filterEvents, filterEventsByLevel, percentile, evaluateCandidate } from "../../../packages/visual/runtime.mjs";
import type { Config, Finding, Level, PanelId } from "../../../packages/visual/runtime.mjs";
import { skinVariables } from "../../../packages/visual/skin-view.mjs";
import { Settings } from "./visual/Settings";
import { RenderMonitor } from "./visual/RenderMonitor";
import { emptyOverrides, resolveComponent, safeSnapshot } from "../../../packages/visual/foundation.mjs";
import type { Overrides } from "../../../packages/visual/foundation.mjs";
import { runRules } from "../../../packages/visual/rules.mjs";
import { createRenderScheduler } from "../../../packages/visual/plugins/drmrender/index.mjs";
import { readLocalPreference, saveLocalPreference } from "./platform/preferences";
import { devBoolean, devEnabled, readDevSnapshot, writeDevSnapshot } from "./platform/devState";
import { updateLabel, previewPublishedLabel, installedBuildLabel, type UpdateResult, type PreviewRelease } from "./platform/updates";
import { inferencePlan, isModelPath, type LocalModel, type ModelCandidate, type InferenceSettings } from "./models/plan";
import { continuationPrompt } from "./chat/continuation";
import { Reply } from "./chat/Reply";
import { Panel, Metric } from "./visual/metrics";
import { HardwareDetails, gib, usage } from "./visual/hardware";
import { formatGib, performanceRam, performanceVram } from "./performance";
import "./style.css";
import { useChat } from "./hooks/useChat";
import type { ChatServices } from "./services";
import type { DisplayTurn } from "./hooks/useSessions";
import { SavedTurn } from "./components/SavedTurn";
import { ChatComposer } from "./components/ChatComposer";
import { ChatWorkspace } from "./components/ChatWorkspace";
import { CollapsibleSection } from "./components/CollapsibleSection";
import { VirtualizedDialogueList } from "./components/VirtualizedDialogueList";
import { NavRail, type NavGroup } from "./components/NavRail";
import { TelemetryPanel } from "./components/TelemetryPanel";
import { Icon } from "./components/Icon";
import { VoicePanel } from "./components/VoicePanel";
type Event = { id: number; time: string; level: Level; source: string; message: string };
type HistoryItem = HistoryEntry;
type SavedDialogue = DisplayTurn;
type DialoguePage = HistoryPage;
type ActiveGeneration = CancelGenerationParams;
type Page = "chat" | "overview" | "settings" | "obs" | "voice" | "models";
const names: Record<PanelId,string> = {console:"Рабочая консоль",hardware:"Ресурсы и оборудование",status:"Система и безопасность",plugins:"Плагины Visual"};
const turnStateLabel:Record<string,string>={completed:"Завершено",cancelled:"Остановлено",failed:"Ошибка",interrupted:"Прервано",finished:"Завершено",streaming:"Генерация",created:"Подготовка",stopping:"Остановка"};

function ChatEditGrid(props: {
  layout: LayoutState;
  previewFor?: (id: PanelId) => LayoutRect | undefined;
  selection?: PanelId[];
  editing: boolean;
  onDown?: (e: React.PointerEvent, id: PanelId, mode: "move" | "resize") => void;
  main: ReactNode;
  resources: ReactNode;
}) {
  const ids = ["chatMain", "chatResources"] as unknown as PanelId[];
  return (
    <div
      className={"panel-grid chat-workspace"+(props.editing?" editing":"")}
      style={{ gridTemplateColumns: `repeat(${props.layout.grid.cols},minmax(0,1fr))`, gridAutoRows: "96px" } as CSSProperties}
    >
      {ids.map((id) => {
        const r = (props.previewFor?.(id) ?? props.layout.blocks[id]) ?? { x: 0, y: 0, w: 6, h: 6 };
        return (
          <div
            className={"panel-slot " + ((id as string) === "chatMain" ? "chat-main" : "chat-resources") + (props.selection?.includes(id) ? " selected" : "")}
            data-block={id as string}
            key={id}
            style={{ gridColumn: `${r.x + 1} / span ${r.w}`, gridRow: `${r.y + 1} / span ${r.h}` } as CSSProperties}
            onPointerDown={props.onDown?((e: React.PointerEvent) => { const f = props.onDown!; f(e, id, "move"); }):undefined}
          >
            {(id as string) === "chatMain" ? props.main : props.resources}
            {props.editing && (
              <span
                className="drag-handle"
                aria-hidden="true"
                title="Тяните за ручку"
                onPointerDown={(e) => {
                  e.stopPropagation();
                  props.onDown?.(e, id, "move");
                }}
              >⠿</span>
            )}
            {props.editing && (
              <span
                className="resize-handle"
                aria-hidden="true"
                onPointerDown={(e) => {
                  e.stopPropagation();
                  props.onDown?.(e, id, "resize");
                }}
              />
            )}
          </div>
        );
      })}
    </div>
  );
}

export function StudioApp({services}:{services:ChatServices}){
 const devSnapshot=readDevSnapshot();
 const {page,setPage,tab,setTab,active,setActive,draft,setDraft,previous,setPrevious,overrides,setOverrides,draftOverrides,setDraftOverrides,previousOverrides,setPreviousOverrides,preview,setPreview,applying,setApplying,findings,setFindings,message,setMessage,status,setStatus,hardware,setHardware,busy,setBusy,events,setEvents,drawer,setDrawer,consoleOpen,setConsoleOpen,paletteOpen,setPaletteOpen,query,setQuery,measuring,setMeasuring,benchmark,setBenchmark,sessionId,setSessionId,sessions,setSessions,sessionsBusy,history,setHistory,historyBusy,historyRequest,sessionRequest,nextHistory,setNextHistory,selectedSessionRef,dialoguePage,setDialoguePage,historyError,setHistoryError,recentTurns,setRecentTurns,pageBusy,setPageBusy,dialogue,setDialogue,activeGeneration,setActiveGeneration,stopBusy,setStopBusy,modelPath,setModelPath,selectedModelPath,setSelectedModelPath,localModel,setLocalModel,modelBusy,setModelBusy,modelDirectory,setModelDirectory,modelCandidates,setModelCandidates,modelScanBusy,setModelScanBusy,catalogNotice,modelMutationMessage,setModelMutationMessage,promptText,setPromptText,liveText,setLiveText,generating,setGenerating,nativeMetrics,setNativeMetrics,performanceSnapshot,liveTerminal,setLiveTerminal,updateBusy,setUpdateBusy,updateBusyRef,updateMessage,setUpdateMessage,availableUpdate,setAvailableUpdate,previews,setPreviews,previewsOpen,setPreviewsOpen,previewsBusy,setPreviewsBusy,generationError,setGenerationError,modelSettingsOpen,setModelSettingsOpen,livePrompt,setLivePrompt,liveGenerationId,setLiveGenerationId,telemetryOpen,setTelemetryOpen,threadRef,followThread,lastDeltaSeq,inferenceSettings,setInferenceSettings,activeLocalRef,startingLocalRef,generationStartingRef,streamReadyRef,streamConnectRef,streamWaiting,setStreamWaiting,pendingLocalRef,shell,seq,inflight,mounted,paletteDialog,effective,effectiveOverrides,notify,refreshStatus,createSession,refreshSessions,openDialogue,loadDialoguePage,scanLocalModels,connectModel,startGeneration,deliverDelta,deliverMetrics,deliverTerminal,selectSession,loadHistory,stopGeneration,loadPreviews,togglePreviews,updatePortable,refresh,openSettings,saveFile,inspect,apply,restore,reset,measure}=useChat(services);
  const withMetricsBlock=(l:LayoutState):LayoutState=>{const b={...l.blocks};delete (b as Record<string,unknown>)["metrics"];delete (b as Record<string,unknown>)["chatMain"];delete (b as Record<string,unknown>)["chatResources"];const blocks:Record<string,LayoutRect>={metrics:{x:0,y:0,w:l.grid.cols,h:2}};for(const [k,v] of Object.entries(b)){blocks[k]={...v,y:v.y+2}}const maxY=Math.max(2,...Object.values(blocks).map(v=>v.y+v.h));blocks["chatMain"]={x:0,y:0,w:8,h:7};blocks["chatResources"]={x:8,y:0,w:4,h:7};return {...l,blocks:blocks as LayoutState["blocks"]} as LayoutState};
  const [layout,setLayout]=useState<LayoutState>(()=>{try{const raw=localStorage.getItem("drmstudio-layout");if(raw)return withMetricsBlock(importLayout(raw))}catch{/* ignore */}return withMetricsBlock({...freshLayout(effective.workspace.order),locked:true})});
  const [selection,setSelection]=useState<PanelId[]>([]);
  type DragState={primary:PanelId;ids:PanelId[];mode:"move"|"resize";startCol:number;startRow:number;orig:Record<string,LayoutRect>;delta:{dx:number;dy:number};size:{w:number;h:number};grid:HTMLElement;guides:{v:number[];h:number[]};invalid:boolean};
  const [drag,setDrag]=useState<null|DragState>(null);
  const ROW_PX=96;
  const clamp=(v:number,lo:number,hi:number)=>Math.max(lo,Math.min(hi,v));
  const [savedLayout,setSavedLayout]=useState<LayoutState|null>(null);
  const [undoStack,setUndoStack]=useState<LayoutState[]>([]);
  const [redoStack,setRedoStack]=useState<LayoutState[]>([]);
  const layoutRef=useRef(layout); layoutRef.current=layout;
  useEffect(()=>{try{localStorage.setItem("drmstudio-layout",exportLayout(layout))}catch{/* ignore */}},[layout]);
  useEffect(()=>{setLayout(l=>{const f=withMetricsBlock(freshLayout(effective.workspace.order));return l.locked?{...f,locked:true}:f})},[effective.workspace.order.join(",")]);
    useEffect(()=>{if((page==="overview"||page==="voice"||page==="models")&&!hardware&&status?.state==="ready")void refresh()},[page,hardware,status?.state]);
const persist=()=>{setSavedLayout(layout);setLayout(l=>toggleLock(l))};
  const enterEdit=()=>{setSavedLayout(layout);setUndoStack([]);setRedoStack([]);setLayout(l=>toggleLock(l))};
  const cancelEdit=()=>{if(savedLayout)setLayout(savedLayout);else{const l=freshLayout(effective.workspace.order);setLayout(l)}setUndoStack([]);setRedoStack([])};
  const undoEdit=()=>{const s=undoStack;if(!s.length)return;const prev=s[s.length-1];setUndoStack(s.slice(0,-1));setRedoStack([...redoStack,layoutRef.current]);setLayout(prev)};
  const redoEdit=()=>{const r=redoStack;if(!r.length)return;const next=r[r.length-1];setRedoStack(r.slice(0,-1));setUndoStack([...undoStack,layoutRef.current]);setLayout(next)};
  const resetEdit=()=>{const l=withMetricsBlock(freshLayout(effective.workspace.order));setUndoStack([...undoStack,layoutRef.current]);setRedoStack([]);setLayout(l)};
  useEffect(()=>{if(layout.locked)return;const onKey=(ev:KeyboardEvent)=>{if(ev.key==="Escape"){setSelection([]);return}if(ev.key.startsWith("Arrow")){if(!selection.length)return;ev.preventDefault();const step=ev.shiftKey?4:1;const dx=ev.key==="ArrowLeft"?-step:ev.key==="ArrowRight"?step:0;const dy=ev.key==="ArrowUp"?-step:ev.key==="ArrowDown"?step:0;if(dx||dy)commitEdit(l=>moveSelection(l,selection as PanelId[],dx,dy));return}if(!(ev.ctrlKey||ev.metaKey))return;if(ev.key==="z"&&!ev.shiftKey){ev.preventDefault();undoEdit()}else if((ev.key==="z"&&ev.shiftKey)||ev.key==="y"){ev.preventDefault();redoEdit()}};window.addEventListener("keydown",onKey);return ()=>window.removeEventListener("keydown",onKey)},[layout.locked,undoStack,redoStack,selection]);
  const dragRef=useRef<DragState|null>(null);
  const [marquee,setMarquee]=useState<null|{x0:number;y0:number;x1:number;y1:number}>(null);
  const marqueeRef=useRef(marquee);
  const cellOf=(grid:HTMLElement,cx:number,cy:number)=>{const r=grid.getBoundingClientRect();return {col:Math.floor((cx-r.left)/(r.width/layout.grid.cols)),row:Math.floor((cy-r.top)/ROW_PX),cellWPx:r.width/layout.grid.cols}};
  const rectAt=(o:LayoutRect,dx:number,dy:number,cols:number)=>({...o,x:clamp(o.x+dx,0,cols-o.w),y:clamp(o.y+dy,0,48-o.h)});
  const overlapsAny=(r:LayoutRect,blocks:Record<string,LayoutRect>,exclude:Set<string>)=>Object.keys(blocks).some(k=>!exclude.has(k)&&rectsOverlap(r,blocks[k]));
  const computeDrag=(d:DragState,cx:number,cy:number):DragState=>{const c=cellOf(d.grid,cx,cy);const cols=layout.grid.cols;if(d.mode==="resize"){const o=d.orig[d.primary];return {...d,size:{w:clamp(c.col-o.x+1,2,cols-o.x),h:clamp(c.row-o.y+1,2,48)},guides:{v:[],h:[]},invalid:overlapsAny({...o,w:clamp(c.col-o.x+1,2,cols-o.x),h:clamp(c.row-o.y+1,2,48)},layout.blocks,new Set([d.primary]))}}const rawDx=c.col-d.startCol,rawDy=c.row-d.startRow;const snapCells=6/c.cellWPx;const others=Object.keys(layout.blocks).filter(k=>!d.ids.includes(k as PanelId)) as PanelId[];const gv:number[]=[];const gh:number[]=[];for(const k of others){const r=layout.blocks[k];gv.push(r.x,r.x+r.w,r.x+r.w/2);gh.push(r.y,r.y+r.h,r.y+r.h/2)}let dx=rawDx,dy=rawDy;const o=d.orig[d.primary];let candX=clamp(o.x+rawDx,0,cols-o.w);for(const g of gv){if(Math.abs(candX-g)<=snapCells){dx=g-o.x;gv.length=0;break}}let candY=clamp(o.y+rawDy,0,48-o.h);for(const g of gh){if(Math.abs(candY-g)<=snapCells){dy=g-o.y;gh.length=0;break}}
const moved:Record<string,LayoutRect>={};let invalid=false;const sel=new Set(d.ids);
for(const id of d.ids){const r=rectAt(d.orig[id],d.mode==="move"?dx:0,d.mode==="move"?dy:0,cols);moved[id]=r;if(overlapsAny(r,layout.blocks,sel))invalid=true}
const guides={v:d.ids.length===1&&dx!==rawDx?gv:[...new Set(gv.filter(g=>Math.abs(clamp(o.x+dx,0,cols-o.w)-g)<=snapCells))],h:d.ids.length===1&&dy!==rawDy?gh:[...new Set(gh.filter(g=>Math.abs(clamp(o.y+dy,0,48-o.h)-g)<=snapCells))]};
return {...d,delta:{dx,dy},guides,invalid};};
  const dragPreview=(id:PanelId):LayoutRect|undefined=>{const d=drag;if(!d)return undefined;if(d.mode==="resize"&&id===d.primary){const o=d.orig[id];return {...o,w:d.size.w,h:d.size.h}}if(d.mode==="move"&&d.ids.includes(id))return rectAt(d.orig[id],d.delta.dx,d.delta.dy,layout.grid.cols);return undefined};
  const onSlotPointerDown=(e:React.PointerEvent,id:PanelId,mode:"move"|"resize")=>{if(layout.locked)return;const t=e.target as HTMLElement;if(mode==="move"&&(t.closest("button,input,select,textarea,a,[contenteditable]")))return;if(mode==="move"&&(e.ctrlKey||e.metaKey||e.shiftKey)){setSelection(s=>s.includes(id)?s.filter(x=>x!==id):[...s,id]);return}const ids=selection.includes(id)?selection:[id];if(mode==="move")setSelection(ids);const grid=(e.currentTarget as HTMLElement).parentElement as HTMLElement;const c=cellOf(grid,e.clientX,e.clientY);const orig:Record<string,LayoutRect>={};for(const x of ids)orig[x]={...layout.blocks[x]};const d:DragState={primary:id,ids,mode,startCol:c.col,startRow:c.row,orig,delta:{dx:0,dy:0},size:mode==="resize"?{w:layout.blocks[id].w,h:layout.blocks[id].h}:{w:0,h:0},grid,guides:{v:[],h:[]},invalid:false};dragRef.current=d;setDrag(d)};
  const onGridPointerDown=(e:React.PointerEvent)=>{if(layout.locked)return;if(e.target!==e.currentTarget)return;setSelection([]);const m={x0:e.clientX,y0:e.clientY,x1:e.clientX,y1:e.clientY};marqueeRef.current=m;setMarquee(m)};
  useEffect(()=>{if(marquee===null)return;const move=(ev:PointerEvent)=>{const m=marqueeRef.current;if(!m)return;marqueeRef.current={...m,x1:ev.clientX,y1:ev.clientY};setMarquee(marqueeRef.current)};const up=(ev:PointerEvent)=>{const m=marqueeRef.current;if(!m)return;marqueeRef.current=null;setMarquee(null);const grid=(document.querySelector(".panel-grid.editing") as HTMLElement);if(!grid)return;const gr=grid.getBoundingClientRect();const x0=Math.min(m.x0,m.x1)-gr.left,y0=Math.min(m.y0,m.y1)-gr.top,x1=Math.max(m.x0,m.x1)-gr.left,y1=Math.max(m.y0,m.y1)-gr.top;const hit:PanelId[]=[];grid.querySelectorAll(".panel-slot[data-block]").forEach(el=>{const b=el.getBoundingClientRect();if(b.left-gr.left<x1&&b.right-gr.left>x0&&b.top-gr.top<y1&&b.bottom-gr.top>y0)hit.push((el as HTMLElement).dataset.block as PanelId)});if(hit.length)setSelection(hit)};window.addEventListener("pointermove",move);window.addEventListener("pointerup",up);return ()=>{window.removeEventListener("pointermove",move);window.removeEventListener("pointerup",up)}},[marquee!==null]);
  useEffect(()=>{if(!drag)return;const move=(ev:PointerEvent)=>{const d=dragRef.current;if(!d)return;const nd=computeDrag(d,ev.clientX,ev.clientY);dragRef.current=nd;setDrag(nd)};const up=(ev:PointerEvent)=>{const d=dragRef.current;if(!d)return;dragRef.current=null;setDrag(null);const nd=computeDrag(d,ev.clientX,ev.clientY);if(d.mode==="move"&&nd.delta.dx===0&&nd.delta.dy===0)return;let next:LayoutState;const cur=layoutRef.current;try{if(d.mode==="resize")next=placeBlockAt(cur,d.primary,{...d.orig[d.primary],w:nd.size.w,h:nd.size.h});else if(d.ids.length===1)next=placeBlockAt(cur,d.primary,rectAt(d.orig[d.primary],nd.delta.dx,nd.delta.dy,layout.grid.cols));else next=moveSelection(cur,d.ids as PanelId[],nd.delta.dx,nd.delta.dy)}catch{return}setUndoStack(s=>[...s.slice(-49),cur]);setRedoStack([]);setLayout(next)};window.addEventListener("pointermove",move);window.addEventListener("pointerup",up);return ()=>{window.removeEventListener("pointermove",move);window.removeEventListener("pointerup",up)}},[drag!==null]);
  const commitEdit=(fn:(l:LayoutState)=>LayoutState)=>{const cur=layoutRef.current;let next:LayoutState;try{next=fn(cur)}catch{return}setUndoStack(s=>[...s.slice(-49),cur]);setRedoStack([]);setLayout(next)};
  const alignSel=(mode:string)=>commitEdit(l=>alignSelection(l,selection as PanelId[],mode));
  const distSel=(axis:"x"|"y")=>commitEdit(l=>distributeSelection(l,selection as PanelId[],axis));
  const autoArrangeSel=()=>commitEdit(l=>autoArrange(l));
  const [metricDrag,setMetricDrag]=useState<null|{name:string;toIndex:number}>(null);
  const metricDragRef=useRef(metricDrag); metricDragRef.current=metricDrag;
  const onMetricPointerDown=(e:React.PointerEvent,name:string)=>{if(layout.locked)return;const t=e.target as HTMLElement;if(t.closest("button,input,select,textarea,a,[contenteditable]"))return;setMetricDrag({name,toIndex:metricOrder(layoutRef.current).indexOf(name)});
    const move=(ev:PointerEvent)=>{const grid=document.querySelector(".metrics");if(!grid)return;const cards=grid.querySelectorAll(".metric-cell");const x=ev.clientX;let idx=0;cards.forEach((c,i)=>{const b=c.getBoundingClientRect();if(x>b.left+b.width/2)idx=i+1});setMetricDrag({name,toIndex:idx})};
    const up=()=>{window.removeEventListener("pointermove",move);const d=metricDragRef.current;if(d)commitEdit(l=>reorderMetric(l,d.name,d.toIndex));setMetricDrag(null)};
    window.addEventListener("pointermove",move);window.addEventListener("pointerup",up,{once:true})};


 const DEFAULT_HIDDEN_RAIL=["patches","tasks","console"];
 const [hiddenRail,setHiddenRail]=useState<string[]>(()=>{try{const parsed:unknown=JSON.parse(readLocalPreference("hiddenRail",""));if(Array.isArray(parsed))return parsed.filter((x):x is string=>typeof x==="string")}catch{/* ignore */}return [...DEFAULT_HIDDEN_RAIL]});
 const toggleRailItem=(id:string)=>setHiddenRail(prev=>{const next=prev.includes(id)?prev.filter(x=>x!==id):[...prev,id];saveLocalPreference("hiddenRail",JSON.stringify(next));return next});
 const resetRailVisibility=()=>{setHiddenRail([...DEFAULT_HIDDEN_RAIL]);saveLocalPreference("hiddenRail",JSON.stringify(DEFAULT_HIDDEN_RAIL))};
 const [copyFeedback,setCopyFeedback]=useState<{kind:"success"|"error";text:string}|null>(null);
 const [notificationFilter,setNotificationFilter]=useState<"all"|Level>("all");
 const [railCollapsed,setRailCollapsed]=useState(()=>devBoolean(devSnapshot.railCollapsed,true));
 useEffect(()=>{if(devEnabled())writeDevSnapshot({railCollapsed})},[railCollapsed]);
 useEffect(()=>{
  if(!devEnabled())return;
  const flush=()=>writeDevSnapshot({railCollapsed});
  window.addEventListener("drm-dev-flush",flush);
  return()=>window.removeEventListener("drm-dev-flush",flush);
 },[railCollapsed]);
 const runWindowControl=useCallback(async(action:()=>Promise<void>)=>{
  try{await action()}catch(error){
   if(!mounted.current)return;
   notify("error","Окно","Команда окна не выполнена: "+sessionErrorMessage(error));
   setDrawer(true);
  }
 },[mounted,notify,setDrawer]);
 const commands=[
  {category:"Обновление",name:"Обновить приложение",run:()=>void updatePortable(),disabled:updateBusy||generating},
  {category:"Навигация",name:"Чат",run:()=>setPage("chat")},
  {category:"Навигация",name:"Обзор",run:()=>setPage("overview")},
  {category:"Навигация",name:"Голос",run:()=>setPage("voice")},
  {category:"Навигация",name:"Модели",run:()=>setPage("models")},
  {category:"Навигация",name:"Настройки",run:()=>openSettings()},
  {category:"Система",name:"Обновить состояние",run:()=>void refreshStatus()},
  {category:"Система",name:"Аппаратный паспорт",run:()=>void refresh(),disabled:busy||status?.state!=="ready"},
  {category:"Интерфейс",name:"Уведомления",run:()=>setDrawer(v=>!v)},
  {category:"Интерфейс",name:"Консоль событий",run:()=>setConsoleOpen(v=>!v)},
  {category:"Интерфейс",name:"Аудит оформления",run:()=>{openSettings("accessibility");inspect(effective,true)}},
  {category:"Интерфейс",name:"Производительность",run:()=>openSettings("performance")}
 ];
 const commandCategories=["Навигация","Система","Интерфейс","Обновление"] as const;
 const filteredCommands=commands.filter(command=>(!devEnabled()||command.category!=="Обновление")&&`${command.category} ${command.name}`.toLowerCase().includes(query.trim().toLowerCase()));
 const policyEvents=filterEvents(events,active.notifications);
 const visibleEvents=filterEventsByLevel(policyEvents,notificationFilter);
 const ram=usage(hardware);
 const ramUsage=performanceRam(performanceSnapshot);
 const vramUsage=performanceVram(performanceSnapshot);
 const previewMetrics={ram: ramUsage?`${formatGib(String(ramUsage.used))} / ${formatGib(String(ramUsage.total))}`:(ram==null?null:`${ram.toFixed(1)}%`),
   vram: (()=>{const v=performanceVram(performanceSnapshot);return v?`${formatGib(String(v.used))} / ${formatGib(String(v.total))}`:null})(),
   ramPercent: ramUsage&&ramUsage.total>0?ramUsage.used/ramUsage.total:(ram==null?null:ram/100),
   vramPercent: vramUsage&&vramUsage.total>0?vramUsage.used/vramUsage.total:null};
 const skin=effective.skin;
 const style=skinVariables(effective) as CSSProperties;
 const refreshAction=<button onClick={()=>void refresh()} disabled={busy||status?.state!=="ready"}>{busy?"Чтение…":"Обновить"}</button>;
 const systemDetails=<><dl><dt>Runtime</dt><dd>{status?.state??"Неизвестно"}</dd><dt>LLM Engine</dt><dd>{status?.inferenceAvailable?"Локальный механизм доступен; модель и GPU не проверены":"Локальный механизм недоступен"}</dd><dt>Изоляция</dt><dd>Не проверена в Visual</dd><dt>Модель требуется</dt><dd>{status?status.modelRequired?"Да":"Нет":"Неизвестно"}</dd></dl><p className="muted">Только разрешённая read-only диагностика. Системные команды не вызываются.</p></>;
 const adaptivePlan=localModel&&hardware?inferencePlan(localModel,hardware,inferenceSettings.backend):null;
 const selectedCandidate=modelCandidates.find(item=>item.path===modelPath);
 const catalogMetadata=selectedCandidate?.catalog;
 const modelSetup=<><div className="model-discovery" style={{display:"grid",gap:8,margin:"12px 0",gridTemplateColumns:"minmax(0,1fr) auto",alignItems:"end"}}>
   <label>Каталог моделей GGUF<input style={{display:"block",width:"100%",height:36,boxSizing:"border-box"}} aria-label="Каталог моделей" value={modelDirectory} onChange={event=>setModelDirectory(event.target.value)} disabled={generating||modelScanBusy}/></label>
   <button style={{height:36,minHeight:36,alignSelf:"end",paddingBlock:0}} onClick={()=>void scanLocalModels()} disabled={modelScanBusy||generating||!modelDirectory.trim()}>{modelScanBusy?"Поиск…":"Найти GGUF"}</button>
   <button style={{gridColumn:"1 / -1",height:36,minHeight:36,paddingBlock:0}} onClick={()=>void scanLocalModels(true)} disabled={modelScanBusy||generating}>{modelScanBusy?"Поиск…":"Ollama / Hugging Face / LM Studio"}</button>
   {catalogNotice&&<p role="status" data-testid="catalog-list-status" data-status={catalogNotice.kind} className={catalogNotice.kind==="ready"||catalogNotice.kind==="cache"?"muted":"warning"} style={{gridColumn:"1 / -1",margin:0}}>{catalogNotice.text}</p>}
   <select style={{gridColumn:"1 / -1",width:"100%"}} aria-label="Найденные модели GGUF" value={modelCandidates.some(item=>item.path===modelPath)?modelPath:""} disabled={modelScanBusy||modelBusy||generating||!modelCandidates.length}
     onChange={event=>{const path=event.target.value;setModelMutationMessage(null);if(!path){setModelPath("");setLocalModel(null);setSelectedModelPath("");return;}setModelPath(path);setLocalModel(null);setSelectedModelPath("");void connectModel(path);}}>
     <option value="">{modelCandidates.length?"Выберите модель из списка":"Модели пока не найдены"}</option>
     {modelCandidates.map(item=><option key={item.path} value={item.path}>{item.name} · {gib(item.sizeBytes)}{hardware?.ramAvailableBytes&&Number(item.sizeBytes)>Number(hardware.ramAvailableBytes)?" · RAM: требуется проверка":hardware?.gpus?.some(g=>!g.software&&g.dedicatedBytes&&Number(item.sizeBytes)<=Number(g.dedicatedBytes))?" · веса помещаются в VRAM по объёму":" · VRAM: проверить"}</option>)}
   </select>
   {catalogMetadata&&<small className="muted" data-testid="catalog-metadata" style={{gridColumn:"1 / -1",overflowWrap:"anywhere"}}>
     Catalog: {catalogMetadata.adapter} · {catalogMetadata.name??selectedCandidate?.name??"name unknown"} · revision: {catalogMetadata.revision??"unknown"}<br/>
     Architecture: {catalogMetadata.architecture??"unknown"} · context: {catalogMetadata.contextLength??"unknown"} · layers: {catalogMetadata.layers??"unknown"} · quantization: {catalogMetadata.quantization??"unknown"}<br/>
     {catalogMetadata.declaredSha256?`Declared SHA-256 (не перепроверен): ${catalogMetadata.declaredSha256}`:"Declared SHA-256: unknown"}
   </small>}
   <small className="muted" style={{gridColumn:"1 / -1"}}>Read-only scan без network: выбранный каталог или известные локальные каталоги Ollama/HF/LM Studio. GGUF проверяется по magic; symlinks пропускаются. Catalog metadata declared и не заменяет проверку файла. Выбор файла вычисляет его SHA-256.</small>
 </div>
 <div className="model-picker" style={{display:"flex",flexWrap:"wrap",alignItems:"end",gap:8,margin:"10px 0"}}>
   <label style={{flex:"1 1 270px"}}>Локальный файл GGUF
     <input style={{display:"block",width:"100%",minWidth:0,height:36,boxSizing:"border-box"}} aria-label="Путь к GGUF" value={modelPath}
       onChange={event=>{setModelPath(event.target.value);setLocalModel(null);setSelectedModelPath("");setModelMutationMessage(null);}} disabled={generating||modelBusy}
       placeholder="E:\\_AI\\_LLM\\model.gguf" />
   </label>
   <button style={{height:36,minHeight:36,paddingBlock:0}} onClick={()=>void connectModel()} disabled={modelBusy||generating||!isModelPath(modelPath.trim())}>
     {modelBusy?"Проверка…":modelMutationMessage?"Перерегистрировать GGUF":"Подключить GGUF"}
   </button>
   <span className="muted" style={{flexBasis:"100%"}}>{localModel?<>{localModel.name+" · "+gib(localModel.sizeBytes)+" · "+(localModel.architecture??"Архитектура неизвестна")}<br/>SHA-256: <code className="model-sha256">{localModel.sha256}</code></>:"Укажите абсолютный путь к локальной модели"}</span>
   <small className="muted" style={{flexBasis:"100%"}}>SHA-256 вычислен при выборе и повторно проверяется перед генерацией; повторный hash не входит в worker TTFT. Это identity check, не protected trust/AppContainer gate.</small>
 </div>
 {localModel&&<div className="history-list"><strong>Adaptive Inference · оценка</strong>{adaptivePlan?<><p>Контекст: {adaptivePlan.context} · GPU-слои: {adaptivePlan.gpuLayers} · KV-cache: {adaptivePlan.kv===null?"Неизвестно":gib(String(adaptivePlan.kv))}</p><p>RAM: {gib(String(adaptivePlan.ram))} · VRAM: {gib(String(adaptivePlan.vram))}</p><small>{adaptivePlan.uncertain?"Гибридная или неизвестная геометрия: показан только размер весов, без оценки полной памяти.":"Оценка FP16 KV и пропорционального размещения весов; VRAM по паспортной ёмкости, не по свободной памяти. Буферы и распределение слоёв могут отличаться."}</small><button disabled={generating||updateBusy||adaptivePlan.uncertain||(inferenceSettings.backend==="vulkan"&&adaptivePlan.gpuLayers===0)} onClick={()=>setInferenceSettings(old=>({...old,context:adaptivePlan.context,gpuLayers:adaptivePlan.gpuLayers,maxNewTokens:Math.min(old.maxNewTokens,adaptivePlan.context/2)}))}>Применить рекомендованные настройки</button></>:<p className="muted">Недостаточно данных или бюджета памяти. Обновите аппаратный паспорт либо настройте вручную.</p>}</div>}
 <div className="history-controls" aria-label="Настройки локальной генерации">
   <label>Устройство
     <select value={inferenceSettings.backend} disabled={generating}
       onChange={event=>setInferenceSettings(old=>({...old,backend:event.target.value as InferenceSettings["backend"]}))}>
       <option value="auto">Авто: Vulkan при наличии GPU</option>
       <option value="cpu">Только CPU</option>
       <option value="vulkan">Только Vulkan (ошибка, если недоступен)</option>
     </select>
   </label>
   <label>Контекст {localModel?.contextLength?`(GGUF: ${localModel.contextLength})`:""}
     <select aria-label="Контекст" value={inferenceSettings.context} disabled={generating}
       onChange={event=>{const context=Number(event.target.value);setInferenceSettings(old=>({...old,context,maxNewTokens:old.maxNewTokens<context?old.maxNewTokens:context/2}));}}>
       <option value={2048}>2048</option><option value={4096}>4096</option><option value={8192}>8192</option><option value={16384}>16384</option><option value={32768}>32768</option>
     </select>
   </label>
   <label>Максимум токенов
     <select aria-label="Максимум токенов" value={inferenceSettings.maxNewTokens} disabled={generating}
       onChange={event=>setInferenceSettings(old=>({...old,maxNewTokens:Number(event.target.value)}))}>
       <option value={128}>128</option><option value={256}>256</option>
       <option value={512}>512</option><option value={1024}>1024</option>
       <option value={2048} disabled={inferenceSettings.context<=2048}>2048</option><option value={4096} disabled={inferenceSettings.context<=4096}>4096</option><option value={8192} disabled={inferenceSettings.context<=8192}>8192</option><option value={16384} disabled={inferenceSettings.context<=16384}>16384</option>
     </select>
   </label>
   <label>CPU-потоки
     <select value={inferenceSettings.threads} disabled={generating}
       onChange={event=>setInferenceSettings(old=>({...old,threads:Number(event.target.value)}))}>
       <option value={4}>4</option><option value={8}>8</option>
       <option value={12}>12</option><option value={16}>16</option><option value={24}>24</option>
     </select>
   </label>
   <label>GPU-слои
     <select value={inferenceSettings.gpuLayers} disabled={generating}
       onChange={event=>setInferenceSettings(old=>({...old,gpuLayers:Number(event.target.value)}))}>
       <option value={0}>0</option>{![0,16,32,40,48,56,60,64,1024].includes(inferenceSettings.gpuLayers)&&<option value={inferenceSettings.gpuLayers}>{inferenceSettings.gpuLayers}</option>}<option value={16}>16</option><option value={32}>32</option><option value={40}>40</option>
       <option value={48}>48</option><option value={56}>56</option><option value={60}>60</option><option value={64}>64</option><option value={1024}>Все доступные</option>
     </select>
   </label>
 </div>
 <p className="muted">Бюджет входного контекста: {inferenceSettings.context-inferenceSettings.maxNewTokens} токенов до учёта шаблона и служебных данных. Это настроенный предел, не измерение фактического расхода.</p><p className="muted">Максимум токенов включает размышления и итоговый ответ. Большой лимит оставляет меньше места для истории и может увеличить время генерации. Максимальное время генерации: {Math.ceil(inferenceSettings.maxNewTokens/512)*5} мин; без новых фрагментов — до 5 мин.</p>
 <p className="muted">Режим «Авто» выбирает Vulkan только если реальное устройство обнаружено в нативном backend. Паспорт GPU не подтверждает использование VRAM. Product First без AppContainer: используйте доверенные GGUF.</p></>;
 const sessionControls=<><div className="history-controls"><select aria-label="Локальная сессия" disabled={generating} value={sessionId} onChange={e=>selectSession(e.target.value)}><option value="">Выберите локальную сессию</option>{sessions?.map(id=><option key={id} value={id}>{id}</option>)}</select><button onClick={()=>void createSession()} disabled={sessionsBusy||generating}>Новая сессия</button><button onClick={()=>void refreshSessions()} disabled={sessionsBusy}>{sessionsBusy?"Загрузка…":"Найти сессии"}</button><button onClick={()=>void loadHistory()} disabled={historyBusy||sessionId.trim()===""}>{historyBusy?"Чтение…":"История"}</button><button onClick={()=>void loadDialoguePage()} disabled={pageBusy||!sessionId}>{pageBusy?"Чтение…":"Диалоги"}</button></div></>;
 const historyDetails=<>{history!==null&&<div className="history-list">{history.length===0?<p className="muted">В сессии пока нет генераций.</p>:<ul>{history.map(item=><li key={item.generationId}><button onClick={()=>void openDialogue(item.generationId)}>{item.generationId}</button> · {item.state} · seq {item.persistedSeq}</li>)}</ul>}{nextHistory&&<button disabled={historyBusy} onClick={()=>void loadHistory(nextHistory)}>Следующая страница</button>}</div>}{dialoguePage&&<section className="history-list" aria-label="Сохранённые диалоги">
   <h3>Диалоги из локальной базы</h3>
   {dialoguePage.entries.length===0?<p className="muted">Сохранённых диалогов нет.</p>:<VirtualizedDialogueList entries={dialoguePage.entries} onSelect={setDialogue}/>}
   {dialoguePage.nextCursor&&<button disabled={pageBusy} onClick={()=>void loadDialoguePage(dialoguePage.nextCursor)}>{pageBusy?"Чтение…":"Ещё диалоги"}</button>}
 </section>}{dialogue&&<article className="history-list"><h3>Сохранённый диалог</h3><strong>Запрос</strong><p style={{whiteSpace:"pre-wrap"}}>{dialogue.prompt}</p><strong>Ответ</strong><Reply raw={continuationProjection(dialogue.prompt,dialogue.text)} state={dialogue.state}/><small>{dialogue.state}</small></article>}{(generating||liveText||nativeMetrics)&&<article className="history-list" aria-live="polite">
   <h3>{generating?"Генерация ответа…":"Ответ модели"}</h3>
   <Reply raw={continuationProjection(livePrompt,liveText,generating)} streaming={generating} state={liveTerminal} finishReason={metricFields(nativeMetrics).finish_reason}/>
   {!!liveText&&!generating&&<button type="button" onClick={()=>void copyReply(presentReply(continuationProjection(livePrompt,liveText)))}>{presentReply(continuationProjection(livePrompt,liveText)).answer.trim()?"Скопировать ответ":"Скопировать размышления"}</button>}
   {nativeMetrics&&<pre className="native-metrics" aria-label="Фактические метрики декодирования">{nativeMetrics}</pre>}
 </article>}
 {generationError&&<p role="alert" className="history-list">{generationError}</p>}</>;
 const composer=<ChatComposer inferenceSettings={inferenceSettings} setInferenceSettings={setInferenceSettings} nativeMetrics={nativeMetrics} localModel={localModel} generating={generating} updateBusy={updateBusy} streamWaiting={streamWaiting} promptText={promptText} setPromptText={setPromptText} selectedModelPath={selectedModelPath} modelPath={modelPath} modelBusy={modelBusy} sessionsBusy={sessionsBusy} activeGeneration={activeGeneration} stopBusy={stopBusy} onSend={startGeneration} onStop={stopGeneration}/>;
 const metricsFields=metricFields(nativeMetrics);
 const metricStage:Record<string,string>={backend_initialization:"Инициализация backend",model_loading:"Загрузка GGUF",placement_failed:"Не удалось разместить модель",model_load_failed:"Ошибка загрузки",model_loaded:"Модель загружена",model_reused:"Модель уже в памяти",prefill:"Обработка контекста",decoding:"Генерация"};
 const liveCompletion=replyCompletion(liveText,liveTerminal,metricsFields.finish_reason);
 const runtimeStage=generating?(stopBusy?"Остановка…":metricStage[metricsFields.stage]??"Подготовка"):liveTerminal?(liveCompletion.label??turnStateLabel[liveTerminal]??liveTerminal):"Ожидание";
 const vram=measuredVram(metricsFields);
 // The status bar uses the same measured fields as Runtime. Keep these
 // snapshots distinct from currently requested model settings and CPU usage.
 const footerBackend=localModel&&metricsFields.backend?metricsFields.backend.toUpperCase()+((metricsFields.stage==="model_loading"||metricsFields.stage==="placement_failed"||metricsFields.stage==="model_load_failed")?" (попытка)":""):"—";
 const footerRate=localModel&&metricsFields.tokens_per_second?.trim()&&Number.isFinite(Number(metricsFields.tokens_per_second))&&Number(metricsFields.tokens_per_second)>=0?metricsFields.tokens_per_second:"—";
 const footerTtft=localModel&&metricsFields.first_token_ms?.trim()&&Number.isFinite(Number(metricsFields.first_token_ms))&&Number(metricsFields.first_token_ms)>=0?metricsFields.first_token_ms:"—";
 const footerTokens=localModel&&metricsFields.generated_tokens?.trim()&&Number.isFinite(Number(metricsFields.generated_tokens))&&Number(metricsFields.generated_tokens)>=0?metricsFields.generated_tokens:"—";
 const footerVram=localModel&&vram?gib(String(vram.used))+" / "+gib(String(vram.total)):"—";
 const footerRam=hardware&&ram!==null?gib(String(Number(hardware.ramTotalBytes)-Number(hardware.ramAvailableBytes)))+" / "+gib(hardware.ramTotalBytes):"—";
 const persistedEntries=dialoguePage?.entries??[];
 const persistedIds=new Set(persistedEntries.map(entry=>entry.generationId));
 const recentEntries=recentTurns.filter(entry=>!persistedIds.has(entry.generationId));
 const threadEntries=[...persistedEntries,...recentEntries];
 const savedLive=threadEntries.find(entry=>entry.generationId===liveGenerationId);
 const copyText=presentReply(continuationProjection(livePrompt,savedLive?.text??liveText,generating));
 const canContinue=!!localModel&&selectedModelPath===modelPath.trim()&&!generating&&!updateBusy&&!modelBusy&&!sessionsBusy&&!streamWaiting&&!promptText.trim();
 const continueAnswer=(question:string,answer:string)=>{
   const next=continuationPrompt(question,answer,inferenceSettings);
   if(!next){notify("warning","GGUF","Недостаточно места в контексте для продолжения. Увеличьте контекст или уменьшите лимит ответа.");return;}
   void startGeneration(next);
 };
 const copyReply=async(reply:ReturnType<typeof presentReply>)=>{
   const value=reply.answer.trim()?reply.answer:reply.reasoning;
   if(!value.trim()){
     setCopyFeedback({kind:"error",text:"Копировать нечего: ответ и размышления пусты."});
     return;
   }
   try{
     await navigator.clipboard.writeText(value);
     const text=reply.answer.trim()?"Ответ скопирован.":"Размышления скопированы.";
     setCopyFeedback({kind:"success",text});
     notify("info","GGUF",text);
   }catch(error){
     const text="Не удалось скопировать: "+sessionErrorMessage(error);
     setCopyFeedback({kind:"error",text});
     notify("error","GGUF",text);
   }
 };
 const renderTurn=(entry:SavedDialogue)=>{
   const finishReason=entry.generationId===liveGenerationId?metricsFields.finish_reason:undefined;
   const latestSaved=!livePrompt&&!dialoguePage?.nextCursor&&!pageBusy&&threadEntries.at(-1)?.generationId===entry.generationId;
   return <SavedTurn key={entry.generationId} entry={entry} finishReason={finishReason} latestSaved={latestSaved} generating={generating} canContinue={canContinue} onCopy={reply=>{void copyReply(reply);}} onContinue={continueAnswer}/>;
 };
 const chatSessionControls=<div className="history-controls"><select aria-label="Локальная сессия" disabled={generating} value={sessionId} onChange={event=>selectSession(event.target.value)}><option value="">Выберите локальную сессию</option>{sessions?.map(id=><option key={id} value={id}>{id}</option>)}</select><button disabled={sessionsBusy||generating} onClick={()=>void createSession()}>Новая сессия</button><button disabled={sessionsBusy||generating} onClick={()=>void refreshSessions()}>{sessionsBusy?"Поиск…":"Найти сессии"}</button><button disabled={pageBusy||!sessionId||generating} onClick={()=>void loadDialoguePage()}>Обновить диалог</button></div>;
 const renderMetric=(name:string)=>{switch(name){case "Runtime":return <Metric name="Runtime" value={status?.state??"—"} detail="Состояние Core"/>;case "CPU":return <Metric name="CPU" value={hardware?.logicalCpus??"—"} detail={hardware?"Логических ядер":"Паспорт не запрошен"}/>;case "RAM":return <Metric name="RAM" value={gib(hardware?.ramTotalBytes)} detail={ram===null?"Нет снимка":"Занято "+ram.toFixed(1)+"%"} progress={ram}/>;case "GPU":return <Metric name="GPU" value={hardware?.gpus?.length??"—"} detail="Число адаптеров"/>;case "VRAM":return <Metric name="VRAM" value={vramUsage?`${formatGib(String(vramUsage.used))} / ${formatGib(String(vramUsage.total))}`:"—"} detail={vramUsage?`Занято ${(vramUsage.used/vramUsage.total*100).toFixed(1)}% устройства`:"Нет снимка Performance Inspector"} progress={vramUsage?vramUsage.used/vramUsage.total*100:null}/>;case "Таймеры":return <Metric name="Таймеры" value={active.behavior.autoRefresh?`каждые ${active.behavior.interval} с`:"выкл"} detail="Автообновление аппаратного паспорта (Настройки → Поведение)"/>;default:return <Metric name="LLM" value={status?.inferenceAvailable?"Доступен":"—"} detail="Генерация не подключена"/>}};
 const modelMetadata=localModel?<details open={page==="models"}><summary>Метаданные GGUF</summary><dl><dt>Контекст</dt><dd>{localModel.contextLength??"—"}</dd><dt>Слои</dt><dd>{localModel.layers??"—"}</dd><dt>Размерность</dt><dd>{localModel.embeddingLength??"—"}</dd><dt>Attention heads</dt><dd>{localModel.attentionHeads??"—"}</dd><dt>KV heads</dt><dd>{localModel.kvHeads??"—"}</dd><dt>Key dimension</dt><dd>{localModel.keyLength??"—"}</dd><dt>Value dimension</dt><dd>{localModel.valueLength??"—"}</dd><dt>GGUF file type</dt><dd>{localModel.fileType??"—"}</dd><dt>Параметры</dt><dd>{localModel.parameterCount??"—"}</dd></dl><small>Отсутствующие скалярные метаданные не вычисляются по имени файла.</small></details>:null;
 const chatWorkspace=<ChatWorkspace main={<>
     <Panel id="chat-model" title="Языковая панель" action={<button onClick={()=>setModelSettingsOpen(v=>!v)} aria-expanded={modelSettingsOpen||!localModel}>{modelSettingsOpen?"Свернуть":"Настроить модель"}</button>}>
       {modelMutationMessage&&<p role="alert" className="chat-error" data-testid="model-mutation-warning">{modelMutationMessage}</p>}
       <div className="model-strip">
         <div style={{flex:"2 1 240px",minWidth:0,overflowWrap:"anywhere"}}><small className="muted">Языковая модель</small><div>{localModel?.name??"Выберите GGUF"}</div>{localModel&&<small className="muted" style={{display:"block",maxWidth:"100%",overflowWrap:"anywhere"}}>SHA-256: <code className="model-sha256" data-testid="registered-model-sha256">{localModel.sha256}</code></small>}{localModel&&<div className="model-summary"><span>{gib(localModel.sizeBytes)} · {localModel.architecture??"Архитектура неизвестна"} · {inferenceSettings.backend==="auto"?"Auto":inferenceSettings.backend==="vulkan"?"Vulkan":"CPU"}</span><small>{generating||liveTerminal?runtimeStage:"Готова к загрузке"}</small></div>}</div>
         <div className="vision-strip"><small className="muted">Модуль зрения</small><div>{localModel?.visionCandidates?.length?localModel.visionCandidates.join(", "):"Не обнаружен"}</div><small className="muted">{localModel?.visionCandidates?.length?"Подобран по имени и GGUF-архитектуре. Генерация с изображениями пока недоступна.":"Обработка изображений пока недоступна."}</small></div>
       </div>
      {(modelSettingsOpen||!localModel)&&modelSetup}
      {modelSettingsOpen&&localModel&&<details><summary>Метаданные GGUF</summary><dl><dt>Контекст</dt><dd>{localModel.contextLength??"—"}</dd><dt>Слои</dt><dd>{localModel.layers??"—"}</dd><dt>Размерность</dt><dd>{localModel.embeddingLength??"—"}</dd><dt>Attention heads</dt><dd>{localModel.attentionHeads??"—"}</dd><dt>KV heads</dt><dd>{localModel.kvHeads??"—"}</dd><dt>Key dimension</dt><dd>{localModel.keyLength??"—"}</dd><dt>Value dimension</dt><dd>{localModel.valueLength??"—"}</dd><dt>GGUF file type</dt><dd>{localModel.fileType??"—"}</dd><dt>Параметры</dt><dd>{localModel.parameterCount??"—"}</dd></dl><small>Отсутствующие скалярные метаданные не вычисляются по имени файла.</small></details>}
     </Panel>
     <Panel id="chat-thread" title="Диалог" action={<span className="chip">{sessionId?"Локальная сессия":"Новый разговор"}</span>}>
       {chatSessionControls}
       <div ref={threadRef} className="chat-thread" role="log" aria-label="Сообщения диалога" onScroll={event=>{const el=event.currentTarget;followThread.current=el.scrollHeight-el.scrollTop-el.clientHeight<64;}}>
         {pageBusy&&!dialoguePage&&<p role="status" className="muted" data-testid="chat-history-loading">Загрузка сохранённых сообщений…</p>}
         {persistedEntries.map(renderTurn)}
         {dialoguePage?.nextCursor&&<button disabled={pageBusy||generating} onClick={()=>void loadDialoguePage(dialoguePage.nextCursor)}>{pageBusy?"Загрузка сообщений…":"Следующие сообщения"}</button>}
         {recentEntries.map(renderTurn)}
         {livePrompt&&!threadEntries.some(entry=>entry.generationId===liveGenerationId)&&<div className="chat-turn"><article className="chat-message user"><small><Icon name="user" size={13}/>{livePrompt.startsWith(continuationPrefix)?"Продолжение ответа":"Вы"}</small><p>{livePrompt.startsWith(continuationPrefix)?"Продолжить":livePrompt}</p></article><article className="chat-message assistant"><small><Icon name="bot" size={13}/>{generating?(stopBusy?"Остановка…":"Генерация ответа…"):"Модель · "+(liveCompletion.label??turnStateLabel[liveTerminal??""]??"Завершено")}</small><Reply raw={continuationProjection(livePrompt,liveText,generating)} streaming={generating} state={liveTerminal} finishReason={metricFields(nativeMetrics).finish_reason}/></article></div>}
         {threadEntries.length===0&&!livePrompt&&!pageBusy&&<div className="chat-welcome" data-testid="chat-history-empty"><h3>{sessionId?dialoguePage?"Сохранённых сообщений пока нет":"История не загружена":localModel?"Начните разговор":"Выберите локальную GGUF"}</h3><p>{sessionId?dialoguePage?"Новые ответы появятся здесь. История хранится только на этом компьютере.":"Нажмите «Обновить диалог», чтобы прочитать локальную историю.":"История хранится на этом компьютере."}</p>{sessionId&&!dialoguePage&&<button disabled={pageBusy} onClick={()=>void loadDialoguePage()}>Загрузить сообщения</button>}</div>}
       </div>
       {generationError&&<p role="alert" className="chat-error">{generationError}</p>}
       {historyError&&<div className="chat-error" role="status"><span>{historyError}</span><button disabled={pageBusy||!sessionId} onClick={()=>void loadDialoguePage()}>Повторить загрузку</button></div>}
       {copyFeedback&&<p role={copyFeedback.kind==="error"?"alert":"status"} className={copyFeedback.kind==="error"?"chat-error":"muted"} data-testid="copy-feedback">{copyFeedback.text}</p>}
       {!!(copyText.answer||copyText.reasoning)&&!generating&&!savedLive&&<button onClick={()=>void copyReply(copyText)}>{copyText.answer.trim()?"Скопировать ответ":"Скопировать размышления"}</button>}
       {!generating&&livePrompt&&(liveCompletion.notice||liveTerminal==="cancelled")&&copyText.answer.trim()&&<button disabled={!canContinue} onClick={()=>continueAnswer(livePrompt,copyText.answer)}>Продолжить ответ</button>}
       {!generating&&livePrompt&&liveCompletion.notice&&!copyText.answer.trim()&&<button onClick={()=>{setPromptText(continuationQuestion(livePrompt));setInferenceSettings(old=>({...old,responseMode:"fast"}));}}>Подготовить быстрый повтор</button>}
       {composer}
     </Panel>
 </>} resources={<>
     <Panel id="chat-telemetry" title="Телеметрия" action={<span className="chip">Industrial Glass</span>}><TelemetryPanel snapshot={performanceSnapshot} hardware={hardware}/></Panel>
     <Panel id="chat-metrics" title="Performance Inspector" action={<button onClick={()=>setTelemetryOpen(v=>!v)} aria-expanded={telemetryOpen}>{telemetryOpen?"Скрыть":"Показать"}</button>}>
       {telemetryOpen&&<><PerformanceInspector snapshot={performanceSnapshot} model={localModel} hardware={hardware} settings={inferenceSettings}/><dl><dt>Устройство</dt><dd>{metricsFields.device||"—"}</dd><dt>GPU-слои (попытка)</dt><dd>{metricsFields.gpu_layers_requested??"—"}</dd><dt>GPU-слои (отчёт загрузчика)</dt><dd>{metricsFields.gpu_layers_reported?.trim()&&metricsFields.gpu_layers_reported_total?.trim()?metricsFields.gpu_layers_reported+" / "+metricsFields.gpu_layers_reported_total:"Не подтверждено"}</dd><dt>Буфер модели GPU / RAM</dt><dd>{metricsFields.gpu_model_buffer_mib?.trim()?metricsFields.gpu_model_buffer_mib+" МиБ":"—"} / {metricsFields.host_model_buffer_mib?.trim()?metricsFields.host_model_buffer_mib+" МиБ":"—"}</dd><dt>Слоёв в модели</dt><dd>{metricsFields.model_layers??"—"}</dd><dt>Лимит ответа</dt><dd>{metricsFields.output_token_limit??"—"}</dd><dt>Режим ответа</dt><dd>{metricsFields.response_policy==="fast_qwen"?"Быстрый — шаблон Qwen":metricsFields.response_policy==="fast_unsupported"?"Не поддерживается":metricsFields.response_policy==="model_default"?"По умолчанию":"—"}</dd><dt>История (пар)</dt><dd>{metricsFields.history_turns_used??"—"}</dd><dt>Загрузка GGUF</dt><dd>{metricsFields.warm_model==="1"?"Повторно используется":metricsFields.model_load_ms?metricsFields.model_load_ms+" мс":"—"}</dd></dl><small>VRAM — последний замер занятой памяти всего устройства, не отдельного процесса. После завершения или Stop показан последний замер, а не текущая загрузка. Отчёт загрузчика показывает число слоёв по llama.cpp (может включать выходной слой), не фактическую загрузку GPU. Неизвестные данные не заменяются запросом.</small></>}
     </Panel>
     <Panel id="chat-hardware" title="Ресурсы" action={refreshAction}><HardwareDetails hardware={hardware}/></Panel>
     <Panel id="chat-plugins" title="Плагины Visual"><div className="plugin-row"><strong>drmRender</strong><small>{active.render.profile}</small></div><div className="plugin-row"><strong>drmEvolutionEngine</strong><small>Лаборатория</small></div><button onClick={()=>openSettings("performance")}>Performance Inspector</button></Panel>
 </>}/>;
 const futureNav=(id:string,label:string,icon:NavGroup["items"][number]["icon"]):NavGroup["items"][number]=>({id,label,compatName:label,icon,future:true,disabled:true});
 const navGroups:NavGroup[]=[
  {id:"system",label:"Система",items:[
   {id:"chat",label:"Чат",compatName:"▣ Чат",icon:"chat",current:page==="chat",run:()=>setPage("chat")},
   {id:"overview",label:"Обзор",compatName:"◈ Обзор",icon:"overview",current:page==="overview",run:()=>setPage("overview")},
   {id:"obs",label:"Наблюдаемость",compatName:"◔ Наблюдаемость",icon:"obs",current:page==="obs",run:()=>setPage("obs")},
   {id:"console",label:"Консоль",compatName:"Консоль",icon:"console",run:()=>setConsoleOpen(v=>!v)},
   futureNav("agents","Агенты","agents"),futureNav("providers","Провайдеры","providers"),{id:"models",label:"Модели",compatName:"Модели",icon:"models",current:page==="models",run:()=>setPage("models")},futureNav("files","Файлы","files"),
  ]},
  {id:"tools",label:"Инструменты",items:[
   futureNav("patches","Патчи","patches"),futureNav("code","Код","code"),futureNav("tasks","Задачи","tasks"),futureNav("plugins","Плагины","plugins"),
   futureNav("skills","Навыки","skills"),futureNav("repositories","Репозитории","repositories"),futureNav("markdown","Markdown","markdown"),futureNav("roadmap","Roadmap","roadmap"),
  ]},
  {id:"domains",label:"Домены",items:[
   {id:"voice",label:"Голос",compatName:"Голос",icon:"voice",current:page==="voice",run:()=>setPage("voice")},futureNav("mcp","MCP","mcp"),futureNav("screen","Экран","screen"),futureNav("auto","Авто","auto"),
   futureNav("router","Роутер","router"),futureNav("routing","Маршрутизация","routing"),futureNav("vibe","Vibe","vibe"),futureNav("sandbox","Sandbox","sandbox"),
  ]},
  {id:"control",label:"Управление",items:[
   {id:"resources",label:"Ресурсы",compatName:"▤ Ресурсы",icon:"resources",run:()=>{setPage("overview");void refresh()},disabled:status?.state!=="ready"||busy},
   {id:"performance",label:"Производительность",compatName:"◫ Производительность",icon:"gauge",run:()=>openSettings("performance")},
   {id:"layout",label:"Компоновка",compatName:"⊞ Компоновка",icon:"layout",run:()=>openSettings("layout")},
   {id:"audit",label:"Аудит",compatName:"✓ Аудит",icon:"audit",run:()=>openSettings("accessibility")},
   {id:"skin",label:"SkinStudio",compatName:"SkinStudio",icon:"palette",run:()=>openSettings("appearance")},
   {id:"diagnostics",label:"Диагностика",compatName:"Диагностика",icon:"diagnostics",run:()=>{openSettings("accessibility");inspect(effective,true)}},
   {id:"settings",label:"Настройки",compatName:"⚙ Настройки",icon:"settings",current:page==="settings",run:()=>openSettings()},
   {id:"update",label:"Обновление",compatName:"Обновление",icon:"update",run:()=>void updatePortable(),disabled:updateBusy||generating},
  ]},
 ];
 const visibleGroups=navGroups.map(g=>({...g,items:g.items.filter(i=>!hiddenRail.includes(i.id))})).filter(g=>g.items.length>0);
 const railItems=navGroups.flatMap(g=>g.items.map(i=>({group:g.label,id:i.id,label:i.label})));
 const modelsPage=<div className="panel-grid"><div className="panel-slot" style={{gridColumn:"1 / -1"} as CSSProperties}><Panel id="models-page" title="Модели и инференс" action={<span className="chip">{localModel?localModel.name:"GGUF не выбрана"}</span>}>{modelSetup}{modelMetadata}</Panel></div></div>;
 const panels:Record<PanelId,ReactNode>={
 console:<Panel id="console" title={names.console} action={<span className="chip">{localModel?inferenceSettings.backend==="cpu"?"CPU":inferenceSettings.backend==="vulkan"?"Vulkan (запрошен)":"Авто: GPU/CPU":"Выбор GGUF"}</span>}>{modelSetup}{sessionControls}{historyDetails}{composer}</Panel>,
 hardware:<Panel id="hardware" title={effective.workspace.mergeResources?"Ресурсы и система":names.hardware} action={refreshAction}><HardwareDetails hardware={hardware}/>{effective.workspace.mergeResources&&!effective.workspace.hidden.includes("status")&&<><hr/>{systemDetails}</>}</Panel>,
 status:<Panel id="system" title={names.status}>{systemDetails}</Panel>,
 plugins:<Panel id="plugins" title={names.plugins}><div className="plugin-row"><div><strong>drmRender</strong><small>Профиль Visual: {active.render.profile}</small></div><span className="chip">DOM / SVG</span></div><div className="plugin-row"><div><strong>drmEvolutionEngine</strong><small>Изолированное сравнение конфигураций</small></div><span className="chip">Лаборатория</span></div><button onClick={()=>openSettings("performance")}>Performance Inspector</button><RenderMonitor ram={ram} sample={hardware} mode={active.render.profile}/><p className="muted">drmRender: реальные поверхности в этой панели. drmEvolutionEngine: только лабораторный адаптер; live host не подключён.</p></Panel>};
 return <div ref={shell} className={"visual-shell density-"+skin.density+(skin.motion?" motion":"")+(effective.render.profile==="economy"?" economy":"")+" effects-"+effective.render.profile} style={style}>
  <header className="topbar" data-tauri-drag-region><div className="brand" data-tauri-drag-region><div className="logo" aria-hidden="true" data-tauri-drag-region>drm</div><div data-tauri-drag-region><h1 data-tauri-drag-region>drmLLMstudio</h1></div></div><span className="branch-label" data-tauri-drag-region>{installedBuildLabel(status?.releaseTag,status?.appVersion)} · Portable</span><button type="button" onClick={()=>void togglePreviews()} aria-expanded={previewsOpen} disabled={previewsBusy} title="Список опубликованных Preview-релизов">{previewsBusy?"Превью…":"Превью"}</button><button type="button" onClick={()=>void updatePortable()} disabled={updateBusy||generating} className="update-action" title="Проверить только Stable, установить и перезапустить приложение">{updateBusy?"Обновление…":availableUpdate?"Обновить до "+updateLabel(availableUpdate):"Обновить"}</button><button className="search" onClick={()=>{setQuery("");setPaletteOpen(true)}}>⌕ Поиск команд <kbd>Ctrl+K</kbd></button><button onClick={()=>setDrawer(v=>!v)} aria-expanded={drawer}>Уведомления <span className="count">{policyEvents.filter(e=>e.level!=="info").length}</span></button><button onClick={()=>openSettings()}>Настройки</button><span className="window-controls"><button type="button" className="win-btn" title="Свернуть" aria-label="Свернуть окно" onClick={()=>void runWindowControl(minimizeWindow)}>–</button><button type="button" className="win-btn" title="Развернуть" aria-label="Развернуть окно" onClick={()=>void runWindowControl(toggleMaximizeWindow)}>□</button><button type="button" className="win-btn win-close" title="Закрыть" aria-label="Закрыть окно" onClick={()=>void runWindowControl(closeWindow)}>×</button></span></header>{previewsOpen&&<section className="preview-panel" aria-label="Preview-обновления"><div className="section-title"><h2>Preview-обновления</h2><button onClick={()=>setPreviewsOpen(false)} aria-label="Закрыть превью">×</button></div>{previews===null?<p className="muted">Загрузка…</p>:previews.length===0?<p className="muted">Опубликованных Preview нет.</p>:<ul>{previews.map(pv=><li key={pv.tag}><b>{pv.tag}</b>{pv.prerelease?<small> превью</small>:<small> стабильный</small>} <small>{pv.name} · {previewPublishedLabel(pv.publishedAt)}</small> <button type="button" disabled={updateBusy||generating} onClick={()=>void updatePortable(pv.tag)}>{status?.releaseTag===pv.tag?"Проверить":"Установить"}</button></li>)}</ul>}</section>}
  <div className={"workspace"+(railCollapsed?" rail-collapsed":"")}><NavRail groups={visibleGroups} collapsed={railCollapsed} onToggleCollapsed={()=>setRailCollapsed(v=>!v)}/>
  <main className={"content page-"+page}><div className="page-title"><div><h2>{page==="chat"?"Чат":page==="overview"?"Центр управления":page==="obs"?"Наблюдаемость":page==="voice"?"Голос":page==="models"?"Модели":"Настройки интерфейса"}</h2></div><div className="page-actions">{page!=="settings"?<><button onClick={()=>void refreshStatus()}>Статус</button></>:<><button onClick={()=>setPreview(v=>!v)} aria-pressed={preview}>{preview?"Закрыть preview":"Предпросмотр"}</button><button onClick={()=>apply()} className="primary" aria-disabled={applying}>Применить</button></>}</div></div>
  {page==="chat"?(<ChatEditGrid layout={layout} previewFor={layout.locked?undefined:dragPreview} selection={layout.locked?undefined:selection} editing={!layout.locked} onDown={layout.locked?undefined:onSlotPointerDown} main={chatWorkspace.props.main} resources={chatWorkspace.props.resources}/>):page==="overview"?<><div className={"panel-grid"+(layout.locked?"":" editing")} onPointerDown={onGridPointerDown} style={{gridTemplateColumns:`repeat(${layout.grid.cols},minmax(0,1fr))`,gridAutoRows:layout.locked?"minmax(96px,auto)":"96px"} as CSSProperties}>{drag&&<>{drag.guides.v.map((g,i)=><span key={"gv"+i} className="guide v" style={{left:`calc(${(g/layout.grid.cols*100).toFixed(3)}% - 0.5px)`}}/>)}{drag.guides.h.map((g,i)=><span key={"gh"+i} className="guide h" style={{top:`${g*96}px`}}/>)}</>}{marquee&&<span className="marquee" style={{left:Math.min(marquee.x0,marquee.x1),top:Math.min(marquee.y0,marquee.y1),width:Math.abs(marquee.x1-marquee.x0),height:Math.abs(marquee.y1-marquee.y0)}}/>}<div className={"metrics panel-slot"+(selection.includes("metrics" as PanelId)?" selected":"")+(drag&&drag.invalid&&drag.ids.includes("metrics" as PanelId)?" invalid":"")} data-block="metrics" onPointerDown={e=>onSlotPointerDown(e,"metrics" as PanelId,"move")} style={{gridColumn:`${((dragPreview("metrics" as PanelId)??layout.blocks["metrics" as PanelId])??{x:0,y:0,w:12,h:2}).x+1} / span ${((dragPreview("metrics" as PanelId)??layout.blocks["metrics" as PanelId])??{w:12}).w}`,gridRow:`${((dragPreview("metrics" as PanelId)??layout.blocks["metrics" as PanelId])??{y:0,h:2}).y+1} / span ${((dragPreview("metrics" as PanelId)??layout.blocks["metrics" as PanelId])??{h:2}).h}`} as CSSProperties}>{metricOrder(layout).map(name=><div key={name} className={"metric-cell"+(metricDrag&&metricDrag.name===name?" dragging":"")} onPointerDown={e=>onMetricPointerDown(e,name)}>{renderMetric(name)}</div>)}{!layout.locked&&<span className="drag-handle" aria-hidden="true" title="Тяните за ручку" onPointerDown={e=>{e.stopPropagation();onSlotPointerDown(e,"metrics" as PanelId,"move")}}>⠿</span>}{!layout.locked&&<span className="resize-handle" aria-hidden="true" onPointerDown={e=>{e.stopPropagation();onSlotPointerDown(e,"metrics" as PanelId,"resize")}}/>}</div>
  <CollapsibleSection id="dashboard-timers-content" className="timers-panel" title="Таймеры и обновления" testId="timers-panel" action={<button onClick={()=>openSettings("behavior")}>Настроить</button>}>
    <dl className="timers-list">
      <div><dt>Аппаратный паспорт</dt><dd>{active.behavior.autoRefresh?`авто, каждые ${active.behavior.interval} с`:`вручную (кнопка «Обновить»)`}</dd></div>
      <div><dt>Интервал опроса</dt><dd>{active.behavior.interval} с (10–300)</dd></div>
      <div><dt>Статус Core</dt><dd>{status?.state??"—"}</dd></div>
      <div><dt>События</dt><dd>{events.length} в журнале событий внизу окна</dd></div>
    </dl>
  </CollapsibleSection>
  <CollapsibleSection id="dashboard-skins-content" className="skins-panel" title="Скины" testId="skins-panel" action={<button onClick={()=>openSettings("appearance")}>Внешний вид</button>}>
    <div className="skin-gallery" data-testid="overview-skin-gallery"><SkinProfiles draft={active} metrics={previewMetrics} choose={id=>{try{apply(applySkinProfile(draft,id))}catch(e){setMessage(e instanceof Error?e.message:"Профиль не применён")}}}/></div>
  </CollapsibleSection>
  {effective.workspace.order.filter(id=>!effective.workspace.hidden.includes(id)&&!(effective.workspace.mergeResources&&id==="status"&&!effective.workspace.hidden.includes("hardware"))).map(id=>{const r=(dragPreview(id)??layout.blocks[id])??{x:0,y:0,w:6,h:6};return <div className={"panel-slot"+(selection.includes(id)?" selected":"")+(drag&&drag.invalid&&drag.ids.includes(id)?" invalid":"")} data-block={id} key={id} style={{gridColumn:`${r.x+1} / span ${r.w}`,gridRow:`${r.y+1} / span ${r.h}`,"--padding":resolveComponent(effective.component,effectiveOverrides,id).cardPadding+"px","--radius":resolveComponent(effective.component,effectiveOverrides,id).cardRadius+"px"} as CSSProperties} onPointerDown={e=>onSlotPointerDown(e,id,"move")}>{panels[id]}{!layout.locked&&<span className="drag-handle" aria-hidden="true" title="Тяните за ручку" onPointerDown={e=>{e.stopPropagation();onSlotPointerDown(e,id,"move")}}>⠿</span>}{!layout.locked&&<span className="resize-handle" aria-hidden="true" onPointerDown={e=>{e.stopPropagation();onSlotPointerDown(e,id,"resize")}}/>}</div>})}</div></>:page==="obs"?<ObsPanel/>:page==="voice"?<VoicePanel status={status} hardware={hardware} localModel={localModel} notify={notify}/>:page==="models"?modelsPage:<><details open={tab==="layout"}><summary>drmSkin Studio — редактор темы и раскладки (замок 🔒)</summary><p>Применение в редакторе переносит тему в черновик Desktop. Для применения к рабочему интерфейсу используйте верхнюю кнопку «Применить».</p><SkinStudio initial={draft} onApply={setDraft} metrics={previewMetrics}/></details><Settings applyProfile={id=>{try{apply(applySkinProfile(draft,id))}catch(e){setMessage(e instanceof Error?e.message:"Профиль не применён")}}} metrics={previewMetrics} overrides={draftOverrides} setOverrides={setDraftOverrides} activeOverrides={overrides} tab={tab} setTab={setTab} draft={draft} setDraft={setDraft} active={active} findings={findings} audit={()=>inspect(draft,preview)} message={message} setMessage={setMessage} restore={restore} canRestore={previous!==null} reset={reset} measuring={measuring} benchmark={benchmark} measure={()=>void measure()} saveFile={saveFile} railItems={railItems} hiddenRail={hiddenRail} onToggleRailItem={toggleRailItem} onResetRail={resetRailVisibility}/></>}
  {!layout.locked&&<div className="edit-bar"><span className="muted">Тяните карточку, Ctrl-клик — multi-select, стрелки — сдвиг; отпустите на другой карточке для обмена.</span><button type="button" onClick={undoEdit} disabled={undoStack.length===0} title="Назад (Ctrl+Z)">↶ Назад</button><button type="button" onClick={redoEdit} disabled={redoStack.length===0} title="Вперёд (Ctrl+Shift+Z)">↷ Вперёд</button><button type="button" onClick={resetEdit} title="Сбросить раскладку по умолчанию">Сброс</button><button type="button" onClick={autoArrangeSel} title="Автоупорядочить все блоки">Авто</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("left")} title="Выровнять по левому краю">⇤</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("centerX")} title="По центру по горизонтали">↔</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("right")} title="По правому краю">⇥</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("top")} title="По верхнему краю">⇈</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("centerY")} title="По центру по вертикали">↕</button><button type="button" className="al" disabled={selection.length<2} onClick={()=>alignSel("bottom")} title="По нижнему краю">⇊</button><button type="button" disabled={selection.length<3} onClick={()=>distSel("x")} title="Распределить по горизонтали">⇆</button><button type="button" disabled={selection.length<3} onClick={()=>distSel("y")} title="Распределить по вертикали">⇅</button><button type="button" onClick={cancelEdit}>Отмена</button><button type="button" className="primary" onClick={persist}>Закрепить</button></div>}
  <button type="button" className="layout-lock" aria-pressed={!layout.locked} title={layout.locked?"Редактировать блоки":"Заблокировать раскладку"} aria-label={layout.locked?"Редактировать блоки":"Заблокировать раскладку"} onClick={()=>layout.locked?enterEdit():persist()}>{layout.locked?"🔒":"🔓"}</button>
  </main>{drawer&&<aside className="notification-drawer" aria-label="Уведомления">
   <div className="section-title"><h2>Требует внимания</h2><button onClick={()=>setDrawer(false)} aria-label="Закрыть уведомления">×</button></div>
   <div className="notification-filter"><label>Уровень<select aria-label="Фильтр уведомлений" value={notificationFilter} onChange={event=>setNotificationFilter(event.target.value as "all"|Level)}><option value="all">Все</option><option value="info">INFO</option><option value="warning">WARNING</option><option value="error">ERROR</option></select></label><span className="chip">{visibleEvents.length}/{policyEvents.length}</span></div>
   <div aria-live="polite" data-testid="notification-events">{visibleEvents.length===0?<p className="muted">{policyEvents.length===0?"Нет событий по выбранной политике.":"Нет событий выбранного уровня."}</p>:visibleEvents.map(e=><article className={"event "+e.level} key={e.id} data-level={e.level}><small>{e.time} · {e.source} · {e.level}</small><p>{e.message}</p></article>)}</div>
  </aside>}</div>
  <div className="bottom-dock">
    <section className="watchdog" aria-label="Консоль событий">
      {consoleOpen&&<div id="desktop-event-log" className="event-log" role="log" aria-label="События приложения" aria-live="polite">{events.length===0?<p>Нет событий.</p>:events.map(e=><div key={e.id} className={e.level}><time>{e.time}</time> <b>{e.level.toUpperCase()}</b> [{e.source}] {e.message}</div>)}</div>}
      <button className="console-toggle" aria-expanded={consoleOpen} aria-controls={consoleOpen?"desktop-event-log":undefined} onClick={()=>setConsoleOpen(v=>!v)}>{consoleOpen?"▾":"▸"} Консоль / События <span className="muted">{events.length}</span></button>
    </section>
    <footer className="status-bar" aria-label="Строка состояния приложения">
      <span className="status-version">drmLLMstudio · {installedBuildLabel(status?.releaseTag,status?.appVersion)}</span>
      <span title="Состояние локального ядра"><i className="status-dot" data-ready={status?.state==="ready"}/>Core: {status?.state??"unavailable"}</span>
      <span title="Этап текущей или последней генерации">{runtimeStage}</span>
      <span title="Backend из последнего нативного замера, не выбранный режим Auto">Backend: <strong>{footerBackend}</strong></span>
      <span title="TTFT native worker; не end-to-end latency">TTFT: <strong>{footerTtft}</strong> мс</span>
      <span title="Токены в секунду декодирования; после завершения — итоговый замер"><strong>{footerRate}</strong> т/с</span>
      <span title="Число сгенерированных токенов в последнем замере">Токены: {footerTokens}{metricsFields.output_token_limit?"/"+metricsFields.output_token_limit:""}</span>
      <span title="Последний замер занятой VRAM всего устройства, не отдельного процесса">VRAM: {footerVram}</span>
      <span title="Последний аппаратный снимок занятой и общей системной RAM">RAM: {footerRam}</span>
      <span title="Настроенный размер контекста и лимит ответа">Контекст: {inferenceSettings.context}</span><span title="Последнее измерение устройства">{metricsFields.device||"Устройство: —"}</span>
      <span role="status" aria-live="polite" className="status-update">{updateMessage??status?.updateResult??(availableUpdate?"Доступно: "+updateLabel(availableUpdate):"Stable · проверка при запуске и по кнопке")}</span>
    </footer>
  </div>
  <dialog ref={paletteDialog} onClose={e=>{if(!e.currentTarget.open)setPaletteOpen(false)}} onCancel={()=>setPaletteOpen(false)}><div className="section-title"><h2>Палитра команд</h2><button onClick={()=>setPaletteOpen(false)} aria-label="Закрыть палитру">×</button></div><input autoFocus aria-label="Поиск команды" placeholder="Поиск локальной команды" value={query} onChange={e=>setQuery(e.target.value)}/><div className="command-list">{commandCategories.map(category=>{const group=filteredCommands.filter(command=>command.category===category);return group.length===0?null:<section className="command-group" role="group" aria-label={category} data-command-category={category} key={category}><h3>{category}</h3><div>{group.map(command=><button key={command.name} disabled={command.disabled} onClick={()=>{setPaletteOpen(false);command.run()}}>{command.name}</button>)}</div></section>})}</div>{filteredCommands.length===0&&<p role="status" className="muted">Команды не найдены.</p>}<p className="muted">Локальные команды и обновление Portable по нажатию.</p></dialog>
 </div>;
}
