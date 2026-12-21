import type { HistoryRecord } from "../../../../packages/contracts/enums.generated";
import { presentReply, replyCompletion, continuationProjection, continuationPrefix } from "../chatPresentation";
import { Reply } from "../chat/Reply";
const stateLabels:Record<string,string>={completed:"Завершено",cancelled:"Остановлено",failed:"Ошибка",interrupted:"Прервано",finished:"Завершено",streaming:"Генерация",created:"Подготовка",stopping:"Остановка"};
export function SavedTurn({entry,finishReason,latestSaved,generating,canContinue,onCopy,onContinue}:{
 entry:HistoryRecord; finishReason?:string; latestSaved:boolean; generating:boolean; canContinue:boolean;
 onCopy:(reply:ReturnType<typeof presentReply>)=>void; onContinue:(question:string,answer:string)=>void;
}){
 const displayText=continuationProjection(entry.prompt,entry.text);
 const reply=presentReply(displayText);
 const completion=replyCompletion(entry.text,entry.state,finishReason);
 return <div className="chat-turn"><article className="chat-message user"><small>{entry.prompt.startsWith(continuationPrefix)?"Продолжение ответа":"Вы"}</small><p>{entry.prompt.startsWith(continuationPrefix)?"Продолжить":entry.prompt}</p></article><article className="chat-message assistant"><small>Модель · {completion.label??stateLabels[entry.state]??entry.state}</small><Reply raw={displayText} state={entry.state} finishReason={finishReason}/>{!generating&&(reply.answer.trim()||reply.reasoning)&&<button className="copy-saved" onClick={()=>onCopy(reply)}>{reply.answer.trim()?"Копировать":"Копировать размышления"}</button>}{latestSaved&&reply.answer.trim()&&["completed","finished","cancelled","interrupted"].includes(entry.state)&&<button disabled={!canContinue} onClick={()=>onContinue(entry.prompt,reply.answer)}>Продолжить ответ</button>}</article></div>;
}
