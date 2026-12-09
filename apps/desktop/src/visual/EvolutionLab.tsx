import React,{useEffect,useRef,useState} from "react";
import type {DrmEvolutionEngine,RecordEntry,Snapshot} from "../../../../packages/visual/plugins/drmevolution/src/index";
export function EvolutionLab(){
 const alive=useRef(true),engine=useRef<DrmEvolutionEngine|null>(null),running=useRef(false);
 const [busy,setBusy]=useState(false),[rows,setRows]=useState<RecordEntry[]>([]),[snapshot,setSnapshot]=useState<Snapshot|null>(null),[error,setError]=useState("");
 useEffect(()=>{alive.current=true;const visibility=()=>{if(document.hidden)engine.current?.cancel()};document.addEventListener("visibilitychange",visibility);return()=>{alive.current=false;engine.current?.cancel();document.removeEventListener("visibilitychange",visibility)}},[]);
 async function run(){
  if(running.current||document.hidden)return;running.current=true;setBusy(true);setError("");setRows([]);setSnapshot(null);
  try{
   const [{DrmEvolutionEngine,MemoryStore},{createDemoAdapter}]=await Promise.all([import("../../../../packages/visual/plugins/drmevolution/src/index"),import("../../../../packages/visual/plugins/drmevolution/src/demo-adapter")]);
   if(!alive.current||document.hidden)return;
   const store=new MemoryStore(),adapter=createDemoAdapter(store,"isolated desktop JS fixture");
   // This is a demo-domain readiness signal, NOT measured Core resource pressure.
   const e=new DrmEvolutionEngine({store,pressure:()=>({idle:!document.hidden,generating:false,modelLoading:false,fraction:0}),policy:{autoApply:true,maxCycleMs:15000,maxCandidates:3},namespace:"visual.demo.evolution"});
   engine.current=e;e.register(adapter);const unsubscribe=e.subscribe(record=>{if(alive.current)setRows(old=>[...old,record])});
   try{await new Promise<void>(r=>window.setTimeout(r,0));if(!alive.current||document.hidden)return;await e.runCycle(adapter.id);if(alive.current)setSnapshot(await adapter.snapshot())}finally{unsubscribe();e.cancel();engine.current=null}
  }catch(e){if(alive.current)setError(e instanceof Error?e.message:"Не удалось завершить испытания")}finally{running.current=false;if(alive.current)setBusy(false)}
 }
 return <section className="panel setting-block" data-audit="evolution-lab"><div className="section-title"><h2>drmEvolutionEngine · автономная лаборатория</h2><span className="chip">Изолированный fixture</span></div><div className="panel-body"><p>Оригинальный движок поиска, сравнения, автоматического применения и повторной проверки. Все изменения ограничены временной конфигурацией демонстрационного алгоритма.</p><div className="button-row"><button disabled={busy} onClick={()=>void run()}>{busy?"Испытания…":"Запустить цикл Evolution"}</button><button disabled={!busy} onClick={()=>engine.current?.cancel()}>Остановить</button></div>{error&&<p role="alert" className="error">{error}</p>}{snapshot&&<p role="status">Конфигурация fixture: {String(snapshot.config.lookup)} / batch {String(snapshot.config.batch)} · ревизия {snapshot.revision}</p>}{rows.map(r=><article key={r.id} className="event"><strong>{r.status}</strong><p>{String(r.candidate.lookup)} / batch {String(r.candidate.batch)}</p>{r.comparison&&<small>Выигрыш: {(r.comparison.gain*100).toFixed(2)}% · победы {r.comparison.wins}</small>}<small>{r.reason}</small></article>)}<p className="muted">Ручной запуск лаборатории, автоматическое внедрение только в fixture. Данные pressure относятся к демонстрационному домену, не к Core. История и транзакции в памяти. Не включать постоянный production-цикл до появления измеряемого host-контракта и устойчивого хранения.</p></div></section>;
}
