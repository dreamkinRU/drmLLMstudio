import React,{useEffect,useRef,useState} from "react";
import {DrmRenderPlugin,DEFAULT_PROFILE} from "../../../../packages/visual/plugins/drmrender/src/index";
import type {Config} from "../../../../packages/visual/runtime.mjs";
type Props={ram:number|null;sample:object|null;mode:Config["render"]["profile"]};
type Report=ReturnType<DrmRenderPlugin["getMetrics"]>;
export function RenderMonitor({ram,sample,mode}:Props){
 const text=useRef<HTMLDivElement>(null),chart=useRef<HTMLDivElement>(null),engine=useRef<DrmRenderPlugin|null>(null);
 const points=useRef<{x:number;y:number}[]>([]),last=useRef<object|null>(null),sequence=useRef(0);
 const [report,setReport]=useState<Report|null>(null),[error,setError]=useState(""),[count,setCount]=useState(0),[range,setRange]=useState<{min:number;max:number}|null>(null);
 useEffect(()=>{
  if(!text.current||!chart.current)return;
  const plugin=new DrmRenderPlugin();engine.current=plugin;
  try{
   plugin.mount({id:"ram-value",kind:"text",element:text.current,priority:1,backend:"dom"});
   plugin.mount({id:"ram-series",kind:"svg",element:chart.current,priority:2,backend:"svg"});
   setReport(plugin.getMetrics());
  }catch(e){setError(e instanceof Error?e.message:"Renderer unavailable");plugin.shutdown();engine.current=null}
  return ()=>{engine.current=null;plugin.shutdown();last.current=null};
 },[]);
 useEffect(()=>{
  const plugin=engine.current;if(!plugin)return;
  try{plugin.setProfile({...DEFAULT_PROFILE,mode,worker:false,allowVisibleChanges:false})}catch(e){setError(String(e))}
 },[mode]);
 useEffect(()=>{
  const plugin=engine.current;if(!plugin)return;
  try{
   if(sample&&sample!==last.current&&ram!==null&&Number.isFinite(ram)&&ram>=0&&ram<=100){
    last.current=sample;points.current=[...points.current,{x:++sequence.current,y:ram}].slice(-60);
    plugin.updatePressure({ram:ram/100,timestamp:performance.now()});
   }
   plugin.update("ram-value",{kind:"text",text:ram===null?"Нет аппаратного снимка":ram.toFixed(1)+"% системной RAM занято"});
   const p=points.current;setCount(p.length);
   if(p.length){const ys=p.map(x=>x.y),min=Math.min(...ys),max=Math.max(...ys);setRange({min,max});}
   // SVG scales the observed range; values are samples, not a time series at uniform intervals.
   plugin.update("ram-series",{kind:"svg",points:p,label:"Последовательность аппаратных снимков RAM, "+p.length+" значений"});
  }catch(e){setError(String(e))}
 },[ram,sample]);
 return <section className="render-monitor" aria-label="drmRender Monitor">
  <div className="button-row"><strong>drmRender · активные поверхности</strong><span className="chip">{mode}</span></div>
  {error&&<p role="alert" className="error">{error}</p>}
  <div ref={text} className="render-value" aria-hidden="true"/>
  <p className="muted">{ram===null?"Снимок памяти отсутствует.":ram.toFixed(1)+"% RAM занято — последний аппаратный снимок."}</p>
  <div ref={chart} className="render-chart" hidden={count<2}/>
  <small>{count} / 60 снимков{range?" · диапазон "+range.min.toFixed(1)+"–"+range.max.toFixed(1)+"%":""}. Порядок снимков, не равномерное время; шкала SVG по наблюдаемому диапазону.</small>
  <button disabled={!engine.current} onClick={()=>{const e=engine.current;if(e)setReport(e.getMetrics())}}>Обновить метрики отрисовки</button>
  {report&&<dl><dt>Поверхности</dt><dd>{report.surfaceCount}</dd><dt>Измерения планировщика</dt><dd>{report.samples}</dd><dt>P95 работы планировщика</dt><dd>{report.samples?report.p95.toFixed(3)+" мс":"Нет данных"}</dd><dt>Ошибки</dt><dd>{report.errors}</dd><dt>Backend</dt><dd>{report.activeBackends.map(b=>b.backend??"unavailable").join(" / ")}</dd></dl>}
  <small>Измерения самого плагина, не FPS, CPU/GPU, VRAM или LLM throughput. Worker выключен до отдельной проверки сборки.</small>
 </section>;
}
