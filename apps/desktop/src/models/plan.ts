import type { HardwarePassport as Hardware } from "../../../../packages/contracts/enums.generated";

export type LocalModel = {name:string;sizeBytes:string;sha256:string;mode:string;architecture?:string|null;contextLength?:number|null;layers?:number|null;embeddingLength?:number|null;attentionHeads?:number|null;kvHeads?:number|null;keyLength?:number|null;valueLength?:number|null;fileType?:number|null;parameterCount?:number|null;visionCandidates?:string[]};
export type CatalogMetadata = {adapter:"ollama"|"huggingFace"|"lmStudio";name:string|null;revision:string|null;architecture:string|null;contextLength:number|null;layers:number|null;parameterCount:string|null;fileType:number|null;quantization:string|null;declaredSha256:string|null;declaredSizeBytes:string|null};
export type ModelCandidate = {name:string;path:string;sizeBytes:string;catalog?:CatalogMetadata|null};
export type InferenceSettings = {backend:"cpu"|"auto"|"vulkan";context:number;maxNewTokens:number;threads:number;gpuLayers:number;responseMode:"model_default"|"fast"};
// Conservative planning only: file size is a weight proxy, not a measured allocation.
export function inferencePlan(model:LocalModel,hardware:Hardware,backend:InferenceSettings["backend"]){
 const positive=(v:unknown)=>typeof v==="number"&&Number.isSafeInteger(v)&&v>0;
 const safeProduct=(values:number[]):number|null=>{
  let result=1;
  for(const value of values){
   result*=value;
   if(!Number.isSafeInteger(result))return null;
  }
  return result;
 };
 const weights=Number(model.sizeBytes),ram=Number(hardware.ramAvailableBytes);
 if(!positive(weights)||!positive(ram))return null;
 const arch=model.architecture?.toLowerCase()??"";
 // Only conventional attention architectures; hybrid/recurrent models need native measurements.
 const conventional=["llama","qwen2","mistral"].includes(arch);
 // qwen3 includes hybrid variants: never assume every layer has a conventional KV cache.
 const {layers,kvHeads,attentionHeads,embeddingLength}=model;
 const dim=positive(attentionHeads)&&positive(embeddingLength)&&(embeddingLength! % attentionHeads!) === 0?embeddingLength!/attentionHeads!:0;
 const key=model.keyLength??dim,value=model.valueLength??dim;
 const geometry=conventional&&positive(layers)&&positive(kvHeads)&&positive(key)&&positive(value);
 let perToken:number|null=null;
 if(geometry){
  const dimension=key+value;
  if(!Number.isSafeInteger(dimension))return null;
  perToken=safeProduct([2,layers!,kvHeads!,dimension]);
  if(perToken===null)return null;
 }
 let gpuCapacity=0,gpuCapacityOverflow=false;
 for(const gpu of hardware.gpus??[]){
  if(gpu.software)continue;
  const value=Number(gpu.dedicatedBytes);
  if(!Number.isSafeInteger(value)||value<0)continue;
  if(!Number.isSafeInteger(gpuCapacity+value)){gpuCapacityOverflow=true;break;}
  gpuCapacity+=value;
 }
 if(gpuCapacityOverflow)gpuCapacity=0;
 // Dedicated capacity is not free VRAM. Reserve 25% plus 1 GiB for other allocations.
 const gpuBudget=backend==="cpu"?0:Math.max(0,Math.floor(gpuCapacity*.75)-2**30);
 const ramBudget=Math.max(0,Math.floor(ram*.8)-2**30);
 if(!Number.isSafeInteger(gpuBudget)||!Number.isSafeInteger(ramBudget))return null;
 const limit=Math.min(32768,model.contextLength??2048);
 for(const context of [32768,16384,8192,4096,2048].filter(c=>c<=limit&&(perToken!==null||c<=2048))){
   const kv=perToken===null?null:perToken*context;
   if(kv!==null&&!Number.isSafeInteger(kv))continue;
   // Unknown KV: no automatic GPU placement or memory-fit claim.
   if(kv===null)return {context,gpuLayers:0,kv,ram:weights,vram:0,uncertain:true};
   let gpuLayers=0;
   if(positive(layers)){
    const requested=Math.floor(Math.max(0,gpuBudget-kv)/weights*layers!);
    if(!Number.isSafeInteger(requested))continue;
    gpuLayers=Math.max(0,Math.min(layers!,requested));
   }
   const scaledWeights=weights*gpuLayers;
   if(!Number.isSafeInteger(scaledWeights))continue;
   const gpuWeights=positive(layers)?Math.ceil(scaledWeights/layers!):0;
   const vram=gpuLayers>0?gpuWeights+kv:0;
   const host=weights-gpuWeights+(gpuLayers===0?kv:0);
   if(!Number.isSafeInteger(gpuWeights)||!Number.isSafeInteger(vram)||!Number.isSafeInteger(host)||host<0)continue;
   if(host<=ramBudget&&vram<=gpuBudget)return {context,gpuLayers,kv,ram:host,vram,uncertain:false};
 }
 return null;
}
export const isModelPath = (path:string) => /\.gguf$/i.test(path) || /(?:^|[\\/])sha256-[a-f0-9]{64}$/i.test(path);
const modelMutationMarkers = ["GGUF изменился после регистрации SHA-256", "Повторная проверка SHA-256 не выполнена: Changed"];
export function isModelMutationError(error:unknown){
 const message=error instanceof Error?error.message:String(error);
 return modelMutationMarkers.some(marker=>message.includes(marker));
}
