"""Static browser-fixture acceptance: no mocked Tauri globals or native host.
Build: cd apps/desktop && npm ci && npm run build:browser-fixture
Run from root: CHROMIUM_PATH=/path/to/chromium python packages/visual/tests/standalone-browser.py
Optional DRM_VISUAL_EVIDENCE points to a directory for actual screenshots.
"""
import hashlib
import json
import os
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / "apps/desktop/dist/browser-fixture"
OUT = os.environ.get("DRM_VISUAL_EVIDENCE")


def hashes():
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
            for p in DIST.iterdir() if p.is_file()}


def shot(page, name):
    if OUT:
        Path(OUT).mkdir(parents=True, exist_ok=True)
        page.screenshot(path=str(Path(OUT) / name), animations="disabled")


def main():
    before = hashes()
    bundle = (DIST / "app.js").read_text(encoding="utf-8")
    assert "__TAURI_INTERNALS__" not in bundle
    assert "plugin:event|listen" not in bundle
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(DIST)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                executable_path=os.environ.get("CHROMIUM_PATH", "/usr/bin/chromium"),
                headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
            page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
            errors, navigations = [], []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.on("framenavigated", lambda frame: navigations.append(frame.url) if frame == page.main_frame else None)
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            assert page.evaluate("typeof window.__TAURI_INTERNALS__ === 'undefined'")
            marker = page.get_by_role("status").filter(has_text="BROWSER FIXTURE")
            expect(marker).to_be_visible()
            for name in ("Найти GGUF", "Подключить GGUF", "Новая сессия", "Отправить",
                         "Остановить генерацию", "Превью", "Обновить приложение"):
                expect(page.get_by_role("button", name=name, exact=True)).to_be_disabled()
            expect(page.get_by_label("Ввод сообщения недоступен")).to_be_disabled()
            select = page.get_by_label("Локальная сессия")
            expect(select.locator("option")).to_have_count(2)
            select.select_option("fixture-session")
            thread = page.get_by_role("log", name="Сообщения диалога")
            turns = thread.locator(".chat-turn")
            expect(turns).to_have_count(20)
            next_page = thread.get_by_role("button", name="Следующие сообщения")
            next_page.click()
            expect(turns).to_have_count(40)
            next_page.click()
            expect(turns).to_have_count(45)
            expect(next_page).to_have_count(0)
            expect(thread).to_contain_text("[fixture] Synthetic response 45.")
            # At compact width the explicit fixture marker remains visible
            # and must not cover an actionable native or settings control.
            page.set_viewport_size({"width": 390, "height": 844})
            expect(marker).to_be_visible()
            page.get_by_role("button", name="Настройки", exact=True).click()
            expect(page.get_by_role("heading", name="Настройки интерфейса")).to_be_visible()
            page.set_viewport_size({"width": 1440, "height": 900})
            page.get_by_role("button", name="▣ Чат", exact=True).click()
            expect(select).to_have_value("fixture-session")
            expect(turns).to_have_count(45)
            shot(page, "agent02-standalone-chat.png")
            page.reload()
            expect(select).to_have_value("fixture-session")
            expect(turns).to_have_count(20)
            page.get_by_role("button", name="Настройки", exact=True).click()
            shell = page.locator(".visual-shell")
            old = shell.evaluate("el=>getComputedStyle(el).getPropertyValue('--accent').trim()")
            page.get_by_role("button", name="Экспорт / Импорт", exact=True).click()
            upload = page.get_by_label("Импорт в черновик")
            valid = json.loads((ROOT / "packages/visual/themes/palette.drmskin").read_text())
            valid["skin"]["palette"]["accent"] = "#9bdcff"
            upload.set_input_files({"name": "agent02.drmskin", "mimeType": "application/json",
                                    "buffer": json.dumps(valid).encode()})
            expect(page.get_by_role("status").filter(has_text="Черновик изменён")).to_be_visible()
            expect(shell).to_have_css("--accent", old)
            # Keyboard activation preserves the focused Apply button and the
            # document; a real pointer click naturally focuses its target.
            apply = page.locator(".page-actions").get_by_role("button", name="Применить")
            apply.focus()
            apply.press("Enter")
            expect(shell).to_have_css("--accent", "#9bdcff")
            expect(apply).to_be_focused()
            invalid = json.loads(json.dumps(valid))
            invalid["skin"]["palette"]["accent"] = "invalid"
            upload.set_input_files({"name": "invalid.drmskin", "mimeType": "application/json",
                                    "buffer": json.dumps(invalid).encode()})
            expect(page.get_by_role("status").filter(has_text="Палитра: только HEX")).to_be_visible()
            expect(shell).to_have_css("--accent", "#9bdcff")
            restore = page.get_by_role("button", name="Откат", exact=True)
            restore.focus()
            restore.press("Enter")
            expect(shell).to_have_css("--accent", old)
            expect(restore).to_be_focused()
            page.get_by_role("button", name="Внешний вид", exact=True).click()
            field = page.get_by_label("Название скина", exact=True)
            field.fill("Focus transaction")
            field.focus()
            # Programmatic activation isolates reconciliation from a pointer's
            # normal focus transfer, testing identity/caret of a real input.
            field.evaluate("el=>{el.setSelectionRange(3,8);window.focusedSkinField=el}")
            apply.evaluate("el=>el.click()")
            expect(page.get_by_role("status").filter(has_text="Настройки применены")).to_be_visible()
            expect(field).to_be_focused()
            assert field.evaluate("el=>el===window.focusedSkinField && el.selectionStart===3 && el.selectionEnd===8")
            shot(page, "agent02-standalone-skin.png")
            page.get_by_role("button", name="▣ Чат", exact=True).click()
            expect(select).to_have_value("fixture-session")
            expect(thread).to_contain_text("[fixture] Prompt 1")
            expect(marker).to_be_visible()
            assert len(navigations) == 2, navigations  # initial load + explicit reload only
            assert not errors, errors
            assert hashes() == before
            print(f"PASS: standalone static fixture; pagination, restore, native controls, "
                  f"skin import/rollback/focus; Chromium {browser.version}; not native acceptance.")
            browser.close()
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    main()
