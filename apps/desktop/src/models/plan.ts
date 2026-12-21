import type { HardwarePassport as Hardware } from "../../../../packages/contracts/enums.generated";

export type LocalModel = {name:string;sizeBytes:string;mode:string;architecture?:string|null;contextLength?:number|null;layers?:number|null;embeddingLength?:number|null;attentionHeads?:number|null;kvHeads?:number|null;keyLength?:number|null;valueLength?:number|null;fileType?:number|null;parameterCount?:number|null;visionCandidates?:string[]};
export type ModelCandidate = {name:string;path:string;sizeBytes:string};
export type InferenceSettings = {backend:"cpu"|"auto"|"vulkan";context:number;maxNewTokens:number;threads:number;gpuLayers:number;responseMode:"model_default"|"fast"};
// Conservative planning only: file size is a weight proxy, not a measured allocation.
export function inferencePlan(model:LocalModel,hardware:Hardware,backend:InferenceSettings["backend"]){
 const positive=(v:unknown)=>typeof v==="number"&&Number.isSafeInteger(v)&&v>0;
 const weights=Number(model.sizeBytes),ram=Number(hardware.ramAvailableBytes);
 if(!positive(weights)||!positive(ram))return null;
 const arch=model.architecture?.toLowerCase()??"";
 // Only conventional attention architectures; hybrid/recurrent models need native measurements.
 const conventional=["llama","qwen2","mistral"].includes(arch);
 // qwen3 includes hybrid variants: never assume every layer has a conventional KV cache.
 const {layers,kvHeads,attentionHeads,embeddingLength}=model;
 const dim=positive(attentionHeads)&&positive(embeddingLength)&&(embeddingLength! % attentionHeads!) === 0?embeddingLength!/attentionHeads!:0;
 const key=model.keyLength??dim,value=model.valueLength??dim;
 const perToken=conventional&&positive(layers)&&positive(kvHeads)&&positive(key)&&positive(value)?2*layers!*kvHeads!*(key+value):null;
 const gpuCapacity=Math.max(0,...(hardware.gpus??[]).filter(g=>!g.software).map(g=>Number(g.dedicatedBytes)||0));
 // Dedicated capacity is not free VRAM. Reserve 25% plus 1 GiB for other allocations.
 const gpuBudget=backend==="cpu"?0:Math.max(0,Math.floor(gpuCapacity*.75)-2**30);
 const ramBudget=Math.max(0,Math.floor(ram*.8)-2**30);
 const limit=Math.min(32768,model.contextLength??2048);
 for(const context of [32768,16384,8192,4096,2048].filter(c=>c<=limit&&(perToken!==null||c<=2048))){
   const kv=perToken===null?null:perToken*context;
   // Unknown KV: no automatic GPU placement or memory-fit claim.
   if(kv===null)return {context,gpuLayers:0,kv,ram:weights,vram:0,uncertain:true};
   const gpuLayers=positive(layers)?Math.max(0,Math.min(layers!,Math.floor(Math.max(0,gpuBudget-kv)/weights*layers!))):0;
   const gpuWeights=positive(layers)?Math.ceil(weights*gpuLayers/layers!):0;
   const vram=gpuLayers>0?gpuWeights+kv:0;
   const host=weights-gpuWeights+(gpuLayers===0?kv:0);
   if(host<=ramBudget&&vram<=gpuBudget)return {context,gpuLayers,kv,ram:host,vram,uncertain:false};
 }
 return null;
}
export const isModelPath = (path:string) => /\.gguf$/i.test(path) || /(?:^|[\\/])sha256-[a-f0-9]{64}$/i.test(path);
