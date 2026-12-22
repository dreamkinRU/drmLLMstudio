// Joint acceptance (ADAPTER_CONTRACT.md §6): the same scenarios through the
// Tauri adapter (IPC mocked with real host semantics, see mock-tauri.mjs) and
// the browser fixture must produce identical results. Errors compare by
// code/category/retry; messages are implementation-specific (fixture marked).
import { createTauriAdapter } from "../../src/adapters/tauri-adapter.ts";
import { createFixtureAdapter } from "../../../../packages/visual/adapter-fixture.ts";

async function main() {
  const tauri = createTauriAdapter();
  const fixture = createFixtureAdapter();
  const out: string[] = [];
  let failures = 0;

  const normalize = (v: unknown) => {
    const r = v as { ok?: unknown; err?: { code?: string; category?: string; retry?: string } };
    if (r && r.err) return { err: { code: r.err.code, category: r.err.category, retry: r.err.retry } };
    return v;
  };
  const compare = (name: string, a: unknown, b: unknown) => {
    const ok = JSON.stringify(normalize(a)) === JSON.stringify(normalize(b));
    if (!ok) failures++;
    out.push(`${ok ? "PASS" : "FAIL"} ${name}`);
    if (!ok) out.push(`  tauri:   ${JSON.stringify(normalize(a))}\n  fixture: ${JSON.stringify(normalize(b))}`);
  };
  const capture = async (fn: () => Promise<unknown>) => {
    try {
      return { ok: await fn() };
    } catch (e) {
      return { err: e as { code?: string } };
    }
  };

  compare("readStatus", await capture(() => tauri.readStatus()), await capture(() => fixture.readStatus()));
  compare("readHardware", await capture(() => tauri.readHardware()), await capture(() => fixture.readHardware()));
  compare("history limit=2 page1", await capture(() => tauri.readHistory("fixture-session", 2)), await capture(() => fixture.readHistory("fixture-session", 2)));
  const t1 = await tauri.readHistory("fixture-session", 2);
  const f1 = await fixture.readHistory("fixture-session", 2);
  compare(
    "history limit=2 page2 (cursor)",
    await capture(() => tauri.readHistory("fixture-session", 2, t1.nextCursor ?? undefined)),
    await capture(() => fixture.readHistory("fixture-session", 2, f1.nextCursor ?? undefined)),
  );
  compare("history limit=0 invalid", await capture(() => tauri.readHistory("fixture-session", 0)), await capture(() => fixture.readHistory("fixture-session", 0)));
  compare("history limit=21 invalid", await capture(() => tauri.readHistory("fixture-session", 21)), await capture(() => fixture.readHistory("fixture-session", 21)));
  compare("history limit=2.5 non-integer", await capture(() => tauri.readHistory("fixture-session", 2.5)), await capture(() => fixture.readHistory("fixture-session", 2.5)));
  compare("readGeneration fixture-1", await capture(() => tauri.readGeneration("fixture-1")), await capture(() => fixture.readGeneration("fixture-1")));
  compare("readGeneration fixture-45 (last)", await capture(() => tauri.readGeneration("fixture-45")), await capture(() => fixture.readGeneration("fixture-45")));

  // Host-level pagination: 45 records, host page fixed at 20. Both sides must
  // agree AND hit the expected absolute cursors (identical-but-wrong is a failure).
  const expect = (name: string, cond: boolean) => {
    if (!cond) failures++;
    out.push(`${cond ? "PASS" : "FAIL"} ${name}`);
  };
  const tPage1 = await tauri.readHistory("fixture-session", 20);
  const fPage1 = await fixture.readHistory("fixture-session", 20);
  compare("history limit=20 page1 of 45", { ok: tPage1 }, { ok: fPage1 });
  expect("page1: 20 entries, cursor fixture-20 (tauri)", tPage1.entries.length === 20 && tPage1.nextCursor === "fixture-20");
  expect("page1: 20 entries, cursor fixture-20 (fixture)", fPage1.entries.length === 20 && fPage1.nextCursor === "fixture-20");
  const tPage2 = await tauri.readHistory("fixture-session", 20, tPage1.nextCursor ?? undefined);
  const fPage2 = await fixture.readHistory("fixture-session", 20, fPage1.nextCursor ?? undefined);
  compare("history limit=20 page2 (host cursor)", { ok: tPage2 }, { ok: fPage2 });
  expect("page2: cursor fixture-40 (tauri)", tPage2.nextCursor === "fixture-40");
  expect("page2: cursor fixture-40 (fixture)", fPage2.nextCursor === "fixture-40");
  const tPage3 = await tauri.readHistory("fixture-session", 20, tPage2.nextCursor ?? undefined);
  const fPage3 = await fixture.readHistory("fixture-session", 20, fPage2.nextCursor ?? undefined);
  compare("history limit=20 page3 (tail of 5)", { ok: tPage3 }, { ok: fPage3 });
  expect("page3: 5 entries, null cursor (tauri)", tPage3.entries.length === 5 && tPage3.nextCursor === null);
  expect("page3: 5 entries, null cursor (fixture)", fPage3.entries.length === 5 && fPage3.nextCursor === null);

  // Client-side truncation inside one host page + recomputed cursor.
  const t7 = await tauri.readHistory("fixture-session", 7);
  const f7 = await fixture.readHistory("fixture-session", 7);
  compare("history limit=7 truncation page1", { ok: t7 }, { ok: f7 });
  expect("limit=7: 7 entries, recomputed cursor fixture-7 (tauri)", t7.entries.length === 7 && t7.nextCursor === "fixture-7");
  expect("limit=7: 7 entries, cursor fixture-7 (fixture)", f7.entries.length === 7 && f7.nextCursor === "fixture-7");
  compare(
    "history limit=7 page2 (recomputed cursor)",
    await capture(() => tauri.readHistory("fixture-session", 7, t7.nextCursor ?? undefined)),
    await capture(() => fixture.readHistory("fixture-session", 7, f7.nextCursor ?? undefined)),
  );

  // Host-structured errors must have exact fixture code/category/retry parity.
  compare("missing session preserves domain error",
    await capture(() => tauri.readHistory("unknown-session", 5)),
    await capture(() => fixture.readHistory("unknown-session", 5)));
  compare("unknown cursor preserves domain error",
    await capture(() => tauri.readHistory("fixture-session", 5, "invalid-cursor")),
    await capture(() => fixture.readHistory("fixture-session", 5, "invalid-cursor")));
  compare("unknown generation preserves domain error",
    await capture(() => tauri.readGeneration("nonexistent")),
    await capture(() => fixture.readGeneration("nonexistent")));
  const transport = await capture(() => tauri.readGeneration("__transport_failure__"));
  expect("unstructured reject remains transport.ipc_failed",
    transport.err?.code === "transport.ipc_failed" &&
    transport.err?.category === "transport" && transport.err?.retry === "manual");

  console.log(out.join("\n"));
  console.log(failures === 0 ? "JOINT_ACCEPTANCE_PASS" : `JOINT_ACCEPTANCE_FAIL(${failures})`);
  if (failures > 0) process.exit(1);
}

main();
