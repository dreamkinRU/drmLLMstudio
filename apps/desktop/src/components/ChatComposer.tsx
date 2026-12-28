import type { Dispatch, SetStateAction } from "react";
import type { CancelGenerationParams } from "../../../../packages/contracts/enums.generated";
import type { InferenceSettings, LocalModel } from "../models/plan";
import { metricFields } from "../chatPresentation";
export function ChatComposer({inferenceSettings,setInferenceSettings,nativeMetrics,localModel,generating,updateBusy,streamWaiting,promptText,setPromptText,selectedModelPath,modelPath,modelBusy,sessionsBusy,activeGeneration,stopBusy,onSend,onStop}:{
 inferenceSettings:InferenceSettings; setInferenceSettings:Dispatch<SetStateAction<InferenceSettings>>;
 nativeMetrics:string|null;localModel:LocalModel|null;generating:boolean;updateBusy:boolean;streamWaiting:boolean;
 promptText:string;setPromptText:Dispatch<SetStateAction<string>>;selectedModelPath:string;modelPath:string;modelBusy:boolean;sessionsBusy:boolean;
 activeGeneration:CancelGenerationParams|null;stopBusy:boolean;onSend:()=>Promise<void>;onStop:()=>Promise<void>;
}){
 return <div className="chat-composer-dock"><div className="history-controls">
   <label>Режим ответа <select aria-label="Режим ответа" value={inferenceSettings.responseMode} disabled={!localModel||generating||updateBusy}
      onChange={event=>setInferenceSettings(old=>({...old,responseMode:event.target.value as InferenceSettings["responseMode"]}))}>
     <option value="model_default">Как настроена модель</option><option value="fast">Быстрый ответ (совместимые Qwen)</option>
   </select></label>
   {inferenceSettings.responseMode==="fast"&&<small className="muted">Без размышлений в совместимом шаблоне; модель может не выполнить режим.</small>}
   {metricFields(nativeMetrics).response_policy==="fast_unsupported"&&<small role="status">Быстрый режим не поддерживается этим шаблоном; применена настройка модели.</small>}
 </div><div className="composer">
   <textarea value={promptText} onChange={event=>setPromptText(event.target.value)}
     onKeyDown={event=>{if(event.key==="Enter"&&!event.shiftKey&&!event.nativeEvent.isComposing){event.preventDefault();void onSend();}}}
     disabled={!localModel||generating||updateBusy||streamWaiting}
     aria-label={localModel?"Ввод сообщения":"Ввод сообщения недоступен"}
     placeholder={localModel?"Введите вопрос для GGUF · Enter — отправить, Shift+Enter — новая строка":"Выберите локальный GGUF"}/>
   <button onClick={()=>void onSend()}
     disabled={!localModel||selectedModelPath!==modelPath.trim()||!promptText.trim()||generating||updateBusy||streamWaiting||modelBusy||sessionsBusy}>
     {streamWaiting?"Подключение…":generating?"Генерация…":"Отправить"}
   </button><button onClick={()=>void onStop()} disabled={!activeGeneration||stopBusy} title={activeGeneration?"Запросить остановку текущей генерации":"Нет активной подтверждённой генерации"} aria-label="Остановить генерацию">{stopBusy?"Остановка…":"Стоп"}</button></div></div>;
}
