"""Desktop frontend acceptance fixture, not a native Tauri test.
Build apps/desktop first. Requires Python Playwright and installed Chromium.
Screenshots are candidates, never overwrite approved reference images.
"""
import os
import re
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / "apps" / "desktop" / "dist"
OUT = Path(os.environ.get("DRM_VISUAL_EVIDENCE", str(ROOT / "docs" / "visual" / "prototypes" / "desktop-candidate")))
assert (DIST / "app.js").is_file(), "Build frontend: cd apps/desktop && npm ci && npm run build"
OUT.mkdir(parents=True, exist_ok=True)
server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(DIST)))
threading.Thread(target=server.serve_forever, daemon=True).start()
try:
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH", "/usr/bin/chromium"), headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
        page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script("""window.__TAURI_INTERNALS__ = { invoke: async (cmd) => {
          if (cmd === 'read_status') return {state:'ready',modelRequired:false,inferenceAvailable:false};
          if (cmd === 'read_hardware') return {cpu:'Fixture CPU',logicalCpus:8,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',gpus:[{name:'Fixture GPU',dedicatedBytes:'4294967296',software:false}],os:'Fixture OS',architecture:'x86_64'};
          throw Error('Unsupported fixture command: '+cmd);
        }};""")
        page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        expect(page.get_by_role("heading",name="Центр управления")).to_be_visible()
        expect(page.get_by_role("button",name="Обновить",exact=True)).to_be_enabled()
        page.get_by_role("button",name="Обновить",exact=True).click()
        expect(page.get_by_text("Fixture CPU",exact=False).first).to_be_visible()
        expect(page.get_by_role("button",name="Отправить",exact=True)).to_be_disabled()
        page.screenshot(path=str(OUT/"control-center-fixture.png"),full_page=True,animations="disabled")
        page.keyboard.press("Control+k")
        expect(page.get_by_role("dialog")).to_be_visible()
        page.keyboard.press("Escape")
        page.get_by_role("button",name="Настройки",exact=True).click()
        expect(page.get_by_role("heading",name="Настройки интерфейса")).to_be_visible()
        page.get_by_role("button",name=re.compile("Semantic Minimalism")).click()
        page.get_by_role("button",name="Применить",exact=True).click()
        expect(page.get_by_role("status").filter(has_text="Настройки применены")).to_be_visible()
        page.screenshot(path=str(OUT/"settings-fixture.png"),full_page=True,animations="disabled")
        page.get_by_role("button",name="Раскладка",exact=True).click()
        expect(page.get_by_role("heading",name="Universal Workspace Composer")).to_be_visible()
        page.get_by_role("button",name="Уведомления",exact=False).first.click()
        expect(page.get_by_label("Уведомления",exact=True)).to_be_visible()
        page.get_by_role("button",name="Закрыть уведомления").click()
        page.set_viewport_size({"width": 390, "height": 844})
        assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 2"), "Horizontal overflow"
        page.screenshot(path=str(OUT/"settings-narrow-fixture.png"),full_page=True,animations="disabled")
        assert not errors, errors
        print("PASS: desktop React fixture; screenshots are not native/real telemetry evidence; Chromium",browser.version)
        browser.close()
finally:
    server.shutdown()
    server.server_close()
