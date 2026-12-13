import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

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
  stage = "complete";
  await getCurrentWindow().setTitle("DRM_CANCEL_DENIED_PASS");
}

void probe().catch(async error => {
  document.body.textContent = String(error);
  await getCurrentWindow().setTitle("DRM_CANCEL_PROBE_FAIL_" + stage);
});
