"""Measure built Desktop theme application in local Chromium only.

Build once before running. The fixture never launches Tauri, invokes a
real model, or substitutes Chromium measurements for Windows/WebView2.
"""
import json
import math
import os
import re
import statistics
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / "apps/desktop/dist"
THEMES = (("Cyber Grid", "#bf9fff"), ("Terminal Classic", "#79ef8e"))
FIXTURE = """window.__TAURI_INTERNALS__ = { invoke: async (cmd) => {
  if (cmd === 'read_status') return {state:'ready', modelRequired:false, inferenceAvailable:false};
  if (cmd === 'read_hardware') return {cpu:'Fixture',logicalCpus:8,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',gpus:[],os:'Fixture',architecture:'x86_64'};
  if (cmd === 'check_portable_update') return {available:false};
  throw Error('Unsupported latency fixture command: '+cmd);
}};"""

# Capture the actual click before React handles it. Once the expected CSS is
# visible, wait two further animation frames; require it to remain visible.
TIMER = """accent => {
  window.__skinMeasurement = new Promise((resolve, reject) => {
    let frame = 0, start = null, settled = 0;
    const timeout = setTimeout(() => {
      document.removeEventListener('click', event, true);
      cancelAnimationFrame(frame);
      reject(new Error('theme application timed out: '+accent));
    }, 5000);
    const poll = () => {
      const shell = document.querySelector('.visual-shell');
      const value = shell && getComputedStyle(shell).getPropertyValue('--accent').trim().toLowerCase();
      settled = value === accent ? settled + 1 : 0;
      if (settled >= 3) {
        clearTimeout(timeout);
        resolve(performance.now()-start);
      } else {
        frame = requestAnimationFrame(poll);
      }
    };
    const event = e => {
      if (!(e.target instanceof Element) || e.target.closest('button')?.textContent?.trim() !== 'Применить') return;
      document.removeEventListener('click', event, true);
      start = performance.now();
      frame = requestAnimationFrame(poll);
    };
    document.addEventListener('click', event, true);
  });
  // Prevent a rejected promise from being reported before Playwright reads it.
  window.__skinMeasurement.catch(() => {});
}"""


def main():
    result = {"environment": "Chromium fixture (not native)", "browser": None,
              "warmups": [], "measurements": [], "target_ms": 100, "errors": []}
    server = None
    try:
        assert (DIST / "app.js").is_file(), "Build Desktop before measuring"
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(DIST)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                executable_path=os.environ.get("CHROMIUM_PATH", "/usr/bin/chromium"),
                headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
            result["browser"] = browser.version
            try:
                page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
                page.on("pageerror", lambda error: result["errors"].append(str(error)))
                page.add_init_script(FIXTURE)
                page.goto(f"http://127.0.0.1:{server.server_port}/")
                page.get_by_role("button", name="Настройки", exact=True).click()
                expect(page.get_by_role("heading", name="Настройки интерфейса")).to_be_visible()
                shell = page.locator(".visual-shell")
                for i in range(35):
                    profile, accent = THEMES[i % 2]
                    assert shell.evaluate("el=>getComputedStyle(el).getPropertyValue('--accent').trim().toLowerCase()") != accent
                    page.get_by_role("button", name=re.compile(profile)).click()
                    page.evaluate(TIMER, accent)
                    page.get_by_role("button", name="Применить", exact=True).click()
                    duration = page.evaluate("window.__skinMeasurement")
                    expect(shell).to_have_css("--accent", accent)
                    expect(page.get_by_role("status").filter(has_text="Настройки применены")).to_be_visible()
                    assert math.isfinite(duration) and duration >= 0
                    result["warmups" if i < 5 else "measurements"].append(
                        {"profile": profile, "ms": duration})
            finally:
                browser.close()
    except Exception as error:
        result["errors"].append(str(error))
    finally:
        if server is not None:
            server.shutdown()
            server.server_close()
    values = sorted(x["ms"] for x in result["measurements"])
    result.update(median_ms=statistics.median(values) if values else None,
                  p95_ms=values[math.ceil(0.95 * len(values)) - 1] if values else None,
                  max_ms=max(values) if values else None,
                  over_100_ms=sum(x > 100 for x in values))
    result["status"] = "PASS" if (len(result["warmups"]) == 5 and len(values) == 30
                                  and not result["errors"] and not result["over_100_ms"]) else "FAIL"
    raw = json.dumps(result, ensure_ascii=False, indent=2)
    if os.environ.get("DRM_VISUAL_EVIDENCE"):
        out = Path(os.environ["DRM_VISUAL_EVIDENCE"])
        out.mkdir(parents=True, exist_ok=True)
        (out / "skin-latency.json").write_text(raw + "\n", encoding="utf-8")
    print(raw)
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
