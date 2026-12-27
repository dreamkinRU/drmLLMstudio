// Platform-neutral dependency contract for Desktop UI and Visual hooks.
import type { CoreAdapter } from "../../../packages/visual/adapter";
import type { CancelGenerationParams, CancelGenerationResult, HistoryEntry, PerformanceSnapshot } from "../../../packages/contracts/enums.generated";
import type { LocalModel, ModelCandidate, InferenceSettings } from "./models/plan";
import type { UpdateResult, PreviewRelease } from "./platform/updates";
import type { DisconnectStream, LocalDelta, LocalTerminal, NativeMetrics } from "./localStream";

export interface ChatServices {
  core: CoreAdapter;
  isNativeHost(): boolean;
  createSession(sessionId: string): Promise<string>;
  listSessions(): Promise<string[]>;
  readLegacyHistory(sessionId: string, limit: number, after: string | null): Promise<HistoryEntry[]>;
  selectLocalModel(path: string): Promise<LocalModel>;
  listLocalModels(directory: string): Promise<ModelCandidate[]>;
  configureLocalInference(settings: InferenceSettings): Promise<InferenceSettings>;
  generateLocal(sessionId: string, prompt: string): Promise<CancelGenerationParams>;
  cancelGeneration(identity: CancelGenerationParams, operationId: string): Promise<CancelGenerationResult>;
  readPerformance(): Promise<PerformanceSnapshot>;
  checkPortableUpdate(): Promise<UpdateResult>;
  listPreviewReleases(): Promise<PreviewRelease[]>;
  updatePortable(tag?: string): Promise<UpdateResult>;
  onUpdateProgress(callback: (payload: string) => void): Promise<() => void>;
  saveTextFile(name: string, content: string): Promise<string>;
  connectLocalStream(callbacks: {
    delta(payload: LocalDelta): void;
    metrics(payload: NativeMetrics): void;
    terminal(payload: LocalTerminal): void;
  }): Promise<DisconnectStream>;
}
