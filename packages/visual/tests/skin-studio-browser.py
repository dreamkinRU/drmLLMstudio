"""Standalone drmSkin Studio browser acceptance (Chromium, loopback only).

Build first: cd apps/desktop && npm ci && npm run skin:build.
Requires Python Playwright and a Chromium build (playwright install chromium,
or set CHROMIUM_PATH to a system Chrome). Serves apps/desktop/dist-skin on
127.0.0.1 only; never launches Tauri, Core, or a model.

Covers: Apply (incl. audit gate), Cancel, Restore, reload persistence,
named versions, host state synchronization, panel reorder persistence,
invalid storage fallback. Screenshots are evidence candidates, never
approved baselines. Exit code 0 only when every check passes.
"""
import json
import os
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / "apps" / "desktop" / "dist-skin"
OUT = Path(os.environ.get("DRM_VISUAL_EVIDENCE",
                          str(ROOT / "docs" / "visual" / "prototypes" / "skin-studio-standalone")))
STORAGE_KEY = "drm.skin-studio.v1"
assert (DIST / "app.js").is_file(), "Build standalone: cd apps/desktop && npm ci && npm run skin:build"
OUT.mkdir(parents=True, exist_ok=True)

RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" :: " + detail if detail else ""))


def host_label(page):
    return page.locator("main > p", has_text="Применённая тема").inner_text()


def status_text(page):
    return page.locator(".skin-studio-status").inner_text()


def active_name(page):
    return status_text(page).split("/", 1)[1].strip()


def theme_name_input(page):
    return page.locator(".skin-studio-editor > label input")


def stored_payload(page):
    raw = page.evaluate(f"localStorage.getItem('{STORAGE_KEY}')")
    return json.loads(raw) if raw else None


def click_button(page, text):
    page.locator(".skin-studio button", has_text=text).first.click()


def new_page(browser, base, errors, init_script=None):
    context = browser.new_context(viewport={"width": 1440, "height": 1400})
    if init_script:
        context.add_init_script(init_script)
    page = context.new_page()
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(base, wait_until="networkidle")
    page.wait_for_selector(".skin-studio", timeout=15000)
    return context, page


def fresh_config():
    return {"schema": 1,
            "skin": {"name": "Industrial Glass", "scheme": "industrial",
                     "palette": {"bg": "#0b1421", "panel": "#142235", "text": "#e5eef8",
                                 "muted": "#a8bbce", "accent": "#48b7ff", "ok": "#63dcb0",
                                 "warn": "#ffca72", "error": "#ff9a9a"},
                     "font": "system", "fontSize": 14, "density": "compact", "motion": False},
            "workspace": {"order": ["console", "hardware", "status", "plugins"],
                          "hidden": [], "mergeResources": False, "profile": "standard"},
            "notifications": {"minimum": "info", "enabled": True},
            "behavior": {"autoRefresh": False, "interval": 30},
            "render": {"profile": "adaptive"}, "rules": {"minContrast": 4.5},
            "component": {"cardPadding": 12, "cardRadius": 6}}


def main():
    server = ThreadingHTTPServer(("127.0.0.1", 0),
                                 partial(SimpleHTTPRequestHandler, directory=str(DIST)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_address[1]}/"
    errors = []
    try:
        with sync_playwright() as pw:
            launch = {"headless": True, "args": ["--no-sandbox", "--disable-dev-shm-usage"]}
            if os.environ.get("CHROMIUM_PATH"):
                launch["executable_path"] = os.environ["CHROMIUM_PATH"]
            browser = pw.chromium.launch(**launch)
            print("Chromium:", browser.version)

            # 1. Clean boot from empty storage.
            context, page = new_page(browser, base, errors)
            check("boot: factory theme", active_name(page) == "Industrial Glass", status_text(page))
            check("boot: host label synchronized",
                  host_label(page) == "Применённая тема: Industrial Glass", host_label(page))
            check("boot: no persisted payload yet", stored_payload(page) is None)
            page.screenshot(path=str(OUT / "01-boot.png"), full_page=True)

            # 2. Apply updates active config, host label and storage.
            theme_name_input(page).fill("Acceptance Theme")
            click_button(page, "Применить")
            page.wait_for_function("document.querySelector('.skin-studio-status').textContent.includes('Acceptance Theme')")
            check("apply: active updated", active_name(page) == "Acceptance Theme", status_text(page))
            check("apply: host label synchronized",
                  host_label(page) == "Применённая тема: Acceptance Theme", host_label(page))
            payload = stored_payload(page)
            check("apply: persisted to storage",
                  payload is not None and payload.get("active", {}).get("skin", {}).get("name") == "Acceptance Theme")
            check("apply: storage format version",
                  payload is not None and payload.get("format") == "drmskinstudio" and payload.get("version") == 1)
            page.screenshot(path=str(OUT / "02-apply.png"), full_page=True)

            # 3. Cancel reverts the draft, active and storage untouched.
            theme_name_input(page).fill("Draft Only")
            click_button(page, "Отменить")
            check("cancel: draft reverted", theme_name_input(page).input_value() == "Acceptance Theme",
                  theme_name_input(page).input_value())
            check("cancel: active unchanged", active_name(page) == "Acceptance Theme")
            check("cancel: host label unchanged",
                  host_label(page) == "Применённая тема: Acceptance Theme")
            check("cancel: storage unchanged",
                  stored_payload(page)["active"]["skin"]["name"] == "Acceptance Theme")

            # 4. Audit gate: imported low-contrast skin is blocked at Apply.
            bad = fresh_config()
            bad["skin"]["name"] = "Low Contrast"
            bad["skin"]["palette"]["text"] = bad["skin"]["palette"]["bg"]
            bad_skin = {"format": "drmskin", "version": 1, "skin": bad["skin"]}
            page.locator('input[type="file"]').set_input_files(
                {"name": "bad.drmskin", "mimeType": "application/json",
                 "buffer": json.dumps(bad_skin).encode()})
            page.wait_for_function("document.querySelector('.skin-studio-editor > label input').value === 'Low Contrast'")
            click_button(page, "Применить")
            page.wait_for_selector(".skin-studio-error", timeout=5000)
            error_text = page.locator(".skin-studio-error").inner_text()
            check("audit gate: critical contrast blocks apply", "CORE-CONTRAST" in error_text
                  or "4.5" in error_text or "контраст" in error_text.lower(), error_text[:120])
            check("audit gate: active unchanged", active_name(page) == "Acceptance Theme", status_text(page))
            check("audit gate: host label unchanged",
                  host_label(page) == "Применённая тема: Acceptance Theme")
            page.screenshot(path=str(OUT / "03-audit-gate.png"), full_page=True)
            click_button(page, "Отменить")

            # 5. Restore returns the previous known-good config and syncs host.
            click_button(page, "Откатить")
            page.wait_for_function("document.querySelector('.skin-studio-status').textContent.includes('Industrial Glass')")
            check("restore: previous config active", active_name(page) == "Industrial Glass", status_text(page))
            check("restore: host label synchronized",
                  host_label(page) == "Применённая тема: Industrial Glass", host_label(page))
            check("restore: persisted",
                  stored_payload(page)["active"]["skin"]["name"] == "Industrial Glass")
            page.screenshot(path=str(OUT / "04-restore.png"), full_page=True)

            # 6. Named versions: save, list, load into draft, delete, duplicate guard.
            theme_name_input(page).fill("Version Base")
            page.locator('input[placeholder*="Тёмная"]').fill("v1")
            click_button(page, "Сохранить версию")
            page.wait_for_selector(".skin-studio-versions li", timeout=5000)
            check("versions: v1 listed",
                  "v1" in page.locator(".skin-studio-versions").inner_text())
            theme_name_input(page).fill("Changed Name")
            page.locator('input[placeholder*="Тёмная"]').fill("v2")
            click_button(page, "Сохранить версию")
            page.wait_for_function("document.querySelectorAll('.skin-studio-versions li').length === 2")
            check("versions: v2 listed", "v2" in page.locator(".skin-studio-versions").inner_text())
            page.locator('input[placeholder*="Тёмная"]').fill("v1")
            click_button(page, "Сохранить версию")
            page.wait_for_selector(".skin-studio-error", timeout=5000)
            check("versions: duplicate name rejected",
                  "уже существует" in page.locator(".skin-studio-error").inner_text())
            rows = page.locator(".skin-studio-versions li")
            rows.first.locator("button", has_text="В черновик").click()
            check("versions: load into draft only",
                  theme_name_input(page).input_value() == "Version Base"
                  and active_name(page) == "Industrial Glass",
                  theme_name_input(page).input_value() + " / " + status_text(page))
            rows.nth(1).locator("button", has_text="Удалить").click()
            page.wait_for_function("document.querySelectorAll('.skin-studio-versions li').length === 1")
            check("versions: delete removes v2",
                  "v2" not in page.locator(".skin-studio-versions").inner_text())
            check("versions: persisted to storage",
                  [v["name"] for v in stored_payload(page)["versions"]] == ["v1"])
            page.screenshot(path=str(OUT / "05-versions.png"), full_page=True)

            # 7. Panel reorder is a draft edit; Apply persists it across reload.
            order_before = page.locator(".skin-studio-preview-panels article small").all_inner_texts()
            page.locator('button[aria-label="Переместить ниже: Ресурсы"]').click()
            order_after = page.locator(".skin-studio-preview-panels article small").all_inner_texts()
            check("layout: reorder changes preview order", order_before != order_after,
                  f"{order_before} -> {order_after}")
            click_button(page, "Применить")
            page.wait_for_function("document.querySelector('.skin-studio-status').textContent.includes('Version Base')")

            # 8. Reload restores persisted active config, versions and layout.
            page.reload(wait_until="networkidle")
            page.wait_for_selector(".skin-studio", timeout=15000)
            check("reload: active persisted", active_name(page) == "Version Base", status_text(page))
            check("reload: host label synchronized",
                  host_label(page) == "Применённая тема: Version Base", host_label(page))
            check("reload: versions persisted",
                  "v1" in page.locator(".skin-studio-versions").inner_text()
                  and "v2" not in page.locator(".skin-studio-versions").inner_text())
            check("reload: layout persisted",
                  page.locator(".skin-studio-preview-panels article small").all_inner_texts() == order_after)
            check("reload: rollback is session-scoped (Restore disabled)",
                  page.locator(".skin-studio-actions button", has_text="Откатить").is_disabled())
            page.screenshot(path=str(OUT / "06-reload.png"), full_page=True)

            # 8b. Apply without edits is idempotent; factory reset restores defaults.
            click_button(page, "Применить")
            check("apply: idempotent without edits",
                  active_name(page) == "Version Base"
                  and page.locator(".skin-studio-error").count() == 0)
            click_button(page, "Заводская тема")
            check("factory reset: draft returns to defaults",
                  theme_name_input(page).input_value() == "Industrial Glass")
            click_button(page, "Применить")
            page.wait_for_function("document.querySelector('.skin-studio-status').textContent.includes('Industrial Glass')")
            check("factory reset: applied and host synchronized",
                  active_name(page) == "Industrial Glass"
                  and host_label(page) == "Применённая тема: Industrial Glass")

            # 8c. Export downloads a declarative .drmskin of the draft.
            with page.expect_download() as download_info:
                click_button(page, "Экспорт .drmskin")
            download = download_info.value
            check("export: downloads theme.drmskin", download.suggested_filename == "theme.drmskin",
                  download.suggested_filename)
            context.close()

            # 9. Invalid storage fallback: corrupt, foreign, schema-invalid and
            # audit-failing payloads all fall back to factory defaults safely.
            good = fresh_config()
            low = fresh_config()
            low["skin"]["palette"]["text"] = low["skin"]["palette"]["bg"]
            cases = [
                ("corrupt JSON", "{not json"),
                ("foreign format", json.dumps({"format": "other", "version": 1})),
                ("schema-invalid active",
                 json.dumps({"format": "drmskinstudio", "version": 1, "active": {"schema": 1}, "versions": []})),
                ("audit-failing active",
                 json.dumps({"format": "drmskinstudio", "version": 1, "active": low, "versions": []})),
            ]
            for label, raw in cases:
                ctx, pg = new_page(browser, base, errors,
                                   f"localStorage.setItem('{STORAGE_KEY}', {json.dumps(raw)});")
                check(f"fallback[{label}]: factory defaults",
                      active_name(pg) == "Industrial Glass"
                      and host_label(pg) == "Применённая тема: Industrial Glass",
                      status_text(pg))
                if label == "corrupt JSON":
                    pg.screenshot(path=str(OUT / "07-invalid-storage.png"), full_page=True)
                ctx.close()

            # 10. Mixed stored versions: invalid entries skipped, valid survive.
            mixed = json.dumps({"format": "drmskinstudio", "version": 1, "active": good,
                                "versions": [{"name": "Good", "config": good},
                                             {"name": "Bad", "config": low},
                                             "nonsense"]})
            ctx, pg = new_page(browser, base, errors,
                               f"localStorage.setItem('{STORAGE_KEY}', {json.dumps(mixed)});")
            check("fallback[mixed versions]: valid survive, invalid skipped",
                  "Good" in pg.locator(".skin-studio-versions").inner_text()
                  and "Bad" not in pg.locator(".skin-studio-versions").inner_text())
            ctx.close()
            browser.close()
    finally:
        server.shutdown()

    check("no page errors in any scenario", not errors, "; ".join(errors[:3]))
    failed = [name for name, ok, _ in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks passed; evidence in {OUT}")
    if failed:
        print("FAILED:", failed)
        sys.exit(1)
    print("SKIN STUDIO BROWSER ACCEPTANCE PASS")


if __name__ == "__main__":
    main()
