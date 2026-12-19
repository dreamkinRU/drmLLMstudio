/** UI-only projection: raw model output stays untouched in SQLite and inference context. */
export function presentReply(raw:string, streaming=false):{answer:string; reasoning:string} {
  const leading=raw.trimStart();
  const tag="<think>";
  if(streaming&&tag.startsWith(leading.toLowerCase()))return {answer:"",reasoning:""};
  if(!leading.toLowerCase().startsWith(tag))return {answer:raw,reasoning:""};
  const rest=leading.slice(tag.length);
  const close=rest.toLowerCase().indexOf("</think>");
  if(close<0){
    // Hide an incomplete closing delimiter without hiding actual accumulated reasoning.
    const partial=streaming?rest.replace(/<(?:\/?(?:t(?:h(?:i(?:n(?:k)?)?)?)?)?)?$/i,""):rest;
    return {answer:"",reasoning:partial.trim()};
  }
  return {answer:rest.slice(close+8).trimStart(),reasoning:rest.slice(0,close).trim()};
}

/** Terminal transport success does not imply a usable answer. A native
 * finish reason is available only for the current turn; older saved replies
 * can be classified from text, not from guessed token budgets. */
export function replyCompletion(raw:string,state:string|null|undefined,finishReason?:string):{label:string|null;notice:string|null} {
  if(state!=="completed"&&state!=="finished")return {label:null,notice:null};
  const {answer,reasoning}=presentReply(raw);
  if(finishReason==="token_limit")return {label:"Лимит токенов",notice:answer.trim()
    ?"Достигнут лимит генерации. Ответ может быть неполным."
    :"Лимит токенов исчерпан; итоговый ответ не сформирован. Выберите быстрый режим для совместимой модели или увеличьте лимит токенов."};
  if(!answer.trim())return {label:"Ответ не сформирован",notice:reasoning
    ?"Модель завершила генерацию без итогового ответа. Попробуйте увеличить лимит токенов или задать короткий запрос."
    :"Модель завершила генерацию без текста ответа."};
  return {label:null,notice:null};
}

export function metricFields(report:string|null):Record<string,string> {
  const fields:Record<string,string>=Object.create(null);
  for(const line of (report??"").split("\n")){
    const i=line.indexOf("=");if(i>0)fields[line.slice(0,i)]=line.slice(i+1);
  }
  return fields;
}
export function mergeMetricReport(previous:string|null,latest:string):string {
  // Phase-only/unknown reports cannot erase earlier measured values.
  return Object.entries({...metricFields(previous),...metricFields(latest)}).map(([k,v])=>k+"="+v).join("\n");
}
export function measuredVram(fields:Record<string,string>):{used:number;total:number}|null {
  if(fields.backend!=="vulkan"||!fields.gpu_total_bytes?.trim()||!fields.gpu_free_bytes?.trim())return null;
  const total=Number(fields.gpu_total_bytes),free=Number(fields.gpu_free_bytes);
  return Number.isFinite(total)&&total>0&&Number.isFinite(free)&&free>=0&&free<=total?{used:total-free,total}:null;
}
export type DialoguePage<T>={entries:T[];nextCursor:string|null};
export function mergeDialoguePage<T extends {generationId:string}>(previous:DialoguePage<T>|null,incoming:DialoguePage<T>,append:boolean):DialoguePage<T> {
  const unique=(items:T[])=>Array.from(new Map(items.map(item=>[item.generationId,item])).values());
  if(!previous)return {...incoming,entries:unique(incoming.entries)};
  if(append)return {entries:unique([...previous.entries,...incoming.entries]),nextCursor:incoming.nextCursor};
  // SQLite read_history is ascending rowid (after is an exclusive cursor).
  // Preserve a previously loaded contiguous tail when refreshing its prefix.
  const samePrefix=incoming.entries.every((item,i)=>previous.entries[i]?.generationId===item.generationId);
  if(!incoming.nextCursor||!samePrefix||previous.entries.length<=incoming.entries.length)return {...incoming,entries:unique(incoming.entries)};
  return {entries:unique([...incoming.entries,...previous.entries.slice(incoming.entries.length)]),
    nextCursor:previous.nextCursor??previous.entries.at(-1)!.generationId};
}
