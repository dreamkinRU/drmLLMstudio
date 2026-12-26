import { invoke } from "@tauri-apps/api/core";
import type { CancelGenerationParams, CancelGenerationResult, PerformanceSnapshot } from "../../../../packages/contracts/enums.generated";
import type { InferenceSettings, LocalModel, ModelCandidate } from "../models/plan";

export const selectLocalModel = (path: string): Promise<LocalModel> =>
  invoke<LocalModel>("select_local_model", { path });

export const listLocalModels = (directory: string): Promise<ModelCandidate[]> =>
  invoke<ModelCandidate[]>("list_local_models", { directory });

export const configureLocalInference = (settings: InferenceSettings): Promise<InferenceSettings> =>
  invoke<InferenceSettings>("configure_local_inference", { settings });

export const generateLocal = (sessionId: string, prompt: string): Promise<CancelGenerationParams> =>
  invoke<CancelGenerationParams>("generate_local", { sessionId, prompt });

export const cancelGeneration = (generation: CancelGenerationParams, operationId: string): Promise<CancelGenerationResult> =>
  invoke<CancelGenerationResult>("cancel_generation", { ...generation, operationId });

export const readPerformance = (): Promise<PerformanceSnapshot> =>
  invoke<PerformanceSnapshot>("read_performance");
