import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { connectLocalStream } from "./localStream";
import { presentReply, replyCompletion, metricFields, mergeMetricReport, measuredVram, mergeDialoguePage, continuationProjection, continuationQuestion, continuationPrefix } from "./chatPresentation";
import type { DisconnectStream, LocalDelta, LocalTerminal, NativeMetrics } from "./localStream";
import type { CancelGenerationParams, CancelGenerationResult } from "../../../packages/contracts/enums.generated";
import { fresh, validateConfig, geometryAudit, filterEvents, percentile, evaluateCandidate } from "../../../packages/visual/runtime.mjs";
import type { Config, Finding, Level, PanelId } from "../../../packages/visual/runtime.mjs";
import { skinVariables } from "../../../packages/visual/skin-view.mjs";
import { Settings } from "./visual/Settings";
import { RenderMonitor } from "./visual/RenderMonitor";
import { emptyOverrides, resolveComponent, safeSnapshot } from "../../../packages/visual/foundation.mjs";
import type { Overrides } from "../../../packages/visual/foundation.mjs";
import { runRules } from "../../../packages/visual/rules.mjs";
import { createRenderScheduler } from "../../../packages/visual/plugins/drmrender/index.mjs";
import { readStatus, readHardware, type Status, type Hardware } from "./platform/diagnostics";
import { readLocalPreference, saveLocalPreference } from "./platform/preferences";
import { updateLabel, type UpdateResult, type PreviewRelease } from "./platform/updates";
import { inferencePlan, isModelPath, type LocalModel, type ModelCandidate, type InferenceSettings } from "./models/plan";
import { continuationPrompt } from "./chat/continuation";
import { Reply } from "./chat/Reply";
import { Panel, Metric } from "./visual/metrics";
import { HardwareDetails, gib, usage } from "./visual/hardware";
import "./style.css";

type Event = { id: number; time: string; level: Level; source: string; message: string };
type HistoryItem = { generationId: string; state: string; persistedSeq: string };
type SavedDialogue = { generationId:string; sessionId:string; prompt:string; text:string; state:string };
type DialoguePage = { entries:SavedDialogue[]; nextCursor:string|null };
type ActiveGeneration = CancelGenerationParams;
type Page = "chat" | "overview" | "settings";
const names: Record<PanelId,string> = {console:"Рабочая консоль",hardware:"Модели и ресурсы",status:"Система и безопасность",plugins:"Плагины Visual"};
const turnStateLabel:Record<string,string>={completed:"Завершено",cancelled:"Остановлено",failed:"Ошибка",interrupted:"Прервано",finished:"Завершено",streaming:"Генерация",created:"Подготовка",stopping:"Остановка"};
function App(){
 const [page,setPage]=useState<Page>("chat"),[tab,setTab]=useState("appearance"),[active,setActive]=useState<Config>(fresh),[draft,setDraft]=useState<Config>(fresh),[previous,setPrevious]=useState<Config|null>(null);
 const [overrides,setOverrides]=useState<Overrides>(emptyOverrides),[draftOverrides,setDraftOverrides]=useState<Overrides>(emptyOverrides),[previousOverrides,setPreviousOverrides]=useState<Overrides>(emptyOverrides);
 const [preview,setPreview]=useState(false),[applying,setApplying]=useState(false),[findings,setFindings]=useState<Finding[]>([]),[message,setMessage]=useState("Настройки действуют в текущем сеансе.");
 const [status,setStatus]=useState<Status|null>(null),[hardware,setHardware]=useState<Hardware|null>(null),[busy,setBusy]=useState(false),[events,setEvents]=useState<Event[]>([]);
 const [drawer,setDrawer]=useState(false),[consoleOpen,setConsoleOpen]=useState(false),[paletteOpen,setPaletteOpen]=useState(false),[query,setQuery]=useState("");
 const [measuring,setMeasuring]=useState(false),[benchmark,setBenchmark]=useState<{direct:number|null;batched:number|null;gain:number;wins:number;accepted:boolean}|null>(null);
 const [sessionId,setSessionId]=useState(""),[sessions,setSessions]=useState<string[]|null>(null),[sessionsBusy,setSessionsBusy]=useState(false),[history,setHistory]=useState<HistoryItem[]|null>(null),[historyBusy,setHistoryBusy]=useState(false);
 // Stop is enabled only for the identity admitted by the native host.
 const [activeGeneration,setActiveGeneration]=useState<ActiveGeneration|null>(null),[stopBusy,setStopBusy]=useState(false);
 const [modelPath,setModelPath]=useState(()=>readLocalPreference("lastModel","")),[selectedModelPath,setSelectedModelPath]=useState(""),[localModel,setLocalModel]=useState<LocalModel|null>(null),[modelBusy,setModelBusy]=useState(false);
 const [modelDirectory,setModelDirectory]=useState(()=>readLocalPreference("modelDirectory","E:\\_AI\\_LLM\\")),[modelCandidates,setModelCandidates]=useState<ModelCandidate[]>([]),[modelScanBusy,setModelScanBusy]=useState(false);
 const [promptText,setPromptText]=useState(""),[liveText,setLiveText]=useState(""),[generating,setGenerating]=useState(false);
 const [nativeMetrics,setNativeMetrics]=useState<string|null>(null);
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
       const result=await invoke<UpdateResult>("check_portable_update");
       if(alive)setAvailableUpdate(result.status==="available"?result:null);
     }catch{/* Offline checks must not interrupt chat. */}
     finally{checking=false;}
   };
   void check();
   return()=>{alive=false;};
 },[]);
 const [generationError,setGenerationError]=useState<string|null>(null);
 const [modelSettingsOpen,setModelSettingsOpen]=useState(true);
 const [livePrompt,setLivePrompt]=useState("");
 const [liveGenerationId,setLiveGenerationId]=useState("");
 const [telemetryOpen,setTelemetryOpen]=useState(false);
 const threadRef=useRef<HTMLDivElement>(null);
 const followThread=useRef(true);
 const selectedSessionRef=useRef("");
 const lastDeltaSeq=useRef<bigint>(0n);
 const [inferenceSettings,setInferenceSettings]=useState<InferenceSettings>({
   backend:"auto",context:8192,maxNewTokens:2048,threads:8,gpuLayers:1024,responseMode:"fast"
 });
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
 useEffect(()=>{saveLocalPreference("modelDirectory",modelDirectory)},[modelDirectory]);
 useEffect(()=>{if(selectedModelPath)saveLocalPreference("lastModel",selectedModelPath)},[selectedModelPath]);
 // Restore only the user's previously chosen path. Browsers without native
 // Tauri IPC do not try to connect or show synthetic successful model loads.
 useEffect(()=>{
   const internal=(window as unknown as {__TAURI_INTERNALS__?:{transformCallback?:unknown}}).__TAURI_INTERNALS__;
   if(typeof internal?.transformCallback!=="function")return;
   let open=true;
   const previous=readLocalPreference("lastModel","");
   if(previous&&isModelPath(previous)){
     void invoke<LocalModel>("select_local_model",{path:previous}).then(info=>{
       if(!open||!mounted.current)return;
       setModelPath(previous);setSelectedModelPath(previous);setLocalModel(info);setModelSettingsOpen(false);
       notify("info","GGUF","Восстановлен выбранный файл "+info.name+" (загрузка при генерации).");
     }).catch(error=>{
       if(!open||!mounted.current)return;
       setLocalModel(null);setSelectedModelPath("");
       notify("warning","GGUF","Предыдущий файл модели недоступен: "+String(error));
     });
   }
   void invoke<ModelCandidate[]>("list_local_models",{directory:readLocalPreference("modelDirectory","E:\\_AI\\_LLM\\")}).then(found=>{
     if(open&&mounted.current)setModelCandidates(found);
   }).catch(()=>{/* Manual scan reports actionable folder errors. */});
   return ()=>{open=false;};
 },[notify]);
 const refreshStatus=useCallback(async()=>{try{const result=await readStatus();if(mounted.current){setStatus(result);notify("info","Core","Состояние ядра: "+result.state)}}catch{notify("error","Core","Не удалось получить состояние ядра")}},[notify]);
 useEffect(()=>{mounted.current=true;void refreshStatus();return()=>{mounted.current=false;sessionRequest.current++;historyRequest.current++}},[refreshStatus]);
 async function createSession(){
   if(sessionsBusy||generationStartingRef.current||activeLocalRef.current)return;
   const request=++sessionRequest.current;
   setSessionsBusy(true);
   try{
     const id=await invoke<string>("create_session",{sessionId:crypto.randomUUID()});
     if(mounted.current&&sessionRequest.current===request){
       setSessions(previous=>Array.from(new Set([...(previous??[]),id])).sort());
       selectSession(id);
     }
   }catch(error){
     if(mounted.current&&sessionRequest.current===request)notify("error","Core","Не удалось создать сессию: "+String(error));
   }finally{
     if(mounted.current&&sessionRequest.current===request)setSessionsBusy(false);
   }
 }
 async function refreshSessions(){
   if(sessionsBusy)return;
   const request=++sessionRequest.current;
   setSessionsBusy(true);
   try{
     const result=await invoke<string[]>("list_sessions");
     if(mounted.current&&sessionRequest.current===request)setSessions(result);
   }catch(error){
     if(mounted.current&&sessionRequest.current===request){setSessions(null);notify("error","Core","Список сессий недоступен: "+String(error));}
   }finally{
     if(mounted.current&&sessionRequest.current===request)setSessionsBusy(false);
   }
 }
 const [dialoguePage,setDialoguePage]=useState<DialoguePage|null>(null);
 const [historyError,setHistoryError]=useState<string|null>(null);
 const [recentTurns,setRecentTurns]=useState<SavedDialogue[]>([]);
 useLayoutEffect(()=>{
   const thread=threadRef.current;if(!thread)return;
   if(followThread.current)thread.scrollTop=thread.scrollHeight;
 },[dialoguePage,recentTurns,liveText,livePrompt,page]);
 const [pageBusy,setPageBusy]=useState(false);
 const pageRequest=useRef(0);
 const [dialogue,setDialogue]=useState<SavedDialogue|null>(null);
 const dialogueRequest=useRef(0);
 async function openDialogue(id:string){
   const request=++dialogueRequest.current;
   setDialogue(null);
   try { const result=await invoke<SavedDialogue>("read_generation",{generationId:id});
     if(mounted.current&&request===dialogueRequest.current&&result.sessionId===sessionId)setDialogue(result);
   } catch(error){if(mounted.current&&request===dialogueRequest.current)notify("error","Core","Диалог недоступен: "+String(error));}
 }
 async function loadDialoguePage(after:string|null=null){
   if(pageBusy||!sessionId||generationStartingRef.current||activeLocalRef.current)return;
   const request=++pageRequest.current;
   setHistoryError(null);
   setPageBusy(true);
   try {
     const result=await invoke<DialoguePage>("read_dialogue_page",{sessionId,after});
     if(mounted.current&&pageRequest.current===request){
       setDialoguePage(previous=>mergeDialoguePage(previous,result,!!after));
     }
   } catch(error) {
     if(mounted.current&&pageRequest.current===request){setHistoryError("Не удалось загрузить диалоги: "+String(error));notify("error","Core","Не удалось загрузить диалоги: "+String(error));}
   } finally {if(mounted.current&&pageRequest.current===request)setPageBusy(false);}
 }
 async function scanLocalModels(){
   if(modelScanBusy||generating||!modelDirectory.trim())return;
   setModelScanBusy(true);
   try{
     const found=await invoke<ModelCandidate[]>("list_local_models",{directory:modelDirectory.trim()});
     if(mounted.current){setModelCandidates(found);setGenerationError(found.length?null:"В выбранном каталоге файлы GGUF не найдены.");notify("info","GGUF","Найдено моделей: "+found.length);}
   }catch(error){if(mounted.current){setModelCandidates([]);setGenerationError("Не удалось прочитать каталог моделей: "+String(error));}}
   finally{if(mounted.current)setModelScanBusy(false);}
 }
 async function connectModel(selectedPath?:string){
   if(modelBusy||generating||streamWaiting||!(selectedPath??modelPath).trim())return;
   const path=(selectedPath??modelPath).trim();
   if(!isModelPath(path)){
     setLocalModel(null);
     setSelectedModelPath("");
     setGenerationError("Укажите путь к GGUF или файлу модели Ollama sha256.");
     return;
   }
   setModelBusy(true);
   try {
     const info=await invoke<LocalModel>("select_local_model",{path});
     if(mounted.current){
       // A discovered model selection and a manually entered path must share
       // the same confirmed input; otherwise a successful native selection
       // can leave the Send button disabled against a stale path.
       setModelPath(path);
       setLocalModel(info);
       setSelectedModelPath(path);
       setNativeMetrics(null);setLiveTerminal(null);
       if(page==="chat")setModelSettingsOpen(false);
       setGenerationError(null);
       notify("info","GGUF","Выбран "+info.name+". Загрузка произойдёт при запуске генерации.");
       await refreshStatus();
     }
   }catch(error){
     if(mounted.current){
       setLocalModel(null);
       setSelectedModelPath("");
       setGenerationError("Не удалось выбрать модель: "+String(error));
       notify("error","GGUF","Не удалось выбрать модель: "+String(error));
     }
   }finally{if(mounted.current)setModelBusy(false);}
 }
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
   followThread.current=true;
   setLiveTerminal(null);setStopBusy(false);
   setGenerating(true);
   setLiveText("");
   const submittedPrompt=continuation??promptText;
   setLivePrompt(submittedPrompt);setLiveGenerationId("");
   setNativeMetrics(null);
   setGenerationError(null);
   setDialogue(null);
   try {
     let sendSessionId=sessionId.trim();
     if(!sendSessionId){
       sendSessionId=await invoke<string>("create_session",{sessionId:crypto.randomUUID()});
       if(!sendSessionId)throw Error("Core вернул пустой идентификатор сессии");
       if(!mounted.current)return;
       setSessions(previous=>Array.from(new Set([...(previous??[]),sendSessionId])).sort());
       selectSession(sendSessionId,true);
       setLivePrompt(submittedPrompt);
     }
     await invoke<InferenceSettings>("configure_local_inference",{settings:inferenceSettings});
     if(!mounted.current)return;
     const identity=await invoke<ActiveGeneration>("generate_local",{sessionId:sendSessionId,prompt:submittedPrompt});
     if(!mounted.current)return;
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
       setGenerationError("Запуск отклонён: "+String(error));
       notify("error","GGUF","Запуск отклонён: "+String(error));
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
     lastDeltaSeq.current=sequence;
     setLiveText(previous=>previous+payload.text);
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
     if(startingLocalRef.current){
       pendingLocalRef.current.push({kind:"terminal",payload});
     }
     return;
   }
   if(!matchesLocal(identity,payload))return;
   activeLocalRef.current=null;
   setActiveGeneration(null);
   setGenerating(false);setStopBusy(false);setLiveTerminal(payload.state);
   if(payload.error&&payload.state!=="cancelled"){
     setGenerationError(payload.state+": "+payload.error);
     notify("error","GGUF",payload.state+": "+payload.error);
   }else notify("info","GGUF","Генерация: "+payload.state);
 },[matchesLocal,notify]);
 useEffect(()=>{
   const internal=(window as unknown as {__TAURI_INTERNALS__?:{transformCallback?:unknown}}).__TAURI_INTERNALS__;
   if(typeof internal?.transformCallback!=="function")return;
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
 const historyRequest=useRef(0);
 const sessionRequest=useRef(0);
 const [nextHistory,setNextHistory]=useState<string|null>(null);
 function selectSession(id:string,forGeneration=false){
   if(!forGeneration&&(generationStartingRef.current||activeLocalRef.current))return;
   selectedSessionRef.current=id;
   saveLocalPreference("lastSession",id);
   followThread.current=true;setRecentTurns([]);
   setHistoryError(null);setGenerationError(null);
   historyRequest.current++;
   dialogueRequest.current++;
   pageRequest.current++;
   setDialoguePage(null);
   setPageBusy(false);
   setDialogue(null);
   setSessionId(id);
   setLivePrompt("");setLiveText("");setLiveGenerationId("");setLiveTerminal(null);
   setHistory(null);
   setNextHistory(null);
   setHistoryBusy(false);
 }
 async function loadHistory(after:string|null=null){
   const id=sessionId.trim();
   if(historyBusy||!id)return;
   const request=++historyRequest.current;
   const current=()=>mounted.current&&historyRequest.current===request;
   setHistoryBusy(true);
   try{
     const result=await invoke<HistoryItem[]>("read_history",{sessionId:id,limit:101,after});
     if(current()){setHistory(result.slice(0,100));setNextHistory(result.length>100?result[99].generationId:null);notify("info","Core","История сессии "+id+": "+result.length+" генераций")}
   }catch{
     if(current()){setHistory(null);setNextHistory(null);notify("error","Core","Не удалось получить историю сессии "+id)}
   }finally{
     if(current())setHistoryBusy(false);
   }
 }
 // Restore only an existing, owned session returned by native storage.
 useEffect(()=>{
   const internal=(window as unknown as {__TAURI_INTERNALS__?:{transformCallback?:unknown}}).__TAURI_INTERNALS__;
   if(typeof internal?.transformCallback!=="function")return;
   let open=true;const request=++sessionRequest.current;
   void invoke<string[]>("list_sessions").then(result=>{
     if(!open||!mounted.current||sessionRequest.current!==request)return;
     setSessions(result);
     const previous=readLocalPreference("lastSession","");
     if(previous&&result.includes(previous)&&!selectedSessionRef.current&&!generationStartingRef.current&&!activeLocalRef.current)selectSession(previous);
   }).catch(()=>{/* Manual discovery reports errors. */});
   return ()=>{open=false;};
 },[]);
 useEffect(()=>{
   if(page!=="chat"||!sessionId||generating){setPageBusy(false);return;}
   const request=++pageRequest.current;
   setPageBusy(true);setHistoryError(null);
   void invoke<DialoguePage>("read_dialogue_page",{sessionId,after:null}).then(result=>{
     if(mounted.current&&pageRequest.current===request)setDialoguePage(previous=>mergeDialoguePage(previous,result,false));
   }).catch(error=>{
     if(mounted.current&&pageRequest.current===request){setHistoryError("Диалоги недоступны: "+String(error));notify("error","Core","Диалоги недоступны: "+String(error));}
   }).finally(()=>{if(mounted.current&&pageRequest.current===request)setPageBusy(false)});
   return ()=>{pageRequest.current++};
 },[page,sessionId,generating,notify]);
 // Read the exact completed record, not a reconstruction from fragment
 // counts. Keep it visible even when earlier history pages are not yet loaded.
 useEffect(()=>{
   if(!sessionId||!liveGenerationId||!liveTerminal||generating)return;
   const id=liveGenerationId,owner=sessionId;
   let open=true;
   void invoke<SavedDialogue>("read_generation",{generationId:id}).then(record=>{
     if(!open||!mounted.current||selectedSessionRef.current!==owner||record.sessionId!==owner||record.generationId!==id)return;
     setRecentTurns(previous=>[...previous.filter(item=>item.generationId!==id),record]);
   }).catch(()=>{/* The live persisted fragments remain visible; page refresh retries storage. */});
   return ()=>{open=false;};
 },[sessionId,liveGenerationId,liveTerminal,generating]);
 async function stopGeneration(){
   const generation=activeLocalRef.current;
   if(!generation||stopBusy)return;
   setStopBusy(true);
   try{
     const result=await invoke<CancelGenerationResult>("cancel_generation",{
       ...generation,operationId:"stop-"+(++seq.current)
     });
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
   if(previewsBusy)return;
   setPreviewsBusy(true);
   try{
     const list=await invoke<PreviewRelease[]>("list_preview_releases");
     if(mounted.current)setPreviews(list);
   }catch(error){
     if(mounted.current){setPreviews([]);notify("warning","Portable","Список Preview недоступен: "+String(error));}
   }finally{if(mounted.current)setPreviewsBusy(false);}
 }
 async function togglePreviews(){
   const next=!previewsOpen;
   setPreviewsOpen(next);
   if(next&&previews===null)void loadPreviews();
 }
 async function updatePortable(tag?:string){
   if(updateBusyRef.current||generationStartingRef.current||generating)return;
   updateBusyRef.current=true;
   setUpdateBusy(true);setUpdateMessage(tag?"Установка "+tag+"…":"Сравнение SHA-256, загрузка только изменённых файлов…");
   try{
     const result=await invoke<UpdateResult>("update_portable",tag?{tag}:{});
     if(!mounted.current)return;
     setUpdateMessage(result.message);
     notify("info","Portable",result.message);
   }catch(error){
     if(!mounted.current)return;
     const message="Обновление не выполнено: "+String(error);
     setUpdateMessage(message);notify("warning","Portable",message);
   }finally{updateBusyRef.current=false;if(mounted.current)setUpdateBusy(false);}
 }
 const refresh=useCallback(async()=>{if(inflight.current)return;inflight.current=true;setBusy(true);try{const result=await readHardware();if(mounted.current){setHardware(result);notify("info","Core","Аппаратный паспорт получен")}}catch{notify("error","Core","Аппаратный паспорт недоступен")}finally{inflight.current=false;if(mounted.current)setBusy(false)}},[notify]);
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
 async function saveFile(name:string,content:string):Promise<string>{try{return await invoke<string>("save_text_file",{name,content})}catch{const url=URL.createObjectURL(new Blob([content],{type:"application/json"}));const a=document.createElement("a");a.href=url;a.download=name;document.body.append(a);a.click();a.remove();window.setTimeout(()=>URL.revokeObjectURL(url),1000);return name}}
 function inspect(c:Config,includeGeometry:boolean){try{const issues=runRules(c);if(includeGeometry&&shell.current)issues.push(...geometryAudit(Array.from(shell.current.querySelectorAll<HTMLElement>("[data-audit]")).map(e=>({id:e.dataset.audit??"panel",width:e.clientWidth,scrollWidth:e.scrollWidth}))));setFindings(issues);return issues}catch(e){const issues:Finding[]=[{id:"CORE-SCHEMA",severity:"CRITICAL",message:e instanceof Error?e.message:"Недопустимая конфигурация"}];setFindings(issues);return issues}}
 function apply(){try{safeSnapshot({version:1,config:draft,overrides:draftOverrides})}catch(e){setMessage(e instanceof Error?e.message:"Invalid snapshot");return}const issues=inspect(draft,false);if(issues.some(i=>i.severity==="CRITICAL")){setMessage("Применение заблокировано: исправьте ошибки аудита.");return}setApplying(true);setPreview(true)}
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
 const commands=[{name:"Обновить приложение",run:()=>void updatePortable(),disabled:updateBusy||generating},{name:"Чат",run:()=>setPage("chat")},{name:"Обзор",run:()=>setPage("overview")},{name:"Настройки",run:()=>openSettings()},{name:"Обновить состояние",run:()=>void refreshStatus()},{name:"Аппаратный паспорт",run:()=>void refresh(),disabled:busy||status?.state!=="ready"},{name:"Уведомления",run:()=>setDrawer(v=>!v)},{name:"Консоль событий",run:()=>setConsoleOpen(v=>!v)},{name:"Аудит оформления",run:()=>{openSettings("accessibility");inspect(effective,true)}},{name:"Производительность",run:()=>openSettings("performance")}];
 const visibleEvents=filterEvents(events,active.notifications);
 const ram=usage(hardware);
 const skin=effective.skin;
 const style=skinVariables(effective) as CSSProperties;
 const refreshAction=<button onClick={()=>void refresh()} disabled={busy||status?.state!=="ready"}>{busy?"Чтение…":"Обновить"}</button>;
 const systemDetails=<><dl><dt>Runtime</dt><dd>{status?.state??"Неизвестно"}</dd><dt>LLM Engine</dt><dd>{status?.inferenceAvailable?"Локальный механизм доступен; модель и GPU не проверены":"Локальный механизм недоступен"}</dd><dt>Изоляция</dt><dd>Не проверена в Visual</dd><dt>Модель требуется</dt><dd>{status?status.modelRequired?"Да":"Нет":"Неизвестно"}</dd></dl><p className="muted">Только разрешённая read-only диагностика. Системные команды не вызываются.</p></>;
 const adaptivePlan=localModel&&hardware?inferencePlan(localModel,hardware,inferenceSettings.backend):null;
 const modelSetup=<><div className="model-discovery" style={{display:"grid",gap:8,margin:"12px 0",gridTemplateColumns:"minmax(0,1fr) auto",alignItems:"end"}}>
   <label>Каталог моделей GGUF<input style={{display:"block",width:"100%",height:36,boxSizing:"border-box"}} aria-label="Каталог моделей" value={modelDirectory} onChange={event=>setModelDirectory(event.target.value)} disabled={generating||modelScanBusy}/></label>
   <button style={{height:36,minHeight:36,alignSelf:"end",paddingBlock:0}} onClick={()=>void scanLocalModels()} disabled={modelScanBusy||generating||!modelDirectory.trim()}>{modelScanBusy?"Поиск…":"Найти GGUF"}</button>
   <select style={{gridColumn:"1 / -1",width:"100%"}} aria-label="Найденные модели GGUF" value={modelCandidates.some(item=>item.path===modelPath)?modelPath:""} disabled={modelScanBusy||modelBusy||generating||!modelCandidates.length}
     onChange={event=>{const path=event.target.value;if(!path){setModelPath("");setLocalModel(null);setSelectedModelPath("");return;}setModelPath(path);setLocalModel(null);setSelectedModelPath("");void connectModel(path);}}>
     <option value="">{modelCandidates.length?"Выберите модель из списка":"Модели пока не найдены"}</option>
     {modelCandidates.map(item=><option key={item.path} value={item.path}>{item.name} · {gib(item.sizeBytes)}{hardware?.ramAvailableBytes&&Number(item.sizeBytes)>Number(hardware.ramAvailableBytes)?" · RAM: требуется проверка":hardware?.gpus?.some(g=>!g.software&&g.dedicatedBytes&&Number(item.sizeBytes)<=Number(g.dedicatedBytes))?" · веса помещаются в VRAM по объёму":" · VRAM: проверить"}</option>)}
   </select>
   <small className="muted" style={{gridColumn:"1 / -1"}}>Поиск GGUF и Ollama во вложенных каталогах. Выбор из списка сразу подключает файл, без ручного ввода полного пути.</small>
 </div>
 <div className="model-picker" style={{display:"flex",flexWrap:"wrap",alignItems:"end",gap:8,margin:"10px 0"}}>
   <label style={{flex:"1 1 270px"}}>Локальный файл GGUF
     <input style={{display:"block",width:"100%",minWidth:0,height:36,boxSizing:"border-box"}} aria-label="Путь к GGUF" value={modelPath}
       onChange={event=>{setModelPath(event.target.value);setLocalModel(null);setSelectedModelPath("");}} disabled={generating||modelBusy}
       placeholder="E:\\_AI\\_LLM\\model.gguf" />
   </label>
   <button style={{height:36,minHeight:36,paddingBlock:0}} onClick={()=>void connectModel()} disabled={modelBusy||generating||!isModelPath(modelPath.trim())}>
     {modelBusy?"Проверка…":"Подключить GGUF"}
   </button>
   <span className="muted" style={{flexBasis:"100%"}}>{localModel?localModel.name+" · "+gib(localModel.sizeBytes)+" · "+(localModel.architecture??"Архитектура неизвестна"):"Укажите абсолютный путь к локальной модели"}</span>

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
   {dialoguePage.entries.length===0?<p className="muted">Сохранённых диалогов нет.</p>:<ul>{dialoguePage.entries.map(item=><li key={item.generationId}><button onClick={()=>setDialogue(item)}>{item.prompt.slice(0,120)}</button> · {item.state}</li>)}</ul>}
   {dialoguePage.nextCursor&&<button disabled={pageBusy} onClick={()=>void loadDialoguePage(dialoguePage.nextCursor)}>{pageBusy?"Чтение…":"Ещё диалоги"}</button>}
 </section>}{dialogue&&<article className="history-list"><h3>Сохранённый диалог</h3><strong>Запрос</strong><p style={{whiteSpace:"pre-wrap"}}>{dialogue.prompt}</p><strong>Ответ</strong><Reply raw={continuationProjection(dialogue.prompt,dialogue.text)} state={dialogue.state}/><small>{dialogue.state}</small></article>}{(generating||liveText||nativeMetrics)&&<article className="history-list" aria-live="polite">
   <h3>{generating?"Генерация ответа…":"Ответ модели"}</h3>
   <Reply raw={continuationProjection(livePrompt,liveText,generating)} streaming={generating} state={liveTerminal} finishReason={metricFields(nativeMetrics).finish_reason}/>
   {!!liveText&&!generating&&<button type="button" onClick={()=>void copyReply(presentReply(continuationProjection(livePrompt,liveText)))}>{presentReply(continuationProjection(livePrompt,liveText)).answer.trim()?"Скопировать ответ":"Копировать размышления"}</button>}
   {nativeMetrics&&<pre className="native-metrics" aria-label="Фактические метрики декодирования">{nativeMetrics}</pre>}
 </article>}
 {generationError&&<p role="alert" className="history-list">{generationError}</p>}</>;
 const composer=<><div className="history-controls">
   <label>Режим ответа <select aria-label="Режим ответа" value={inferenceSettings.responseMode} disabled={!localModel||generating||updateBusy}
      onChange={event=>setInferenceSettings(old=>({...old,responseMode:event.target.value as InferenceSettings["responseMode"]}))}>
     <option value="model_default">Как настроена модель</option><option value="fast">Быстрый ответ (совместимые Qwen)</option>
   </select></label>
   {inferenceSettings.responseMode==="fast"&&<small className="muted">Без размышлений в совместимом шаблоне; модель может не выполнить режим.</small>}
   {metricFields(nativeMetrics).response_policy==="fast_unsupported"&&<small role="status">Быстрый режим не поддерживается этим шаблоном; применена настройка модели.</small>}
 </div><div className="composer">
   <textarea value={promptText} onChange={event=>setPromptText(event.target.value)}
     onKeyDown={event=>{if(event.key==="Enter"&&!event.shiftKey&&!event.nativeEvent.isComposing){event.preventDefault();void startGeneration();}}}
     disabled={!localModel||generating||updateBusy||streamWaiting}
     aria-label={localModel?"Ввод сообщения":"Ввод сообщения недоступен"}
     placeholder={localModel?"Введите вопрос для GGUF · Enter — отправить, Shift+Enter — новая строка":"Выберите локальный GGUF"}/>
   <button onClick={()=>void startGeneration()}
     disabled={!localModel||selectedModelPath!==modelPath.trim()||!promptText.trim()||generating||updateBusy||streamWaiting||modelBusy||sessionsBusy}>
     {streamWaiting?"Подключение…":generating?"Генерация…":"Отправить"}
   </button><button onClick={()=>void stopGeneration()} disabled={!activeGeneration||stopBusy} title={activeGeneration?"Запросить остановку текущей генерации":"Нет активной подтверждённой генерации"} aria-label="Остановить генерацию">{stopBusy?"Остановка…":"Стоп"}</button></div></>;
 const metricsFields=metricFields(nativeMetrics);
 const metricStage:Record<string,string>={backend_initialization:"Инициализация backend",model_loading:"Загрузка GGUF",placement_failed:"Не удалось разместить модель",model_load_failed:"Ошибка загрузки",model_loaded:"Модель загружена",model_reused:"Модель уже в памяти",prefill:"Обработка контекста",decoding:"Генерация"};
 const liveCompletion=replyCompletion(liveText,liveTerminal,metricsFields.finish_reason);
 const runtimeStage=generating?(stopBusy?"Остановка…":metricStage[metricsFields.stage]??"Подготовка"):liveTerminal?(liveCompletion.label??turnStateLabel[liveTerminal]??liveTerminal):"Ожидание";
 const vram=measuredVram(metricsFields);
 // The status bar uses the same measured fields as Runtime. Keep these
 // snapshots distinct from currently requested model settings and CPU usage.
 const footerBackend=localModel&&metricsFields.backend?metricsFields.backend.toUpperCase()+((metricsFields.stage==="model_loading"||metricsFields.stage==="placement_failed"||metricsFields.stage==="model_load_failed")?" (попытка)":""):"—";
 const footerRate=localModel&&metricsFields.tokens_per_second?.trim()&&Number.isFinite(Number(metricsFields.tokens_per_second))&&Number(metricsFields.tokens_per_second)>=0?metricsFields.tokens_per_second:"—";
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
   try{await navigator.clipboard.writeText(value);notify("info","GGUF",reply.answer.trim()?"Ответ скопирован.":"Размышления скопированы.");}
   catch(error){notify("error","GGUF","Не удалось скопировать: "+String(error));}
 };
 const renderTurn=(entry:SavedDialogue)=>{
   const finishReason=entry.generationId===liveGenerationId?metricsFields.finish_reason:undefined;
   const displayText=continuationProjection(entry.prompt,entry.text);
   const reply=presentReply(displayText);
   const completion=replyCompletion(entry.text,entry.state,finishReason);
   const latestSaved=!livePrompt&&!dialoguePage?.nextCursor&&!pageBusy&&threadEntries.at(-1)?.generationId===entry.generationId;
   return <div key={entry.generationId} className="chat-turn"><article className="chat-message user"><small>{entry.prompt.startsWith(continuationPrefix)?"Продолжение ответа":"Вы"}</small><p>{entry.prompt.startsWith(continuationPrefix)?"Продолжить":entry.prompt}</p></article><article className="chat-message assistant"><small>Модель · {completion.label??turnStateLabel[entry.state]??entry.state}</small><Reply raw={displayText} state={entry.state} finishReason={finishReason}/>{!generating&&(reply.answer.trim()||reply.reasoning)&&<button className="copy-saved" onClick={()=>void copyReply(reply)}>{reply.answer.trim()?"Копировать":"Копировать размышления"}</button>}{latestSaved&&reply.answer.trim()&&["completed","finished","cancelled","interrupted"].includes(entry.state)&&<button disabled={!canContinue} onClick={()=>continueAnswer(entry.prompt,reply.answer)}>Продолжить ответ</button>}</article></div>;
 };
 const chatSessionControls=<div className="history-controls"><select aria-label="Локальная сессия" disabled={generating} value={sessionId} onChange={event=>selectSession(event.target.value)}><option value="">Выберите локальную сессию</option>{sessions?.map(id=><option key={id} value={id}>{id}</option>)}</select><button disabled={sessionsBusy||generating} onClick={()=>void createSession()}>Новая сессия</button><button disabled={sessionsBusy||generating} onClick={()=>void refreshSessions()}>{sessionsBusy?"Поиск…":"Найти сессии"}</button><button disabled={pageBusy||!sessionId||generating} onClick={()=>void loadDialoguePage()}>Обновить диалог</button></div>;
 const chatWorkspace=<div className="chat-workspace">
   <div className="chat-main">
     <Panel id="chat-model" title="Языковая панель" action={<button onClick={()=>setModelSettingsOpen(v=>!v)} aria-expanded={modelSettingsOpen||!localModel}>{modelSettingsOpen?"Свернуть":"Настроить модель"}</button>}>
       <div className="model-strip">
         <div style={{flex:"2 1 240px",minWidth:0,overflowWrap:"anywhere"}}><small className="muted">Языковая модель</small><div>{localModel?.name??"Выберите GGUF"}</div>{localModel&&<div className="model-summary"><span>{gib(localModel.sizeBytes)} · {localModel.architecture??"Архитектура неизвестна"} · {inferenceSettings.backend==="auto"?"Auto":inferenceSettings.backend==="vulkan"?"Vulkan":"CPU"}</span><small>{generating||liveTerminal?runtimeStage:"Готова к загрузке"}</small></div>}</div>
         <div className="vision-strip"><small className="muted">Модуль зрения</small><div>{localModel?.visionCandidates?.length?localModel.visionCandidates.join(", "):"Не обнаружен"}</div><small className="muted">{localModel?.visionCandidates?.length?"Подобран по имени и GGUF-архитектуре. Генерация с изображениями пока недоступна.":"Обработка изображений пока недоступна."}</small></div>
       </div>
       {(modelSettingsOpen||!localModel)&&modelSetup}
       {modelSettingsOpen&&localModel&&<details><summary>Метаданные GGUF</summary><dl><dt>Контекст</dt><dd>{localModel.contextLength??"—"}</dd><dt>Слои</dt><dd>{localModel.layers??"—"}</dd><dt>Размерность</dt><dd>{localModel.embeddingLength??"—"}</dd><dt>Attention heads</dt><dd>{localModel.attentionHeads??"—"}</dd><dt>KV heads</dt><dd>{localModel.kvHeads??"—"}</dd><dt>Key dimension</dt><dd>{localModel.keyLength??"—"}</dd><dt>Value dimension</dt><dd>{localModel.valueLength??"—"}</dd><dt>GGUF file type</dt><dd>{localModel.fileType??"—"}</dd><dt>Параметры</dt><dd>{localModel.parameterCount??"—"}</dd></dl><small>Отсутствующие скалярные метаданные не вычисляются по имени файла.</small></details>}
     </Panel>
     <Panel id="chat-thread" title="Диалог" action={<span className="chip">{sessionId?"Локальная сессия":"Новый разговор"}</span>}>
       {chatSessionControls}
       <div ref={threadRef} className="chat-thread" role="log" aria-label="Сообщения диалога" onScroll={event=>{const el=event.currentTarget;followThread.current=el.scrollHeight-el.scrollTop-el.clientHeight<64;}}>
         {persistedEntries.map(renderTurn)}
         {dialoguePage?.nextCursor&&<button disabled={pageBusy||generating} onClick={()=>void loadDialoguePage(dialoguePage.nextCursor)}>Следующие сообщения</button>}
         {recentEntries.map(renderTurn)}
         {livePrompt&&!threadEntries.some(entry=>entry.generationId===liveGenerationId)&&<div className="chat-turn"><article className="chat-message user"><small>{livePrompt.startsWith(continuationPrefix)?"Продолжение ответа":"Вы"}</small><p>{livePrompt.startsWith(continuationPrefix)?"Продолжить":livePrompt}</p></article><article className="chat-message assistant"><small>{generating?(stopBusy?"Остановка…":"Генерация ответа…"):"Модель · "+(liveCompletion.label??turnStateLabel[liveTerminal??""]??"Завершено")}</small><Reply raw={continuationProjection(livePrompt,liveText,generating)} streaming={generating} state={liveTerminal} finishReason={metricFields(nativeMetrics).finish_reason}/></article></div>}
         {threadEntries.length===0&&!livePrompt&&<div className="chat-welcome"><h3>{localModel?"Начните разговор":"Выберите локальную GGUF"}</h3><p>История хранится на этом компьютере.</p></div>}
       </div>
       {generationError&&<p role="alert" className="chat-error">{generationError}</p>}
       {historyError&&<p className="chat-error" role="status">{historyError}</p>}
       {!!(copyText.answer||copyText.reasoning)&&!generating&&!savedLive&&<button onClick={()=>void copyReply(copyText)}>{copyText.answer.trim()?"Скопировать ответ":"Копировать размышления"}</button>}
       {!generating&&livePrompt&&(liveCompletion.notice||liveTerminal==="cancelled")&&copyText.answer.trim()&&<button disabled={!canContinue} onClick={()=>continueAnswer(livePrompt,copyText.answer)}>Продолжить ответ</button>}
       {!generating&&livePrompt&&liveCompletion.notice&&!copyText.answer.trim()&&<button onClick={()=>{setPromptText(continuationQuestion(livePrompt));setInferenceSettings(old=>({...old,responseMode:"fast"}));}}>Подготовить быстрый повтор</button>}
       {composer}
     </Panel>
   </div>
   <aside className="chat-resources">
     <Panel id="chat-metrics" title="Runtime" action={<button onClick={()=>setTelemetryOpen(v=>!v)} aria-expanded={telemetryOpen}>{telemetryOpen?"Скрыть":"Показать"}</button>}>
       {telemetryOpen&&<><dl><dt>Устройство</dt><dd>{metricsFields.device||"—"}</dd><dt>GPU-слои (попытка)</dt><dd>{metricsFields.gpu_layers_requested??"—"}</dd><dt>GPU-слои (отчёт загрузчика)</dt><dd>{metricsFields.gpu_layers_reported?.trim()&&metricsFields.gpu_layers_reported_total?.trim()?metricsFields.gpu_layers_reported+" / "+metricsFields.gpu_layers_reported_total:"Не подтверждено"}</dd><dt>Буфер модели GPU / RAM</dt><dd>{metricsFields.gpu_model_buffer_mib?.trim()?metricsFields.gpu_model_buffer_mib+" МиБ":"—"} / {metricsFields.host_model_buffer_mib?.trim()?metricsFields.host_model_buffer_mib+" МиБ":"—"}</dd><dt>Слоёв в модели</dt><dd>{metricsFields.model_layers??"—"}</dd><dt>Лимит ответа</dt><dd>{metricsFields.output_token_limit??"—"}</dd><dt>Режим ответа</dt><dd>{metricsFields.response_policy==="fast_qwen"?"Быстрый — шаблон Qwen":metricsFields.response_policy==="fast_unsupported"?"Не поддерживается":metricsFields.response_policy==="model_default"?"По умолчанию":"—"}</dd><dt>История (пар)</dt><dd>{metricsFields.history_turns_used??"—"}</dd><dt>Загрузка GGUF</dt><dd>{metricsFields.warm_model==="1"?"Повторно используется":metricsFields.model_load_ms?metricsFields.model_load_ms+" мс":"—"}</dd></dl><small>VRAM — последний замер занятой памяти всего устройства, не отдельного процесса. После завершения или Stop показан последний замер, а не текущая загрузка. Отчёт загрузчика показывает число слоёв по llama.cpp (может включать выходной слой), не фактическую загрузку GPU. Неизвестные данные не заменяются запросом.</small>{vram&&vram.used/vram.total>=0.98&&<p className="muted">VRAM почти заполнена. Для сравнения скорости попробуйте контекст 2048 и 56 или 60 GPU-слоёв; измерьте в новой сессии на том же запросе.</p>}</>}
     </Panel>
     <Panel id="chat-hardware" title="Ресурсы" action={refreshAction}><HardwareDetails hardware={hardware}/></Panel>
     <Panel id="chat-plugins" title="Плагины Visual"><div className="plugin-row"><strong>drmRender</strong><small>{active.render.profile}</small></div><div className="plugin-row"><strong>drmEvolutionEngine</strong><small>Лаборатория</small></div><button onClick={()=>openSettings("performance")}>Performance Inspector</button></Panel>
   </aside>
 </div>;
 const panels:Record<PanelId,ReactNode>={
 console:<Panel id="console" title={names.console} action={<span className="chip">{localModel?inferenceSettings.backend==="cpu"?"CPU":inferenceSettings.backend==="vulkan"?"Vulkan (запрошен)":"Авто: GPU/CPU":"Выбор GGUF"}</span>}>{modelSetup}{sessionControls}{historyDetails}{composer}</Panel>,
 hardware:<Panel id="hardware" title={effective.workspace.mergeResources?"Ресурсы и система":names.hardware} action={refreshAction}><HardwareDetails hardware={hardware}/>{effective.workspace.mergeResources&&!effective.workspace.hidden.includes("status")&&<><hr/>{systemDetails}</>}</Panel>,
 status:<Panel id="system" title={names.status}>{systemDetails}</Panel>,
 plugins:<Panel id="plugins" title={names.plugins}><div className="plugin-row"><div><strong>drmRender</strong><small>Профиль Visual: {active.render.profile}</small></div><span className="chip">DOM / SVG</span></div><div className="plugin-row"><div><strong>drmEvolutionEngine</strong><small>Изолированное сравнение конфигураций</small></div><span className="chip">Лаборатория</span></div><button onClick={()=>openSettings("performance")}>Performance Inspector</button><RenderMonitor ram={ram} sample={hardware} mode={active.render.profile}/><p className="muted">drmRender: реальные поверхности в этой панели. drmEvolutionEngine: только лабораторный адаптер; live host не подключён.</p></Panel>};
 return <div ref={shell} className={"visual-shell density-"+skin.density+(skin.motion?" motion":"")+(effective.render.profile==="economy"?" economy":"")} style={style}>
  <header className="topbar"><div className="brand"><div className="logo" aria-hidden="true">drm</div><div><h1>drmLLMstudio</h1></div></div><span className="branch-label">{status?.appVersion??"—"} · Portable · Preview</span><button type="button" onClick={()=>void togglePreviews()} aria-expanded={previewsOpen} disabled={previewsBusy} title="Список опубликованных Preview-релизов">{previewsBusy?"Превью…":"Превью"}</button><button type="button" onClick={()=>void updatePortable()} disabled={updateBusy||generating} className="update-action" title="Проверить обновление, установить и перезапустить приложение">{updateBusy?"Обновление…":availableUpdate?"Обновить до "+updateLabel(availableUpdate):"Обновить приложение"}</button><button className="search" onClick={()=>{setQuery("");setPaletteOpen(true)}}>⌕ Поиск команд <kbd>Ctrl+K</kbd></button><button onClick={()=>setDrawer(v=>!v)} aria-expanded={drawer}>Уведомления <span className="count">{visibleEvents.filter(e=>e.level!=="info").length}</span></button><button onClick={()=>openSettings()}>Настройки</button></header>{previewsOpen&&<section className="preview-panel" aria-label="Preview-обновления"><div className="section-title"><h2>Preview-обновления</h2><button onClick={()=>setPreviewsOpen(false)} aria-label="Закрыть превью">×</button></div>{previews===null?<p className="muted">Загрузка…</p>:previews.length===0?<p className="muted">Опубликованных Preview нет.</p>:<ul>{previews.map(pv=><li key={pv.tag}><b>{pv.tag}</b>{pv.prerelease?<small> превью</small>:<small> стабильный</small>} <small>{pv.name} · {pv.publishedAt.slice(0,10)}</small> <button type="button" disabled={updateBusy||generating} onClick={()=>void updatePortable(pv.tag)}>Установить</button></li>)}</ul>}</section>}
  <div className="workspace"><aside className="sidebar" aria-label="Навигация"><nav><button aria-current={page==="chat"?"page":undefined} onClick={()=>setPage("chat")}>▣ Чат</button><button aria-current={page==="overview"?"page":undefined} onClick={()=>setPage("overview")}>◈ Обзор</button><button onClick={()=>{setPage("overview");void refresh()}} disabled={status?.state!=="ready"||busy}>▤ Ресурсы</button><button onClick={()=>openSettings("performance")}>◫ Производительность</button><button onClick={()=>openSettings("layout")}>⊞ Компоновка</button><button onClick={()=>openSettings("accessibility")}>✓ Аудит</button><button aria-current={page==="settings"?"page":undefined} onClick={()=>openSettings()}>⚙ Настройки</button></nav></aside>
  <main className={"content page-"+page}><div className="page-title"><div><h2>{page==="chat"?"Чат":page==="overview"?"Центр управления":"Настройки интерфейса"}</h2></div><div className="page-actions">{page!=="settings"?<><button onClick={()=>void refreshStatus()}>Статус</button></>:<><button onClick={()=>setPreview(v=>!v)} aria-pressed={preview}>{preview?"Закрыть preview":"Предпросмотр"}</button><button onClick={apply} className="primary" disabled={applying}>Применить</button></>}</div></div>
  {page==="chat"?chatWorkspace:page==="overview"?<><div className="metrics"><Metric name="Runtime" value={status?.state??"—"} detail="Состояние Core"/><Metric name="CPU" value={hardware?.logicalCpus??"—"} detail={hardware?"Логических ядер":"Паспорт не запрошен"}/><Metric name="RAM" value={gib(hardware?.ramTotalBytes)} detail={ram===null?"Нет снимка":"Занято "+ram.toFixed(1)+"%"} progress={ram}/><Metric name="GPU" value={hardware?.gpus?.length??"—"} detail="Число адаптеров"/><Metric name="LLM" value={status?.inferenceAvailable?"Доступен":"—"} detail="Генерация не подключена"/></div>
  <div className="panel-grid">{effective.workspace.order.filter(id=>!effective.workspace.hidden.includes(id)&&!(effective.workspace.mergeResources&&id==="status"&&!effective.workspace.hidden.includes("hardware"))).map(id=><div className="panel-slot" key={id} style={{"--padding":resolveComponent(effective.component,effectiveOverrides,id).cardPadding+"px","--radius":resolveComponent(effective.component,effectiveOverrides,id).cardRadius+"px"} as CSSProperties}>{panels[id]}</div>)}</div></>:<Settings overrides={draftOverrides} setOverrides={setDraftOverrides} activeOverrides={overrides} tab={tab} setTab={setTab} draft={draft} setDraft={setDraft} active={active} findings={findings} audit={()=>inspect(draft,preview)} message={message} setMessage={setMessage} restore={restore} canRestore={previous!==null} reset={reset} measuring={measuring} benchmark={benchmark} measure={()=>void measure()} saveFile={saveFile}/>}
  </main>{drawer&&<aside className="notification-drawer" aria-label="Уведомления"><div className="section-title"><h2>Требует внимания</h2><button onClick={()=>setDrawer(false)} aria-label="Закрыть уведомления">×</button></div><div aria-live="polite">{visibleEvents.length===0?<p className="muted">Нет событий по выбранной политике.</p>:visibleEvents.map(e=><article className={"event "+e.level} key={e.id}><small>{e.time} · {e.source} · {e.level}</small><p>{e.message}</p></article>)}</div></aside>}</div>
  <div className="bottom-dock">
    <section className="watchdog" aria-label="Консоль событий">
      {consoleOpen&&<div id="desktop-event-log" className="event-log" role="log" aria-label="События приложения" aria-live="polite">{events.length===0?<p>Нет событий.</p>:events.map(e=><div key={e.id} className={e.level}><time>{e.time}</time> <b>{e.level.toUpperCase()}</b> [{e.source}] {e.message}</div>)}</div>}
      <button className="console-toggle" aria-expanded={consoleOpen} aria-controls={consoleOpen?"desktop-event-log":undefined} onClick={()=>setConsoleOpen(v=>!v)}>{consoleOpen?"▾":"▸"} Консоль / События <span className="muted">{events.length}</span></button>
    </section>
    <footer className="status-bar" aria-label="Строка состояния приложения" tabIndex={0}>
      <span className="status-version">drmLLMstudio · {status?.appVersion??"—"} Portable</span>
      <span title="Состояние локального ядра"><i className="status-dot" data-ready={status?.state==="ready"}/>Core: {status?.state??"unavailable"}</span>
      <span title="Этап текущей или последней генерации">{runtimeStage}</span>
      <span title="Backend из последнего нативного замера, не выбранный режим Auto">Backend: <strong>{footerBackend}</strong></span>
      <span title="Токены в секунду декодирования; после завершения — итоговый замер"><strong>{footerRate}</strong> т/с</span>
      <span title="Число сгенерированных токенов в последнем замере">Токены: {footerTokens}{metricsFields.output_token_limit?"/"+metricsFields.output_token_limit:""}</span>
      <span title="Последний замер занятой VRAM всего устройства, не отдельного процесса">VRAM: {footerVram}</span>
      <span title="Последний аппаратный снимок занятой и общей системной RAM">RAM: {footerRam}</span>
      <span title="Настроенный размер контекста и лимит ответа">Контекст: {inferenceSettings.context}</span><span title="Последнее измерение устройства">{metricsFields.device||"Устройство: —"}</span>
      <span role="status" aria-live="polite" className="status-update">{updateMessage??status?.updateResult??(availableUpdate?"Доступно: "+updateLabel(availableUpdate):"Preview · проверка при запуске и по кнопке")}</span>
      <span title="Тема оформления и профиль рабочего пространства">{preview?"Предпросмотр":skin.name} · {effective.workspace.profile}</span>
    </footer>
  </div>
  <dialog ref={paletteDialog} onClose={e=>{if(!e.currentTarget.open)setPaletteOpen(false)}} onCancel={()=>setPaletteOpen(false)}><div className="section-title"><h2>Палитра команд</h2><button onClick={()=>setPaletteOpen(false)} aria-label="Закрыть палитру">×</button></div><input autoFocus aria-label="Поиск команды" placeholder="Поиск локальной команды" value={query} onChange={e=>setQuery(e.target.value)}/><div className="command-list">{commands.filter(c=>c.name.toLowerCase().includes(query.toLowerCase())).map(c=><button key={c.name} disabled={c.disabled} onClick={()=>{setPaletteOpen(false);c.run()}}>{c.name}</button>)}</div><p className="muted">Локальные команды и обновление Portable по нажатию.</p></dialog>
 </div>;
}
const root=document.getElementById("root");if(!root)throw Error("Missing root");createRoot(root).render(<App/>);
