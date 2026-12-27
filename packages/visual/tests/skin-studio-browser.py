"""Standalone drmSkin Studio browser acceptance (Chromium, loopback only).

Build first: cd apps/desktop && npm ci && npm run skin:build.
Requires Python Playwright and a Chromium build (playwright install chromium,
or set CHROMIUM_PATH to a system Chrome). Serves apps/desktop/dist-skin on
127.0.0.1 only; never launches Tauri, Core, or a model.

Covers: Apply (incl. audit gate), Cancel, Restore, reload persistence,
named profiles, host state synchronization, panel/profile DnD and cancellation,
Rule Editor severity filters and Custom Rule editing, Russian localization, computed DnD animation,
blur/reduced-motion handling, invalid storage fallback. Screenshots are evidence candidates, never
approved baselines. Exit code 0 only when every check passes.
"""
import json
import os
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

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


def begin_synthetic_drag(page, source_selector, kind):
    page.evaluate("""sourceSelector => {
      const source = document.querySelector(sourceSelector);
      const data = new DataTransfer();
      window.__syntheticDnd = {source, data};
      source.dispatchEvent(new DragEvent('dragstart', {bubbles:true, dataTransfer:data}));
    }""", source_selector)
    expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", kind)


def synthetic_drag_over(page, target_selector):
    page.evaluate("""targetSelector => {
      const {data} = window.__syntheticDnd;
      const target = document.querySelector(targetSelector);
      target.dispatchEvent(new DragEvent('dragover', {bubbles:true, cancelable:true, dataTransfer:data}));
    }""", target_selector)
    page.wait_for_function("() => document.querySelectorAll('.is-drop-target').length > 0")


def end_synthetic_drag(page, target_selector=None):
    page.evaluate("""targetSelector => {
      const {source, data} = window.__syntheticDnd;
      if (targetSelector) {
        const target = document.querySelector(targetSelector);
        target.dispatchEvent(new DragEvent('dragover', {bubbles:true, cancelable:true, dataTransfer:data}));
        target.dispatchEvent(new DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer:data}));
      }
      source.dispatchEvent(new DragEvent('dragend', {bubbles:true, dataTransfer:data}));
      delete window.__syntheticDnd;
    }""", target_selector)
    expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", "none")


def synthetic_drag(page, source_selector, target_selector, kind):
    begin_synthetic_drag(page, source_selector, kind)
    end_synthetic_drag(page, target_selector)


def new_page(browser, base, errors, init_script=None, reduced_motion="no-preference"):
    context = browser.new_context(viewport={"width": 1440, "height": 1400},
                                  locale="ru-RU", reduced_motion=reduced_motion)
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
            check("profiles: seven built-in presets", page.locator(".skin-studio-profile-card").count() == 7)
            check("localization: studio chrome",
                  page.locator(".rule-editor legend").inner_text() == "Редактор правил 2.0 · визуальный аудитор"
                  and "Готово" in page.locator(".skin-studio-preview-head").inner_text()
                  and "Ready" not in page.locator(".skin-studio-preview-head").inner_text()
                  and "Визуальные плагины" in page.locator(".skin-studio-preview-panels").inner_text()
                  and page.locator(".skin-studio-editor select").first.locator("option").all_inner_texts() ==
                  ["Системный / Segoe UI", "Без засечек", "Моноширинный"]
                  and page.locator(".skin-file-picker").inner_text() == "Импорт .drmskin"
                  and page.locator(".skin-file-picker-input").evaluate(
                      "node => getComputedStyle(node).clipPath") == "inset(50%)")
            check("localization: profile descriptions",
                  "Промышленный · системный шрифт" in page.locator(".skin-studio-profile-card").first.inner_text()
                  and "Терминал · моноширинный" in page.locator(
                      '.skin-studio-profile-card[data-profile-id="terminal"]').inner_text())
            check("localization: rule registry",
                  "Восстановить допустимую конфигурацию" in page.locator(".rule-editor").inner_text()
                  and "системные · read-only" in page.locator(".rule-editor").inner_text()
                  and "Custom Rules" in page.locator(".rule-editor").inner_text())
            file_input = page.locator(".skin-file-picker-input")
            file_input.focus()
            check("localization: file picker keeps keyboard focus",
                  file_input.evaluate("node => document.activeElement === node")
                  and page.locator(".skin-file-picker").evaluate(
                      "node => getComputedStyle(node).outlineStyle") == "solid")
            file_input.evaluate("node => node.blur()")
            severity_filter = page.locator('.rule-editor select[aria-label="Фильтр критичности"]')
            check("rules: all approved severity filters",
                  severity_filter.locator("option").all_inner_texts() ==
                  ["Все критичности", "INFO", "SUGGESTION", "WARNING", "ERROR", "CRITICAL"])
            severity_filter.select_option("CRITICAL")
            critical_rules = page.locator(".rule-editor-list li")
            check("rules: CRITICAL filter",
                  critical_rules.count() > 0 and critical_rules.evaluate_all(
                      "nodes => nodes.every(node => node.dataset.severity === 'CRITICAL')"))
            severity_filter.select_option("INFO")
            check("rules: empty INFO state", page.locator(".rule-editor-list li").count() == 0
                  and "Нет правил" in page.locator(".rule-editor").inner_text())
            severity_filter.select_option("ALL")
            click_button(page, "Добавить правило")
            check("rules: custom rule editor creates bounded v1 draft",
                  page.locator('.rule-editor-custom-list li[data-rule-id="CUSTOM-RULE-1"]').count() == 1
                  and page.get_by_label("Порог CUSTOM-RULE-1").is_visible()
                  and page.locator('.rule-editor-custom-list [data-rule-id="CORE-SCHEMA"]').count() == 0
                  and page.locator('.rule-editor-custom-list [data-rule-id="CORE-CONTRAST"]').count() == 0)
            page.get_by_label("Порог CUSTOM-RULE-1").fill("6.5")
            page.get_by_label("Сообщение CUSTOM-RULE-1").fill("Browser custom rule")
            click_button(page, "Сохранить Custom Rules")
            page.wait_for_selector('.rule-editor-list li[data-rule-id="CUSTOM-RULE-1"]', timeout=5000)
            check("rules: custom rule saves into studio draft",
                  page.locator('.rule-editor-list li[data-rule-id="CUSTOM-RULE-1"]').count() == 1
                  and page.get_by_label("Порог CUSTOM-RULE-1").input_value() == "6.5"
                  and page.get_by_label("Сообщение CUSTOM-RULE-1").input_value() == "Browser custom rule")
            page.screenshot(path=str(OUT / "01-boot.png"), full_page=True)

            # 2. Apply updates active config, host label and storage.
            theme_name_input(page).fill("Acceptance Theme")
            click_button(page, "Применить")
            page.wait_for_selector(".skin-studio-status:has-text('Acceptance Theme')", timeout=5000)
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
            expect(theme_name_input(page)).to_have_value("Low Contrast", timeout=5000)
            click_button(page, "Применить")
            page.wait_for_selector(".skin-studio-error", timeout=5000)
            error_text = page.locator(".skin-studio-error").inner_text()
            check("localization: audit messages",
                  "текст / фон" in error_text and "текст / поверхность" in error_text, error_text[:120])
            check("audit gate: critical contrast blocks apply", "CORE-CONTRAST" in error_text
                  or "4.5" in error_text or "контраст" in error_text.lower(), error_text[:120])
            check("audit gate: active unchanged", active_name(page) == "Acceptance Theme", status_text(page))
            check("audit gate: host label unchanged",
                  host_label(page) == "Применённая тема: Acceptance Theme")
            severity_filter.select_option("CRITICAL")
            check("rules: live audit findings use the same filter",
                  page.locator(".rule-editor-findings li").count() > 0 and
                  page.locator(".rule-editor-findings li").evaluate_all(
                      "nodes => nodes.every(node => node.dataset.severity === 'CRITICAL')"))
            severity_filter.select_option("ALL")
            page.screenshot(path=str(OUT / "03-audit-gate.png"), full_page=True)
            click_button(page, "Отменить")

            # 5. Restore returns the previous known-good config and syncs host.
            click_button(page, "Откатить")
            page.wait_for_selector(".skin-studio-status:has-text('Industrial Glass')", timeout=5000)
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
            page.wait_for_selector(".skin-studio-versions li:nth-child(2)", timeout=5000)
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
            page.wait_for_selector(".skin-studio-versions li:nth-child(2)", state="detached", timeout=5000)
            check("versions: delete removes v2",
                  "v2" not in page.locator(".skin-studio-versions").inner_text())
            check("versions: persisted to storage",
                  [v["name"] for v in stored_payload(page)["versions"]] == ["v1"])
            page.screenshot(path=str(OUT / "05-versions.png"), full_page=True)

            # 7. Panel DnD is a draft edit; cancellation and outside drops are inert.
            panel_order = page.locator(".skin-studio-preview-panels article small")
            order_before = panel_order.all_inner_texts()
            hardware_row = page.locator('.skin-studio-panel-row[data-panel-id="hardware"]')
            status_row = page.locator('.skin-studio-panel-row[data-panel-id="status"]')
            synthetic_drag(page, '.skin-studio-panel-row[data-panel-id="hardware"]',
                           ".skin-studio-preview-head", "panel")
            check("layout: drop outside a panel target is inert",
                  panel_order.all_inner_texts() == order_before and
                  theme_name_input(page).input_value() == "Version Base")
            page.evaluate("""() => {
              const source = document.querySelector('.skin-studio-panel-row[data-panel-id="hardware"]');
              const target = document.querySelector('.skin-studio-panel-row[data-panel-id="status"]');
              const data = new DataTransfer();
              window.__skinDnd = {source, target, data};
              source.dispatchEvent(new DragEvent('dragstart', {bubbles:true, dataTransfer:data}));
              target.dispatchEvent(new DragEvent('dragover', {bubbles:true, cancelable:true, dataTransfer:data}));
            }""")
            expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", "panel")
            page.keyboard.press("Escape")
            expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", "none")
            page.evaluate("""() => {
              const {source, target, data} = window.__skinDnd;
              target.dispatchEvent(new DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer:data}));
              source.dispatchEvent(new DragEvent('dragend', {bubbles:true, dataTransfer:data}));
              delete window.__skinDnd;
            }""")
            check("layout: Escape cancels a pending drag", panel_order.all_inner_texts() == order_before)
            hardware_row.drag_to(status_row)
            order_dnd = panel_order.all_inner_texts()
            check("layout: DnD reorders preview panels", order_before != order_dnd,
                  f"{order_before} -> {order_dnd}")
            page.locator('button[aria-label="Переместить ниже: Ресурсы"]').click()
            order_after = panel_order.all_inner_texts()
            check("layout: keyboard buttons still reorder after DnD", order_after != order_dnd,
                  f"{order_dnd} -> {order_after}")
            click_button(page, "Применить")
            page.wait_for_selector(".skin-studio-status:has-text('Version Base')", timeout=5000)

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
            page.wait_for_selector(".skin-studio-status:has-text('Industrial Glass')", timeout=5000)
            check("factory reset: applied and host synchronized",
                  active_name(page) == "Industrial Glass"
                  and host_label(page) == "Применённая тема: Industrial Glass")

            # 8c. Export downloads a declarative .drmskin of the draft.
            with page.expect_download() as download_info:
                click_button(page, "Экспорт .drmskin")
            download = download_info.value
            check("export: downloads theme.drmskin", download.suggested_filename == "theme.drmskin",
                  download.suggested_filename)

            page.get_by_role("button", name="Переключить сохранённый профиль v1", exact=True).click()
            page.wait_for_selector(".skin-studio-status:has-text('Version Base')", timeout=5000)
            check("profiles: saved profile switches without reload",
                  active_name(page) == "Version Base" and
                  host_label(page) == "Применённая тема: Version Base")
            page.get_by_role("button", name="Предпросмотр профиля Cyber Grid", exact=True).click()
            check("profiles: preview leaves active theme unchanged",
                  theme_name_input(page).input_value() == "Cyber Grid" and
                  active_name(page) == "Version Base")
            click_button(page, "Отменить")
            page.evaluate("window.__profileSwitchMarker = 'alive'")
            page.get_by_role("button", name="Переключить профиль Terminal Classic", exact=True).click()
            page.wait_for_selector(".skin-studio-status:has-text('Terminal Classic')", timeout=5000)
            check("profiles: built-in switch applies without reload",
                  active_name(page) == "Terminal Classic" and
                  host_label(page) == "Применённая тема: Terminal Classic" and
                  page.evaluate("window.__profileSwitchMarker") == "alive")
            synthetic_drag(page, '.skin-studio-profile-card[data-profile-id="cyber"]',
                           ".skin-studio-preview-head", "profile")
            check("profiles: DnD previews without applying",
                  theme_name_input(page).input_value() == "Cyber Grid" and
                  active_name(page) == "Terminal Classic")
            expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", "none")
            click_button(page, "Отменить")
            synthetic_drag(page, '.skin-studio-profile-card[data-profile-id="cyber"]',
                           ".skin-studio-head", "profile")
            check("profiles: drop outside preview is inert",
                  theme_name_input(page).input_value() == "Terminal Classic" and
                  active_name(page) == "Terminal Classic")
            page.get_by_label("Плавные переходы").check()
            expect(page.locator(".skin-studio")).to_have_attribute("data-motion", "true")
            panel_source = '.skin-studio-panel-row[data-panel-id="hardware"]'
            panel_target = '.skin-studio-panel-row[data-panel-id="status"]'
            begin_synthetic_drag(page, panel_source, "panel")
            synthetic_drag_over(page, panel_target)
            target_row = page.locator(panel_target)
            animation_name = target_row.evaluate("node => getComputedStyle(node).animationName")
            check("layout: drop-target animation is enabled", animation_name == "skin-studio-drop-pulse",
                  animation_name)
            page.locator(".skin-studio-editor fieldset", has_text="Панели рабочего пространства").screenshot(
                path=str(OUT / "08-dnd-drop-target.png"), animations="disabled")
            end_synthetic_drag(page)
            order_before_blur = page.locator(".skin-studio-preview-panels article small").all_inner_texts()
            begin_synthetic_drag(page, panel_source, "panel")
            page.evaluate("window.dispatchEvent(new Event('blur'))")
            expect(page.locator(".skin-studio")).to_have_attribute("data-dragging", "none")
            end_synthetic_drag(page, panel_target)
            check("layout: blur cancels without reordering",
                  page.locator(".skin-studio-preview-panels article small").all_inner_texts() == order_before_blur)
            context.close()

            reduced_context, reduced_page = new_page(browser, base, errors, reduced_motion="reduce")
            reduced_page.get_by_label("Плавные переходы").check()
            begin_synthetic_drag(reduced_page, panel_source, "panel")
            synthetic_drag_over(reduced_page, panel_target)
            reduced_style = reduced_page.locator(panel_target).evaluate("""node => {
              const style = getComputedStyle(node);
              return {animation:style.animationName,
                      zeroDuration:style.transitionDuration.split(',').every(value => parseFloat(value) === 0)};
            }""")
            check("layout: reduced motion disables animation and transitions",
                  reduced_style["animation"] == "none" and reduced_style["zeroDuration"], str(reduced_style))
            end_synthetic_drag(reduced_page)
            reduced_context.close()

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
