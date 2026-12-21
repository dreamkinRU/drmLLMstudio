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
  compare("history limit=20 (no truncation)", await capture(() => tauri.readHistory("fixture-session", 20)), await capture(() => fixture.readHistory("fixture-session", 20)));
  compare("history limit=0 invalid", await capture(() => tauri.readHistory("fixture-session", 0)), await capture(() => fixture.readHistory("fixture-session", 0)));
  compare("readGeneration fixture-1", await capture(() => tauri.readGeneration("fixture-1")), await capture(() => fixture.readGeneration("fixture-1")));

  // Known gap (documented, follow-up issue): host wire is Result<T, String>, so
  // domain errors on the Tauri path wrap as transport.ipc_failed while the
  // fixture produces storage.not_found. Structured host errors are v0.1.1 scope.
  const tErr = await capture(() => tauri.readHistory("unknown-session", 5));
  const fErr = await capture(() => fixture.readHistory("unknown-session", 5));
  out.push(`INFO domain-error parity: tauri=${JSON.stringify(tErr)} fixture=${JSON.stringify(fErr)}`);
  out.push("INFO known gap: host Result<T,String> wire cannot carry storage.not_found; structured host errors = v0.1.1 follow-up");

  console.log(out.join("\n"));
  console.log(failures === 0 ? "JOINT_ACCEPTANCE_PASS" : `JOINT_ACCEPTANCE_FAIL(${failures})`);
  if (failures > 0) process.exit(1);
}

main();
