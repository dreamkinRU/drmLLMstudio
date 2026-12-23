"""Browser acceptance of standalone entries, without a native host."""
import os
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
root = Path(__file__).resolve().parents[3]
out = Path(os.environ["DRM_VISUAL_EVIDENCE"])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ["CHROMIUM_PATH"], args=["--no-sandbox"])
    for module in ("skin", "visual"):
        dist = root / "apps" / "desktop" / ("dist-" + module)
        assert (dist / "app.js").is_file()
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(dist)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        page = browser.new_page(viewport={"width": 1440, "height": 900})
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        try:
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            assert page.evaluate("typeof window.__TAURI_INTERNALS__ === 'undefined'")
            if module == "skin":
                expect(page.get_by_role("heading", name="drmSkin Studio")).to_be_visible()
                name = page.get_by_label("Имя темы")
                name.fill("Standalone acceptance")
                page.get_by_role("button", name="Применить", exact=True).click()
                expect(page.get_by_text("Применённая тема: Standalone acceptance")).to_be_visible()
                name.fill("Discarded")
                page.get_by_role("button", name="Отменить", exact=True).click()
                expect(name).to_have_value("Standalone acceptance")
            else:
                expect(page.get_by_role("heading", name="drmVisual Studio")).to_be_visible()
                expect(page.get_by_role("region", name="drmRender Monitor")).to_be_visible()
                expect(page.get_by_role("region", name="План разработки")).to_be_visible()
                page.get_by_role("searchbox").fill("no-match-standalone-test")
                expect(page.get_by_text("Найдено 0 из", exact=False)).to_be_visible()
            assert not errors, errors
            page.screenshot(path=str(out / f"{module}-standalone.png"), full_page=True)
        finally:
            page.close()
            server.shutdown()
            server.server_close()
    browser.close()
