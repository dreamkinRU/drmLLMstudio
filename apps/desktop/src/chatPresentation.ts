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
  for(const line of (report??"").split(/\r?\n/)){
    const i=line.indexOf("=");if(i>0)fields[line.slice(0,i)]=line.slice(i+1);
  }
  return fields;
}
export function mergeMetricReport(previous:string|null,latest:string):string {
  const prior=metricFields(previous),incoming=metricFields(latest);
  const backendChanged=!!incoming.backend?.trim()&&!!prior.backend?.trim()&&incoming.backend!==prior.backend;
  // A backend transition invalidates the prior device and performance sample.
  const merged:Record<string,string>=Object.assign(Object.create(null),backendChanged?{}:prior);
  for(const [key,value] of Object.entries(incoming)){
    if(!backendChanged&&value.trim()===""&&merged[key]?.trim())continue;
    merged[key]=value;
  }
  return Object.entries(merged).map(([k,v])=>k+"="+v).join("\n");
}
export function measuredVram(fields:Record<string,string>):{used:number;total:number}|null {
  if(fields.backend!=="vulkan"||!fields.gpu_total_bytes?.trim()||!fields.gpu_free_bytes?.trim())return null;
  const total=Number(fields.gpu_total_bytes),free=Number(fields.gpu_free_bytes);
  return Number.isSafeInteger(total)&&total>0&&Number.isSafeInteger(free)&&free>=0&&free<=total?{used:total-free,total}:null;
}
export type DialoguePage<T>={entries:T[];nextCursor:string|null};
const terminalStates=new Set(["completed","cancelled","failed","interrupted"]);
export function mergeDialoguePage<T extends {generationId:string;state:string}>(previous:DialoguePage<T>|null,incoming:DialoguePage<T>,append:boolean):DialoguePage<T> {
  // A stale page may arrive after Stop. Never replace a durable terminal
  // record with an earlier phase of the same generation.
  const prior=new Map(previous?.entries.map(item=>[item.generationId,item]));
  const page=new Map<string,T>();
  for(const item of incoming.entries){
    const id=item.generationId;
    const known=page.get(id)??prior.get(id);
    page.set(id,known&&terminalStates.has(known.state)&&!terminalStates.has(item.state)?known:item);
  }
  const entries=Array.from(page.values());
  if(!previous)return {...incoming,entries};
  if(append){
    for(const [id,item] of page)prior.set(id,item);
    return {entries:Array.from(prior.values()),nextCursor:incoming.nextCursor};
  }
  // SQLite read_history is ascending rowid (after is an exclusive cursor).
  // Preserve a previously loaded contiguous tail when refreshing its prefix.
  const samePrefix=entries.every((item,i)=>previous.entries[i]?.generationId===item.generationId);
  if(!incoming.nextCursor||!samePrefix||previous.entries.length<=entries.length)return {...incoming,entries};
  return {entries:[...entries,...previous.entries.slice(entries.length)],
    nextCursor:previous.nextCursor??previous.entries.at(-1)!.generationId};
}

/** Remove only an exact, substantial suffix/prefix overlap. Raw SQLite text is unchanged. */
export function continuationDisplay(previous:string,next:string):string {
  const a=previous.trimEnd(), b=next.trimStart();
  for(let n=Math.min(a.length,b.length,8192);n>=24;n--){
    if(a.slice(-n)===b.slice(0,n))return b.slice(n).trimStart();
  }
  return next;
}
export const continuationPrefix="Продолжи предыдущий ответ с места остановки, не повторяя написанное. Исходный вопрос: ";
export const continuationSeparator="\nПоследний фрагмент ответа:\n";
export function continuationQuestion(prompt:string):string {
  if(!prompt.startsWith(continuationPrefix))return prompt;
  const end=prompt.indexOf(continuationSeparator,continuationPrefix.length);
  return end<0?prompt:prompt.slice(continuationPrefix.length,end);
}
export function continuationProjection(prompt:string,raw:string,streaming=false):string {
  if(streaming||!prompt.startsWith(continuationPrefix))return raw;
  const end=prompt.indexOf(continuationSeparator,continuationPrefix.length);
  if(end<0)return raw;
  const previous=prompt.slice(end+continuationSeparator.length);
  const {answer,reasoning}=presentReply(raw);
  const clean=continuationDisplay(previous,answer);
  return clean===answer?raw:reasoning?"<think>"+reasoning+"</think>"+clean:clean;
}

export function sessionErrorMessage(error: unknown): string {
  if (typeof error === "string" && error.trim()) return error;
  if (error && typeof error === "object") {
    const { message, code } = error as { message?: unknown; code?: unknown };
    const detail = typeof message === "string" ? message.trim() : "";
    const id = typeof code === "string" ? code.trim() : "";
    if (detail && id) return detail + " (" + id + ")";
    if (detail || id) return detail || id;
  }
  return "Неизвестная ошибка";
}
