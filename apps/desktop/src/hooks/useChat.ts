import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { presentReply, replyCompletion, metricFields, mergeMetricReport, measuredVram, mergeDialoguePage, continuationProjection, continuationQuestion, continuationPrefix, sessionErrorMessage } from "../chatPresentation";
import type { DisconnectStream, LocalDelta, LocalTerminal, NativeMetrics } from "../localStream";
import type { CancelGenerationParams, HistoryEntry, HistoryPage, HistoryRecord, StatusResult, HardwarePassport, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import { fresh, validateConfig, geometryAudit, filterEvents, percentile, evaluateCandidate } from "../../../../packages/visual/runtime.mjs";
import type { Config, Finding, Level, PanelId } from "../../../../packages/visual/runtime.mjs";
import { skinVariables } from "../../../../packages/visual/skin-view.mjs";
import { Settings } from "../visual/Settings";
import { RenderMonitor } from "../visual/RenderMonitor";
import { emptyOverrides, resolveComponent, safeSnapshot, validateOverrides } from "../../../../packages/visual/foundation.mjs";
import type { Overrides } from "../../../../packages/visual/foundation.mjs";
import { runRules } from "../../../../packages/visual/rules.mjs";
import { createRenderScheduler } from "../../../../packages/visual/plugins/drmrender/index.mjs";
import { readLocalPreference, saveLocalPreference } from "../platform/preferences";
import { devBoolean, devEnabled, devInference, devPage, devString, devScroll, readDevSnapshot, writeDevSnapshot, type StudioPage as Page } from "../platform/devState";
import { updateLabel, previewPublishedLabel, installedBuildLabel, type UpdateResult, type PreviewRelease } from "../platform/updates";
import { inferencePlan, isModelMutationError, isModelPath, type LocalModel, type ModelCandidate, type InferenceSettings } from "../models/plan";
import { readCatalogCache, writeCatalogCache } from "../models/catalogCache";
import { continuationPrompt } from "../chat/continuation";
import { Reply } from "../chat/Reply";
import { Panel, Metric } from "../visual/metrics";
import { HardwareDetails, gib, usage } from "../visual/hardware";
import { useSessions } from "./useSessions";
import type { ChatServices } from "../services";
type Event = { id: number; time: string; level: Level; source: string; message: string };
type HistoryItem = HistoryEntry;
type SavedDialogue = HistoryRecord;
type DialoguePage = HistoryPage;
type ActiveGeneration = CancelGenerationParams;
type CatalogNotice = { kind: "ready" | "cache" | "offline" | "error"; text: string };
const MODEL_MUTATION_DETAIL = "GGUF изменился после регистрации; старый SHA-256 сброшен. Нажмите «Перерегистрировать GGUF», чтобы проверить файл заново.";
const names: Record<PanelId,string> = {console:"Рабочая консоль",hardware:"Ресурсы и оборудование",status:"Система и безопасность",plugins:"Плагины Visual"};
const turnStateLabel:Record<string,string>={completed:"Завершено",cancelled:"Остановлено",failed:"Ошибка",interrupted:"Прервано",finished:"Завершено",streaming:"Генерация",created:"Подготовка",stopping:"Остановка"};
function restoredConfig(value:unknown,fallback:Config):Config{
 if(!devEnabled()||!value)return fallback;
 try{return validateConfig(value)}catch{return fallback}
}
function restoredOverrides(value:unknown,fallback:Overrides):Overrides{
 if(!devEnabled()||!value)return fallback;
 try{return validateOverrides(value)}catch{return fallback}
}
export function useChat(services: ChatServices){
 const { core: coreAdapter, isNativeHost, createSession: createNativeSession,
   selectLocalModel, listLocalModels, configureLocalInference, generateLocal,
   cancelGeneration, readPerformance, checkPortableUpdate, listPreviewReleases,
   updatePortable: invokePortableUpdate, onUpdateProgress, saveTextFile, connectLocalStream } = services;
 const snapshot=readDevSnapshot();
 const [page,setPage]=useState<Page>(()=>devPage(snapshot.page)),[tab,setTab]=useState(()=>devString(snapshot.tab,"appearance")),[active,setActive]=useState<Config>(()=>restoredConfig(snapshot.active,fresh())),[draft,setDraft]=useState<Config>(()=>restoredConfig(snapshot.draft,fresh())),[previous,setPrevious]=useState<Config|null>(null);
 const [overrides,setOverrides]=useState<Overrides>(()=>restoredOverrides(snapshot.overrides,emptyOverrides())),[draftOverrides,setDraftOverrides]=useState<Overrides>(()=>restoredOverrides(snapshot.draftOverrides,emptyOverrides())),[previousOverrides,setPreviousOverrides]=useState<Overrides>(emptyOverrides);
 const [preview,setPreview]=useState(false),[applying,setApplying]=useState(false),[findings,setFindings]=useState<Finding[]>([]),[message,setMessage]=useState("Настройки действуют в текущем сеансе.");
 const [status,setStatus]=useState<StatusResult|null>(null),[hardware,setHardware]=useState<HardwarePassport|null>(null),[busy,setBusy]=useState(false),[events,setEvents]=useState<Event[]>([]);
 const [drawer,setDrawer]=useState(()=>devBoolean(snapshot.drawer,false)),[consoleOpen,setConsoleOpen]=useState(()=>devBoolean(snapshot.consoleOpen,false)),[paletteOpen,setPaletteOpen]=useState(false),[query,setQuery]=useState("");
 const [measuring,setMeasuring]=useState(false),[benchmark,setBenchmark]=useState<{direct:number|null;batched:number|null;gain:number;wins:number;accepted:boolean}|null>(null);
 // Stop is enabled only for the identity admitted by the native host.
 const [activeGeneration,setActiveGeneration]=useState<ActiveGeneration|null>(null),[stopBusy,setStopBusy]=useState(false);
 const [modelPath,setModelPath]=useState(()=>readLocalPreference("lastModel","")),[selectedModelPath,setSelectedModelPath]=useState(""),[localModel,setLocalModel]=useState<LocalModel|null>(null),[modelBusy,setModelBusy]=useState(false);
 const [modelDirectory,setModelDirectory]=useState(()=>readLocalPreference("modelDirectory","E:\\_AI\\_LLM\\")),[modelCandidates,setModelCandidates]=useState<ModelCandidate[]>([]),[modelScanBusy,setModelScanBusy]=useState(false);
 const [catalogNotice,setCatalogNotice]=useState<CatalogNotice|null>(null);
 const [modelMutationMessage,setModelMutationMessage]=useState<string|null>(null);
 const catalogRequest=useRef(0);
 const [promptText,setPromptText]=useState(()=>devString(snapshot.promptText,"")),[liveText,setLiveText]=useState(""),[generating,setGenerating]=useState(false);
 const [nativeMetrics,setNativeMetrics]=useState<string|null>(null);
 const [performanceSnapshot,setPerformanceSnapshot]=useState<PerformanceSnapshot|null>(null);
 const performanceRequest=useRef(false);
 const [liveTerminal,setLiveTerminal]=useState<string|null>(null);
 const [updateBusy,setUpdateBusy]=useState(false),[updateMessage,setUpdateMessage]=useState<string|null>(null);
 const updateBusyRef=useRef(false);
 const [availableUpdate,setAvailableUpdate]=useState<UpdateResult|null>(null);
 const [previews,setPreviews]=useState<PreviewRelease[]|null>(null);
 const [previewsOpen,setPreviewsOpen]=useState(false);
 const [previewsBusy,setPreviewsBusy]=useState(false);
 useEffect(()=>{
   let alive=true, checking=false;
   const check=async()=>{
     if(checking||updateBusyRef.current)return;
     checking=true;
     try{
       const result=await checkPortableUpdate();
       if(alive&&result.status==="disabled")setUpdateMessage(result.message);
       if(alive)setAvailableUpdate(result.status==="available"?result:null);
     }catch{/* Offline checks must not interrupt chat. */}
     finally{checking=false;}
   };
   void check();
   return()=>{alive=false;};
 },[]);
 const [generationError,setGenerationError]=useState<string|null>(null);
 const [modelSettingsOpen,setModelSettingsOpen]=useState(()=>devBoolean(snapshot.modelSettingsOpen,true));
 const [livePrompt,setLivePrompt]=useState("");
 const [liveGenerationId,setLiveGenerationId]=useState("");
 const [telemetryOpen,setTelemetryOpen]=useState(()=>devBoolean(snapshot.telemetryOpen,false));
 const defaultInference: InferenceSettings={backend:"auto",context:8192,maxNewTokens:2048,threads:8,gpuLayers:1024,responseMode:"fast"};
 const [inferenceSettings,setInferenceSettings]=useState<InferenceSettings>(()=>devEnabled()?devInference(snapshot.inferenceSettings,defaultInference):defaultInference);
 useEffect(()=>{if(devEnabled())writeDevSnapshot({active,draft,overrides,draftOverrides})},[active,draft,overrides,draftOverrides]);
 useEffect(()=>{if(devEnabled())writeDevSnapshot({page,tab,promptText,drawer,consoleOpen,modelSettingsOpen,telemetryOpen,inferenceSettings})},[page,tab,promptText,drawer,consoleOpen,modelSettingsOpen,telemetryOpen,inferenceSettings]);
 useEffect(()=>{
   if(!devEnabled())return;
   const flush=()=>{
     const scroll=threadRef.current?.scrollTop;
     writeDevSnapshot({page,tab,promptText,drawer,consoleOpen,modelSettingsOpen,telemetryOpen,active,draft,overrides,draftOverrides,inferenceSettings,...(typeof scroll==="number"?{threadScroll:scroll}:{})});
   };
   window.addEventListener("drm-dev-flush",flush);
   return()=>window.removeEventListener("drm-dev-flush",flush);
 },[page,tab,promptText,drawer,consoleOpen,modelSettingsOpen,telemetryOpen,active,draft,overrides,draftOverrides,inferenceSettings]);
 const threadRef=useRef<HTMLDivElement>(null);
 const followThread=useRef(true);
 const lastDeltaSeq=useRef<bigint>(0n);
const pendingDeltaRef=useRef<Map<bigint,string>>(new Map());
 const activeLocalRef=useRef<ActiveGeneration|null>(null);
 const startingLocalRef=useRef(false);
 const generationStartingRef=useRef(false);
 const streamReadyRef=useRef(false);
 const streamConnectRef=useRef<null|(()=>Promise<boolean>)>(null);
 const [streamWaiting,setStreamWaiting]=useState(false);
 const pendingLocalRef=useRef<Array<{kind:"delta";payload:LocalDelta}|{kind:"metrics";payload:NativeMetrics}|{kind:"terminal";payload:LocalTerminal}>>([]);
 const shell=useRef<HTMLDivElement>(null),seq=useRef(0),inflight=useRef(false),mounted=useRef(true),paletteDialog=useRef<HTMLDialogElement>(null);
 const effective=preview?draft:active;
 const effectiveOverrides=preview?draftOverrides:overrides;
 const notify=useCallback((level:Level,source:string,message:string)=>{if(!mounted.current)return;const item={id:++seq.current,time:new Date().toLocaleTimeString("ru-RU"),level,source,message};setEvents(old=>[item,...old].slice(0,200))},[]);
 useEffect(()=>{saveLocalPreference("modelDirectory",modelDirectory);setCatalogNotice(null)},[modelDirectory]);
 useEffect(()=>{if(selectedModelPath)saveLocalPreference("lastModel",selectedModelPath)},[selectedModelPath]);
 // Restore only the user's previously chosen path. Browsers without native
 // Tauri IPC do not try to connect or show synthetic successful model loads.
 useEffect(()=>{
   if(!isNativeHost())return;
   let open=true;
   const previous=readLocalPreference("lastModel","");
   if(previous&&isModelPath(previous)){
     void selectLocalModel(previous).then(info=>{
       if(!open||!mounted.current)return;
       setModelPath(previous);setSelectedModelPath(previous);setLocalModel(info);setModelSettingsOpen(false);
       notify("info","GGUF","Восстановлен выбранный файл "+info.name+"; SHA-256 зарегистрирован. Загрузка при генерации.");
     }).catch(error=>{
       if(!open||!mounted.current)return;
       setLocalModel(null);setSelectedModelPath("");
       notify("warning","GGUF","Предыдущий файл модели недоступен: "+String(error));
     });
   }
   const request=++catalogRequest.current;
   const cached=readCatalogCache("",readLocalPreference);
   if(cached){
     setModelCandidates(cached.candidates);
     setCatalogNotice({kind:"cache",text:`Локальный кэш известных каталогов от ${new Date(cached.savedAtUnixMs).toLocaleString("ru-RU")} · моделей: ${cached.candidates.length}. Данные могут быть устаревшими.`});
   }
   void listLocalModels("").then(found=>{
     if(open&&mounted.current&&catalogRequest.current===request){
       setModelCandidates(found);
       writeCatalogCache("",found,saveLocalPreference);
       setCatalogNotice({kind:"ready",text:`Локальные каталоги доступны · моделей: ${found.length} · только чтение, без network`});
     }
   }).catch(error=>{
     if(!open||!mounted.current||catalogRequest.current!==request)return;
     const latest=readCatalogCache("",readLocalPreference);
     if(latest){
       setModelCandidates(latest.candidates);
       setCatalogNotice({kind:"offline",text:`Offline: известные каталоги недоступны (${sessionErrorMessage(error)}). Показан локальный кэш от ${new Date(latest.savedAtUnixMs).toLocaleString("ru-RU")} · моделей: ${latest.candidates.length}.`});
     }else setCatalogNotice({kind:"offline",text:`Offline: известные каталоги недоступны (${sessionErrorMessage(error)}). Локального кэша нет; повторите чтение позже.`});
   });
   return ()=>{open=false;catalogRequest.current++};
 },[notify]);
 const refreshStatus=useCallback(async()=>{try{const result=await coreAdapter.readStatus();if(mounted.current){setStatus(result);notify("info","Core","Состояние ядра: "+result.state)}}catch{notify("error","Core","Не удалось получить состояние ядра")}},[notify]);
 const refreshPerformance=useCallback(async()=>{
   if(performanceRequest.current||!isNativeHost())return;
   performanceRequest.current=true;
   try{const result=await readPerformance();if(mounted.current)setPerformanceSnapshot(result);}
   catch{}
   finally{performanceRequest.current=false;}
 },[isNativeHost,readPerformance]);
 const {sessionId,setSessionId,sessions,setSessions,sessionsBusy,history,setHistory,historyBusy,nextHistory,setNextHistory,selectedSessionRef,historyRequest,sessionRequest,dialoguePage,setDialoguePage,historyError,setHistoryError,recentTurns,setRecentTurns,pageBusy,setPageBusy,dialogue,setDialogue,createSession,refreshSessions,openDialogue,loadDialoguePage,selectSession,loadHistory}=useSessions({adapter:coreAdapter,services,notify,mounted,generationStartingRef,activeLocalRef,followThread,threadRef,setGenerationError,setLivePrompt,setLiveText,setLiveGenerationId,setLiveTerminal,setNativeMetrics,liveText,livePrompt,liveGenerationId,liveTerminal,page,generating});
 useEffect(()=>{mounted.current=true;void refreshStatus();return()=>{mounted.current=false;sessionRequest.current++;historyRequest.current++}},[refreshStatus]);
 const devScrollRestore=useRef<number|null>(devEnabled()?devScroll(snapshot.threadScroll):null);
 useEffect(()=>{
   if(!devEnabled())return;
   const pending=devScrollRestore.current;
   if(pending===null)return;
   const element=threadRef.current;
   if(!element||!dialoguePage)return;
   element.scrollTop=pending;
   followThread.current=element.scrollHeight-element.scrollTop-element.clientHeight<64;
   devScrollRestore.current=null;
 },[dialoguePage]);
 async function scanLocalModels(known=false){
   if(modelScanBusy||generating||(!known&&!modelDirectory.trim()))return;
   const scope=known?"":modelDirectory.trim();
   const request=++catalogRequest.current;
   setModelScanBusy(true);
   try{
     const found=await listLocalModels(scope);
     if(mounted.current&&catalogRequest.current===request){
       setModelCandidates(found);
       writeCatalogCache(scope,found,saveLocalPreference);
       setCatalogNotice({kind:"ready",text:`${known?"Известные локальные каталоги":"Каталог"} доступен · моделей: ${found.length} · только чтение, без network`});
       setGenerationError(found.length?null:known?"В доступных каталогах Ollama/HF/LM Studio файлы GGUF не найдены.":"В выбранном каталоге файлы GGUF не найдены.");
       notify("info","GGUF",(known?"В доступных известных каталогах найдено моделей: ":"Найдено моделей: ")+found.length);
     }
   }catch(error){
     if(mounted.current&&catalogRequest.current===request){
       const cached=readCatalogCache(scope,readLocalPreference);
       const detail=sessionErrorMessage(error);
       if(cached){
         setModelCandidates(cached.candidates);
         setCatalogNotice({kind:"offline",text:`Offline: каталог недоступен (${detail}). Показан локальный кэш от ${new Date(cached.savedAtUnixMs).toLocaleString("ru-RU")} · моделей: ${cached.candidates.length}. Данные могут быть устаревшими.`});
       }else{
         setModelCandidates([]);
         setCatalogNotice({kind:"error",text:`Каталог недоступен: ${detail}. Локального кэша для этого каталога нет.`});
       }
       setGenerationError((known?"Не удалось прочитать известные каталоги моделей: ":"Не удалось прочитать каталог моделей: ")+detail+(cached?"; показан локальный кэш.":""));
     }
   }finally{if(mounted.current&&catalogRequest.current===request)setModelScanBusy(false);}
 }
 async function connectModel(selectedPath?:string){
   if(modelBusy||generating||streamWaiting||!(selectedPath??modelPath).trim())return;
   const path=(selectedPath??modelPath).trim();
   if(!isModelPath(path)){
     setLocalModel(null);
     setSelectedModelPath("");
     setModelMutationMessage(null);
     setGenerationError("Укажите путь к GGUF или файлу модели Ollama sha256.");
     return;
   }
   setModelMutationMessage(null);
   setModelBusy(true);
   try {
     const info=await selectLocalModel(path);
     if(mounted.current){
       // A discovered model selection and a manually entered path must share
       // the same confirmed input; otherwise a successful native selection
       // can leave the Send button disabled against a stale path.
       setModelPath(path);
       setLocalModel(info);
       setSelectedModelPath(path);
       setNativeMetrics(null);setPerformanceSnapshot(null);setLiveTerminal(null);
       if(page==="chat")setModelSettingsOpen(false);
       setGenerationError(null);
       notify("info","GGUF","Выбран "+info.name+"; SHA-256 зарегистрирован. Перед генерацией identity будет проверен повторно.");
       await refreshStatus();
     }
   }catch(error){
     if(mounted.current){
       setLocalModel(null);
       setSelectedModelPath("");
       if(isModelMutationError(error)){
         invalidateModelMutation(error);
         const detail="Не удалось перерегистрировать GGUF: "+sessionErrorMessage(error)+". Проверьте файл и повторите попытку.";
         setModelMutationMessage(detail);
         notify("warning","GGUF",detail);
       }else{
         setModelMutationMessage(null);
         const detail="Не удалось выбрать модель: "+sessionErrorMessage(error);
         setGenerationError(detail);
         notify("error","GGUF",detail);
       }
     }
   }finally{if(mounted.current)setModelBusy(false);}
 }
 const invalidateModelMutation=useCallback((error:unknown)=>{
   if(!isModelMutationError(error))return false;
   setLocalModel(null);setSelectedModelPath("");setPerformanceSnapshot(null);setNativeMetrics(null);
   setModelMutationMessage(MODEL_MUTATION_DETAIL);
   setGenerationError(null);
   return true;
 },[]);
 async function startGeneration(continuation?:string){
   if(updateBusyRef.current||generationStartingRef.current||activeLocalRef.current||generating||sessionsBusy||modelBusy||!localModel||selectedModelPath!==modelPath.trim()||!(continuation??promptText).trim())return;
   generationStartingRef.current=true;
   // An early click waits for the in-flight registration. A failed
   // subscription retries on Send and keeps the original prompt intact.
   if(!streamReadyRef.current){
     setStreamWaiting(true);
     const connect=streamConnectRef.current;
     const ready=connect?await connect():false;
     if(mounted.current)setStreamWaiting(false);
     if(!ready||!mounted.current){
       generationStartingRef.current=false;
       if(mounted.current&&!connect)setGenerationError("Поток событий недоступен: отсутствует Tauri IPC.");
       return;
     }
   }
   // If the current history page does not reach the latest turn, keep the
   // completed live reply until the canonical read catches up.
   if(sessionId&&liveGenerationId&&liveTerminal&&livePrompt){
     const previous={generationId:liveGenerationId,sessionId,prompt:livePrompt,text:liveText,state:liveTerminal};
     setRecentTurns(old=>old.some(item=>item.generationId===previous.generationId)?old:[...old,previous]);
   }
   startingLocalRef.current=true;
   pendingLocalRef.current=[];
   lastDeltaSeq.current=0n;
  pendingDeltaRef.current.clear();
   followThread.current=true;
   setLiveTerminal(null);setStopBusy(false);
   setGenerating(true);
   setLiveText("");
   const submittedPrompt=continuation??promptText;
   setLivePrompt(submittedPrompt);setLiveGenerationId("");
   setNativeMetrics(null);
   setPerformanceSnapshot(null);
   setGenerationError(null);
   setDialogue(null);
   try {
     let sendSessionId=sessionId.trim();
     if(!sendSessionId){
       sendSessionId=await createNativeSession(crypto.randomUUID());
       if(!sendSessionId)throw Error("Core вернул пустой идентификатор сессии");
       if(!mounted.current)return;
       setSessions(previous=>Array.from(new Set([...(previous??[]),sendSessionId])).sort());
       selectSession(sendSessionId,true);
       setLivePrompt(submittedPrompt);
     }
     await configureLocalInference(inferenceSettings);
     if(!mounted.current)return;
     const identity=await generateLocal(sendSessionId,submittedPrompt);
     if(!mounted.current)return;
     if(identity.sessionId!==sendSessionId)throw Error("Core вернул генерацию другой сессии");
     activeLocalRef.current=identity;
     setActiveGeneration(identity);
     setLiveGenerationId(identity.generationId);
     setPromptText("");
     notify("info","GGUF","Генерация началась: "+identity.generationId);
     // A fast local model may emit deltas or Terminal before the invoke
     // response publishes its generation identity. Replay only the matching
     // owned events in their original arrival order; never synthesize text.
     const pending=pendingLocalRef.current;
     pendingLocalRef.current=[];
     for(const event of pending){
       if(event.kind==="delta")deliverDelta(event.payload);
       else if(event.kind==="metrics")deliverMetrics(event.payload);
       else deliverTerminal(event.payload);
     }
   }catch(error){
     if(mounted.current){
       activeLocalRef.current=null;
       setActiveGeneration(null);
       setGenerating(false);setLivePrompt("");setLiveTerminal(null);
       const mutation=invalidateModelMutation(error);
       const detail=mutation?MODEL_MUTATION_DETAIL:"Запуск отклонён: "+sessionErrorMessage(error);
       if(!mutation)setGenerationError(detail);
       notify(mutation?"warning":"error","GGUF",detail);
     }
   }finally{
     startingLocalRef.current=false;
     generationStartingRef.current=false;
     pendingLocalRef.current=[];
   }
 }
 // The real Tauri event bridge is not present in the browser fixture.
 // Never display fabricated output; only committed DRMF deltas are emitted.
 const matchesLocal=useCallback((generation:ActiveGeneration,payload:LocalDelta|LocalTerminal|NativeMetrics)=>
   payload.generationId===generation.generationId
     && payload.sessionId===generation.sessionId
     && payload.streamEpoch===generation.streamEpoch,[]);
 const deliverDelta=useCallback((payload:LocalDelta)=>{
   const identity=activeLocalRef.current;
   if(identity&&matchesLocal(identity,payload)){
     // Every native delta carries a durable sequence, not a token count.
     // Ignore duplicate or stale events; the saved SQLite reply remains canonical.
     if(!/^[0-9]+$/.test(payload.persistedSeq))return;
     const sequence=BigInt(payload.persistedSeq);
     if(sequence<=lastDeltaSeq.current)return;
     // Out-of-order deltas are buffered by durable sequence and applied in
     // order, so a reordered frame never loses committed text (CHAT-01).
     let appended=payload.text;
     if(sequence>lastDeltaSeq.current+1n){
       if(pendingDeltaRef.current.size>=1024)return;
       pendingDeltaRef.current.set(sequence,payload.text);
       return;
     }
     lastDeltaSeq.current=sequence;
     for(;;){
       const next=lastDeltaSeq.current+1n;
       const buffered=pendingDeltaRef.current.get(next);
       if(buffered===undefined)break;
       pendingDeltaRef.current.delete(next);
       lastDeltaSeq.current=next;
       appended+=buffered;
     }
     setLiveText(previous=>previous+appended);
   }else if(startingLocalRef.current&&pendingLocalRef.current.length<8192){
     pendingLocalRef.current.push({kind:"delta",payload});
   }
 },[matchesLocal]);
 const deliverMetrics=useCallback((payload:NativeMetrics)=>{
   const identity=activeLocalRef.current;
   if(identity&&matchesLocal(identity,payload)){
     setNativeMetrics(old=>mergeMetricReport(old,payload.report));
   }else if(startingLocalRef.current&&pendingLocalRef.current.length<512){
     pendingLocalRef.current.push({kind:"metrics",payload});
   }
 },[matchesLocal]);
 const deliverTerminal=useCallback((payload:LocalTerminal)=>{
   const identity=activeLocalRef.current;
   if(!identity){
     if(startingLocalRef.current&&pendingLocalRef.current.length<8192){
       // Bound pre-identity terminal events just like pending deltas.
       pendingLocalRef.current.push({kind:"terminal",payload});
     }
     return;
   }
   if(!matchesLocal(identity,payload))return;
   activeLocalRef.current=null;
   setActiveGeneration(null);
   setGenerating(false);setStopBusy(false);setLiveTerminal(payload.state);
   void refreshPerformance();
   if(payload.state!=="cancelled"&&(payload.error||lastDeltaSeq.current===0n)){
     const mutation=invalidateModelMutation(payload.error);
     const detail=mutation?MODEL_MUTATION_DETAIL:payload.state+": "+(payload.error||"Генерация завершилась без полученного текста. Повторите запрос; проверьте журнал GGUF.");
     if(!mutation)setGenerationError(detail);
     notify(mutation?"warning":"error","GGUF",detail);
   }else notify("info","GGUF","Генерация: "+payload.state);
 },[matchesLocal,notify,refreshPerformance,invalidateModelMutation]);
 useEffect(()=>{
   if(!telemetryOpen)return;
   void refreshPerformance();
   const timer=window.setInterval(()=>{if(!document.hidden)void refreshPerformance()},2000);
   return()=>window.clearInterval(timer);
 },[telemetryOpen,refreshPerformance]);
 useEffect(()=>{
   if(!isNativeHost())return;
   let closed=false;
   let disconnect:DisconnectStream|null=null;
   let connecting:Promise<boolean>|null=null;
   const connect=():Promise<boolean>=>{
     if(closed)return Promise.resolve(false);
     if(streamReadyRef.current)return Promise.resolve(true);
     if(connecting)return connecting;
     connecting=connectLocalStream({
       delta:payload=>{if(!closed)deliverDelta(payload);},
       metrics:payload=>{if(!closed)deliverMetrics(payload);},
       terminal:payload=>{if(!closed)deliverTerminal(payload);}
     }).then(async stop=>{
       if(closed){await stop();return false;}
       disconnect=stop;
       streamReadyRef.current=true;
       setGenerationError(previous=>previous?.startsWith("Подписка на поток:")?null:previous);
       return true;
     }).catch(error=>{
       if(!closed){
         streamReadyRef.current=false;
         const message="Подписка на поток: "+String(error)+". Нажмите «Отправить» для повторного подключения.";
         setGenerationError(message);
         notify("error","GGUF",message);
       }
       return false;
     }).finally(()=>{connecting=null;});
     return connecting;
   };
   streamConnectRef.current=connect;
   void connect();
   return()=>{
     closed=true;streamReadyRef.current=false;
     if(streamConnectRef.current===connect)streamConnectRef.current=null;
     if(disconnect)void disconnect().catch(error=>console.error("Stream disconnect:",error));
   };
 },[notify,deliverDelta,deliverMetrics,deliverTerminal]);
 async function stopGeneration(){
   const generation=activeLocalRef.current;
   if(!generation||stopBusy)return;
   setStopBusy(true);
   try{
     const result=await cancelGeneration(generation,"stop-"+(++seq.current));
     if(result.generationId!==generation.generationId)throw Error("cancellation identity mismatch");
     // Ignore a late Stop reply once another generation has taken ownership.
     if(!mounted.current||activeLocalRef.current!==generation)return;
     if(result.outcome==="cancelled"||result.outcome==="already_completed"){
       deliverTerminal({...generation,state:result.outcome==="cancelled"?"cancelled":"finished",error:null});
     }else if(result.outcome==="failed")throw Error("Core отклонил остановку");
     // requested / already_stopping is NOT a terminal result: keep Stop and
     // Send disabled, continue receiving persisted output until the terminal.
     notify("info","Core","Результат отмены: "+result.outcome);
   }catch(error){
     if(mounted.current&&activeLocalRef.current===generation){setStopBusy(false);setGenerationError("Отмена отклонена: "+String(error));notify("error","Core","Отмена отклонена: "+String(error));}
   }
 }
 async function loadPreviews(){
   if(devEnabled()){setPreviews([]);return;}
   if(previewsBusy)return;
   setPreviewsBusy(true);
   try{
     const list=await listPreviewReleases();
     if(mounted.current)setPreviews(list);
   }catch(error){
     if(mounted.current){setPreviews([]);notify("warning","Portable","Список Preview недоступен: "+String(error));}
   }finally{if(mounted.current)setPreviewsBusy(false);}
 }
 async function togglePreviews(){
   if(devEnabled()){setPreviewsOpen(false);setUpdateMessage("DEV · Preview и Stable updater отключены");return;}
   const next=!previewsOpen;
   setPreviewsOpen(next);
   if(next)void loadPreviews();
 }
 async function updatePortable(tag?:string){
   if(devEnabled()){setUpdateMessage("DEV · Preview и Stable updater отключены");return;}
   if(updateBusyRef.current||generationStartingRef.current||generating)return;
   updateBusyRef.current=true;
   const planned=availableUpdate?.downloadBytes;
   const target=tag??availableUpdate?.version??null;
   setUpdateBusy(true);setUpdateMessage((target?"Установка "+target+"…":"Сравнение SHA-256…")+(planned?" · загрузка "+(planned/1048576).toFixed(1)+" МиБ":""));
   const stopProgress=await onUpdateProgress(payload=>{
     if(!mounted.current)return;
     const [name,done,total]=payload.split(" ");
     const doneMib=(Number(done)/1048576).toFixed(1),totalMib=(Number(total)/1048576).toFixed(1);
     setUpdateMessage(`Загрузка ${name}: ${doneMib} / ${totalMib} МиБ`);
   }).catch(()=>()=>{});
   try{
     const result=await invokePortableUpdate(tag);
     if(!mounted.current)return;
     setUpdateMessage(result.message);
     notify("info","Portable",result.message);
   }catch(error){
     if(!mounted.current)return;
     const message="Обновление не выполнено: "+String(error);
     setUpdateMessage(message);notify("warning","Portable",message);
   }finally{stopProgress();updateBusyRef.current=false;if(mounted.current)setUpdateBusy(false);}
 }
 const refresh=useCallback(async()=>{if(inflight.current)return;inflight.current=true;setBusy(true);try{const result=await coreAdapter.readHardware();if(mounted.current){setHardware(result);notify("info","Core","Аппаратный паспорт получен")}}catch{notify("error","Core","Аппаратный паспорт недоступен")}finally{inflight.current=false;if(mounted.current)setBusy(false)}},[notify]);
 useEffect(()=>{
   if(page!=="chat"||!generating||status?.state!=="ready")return;
   void refresh();
   const timer=window.setInterval(()=>{if(!document.hidden)void refresh()},2000);
   return ()=>window.clearInterval(timer);
 },[page,generating,status?.state,refresh]);
 useEffect(()=>{if(!active.behavior.autoRefresh||status?.state!=="ready")return;const timer=window.setInterval(()=>{if(!document.hidden)void refresh()},active.behavior.interval*1000);return()=>window.clearInterval(timer)},[active.behavior,refresh,status?.state]);
 useEffect(()=>{const key=(e:KeyboardEvent)=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="k"){e.preventDefault();setPaletteOpen(v=>!v)}};window.addEventListener("keydown",key);return()=>window.removeEventListener("keydown",key)},[]);
 useEffect(()=>{const d=paletteDialog.current;if(!d)return;if(paletteOpen&&!d.open)d.showModal();if(!paletteOpen&&d.open)d.close()},[paletteOpen]);
 function openSettings(t="appearance"){setPage("settings");setTab(t)}
 async function saveFile(name:string,content:string):Promise<string>{try{return await saveTextFile(name,content)}catch{const url=URL.createObjectURL(new Blob([content],{type:"application/json"}));const a=document.createElement("a");a.href=url;a.download=name;document.body.append(a);a.click();a.remove();window.setTimeout(()=>URL.revokeObjectURL(url),1000);return name}}
 function inspect(c:Config,includeGeometry:boolean){try{const issues=runRules(c);if(includeGeometry&&shell.current)issues.push(...geometryAudit(Array.from(shell.current.querySelectorAll<HTMLElement>("[data-audit]")).map(e=>({id:e.dataset.audit??"panel",width:e.clientWidth,scrollWidth:e.scrollWidth}))));setFindings(issues);return issues}catch(e){const issues:Finding[]=[{id:"CORE-SCHEMA",severity:"CRITICAL",message:e instanceof Error?e.message:"Недопустимая конфигурация"}];setFindings(issues);return issues}}
 function apply(target?:Config){const cfg=target??draft;if(applying)return;try{safeSnapshot({version:1,config:cfg,overrides:draftOverrides})}catch(e){setMessage(e instanceof Error?e.message:"Invalid snapshot");return}const issues=inspect(cfg,false);if(issues.some(i=>i.severity==="CRITICAL")){setMessage("Применение заблокировано: исправьте ошибки аудита.");return}setDraft(cfg);setApplying(true);setPreview(true)}
 useLayoutEffect(()=>{if(!applying)return;const issues=inspect(draft,true);setApplying(false);setPreview(false);if(issues.some(i=>i.severity==="CRITICAL"||i.severity==="ERROR")){setMessage("Аудит заблокировал применение. Черновик сохранён.");notify("warning","Visual","Конфигурация отклонена аудитом");return}setPrevious(active);setPreviousOverrides(overrides);setOverrides(draftOverrides);setActive(validateConfig(draft));setMessage("Настройки применены к текущему сеансу.");notify("info","Visual","Конфигурация проверена и применена")},[applying,draft,active,notify,draftOverrides,overrides]);
 function restore(){if(!previous)return;setDraft(previous);setPrevious(active);setActive(previous);setDraftOverrides(previousOverrides);setPreviousOverrides(overrides);setOverrides(previousOverrides);setPreview(false);setFindings([]);setMessage("Предыдущая проверенная конфигурация восстановлена.");notify("info","Visual","Выполнен откат конфигурации")}
 function reset(){setDraft(fresh());setDraftOverrides(emptyOverrides());setPreview(false);setMessage("Заводская конфигурация подготовлена в черновике.")}
 async function measure(){
  if(measuring||document.hidden)return;setMeasuring(true);setBenchmark(null);
  try{
   const direct:number[]=[],batched:number[]=[];
   const run=(batch:boolean)=>{const container=document.createElement("div");const nodes=Array.from({length:100},()=>{const el=document.createElement("span");container.append(el);return el});const q=createRenderScheduler<string>({request:fn=>window.requestAnimationFrame(fn),cancel:id=>window.cancelAnimationFrame(id),apply:(id,value)=>{nodes[Number(id)].textContent=value}});const start=performance.now();for(let j=0;j<20;j++)for(let i=0;i<100;i++){const value=String(j*100+i);if(batch)q.push(String(i),value);else nodes[i].textContent=value}if(batch)q.flush();q.dispose();const elapsed=performance.now()-start;if(nodes.some((n,i)=>n.textContent!==String(1900+i)))throw Error("Несовпадение конечного состояния");return elapsed};
   run(false);run(true);
   for(let i=0;i<7;i++){await new Promise<void>(r=>window.setTimeout(r,0));if(document.hidden||!mounted.current)throw Error("Испытание прервано");if(i%2===0){direct.push(run(false));batched.push(run(true))}else{batched.push(run(true));direct.push(run(false))}}
   const result=evaluateCandidate(direct,batched);setBenchmark({direct:percentile(direct,.5),batched:percentile(batched,.5),...result});notify("info","Visual","Лабораторный тест завершён; конфигурация не изменена");
  }catch(e){notify("warning","Visual",e instanceof Error?e.message:"Испытание не выполнено")}finally{if(mounted.current)setMeasuring(false)}
 }
 return {page,setPage,tab,setTab,active,setActive,draft,setDraft,previous,setPrevious,overrides,setOverrides,draftOverrides,setDraftOverrides,previousOverrides,setPreviousOverrides,preview,setPreview,applying,setApplying,findings,setFindings,message,setMessage,status,setStatus,hardware,setHardware,busy,setBusy,events,setEvents,drawer,setDrawer,consoleOpen,setConsoleOpen,paletteOpen,setPaletteOpen,query,setQuery,measuring,setMeasuring,benchmark,setBenchmark,sessionId,setSessionId,sessions,setSessions,sessionsBusy,history,setHistory,historyBusy,historyRequest,sessionRequest,nextHistory,setNextHistory,selectedSessionRef,dialoguePage,setDialoguePage,historyError,setHistoryError,recentTurns,setRecentTurns,pageBusy,setPageBusy,dialogue,setDialogue,activeGeneration,setActiveGeneration,stopBusy,setStopBusy,modelPath,setModelPath,selectedModelPath,setSelectedModelPath,localModel,setLocalModel,modelBusy,setModelBusy,modelDirectory,setModelDirectory,modelCandidates,setModelCandidates,modelScanBusy,setModelScanBusy,catalogNotice,modelMutationMessage,setModelMutationMessage,promptText,setPromptText,liveText,setLiveText,generating,setGenerating,nativeMetrics,setNativeMetrics,performanceSnapshot,liveTerminal,setLiveTerminal,updateBusy,setUpdateBusy,updateBusyRef,updateMessage,setUpdateMessage,availableUpdate,setAvailableUpdate,previews,setPreviews,previewsOpen,setPreviewsOpen,previewsBusy,setPreviewsBusy,generationError,setGenerationError,modelSettingsOpen,setModelSettingsOpen,livePrompt,setLivePrompt,liveGenerationId,setLiveGenerationId,telemetryOpen,setTelemetryOpen,threadRef,followThread,lastDeltaSeq,inferenceSettings,setInferenceSettings,activeLocalRef,startingLocalRef,generationStartingRef,streamReadyRef,streamConnectRef,streamWaiting,setStreamWaiting,pendingLocalRef,shell,seq,inflight,mounted,paletteDialog,effective,effectiveOverrides,notify,refreshStatus,createSession,refreshSessions,openDialogue,loadDialoguePage,scanLocalModels,connectModel,startGeneration,deliverDelta,deliverMetrics,deliverTerminal,selectSession,loadHistory,stopGeneration,loadPreviews,togglePreviews,updatePortable,refresh,openSettings,saveFile,inspect,apply,restore,reset,measure};
}
