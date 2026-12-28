import { invoke } from "@tauri-apps/api/core";

export type ObsLevel = "info" | "warn" | "error";
export type ObsSeverity = "info" | "warn" | "critical";

export interface ObsEvent {
  seq: number;
  tsUnixMs: number;
  kind: string;
  level: ObsLevel;
  correlationId: string;
  message: string;
  fields: Record<string, unknown>;
}

export interface ActiveAlert {
  name: string;
  metric: string;
  op: string;
  threshold: number;
  value: number;
  severity: ObsSeverity;
  builtin: boolean;
}

export interface ObsSnapshot {
  metrics: {
    uptimeSec: number;
    counters: Record<string, number>;
    gauges: Record<string, number>;
    eventsLen: number;
  };
  alerts: { ok: boolean; active: ActiveAlert[]; checked: number; atUnixMs: number };
  events: ObsEvent[];
}

export async function readObsSnapshot(eventLimit?: number): Promise<ObsSnapshot> {
  return invoke<ObsSnapshot>("read_obs_snapshot", {
    eventLimit: eventLimit ?? 100,
  });
}

export async function emitObsEvent(
  kind: string,
  message: string,
  level: ObsLevel,
): Promise<number> {
  return invoke<number>("emit_obs_event", { kind, message, level });
}
