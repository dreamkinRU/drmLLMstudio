const MODEL='HuggingFaceTB/SmolLM2-135M-Instruct';
const REV='a91318be21aeaf0879874faa161dcb40c68847e9';
let generator, lib, busy=false;
const send=(type,data={})=>postMessage({type,...data});
self.onmessage=async({data})=>{
 if(busy)return;
 busy=true;
 try{
  if(data.type==='load'){
   const t=performance.now();
   if(data.backend==='webgpu'){
    const adapter=await navigator.gpu?.requestAdapter();
    if(!adapter?.features.has('shader-f16'))throw Error('WebGPU shader-f16 недоступен. Выберите WASM.');
   }
   lib=await import('https://cdn.jsdelivr.net/npm/@huggingface/transformers@3.8.1');
   lib.env.allowLocalModels=false;lib.env.useBrowserCache=true;
   // One WASM thread avoids requiring cross-origin isolation on GitHub Pages.
   lib.env.backends.onnx.wasm.numThreads=1;
   generator=await lib.pipeline('text-generation',MODEL,{revision:REV,device:data.backend,dtype:data.backend==='webgpu'?'q4f16':'q8',progress_callback:p=>send('progress',{file:p.file||'',status:p.status,progress:Number.isFinite(p.progress)?p.progress:null})});
   send('ready',{init:(performance.now()-t)/1000});
  }else if(data.type==='generate'){
   if(!generator)throw Error('Модель не загружена');
   const start=performance.now();let first=null,streamed='';
   const streamer=new lib.TextStreamer(generator.tokenizer,{skip_prompt:true,skip_special_tokens:true,callback_function:chunk=>{if(!chunk)return;streamed+=chunk;if(first===null)first=(performance.now()-start)/1000;send('chunk',{chunk,first});}});
   const output=await generator(data.messages,{max_new_tokens:data.maxTokens,do_sample:data.temperature>0,...(data.temperature>0?{temperature:data.temperature,top_p:data.topP}:{}),return_full_text:false,streamer});
   const value=output[0]?.generated_text;
   let text=typeof value==='string'?value:Array.isArray(value)?value.at(-1)?.content:'';
   if(typeof text!=='string'||!text.trim())text=streamed;
   const total=(performance.now()-start)/1000;
   send('done',{text,first,total,speed:total>0?Array.from(text).length/total:null});
  }
 }catch(e){send('error',{message:e?.message||String(e)});}
 finally{busy=false;}
};