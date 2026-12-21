import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = path => readFileSync(new URL("../../../apps/desktop/src/" + path, import.meta.url), "utf8");

test("read-only diagnostic commands have a single desktop adapter", () => {
  const app = source("main.tsx");
  const chat = source("hooks/useChat.ts");
  const sessions = source("hooks/useSessions.ts");
  assert.ok(app.split("\n").length < 200, "main.tsx is a thin composition root");
  assert.match(chat, /function useChat/);
  assert.match(chat, /async function startGeneration/);
  assert.match(chat, /deliverTerminal/);
  assert.match(sessions, /function useSessions/);
  assert.match(sessions, /async function loadDialoguePage/);
  assert.doesNotMatch(chat + sessions, /@tauri-apps\/api|\binvoke\s*\(/);
  for (const command of ["read_status", "read_hardware"]) {
    assert.ok(!app.includes(command));
    assert.equal(source("adapters/tauri-adapter.ts").split('"'+command+'"').length - 1, 1);
  }
});

test("extracted presentation and model planning have no direct Tauri calls", () => {
  for (const file of ["models/plan.ts","chat/continuation.ts","chat/Reply.tsx",
    "visual/metrics.tsx","visual/hardware.tsx","platform/updates.ts"]) {
    assert.doesNotMatch(source(file), /@tauri-apps|__TAURI|\binvoke\b/, file);
  }
});
