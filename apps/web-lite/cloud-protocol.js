export function catalogModels(models) {
 if (!Array.isArray(models)) throw Error('Неизвестный формат каталога');
 return models.filter(model => model && ['openai','anthropic','gemini'].includes(model.provider)
   && typeof model.id === 'string' && model.id.length > 0 && model.id.length <= 160).slice(0,150);
}

export async function* events(body){
 if(!body)throw Error('Поток отсутствует');
 const reader=body.getReader(),decoder=new TextDecoder();let buffer='',data=[];
 function line(s){if(s.endsWith('\r'))s=s.slice(0,-1);if(!s){if(data.length){const value=data.join('\n');data=[];return value;}return null;}if(s.startsWith('data:'))data.push(s.slice(5).replace(/^ /,''));return null;}
 try{while(true){const {done,value}=await reader.read();if(done){buffer+=decoder.decode();break;}buffer+=decoder.decode(value,{stream:true});if(buffer.length>1048576)throw Error('Слишком большое событие');let i;while((i=buffer.indexOf('\n'))>=0){const s=buffer.slice(0,i);buffer=buffer.slice(i+1);const v=line(s);if(v!==null)yield v;}if(data.reduce((n,x)=>n+x.length,0)>1048576)throw Error('Слишком большое событие');}if(buffer){const v=line(buffer);if(v!==null)yield v;}const v=line('');if(v!==null)yield v;}finally{try{await reader.cancel();}catch{}reader.releaseLock();}
}
export function normalize(provider,d){
 if(d.error||d.type==='error')throw Error('Ошибка провайдера во время генерации');
 const n={text:'',done:false,usage:{},reason:''};
 if(provider==='openai'){
  if(d.type==='response.output_text.delta'||d.type==='response.refusal.delta')n.text=typeof d.delta==='string'?d.delta:'';
  if(d.type==='response.failed')throw Error('OpenAI: генерация не завершена');
  if(['response.completed','response.incomplete'].includes(d.type)){n.done=true;n.reason=d.type==='response.incomplete'?'incomplete':'completed';const u=d.response?.usage||{};n.usage={input:u.input_tokens,output:u.output_tokens,total:u.total_tokens};}
 }else if(provider==='anthropic'){
  if(d.type==='content_block_delta'&&d.delta?.type==='text_delta')n.text=d.delta.text||'';
  if(d.type==='content_block_start'&&d.content_block?.type==='text')n.text=d.content_block.text||'';
  if(d.type==='message_start')n.usage={input:d.message?.usage?.input_tokens,output:d.message?.usage?.output_tokens};
  if(d.type==='message_delta'){n.usage={output:d.usage?.output_tokens};n.reason=d.delta?.stop_reason||'';}
  if(d.type==='message_stop')n.done=true;
 }else if(provider==='gemini'){
  if(d.promptFeedback?.blockReason)throw Error('Gemini отклонил запрос');
  const c=d.candidates?.[0];n.text=(c?.content?.parts||[]).filter(p=>!p.thought&&typeof p.text==='string').map(p=>p.text).join('');
  if(c?.finishReason&&c.finishReason!=='FINISH_REASON_UNSPECIFIED'){n.done=true;n.reason=c.finishReason;}
  const u=d.usageMetadata||{};n.usage={input:u.promptTokenCount,output:u.candidatesTokenCount,total:u.totalTokenCount,thinking:u.thoughtsTokenCount};
 }else throw Error('Неизвестный провайдер');
 return n;
}
export function gatewayOrigin(value){const u=new URL(value.trim());if(u.protocol!=='https:'||u.username||u.password||u.pathname!=='/'||u.search||u.hash)throw Error('Укажите HTTPS origin своего шлюза, без пути и параметров');return u.origin;}
