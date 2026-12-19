import { listen } from "@tauri-apps/api/event";

export type LocalDelta = {generationId:string;sessionId:string;streamEpoch:string;text:string;persistedSeq:string};
export type LocalTerminal = {generationId:string;sessionId:string;streamEpoch:string;state:string;error:string|null};
export type NativeMetrics = {generationId:string;sessionId:string;streamEpoch:string;report:string};
export type DisconnectStream = () => Promise<void>;

/** The real desktop and the Windows WebView acceptance use the same subscription.
 * No frontend emission permission is required: all payloads originate in Rust. */
export async function connectLocalStream(callbacks:{
  delta:(payload:LocalDelta)=>void;
  metrics:(payload:NativeMetrics)=>void;
  terminal:(payload:LocalTerminal)=>void;
}):Promise<DisconnectStream> {
  const handles:Array<()=>void>=[];
  const disconnect=async()=>{
    const results=await Promise.allSettled(handles.splice(0).map(async stop=>{await stop();}));
    const failure=results.find(result=>result.status==="rejected");
    if(failure?.status==="rejected")throw failure.reason;
  };
  let event="local-generation-delta";
  try{
    handles.push(await listen<LocalDelta>(event,message=>callbacks.delta(message.payload)));
    event="local-generation-metrics";
    handles.push(await listen<NativeMetrics>(event,message=>callbacks.metrics(message.payload)));
    event="local-generation-terminal";
    handles.push(await listen<LocalTerminal>(event,message=>callbacks.terminal(message.payload)));
    return disconnect;
  }catch(error){
    // If the second or third registration fails, dispose of the partial set
    // before allowing another attempt. Never silently leave duplicate handlers.
    try{await disconnect();}
    catch(cleanupError){throw Error(event+": "+String(error)+"; отключение: "+String(cleanupError));}
    throw Error(event+": "+String(error));
  }
}
