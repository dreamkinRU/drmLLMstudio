import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { connectLocalStream } from "./localStream";
import type { LocalDelta, LocalTerminal, NativeMetrics } from "./localStream";

type Identity = {generationId:string;sessionId:string;streamEpoch:string};
const matches = (id:Identity, event:Identity) =>
  id.generationId===event.generationId && id.sessionId===event.sessionId && id.streamEpoch===event.streamEpoch;

let stage = "bootstrap";
async function rejected(
  args: Record<string, unknown>, expected: string,
): Promise<void> {
  let failed = false;
  try {
    await invoke("cancel_generation", args);
  } catch (error) {
    failed = true;
    if (!String(error).includes(expected)) {
      throw Error("wrong cancellation denial at " + stage + ": " + String(error));
    }
  }
  if (!failed) {
    throw Error("unowned cancellation unexpectedly acknowledged at " + stage);
  }
}

async function probe(): Promise<void> {
  const status = await invoke<{state: string; inferenceAvailable: boolean}>("read_status");
  if (status.state !== "ready" || status.inferenceAvailable !== false) {
    throw Error("unexpected inference admission state");
  }
  stage = "unowned-session";
  await rejected({
    sessionId: "probe-session", generationId: "probe-generation",
    streamEpoch: "probe-epoch", operationId: "cancel-1",
  }, "Denied");
  stage = "invalid-identity";
  await rejected({
    sessionId: "", generationId: "probe-generation",
    streamEpoch: "probe-epoch", operationId: "cancel-2",
  }, "invalid cancellation identity");
  stage = "foreign-session";
  await rejected({
    sessionId: "foreign-session", generationId: "probe-generation",
    streamEpoch: "probe-epoch", operationId: "cancel-3",
  }, "Denied");
  // Exercise the same three native event subscriptions as production before
  // selecting a model. No frontend event emission or mocked Tauri callbacks.
  stage = "stream-listen";
  const deltas:LocalDelta[]=[];
  const metrics:NativeMetrics[]=[];
  const terminals:LocalTerminal[]=[];
  const disconnect=await connectLocalStream({
    delta:payload=>deltas.push(payload),
    metrics:payload=>metrics.push(payload),
    terminal:payload=>terminals.push(payload)
  });
  try {
    stage = "stream-select-model";
    await invoke("select_local_model",{path:"C:/drm-webview-probe/stories260K.gguf"});
    await invoke("configure_local_inference",{settings:{backend:"cpu",context:2048,maxNewTokens:128,threads:4,gpuLayers:1024}});
    const sessionId=await invoke<string>("create_session",{sessionId:"webview-event-positive"});
    stage = "stream-generate";
    const prompt="Once upon a time";
    const identity=await invoke<Identity>("generate_local",{sessionId,prompt});
    if(identity.sessionId!==sessionId)throw Error("wrong generation identity");
    stage = "stream-terminal";
    const deadline=Date.now()+30000;
    let terminal=terminals.find(event=>matches(identity,event));
    while(!terminal && Date.now()<deadline) {
      await new Promise(resolve=>setTimeout(resolve,50));
      terminal=terminals.find(event=>matches(identity,event));
    }
    if(!terminal || terminal.state!=="completed" || terminal.error) {
      throw Error("terminal missing or failed: "+JSON.stringify(terminal));
    }
    stage = "stream-text-metrics";
    const reply=deltas.filter(event=>matches(identity,event)).map(event=>event.text).join("");
    if(!reply.trim() || !metrics.some(event=>matches(identity,event) && event.report.length>0)) {
      throw Error("real delta or metrics absent");
    }
    stage = "stream-final-metrics";
    const final=metrics.filter(event=>matches(identity,event)).map(event=>event.report)
      .reverse().find(report=>report.includes("decode_ms="));
    const fields=Object.fromEntries((final??"").split("\n").filter(line=>line.includes("=")).map(line=>[line.slice(0,line.indexOf("=")),line.slice(line.indexOf("=")+1)]));
    if(!final || fields.backend!=="cpu" || !Number.isFinite(Number(fields.generated_tokens)) || Number(fields.generated_tokens)<=0 || !fields.tokens_per_second || !Number.isFinite(Number(fields.tokens_per_second)) || Number(fields.tokens_per_second)<=0 || !fields.decode_ms || !Number.isFinite(Number(fields.decode_ms)) || Number(fields.decode_ms)<0) {
      throw Error("Missing measured final CPU throughput: "+String(final));
    }
    stage = "stream-sqlite";
    const record=await invoke<{prompt:string;text:string;state:string}>("read_generation",{generationId:identity.generationId});
    if(record.prompt!==prompt || record.text!==reply || record.state!=="completed")throw Error("persisted reply mismatch");
  } finally {
    const priorStage=stage;
    stage="stream-unlisten";
    await disconnect();
    stage=priorStage;
  }
  stage = "complete";
  await getCurrentWindow().setTitle("DRM_CANCEL_DENIED_PASS");
}

void probe().catch(async error => {
  document.body.textContent = String(error);
  await getCurrentWindow().setTitle(("DRM_CANCEL_PROBE_FAIL_" + stage + " " + String(error)).slice(0,200));
});
