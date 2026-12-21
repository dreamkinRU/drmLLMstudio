import { invoke } from "@tauri-apps/api/core";

export const createSession = (sessionId: string): Promise<string> =>
  invoke<string>("create_session", { sessionId });

export const listSessions = (): Promise<string[]> =>
  invoke<string[]>("list_sessions");
