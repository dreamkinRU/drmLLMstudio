import type { InferenceSettings } from "../models/plan";
import { continuationPrefix, continuationQuestion, continuationSeparator } from "../chatPresentation";

// Conservative UTF-8 byte budget, not a tokenizer measurement.
export function continuationPrompt(question:string,answer:string,settings:InferenceSettings):string|null {
 const prefix=continuationPrefix;
 const separator=continuationSeparator;
 const budget=Math.max(0,settings.context-settings.maxNewTokens-512);
 const encoder=new TextEncoder();
 const clip=(value:string,limit:number,tail=false)=>{
   const chars=Array.from(value);if(tail)chars.reverse();
   let used=0;const kept:string[]=[];
   for(const ch of chars){const size=encoder.encode(ch).length;if(used+size>limit)break;used+=size;kept.push(ch);}
   return (tail?kept.reverse():kept).join("");
 };
 const available=Math.max(0,budget-encoder.encode(prefix+separator).length);
 const q=clip(continuationQuestion(question),Math.floor(available/3));
 const tail=clip(answer,available-encoder.encode(q).length,true);
 return q.trim()&&tail.trim()?prefix+q+separator+tail:null;
}
