import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import type { CoreAdapter } from "../../../../packages/visual/adapter";
import type { CancelGenerationParams, HistoryEntry, HistoryPage, HistoryRecord } from "../../../../packages/contracts/enums.generated";
import type { Level } from "../../../../packages/visual/runtime.mjs";
import { readLocalPreference, saveLocalPreference } from "../platform/preferences";
import { mergeDialoguePage, sessionErrorMessage } from "../chatPresentation";
import type { ChatServices } from "../services";
type HistoryItem = HistoryEntry;
export type DisplayTurn = Pick<HistoryRecord, "generationId" | "sessionId" | "prompt" | "text"> & { state: string };
type SavedDialogue = HistoryRecord;
type DialoguePage = HistoryPage;
type ActiveGeneration = CancelGenerationParams;
type Params = {
 adapter: CoreAdapter;
 services: ChatServices;
 notify: (level: Level, source: string, message: string) => void;
 mounted: {current: boolean};
 generationStartingRef: {current: boolean};
 activeLocalRef: {current: ActiveGeneration | null};
 followThread: {current: boolean};
 threadRef: {current: HTMLDivElement | null};
 setGenerationError: Dispatch<SetStateAction<string | null>>;
 setLivePrompt: Dispatch<SetStateAction<string>>;
 setLiveText: Dispatch<SetStateAction<string>>;
 setLiveGenerationId: Dispatch<SetStateAction<string>>;
 setLiveTerminal: Dispatch<SetStateAction<string | null>>;
 setNativeMetrics: Dispatch<SetStateAction<string | null>>;
 liveText: string; livePrompt: string; liveGenerationId: string; liveTerminal: string | null;
 page: "chat" | "overview" | "settings" | "obs" | "voice" | "models"; generating: boolean;
};
export function useSessions({adapter,services,notify,mounted,generationStartingRef,activeLocalRef,followThread,threadRef,setGenerationError,setLivePrompt,setLiveText,setLiveGenerationId,setLiveTerminal,setNativeMetrics,liveText,livePrompt,liveGenerationId,liveTerminal,page,generating}: Params) {
 const coreAdapter=adapter;
 const { createSession: createNativeSession, listSessions: listNativeSessions,
   readLegacyHistory, isNativeHost } = services;
 const [sessionId,setSessionId]=useState(""),[sessions,setSessions]=useState<string[]|null>(null),[sessionsBusy,setSessionsBusy]=useState(false),[history,setHistory]=useState<HistoryItem[]|null>(null),[historyBusy,setHistoryBusy]=useState(false);
 const selectedSessionRef=useRef("");
 async function createSession(){
   if(sessionsBusy||generationStartingRef.current||activeLocalRef.current)return;
   const request=++sessionRequest.current;
   setSessionsBusy(true);
   try{
     const id=await createNativeSession(crypto.randomUUID());
     if(mounted.current&&sessionRequest.current===request){
       setSessions(previous=>Array.from(new Set([...(previous??[]),id])).sort());
       selectSession(id);
     }
   }catch(error){
     if(mounted.current&&sessionRequest.current===request)notify("error","Core","Не удалось создать сессию: "+sessionErrorMessage(error));
   }finally{
     if(mounted.current&&sessionRequest.current===request)setSessionsBusy(false);
   }
 }
 async function refreshSessions(){
   if(sessionsBusy)return;
   const request=++sessionRequest.current;
   setSessionsBusy(true);
   try{
     const result=await listNativeSessions();
     if(mounted.current&&sessionRequest.current===request)setSessions(result);
   }catch(error){
     if(mounted.current&&sessionRequest.current===request){setSessions(null);notify("error","Core","Список сессий недоступен: "+sessionErrorMessage(error));}
   }finally{
     if(mounted.current&&sessionRequest.current===request)setSessionsBusy(false);
   }
 }
 const [dialoguePage,setDialoguePage]=useState<DialoguePage|null>(null);
 const [historyError,setHistoryError]=useState<string|null>(null);
 const [recentTurns,setRecentTurns]=useState<DisplayTurn[]>([]);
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
   try { const result=await coreAdapter.readGeneration(id);
     if(mounted.current&&request===dialogueRequest.current&&selectedSessionRef.current===sessionId&&result.sessionId===sessionId&&result.generationId===id)setDialogue(result);
   } catch(error){if(mounted.current&&request===dialogueRequest.current&&selectedSessionRef.current===sessionId)notify("error","Core","Диалог недоступен: "+sessionErrorMessage(error));}
 }
 async function loadDialoguePage(after:string|null=null){
   if(!sessionId||generationStartingRef.current||activeLocalRef.current)return;
   const request=++pageRequest.current;
   setHistoryError(null);
   setPageBusy(true);
   try {
     const result=await coreAdapter.readHistory(sessionId,20,after??undefined);
     if(result.entries.some(entry=>entry.sessionId!==sessionId))throw Error("Core вернул историю другой сессии");
     if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId){
       setDialoguePage(previous=>mergeDialoguePage(previous,result,!!after));
     }
   } catch(error) {
     if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId){setHistoryError("Не удалось загрузить диалоги: "+sessionErrorMessage(error));notify("error","Core","Не удалось загрузить диалоги: "+sessionErrorMessage(error));}
   } finally {if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId)setPageBusy(false);}
 }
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
   setLivePrompt("");setLiveText("");setLiveGenerationId("");setLiveTerminal(null);setNativeMetrics(null);
   setHistory(null);
   setNextHistory(null);
   setHistoryBusy(false);
 }
 async function loadHistory(after:string|null=null){
   const id=sessionId.trim();
   if(historyBusy||!id)return;
   const request=++historyRequest.current;
   const current=()=>mounted.current&&historyRequest.current===request&&selectedSessionRef.current===id;
   setHistoryBusy(true);
   try{
     const result=await readLegacyHistory(id,101,after);
     if(current()){setHistory(result.slice(0,100));setNextHistory(result.length>100?result[99].generationId:null);notify("info","Core","История сессии "+id+": "+result.length+" генераций")}
   }catch{
     if(current()){setHistory(null);setNextHistory(null);notify("error","Core","Не удалось получить историю сессии "+id)}
   }finally{
     if(current())setHistoryBusy(false);
   }
 }
 // Restore only an existing, owned session returned by native storage.
 useEffect(()=>{
   if(!isNativeHost())return;
   let open=true;const request=++sessionRequest.current;
   void listNativeSessions().then(result=>{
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
   void coreAdapter.readHistory(sessionId,20).then(result=>{
     if(result.entries.some(entry=>entry.sessionId!==sessionId))throw Error("Core вернул историю другой сессии");
     if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId)setDialoguePage(previous=>mergeDialoguePage(previous,result,false));
   }).catch(error=>{
     if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId){setHistoryError("Диалоги недоступны: "+sessionErrorMessage(error));notify("error","Core","Диалоги недоступны: "+sessionErrorMessage(error));}
   }).finally(()=>{if(mounted.current&&pageRequest.current===request&&selectedSessionRef.current===sessionId)setPageBusy(false)});
   return ()=>{pageRequest.current++};
 },[page,sessionId,generating,notify]);
 // Read the exact completed record, not a reconstruction from fragment
 // counts. Keep it visible even when earlier history pages are not yet loaded.
 useEffect(()=>{
   if(!sessionId||!liveGenerationId||!liveTerminal||generating)return;
   const id=liveGenerationId,owner=sessionId;
   let open=true;
   void coreAdapter.readGeneration(id).then(record=>{
     if(!open||!mounted.current||selectedSessionRef.current!==owner||record.sessionId!==owner||record.generationId!==id)return;
     setRecentTurns(previous=>[...previous.filter(item=>item.generationId!==id),record]);
   }).catch(()=>{/* The live persisted fragments remain visible; page refresh retries storage. */});
   return ()=>{open=false;};
 },[sessionId,liveGenerationId,liveTerminal,generating]);
 return {sessionId,setSessionId,sessions,setSessions,sessionsBusy,history,setHistory,historyBusy,nextHistory,setNextHistory,selectedSessionRef,historyRequest,sessionRequest,dialoguePage,setDialoguePage,historyError,setHistoryError,recentTurns,setRecentTurns,pageBusy,setPageBusy,dialogue,setDialogue,createSession,refreshSessions,openDialogue,loadDialoguePage,selectSession,loadHistory};
}
