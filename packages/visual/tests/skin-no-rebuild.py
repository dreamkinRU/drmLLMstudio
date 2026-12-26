"""Runtime external skin import/restore on an already built Desktop fixture.

No build or Cargo command is run by this test. Model and dialogue results are
explicitly simulated IPC; native inference and SQLite require separate tests.
"""
import hashlib
import json
import os
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / "apps/desktop/dist"
PROFILE = ROOT / "packages/visual/themes/palette.drmskin"
FIXTURE = """window.__TAURI_INTERNALS__ = {
 transformCallback: (()=>{let id=0;return ()=>++id;})(), unregisterCallback:()=>{},
 invoke: async (cmd,args) => {
  (window.fixtureCalls ||= []).push({cmd,args});
  if (cmd === 'plugin:event|listen') return 1;
  if (cmd === 'plugin:event|unlisten') return null;
  if (cmd === 'read_status') return {state:'ready', modelRequired:false, inferenceAvailable:true};
  if (cmd === 'read_hardware') return {cpu:'Fixture',logicalCpus:8,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',gpus:[],os:'Fixture',architecture:'x86_64'};
  if (cmd === 'list_local_models') return [];
  if (cmd === 'select_local_model') return {name:'fixture.gguf',sizeBytes:'1048576',sha256:'a'.repeat(64),mode:'cpu'};
  if (cmd === 'list_sessions') return ['skin-session'];
  if (cmd === 'read_history') return [{generationId:'persisted-skin',state:'completed',persistedSeq:'1'}];
  if (cmd === 'read_dialogue_page') return {entries:[{generationId:'skin-dialogue',sessionId:args.sessionId,prompt:'Fixture prompt',text:'Fixture reply',state:'completed'}],nextCursor:null};
  if (cmd === 'check_portable_update') return {available:false};
  throw Error('Unsupported runtime fixture command: '+cmd);
 }};"""
MODEL_PATH = "C:/models/fixture.gguf"
DRAFT = "Сохранённый черновик сообщения"


def hashes():
    return {path.relative_to(DIST).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(DIST.rglob("*")) if path.is_file()}


def upload(page, profile, name):
    page.get_by_label("Импорт в черновик").set_input_files({
        "name": name, "mimeType": "application/json",
        "buffer": json.dumps(profile, ensure_ascii=False).encode("utf-8"),
    })


def main():
    report = {"environment": "Chromium fixture (not native)", "status": "FAIL", "checks": {}, "errors": []}
    server = None
    try:
        assert (DIST / "app.js").is_file(), "Build Desktop exactly once before test"
        report["sha256_before"] = hashes()
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(DIST)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with sync_playwright() as pw:
            browser = pw.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH", "/usr/bin/chromium"),
                                         headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
            report["browser"] = browser.version
            try:
                page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
                scripts, navigations = [], []
                page.on("pageerror", lambda error: report["errors"].append(str(error)))
                page.on("request", lambda request: scripts.append(urlsplit(request.url).path)
                        if urlsplit(request.url).path.endswith(".js") else None)
                page.on("framenavigated", lambda frame: navigations.append(frame.url)
                        if frame == page.main_frame else None)
                page.add_init_script(FIXTURE)
                page.goto(f"http://127.0.0.1:{server.server_port}/")
                page.get_by_role("button", name="◈ Обзор", exact=True).click()
                page.get_by_label("Путь к GGUF").fill(MODEL_PATH)
                page.get_by_role("button", name="Подключить GGUF").click()
                expect(page.get_by_text("fixture.gguf", exact=False).first).to_be_visible()
                page.get_by_role("button", name="Найти сессии").click()
                session = page.get_by_label("Локальная сессия")
                expect(session.locator("option")).to_have_count(2)
                session.select_option("skin-session")
                page.get_by_role("button", name="История", exact=True).click()
                expect(page.get_by_text("persisted-skin", exact=False)).to_be_visible()
                page.get_by_role("button", name="Диалоги", exact=True).click()
                page.get_by_role("button", name="Fixture prompt", exact=True).click()
                expect(page.get_by_text("Fixture reply", exact=True)).to_be_visible()
                page.get_by_label("Ввод сообщения", exact=True).fill(DRAFT)
                page.wait_for_load_state("networkidle")
                page.evaluate("window.__skinDocument = document")
                original_scripts, original_navigations = list(scripts), list(navigations)
                assert original_scripts.count("/app.js") == 1
                original_selects = page.evaluate("window.fixtureCalls.filter(x=>x.cmd==='select_local_model').length")
                page.get_by_role("button", name="Настройки", exact=True).click()
                shell = page.locator(".visual-shell")
                old_accent = shell.evaluate("el=>getComputedStyle(el).getPropertyValue('--accent').trim()")
                page.get_by_role("button", name="Экспорт / Импорт", exact=True).click()
                profile = json.loads(PROFILE.read_text(encoding="utf-8"))
                profile["skin"]["name"] = "Runtime fixture custom"
                profile["skin"]["palette"]["accent"] = "#9bdcff"
                assert profile["skin"]["palette"]["accent"] != old_accent
                upload(page, profile, "runtime-fixture.drmskin")
                expect(page.get_by_role("status").filter(has_text="Черновик изменён")).to_be_visible()
                expect(shell).to_have_css("--accent", old_accent)
                page.get_by_role("button", name="Применить", exact=True).click()
                expect(page.get_by_role("status").filter(has_text="Настройки применены")).to_be_visible()
                expect(shell).to_have_css("--accent", "#9bdcff")
                report["checks"]["external_import_apply"] = "PASS"
                invalid = json.loads(json.dumps(profile))
                invalid["skin"]["palette"]["accent"] = "not-a-color"
                upload(page, invalid, "invalid-fixture.drmskin")
                expect(page.get_by_role("status").filter(has_text="Палитра: только HEX")).to_be_visible()
                expect(shell).to_have_css("--accent", "#9bdcff")
                report["checks"]["invalid_import_rejected"] = "PASS"
                page.get_by_role("button", name="Откат", exact=True).click()
                expect(shell).to_have_css("--accent", old_accent)
                report["checks"]["restore"] = "PASS"
                page.get_by_role("button", name="◈ Обзор", exact=True).click()
                expect(page.get_by_label("Локальная сессия")).to_have_value("skin-session")
                expect(page.get_by_label("Путь к GGUF")).to_have_value(MODEL_PATH)
                expect(page.get_by_text("fixture.gguf", exact=False).first).to_be_visible()
                expect(page.get_by_label("Ввод сообщения", exact=True)).to_have_value(DRAFT)
                expect(page.get_by_text("persisted-skin", exact=False)).to_be_visible()
                expect(page.get_by_text("Fixture reply", exact=True)).to_be_visible()
                assert page.evaluate("window.fixtureCalls.filter(x=>x.cmd==='select_local_model').length") == original_selects
                report["checks"]["session_model_draft_dialogue_history_fixture"] = "PASS"
                page.wait_for_load_state("networkidle")
                assert page.evaluate("window.__skinDocument===document")
                assert navigations == original_navigations, navigations
                assert scripts == original_scripts, (original_scripts, scripts)
                report.update(script_requests_before=original_scripts, script_requests_after=scripts,
                              document_navigations_before=original_navigations, document_navigations_after=navigations)
                report["checks"]["same_document_no_js_reload"] = "PASS"
            finally:
                browser.close()
        report["sha256_after"] = hashes()
        assert report["sha256_before"] == report["sha256_after"]
        report["checks"]["dist_unchanged"] = "PASS"
        if not report["errors"]:
            report["status"] = "PASS"
    except Exception as error:
        report["errors"].append(str(error))
        if DIST.is_dir():
            report["sha256_after"] = hashes()
    finally:
        if server is not None:
            server.shutdown()
            server.server_close()
    raw = json.dumps(report, ensure_ascii=False, indent=2)
    if os.environ.get("DRM_VISUAL_EVIDENCE"):
        out = Path(os.environ["DRM_VISUAL_EVIDENCE"])
        out.mkdir(parents=True, exist_ok=True)
        (out / "skin-no-rebuild.json").write_text(raw + "\n", encoding="utf-8")
    print(raw)
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
