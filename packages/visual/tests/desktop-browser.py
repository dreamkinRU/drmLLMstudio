"""Desktop frontend acceptance fixture, not a native Tauri test.
Build apps/desktop first. Requires Python Playwright and installed Chromium.
Screenshots are candidates, never overwrite approved reference images.
"""
import json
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
assert (DIST / "render-worker.js").is_file(), "Missing bundled worker entry"
assert (DIST / "app.js").is_file(), "Build frontend: cd apps/desktop && npm ci && npm run build"
OUT.mkdir(parents=True, exist_ok=True)


def benchmark_stats(expected, source="measured"):
    return {"sampleCount": expected, "expectedCount": expected, "median": 100, "p50": 100,
            "p95": 100, "min": 100, "max": 100, "source": source, "status": "MEASURED"}


def benchmark_report():
    def metrics(turns, processes):
        return {
            "ttftMs": benchmark_stats(turns), "prefillMs": benchmark_stats(turns),
            "decodeMs": benchmark_stats(turns), "decodeTokensPerSecond": benchmark_stats(turns),
            "prefillTokensPerSecond": benchmark_stats(turns, "derived"),
            "peakRamBytes": benchmark_stats(processes), "steadyRamBytes": benchmark_stats(processes),
            "deviceVramPeakUsedBytes": benchmark_stats(processes, "derived"),
            "deviceVramSteadyUsedBytes": benchmark_stats(processes, "derived"),
            "modelLoadMs": benchmark_stats(processes), "loadWallMs": benchmark_stats(processes),
            "unloadProcessMs": benchmark_stats(processes),
        }
    return {
        "schema": "drm.benchmark-lab.report.v1", "suiteVersion": 1,
        "status": "MEASURED_COMPLETE", "sourceSha": "a" * 40,
        "createdUtc": "2026-01-01T00:00:00.000Z",
        "environment": {"os": "Windows 10 19045", "osBuild": "19045",
                        "powerShell": "WindowsPowerShell 5.1.19045.1", "webView2": "131.0.0.0",
                        "cpu": "Fixture CPU", "ramBytes": 17179869184,
                        "gpus": [{"name": "Radeon RX 7800 XT", "driverVersion": "1.0"}],
                        "thermal": "NOT_CAPTURED"},
        "workload": {"promptSha256": ["c" * 64], "promptBytes": [32], "seed": 0,
                     "sampling": {"temperature": 0.7, "topK": 0, "topP": 1, "repeatPenalty": 1},
                     "responseMode": "model_default", "repetitions": 2, "warmupRepetitions": 1,
                     "cacheModes": ["cold", "warm"], "plannedTurns": 18, "outputTokenBudget": 4608,
                     "percentileMethod": "nearest-rank; median=p50; all repetitions included"},
        "worker": {"sha256": "b" * 64, "wireVersion": 2},
        "tiers": [{
            "tier": tier, "model": {"sha256": "d" * 64, "bytes": 1024},
            "settings": {"backend": "vulkan", "context": 4096, "outputTokens": 256,
                         "threads": 8, "gpuLayers": 1024},
            "runs": [
                {"cache": "cold", "turnSamplesExpected": 2, "processSamplesExpected": 2,
                 "placements": [{"backend": "vulkan", "device": "Radeon RX 7800 XT", "processSamples": 2}],
                 "status": "MEASURED_COMPLETE", "metrics": metrics(2, 2)},
                {"cache": "warm", "turnSamplesExpected": 2, "processSamplesExpected": 1,
                 "placements": [{"backend": "vulkan", "device": "Radeon RX 7800 XT", "processSamples": 1}],
                 "status": "MEASURED_COMPLETE", "metrics": metrics(2, 1)},
            ],
        } for tier in ("small", "medium", "large")],
    }


def check_glass_code(locator):
    style = locator.evaluate("""el => {
      const probe = document.createElement('div');
      probe.style.border = '1px solid var(--line)';
      probe.style.borderRadius = 'var(--radius)';
      probe.style.background = 'color-mix(in srgb,var(--panel) 78%,transparent)';
      el.parentElement.appendChild(probe);
      const computed = getComputedStyle(el), expected = getComputedStyle(probe);
      const result = {
        background: computed.backgroundColor, expectedBackground: expected.backgroundColor,
        border: computed.borderTopColor, expectedBorder: expected.borderTopColor,
        radius: computed.borderTopLeftRadius, expectedRadius: expected.borderTopLeftRadius,
        borderWidth: computed.borderTopWidth, borderStyle: computed.borderTopStyle,
        font: computed.fontFamily, blur: computed.backdropFilter, overflow: computed.overflowX
      };
      probe.remove();
      return result;
    }""")
    assert style["background"] == style["expectedBackground"], style
    assert style["border"] == style["expectedBorder"], style
    assert style["radius"] == style["expectedRadius"], style
    assert style["borderWidth"] == "1px" and style["borderStyle"] == "solid", style
    assert "Consolas" in style["font"] and "blur" in style["blur"], style
    assert style["overflow"] == "auto", style
    return style


def surface_motion_styles(page):
    return page.locator(".metric, .panel, .sidebar").evaluate_all("""nodes => nodes.map(node => {
      const style = getComputedStyle(node);
      return {selector: node.className, properties: style.transitionProperty,
              durations: style.transitionDuration, animation: style.animationName};
    })""")


def check_surface_motion(page, enabled):
    styles = surface_motion_styles(page)
    assert styles, "No main surfaces found"
    for style in styles:
        properties = style["properties"].split(", ")
        durations = style["durations"].split(", ")
        if enabled:
            transitions = dict(zip(properties, durations))
            for name in ("background-color", "border-color", "box-shadow"):
                assert transitions.get(name) == "0.28s", style
        else:
            assert all(float(value.removesuffix("s")) == 0 for value in durations), style
            assert style["animation"] == "none", style
    return styles


server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(DIST)))
threading.Thread(target=server.serve_forever, daemon=True).start()
try:
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH", "/usr/bin/chromium"), headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
        page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=1, locale="ru-RU")
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script("""window.__TAURI_INTERNALS__ = { metadata: {currentWindow:{label:'main'}}, invoke: async (cmd, args) => {
          (window.fixtureCalls ||= []).push(cmd);
          if (cmd === 'read_status') return {state:'ready',modelRequired:false,inferenceAvailable:!!window.fixtureInference,appVersion:'0.1.9',releaseTag:'preview-v0.1.9-531'};
          if (cmd === 'list_preview_releases') return [{tag:'preview-v0.1.9-531',name:'Fixture Preview',publishedAt:'2026-12-21T11:27:18',prerelease:true}];
          if (cmd === 'read_hardware') return {cpu:'Fixture CPU',logicalCpus:8,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',gpus:[{name:'Fixture GPU',dedicatedBytes:'4294967296',software:false}],os:'Fixture OS',architecture:'x86_64'};
          if (cmd === 'read_obs_snapshot') return {metrics:{uptimeSec:42,counters:{'obs.test.events':3},gauges:{'vram.free':1024},eventsLen:1},alerts:{ok:true,active:[],checked:0,atUnixMs:0},events:[{seq:1,tsUnixMs:1767000000000,kind:'obs.panel',level:'info',correlationId:'fixture',message:'Панель наблюдаемости открыта',fields:{}}]};
          if (cmd === 'emit_obs_event') return 2;
          if (cmd === 'read_performance') return {generationId:null,sessionId:null,stage:null,backend:null,device:null,firstTokenMs:null,prefillMs:null,decodeMs:null,generatedTokens:null,decodeTokensPerSecond:null,gpuTotalBytes:null,gpuFreeBytes:null,ramTotalBytes:null,ramAvailableBytes:null,modelSha256:null,contextLength:null,gpuLayers:null,gpuModelBufferMib:null,hostModelBufferMib:null,promptTokens:null,sampledAtUnixMs:null};
          if (cmd === 'list_sessions') return ['A','B','C','D','E'];
          if (cmd === 'read_dialogue_page') {
            if (window.largeDialogues) {
              const start = args.after === undefined ? 0 : Number(args.after) + 1;
              const entries = Array.from({length:Math.max(0,Math.min(20,500-start))},(_,offset) => {
                const index = start + offset;
                return {generationId:'bulk-'+index,sessionId:args.sessionId,prompt:'Bulk prompt '+index,text:'Bulk answer '+index,state:'completed'};
              });
              return {entries,nextCursor:start+entries.length<500?String(start+entries.length-1):null};
            }
            return {entries:[{generationId:'dialogue-A',sessionId:args.sessionId,prompt:'Fixture prompt',text:'Fixture reply',state:'completed'}],nextCursor:null};
          }
          if (cmd === 'read_history') {
            (window.historyArgs ||= []).push(args);
            return new Promise((resolve,reject) => {
              (window.historyReads ||= []).push(resolve);
              (window.historyRejects ||= []).push(reject);
            });
          }
          if (['plugin:window|minimize','plugin:window|toggle_maximize','plugin:window|close'].includes(cmd)) {
            if (window.fixtureRejectWindowControl) throw Error('Fixture window control denied: '+cmd);
            return null;
          }
          throw Error('Unsupported fixture command: '+cmd);
        }};""")
        page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        expect(page.locator("[data-audit=chat-model]")).to_be_visible()
        expect(page.get_by_role("log",name="Сообщения диалога")).to_be_visible()
        expect(page.get_by_role("button",name="Отправить",exact=True)).to_be_disabled()
        expect(page.locator(".chat-composer-dock")).to_be_visible()
        # WP A1: collapsed nav rail 48–56px, temp cards show "— / нет данных" (no fake sensor numbers)
        rail = page.locator(".sidebar")
        expect(rail).to_have_class(re.compile(r"rail-collapsed"))
        rail_width = rail.evaluate("el => el.getBoundingClientRect().width")
        assert 48 <= rail_width <= 56, rail_width
        temp_cpu = page.get_by_test_id("temp-cpu")
        temp_gpu = page.get_by_test_id("temp-gpu")
        expect(temp_cpu).to_contain_text("нет данных")
        expect(temp_gpu).to_contain_text("нет данных")
        assert temp_cpu.locator("strong").inner_text().strip() == "—"
        assert temp_gpu.locator("strong").inner_text().strip() == "—"
        expect(page.get_by_test_id("telemetry-panel")).to_be_visible()
        expect(page.locator(".status-version")).to_contain_text("preview-v0.1.9-531")
        expect(page.locator(".status-bar")).not_to_contain_text("Industrial Glass")
        page.get_by_role("button",name="Превью",exact=True).click()
        expect(page.locator(".preview-panel")).to_contain_text("2026-12-21 11:27")
        expect(page.locator(".preview-panel").get_by_role("button",name="Проверить")).to_be_visible()
        page.get_by_role("button",name="Закрыть превью").click()
        # The workspace, not the document or bottom dock, scrolls. Both rows
        # are fully within the viewport before and after the console opens.
        for width,height in ((1240,760),(1100,480),(640,480),(390,844)):
            page.set_viewport_size({"width":width,"height":height})
            for opened in (False,True):
                toggle=page.locator(".console-toggle")
                if (toggle.get_attribute("aria-expanded")=="true")!=opened:
                    toggle.click()
                layout=page.evaluate("""() => {
                    const w=document.querySelector('.workspace'),dock=document.querySelector('.bottom-dock');
                    const button=document.querySelector('.console-toggle'),bar=document.querySelector('.status-bar');
                    w.scrollTop=w.scrollHeight;
                    bar.scrollLeft=200;
                    const b=button.getBoundingClientRect(),f=bar.getBoundingClientRect(),d=dock.getBoundingClientRect(),r=w.getBoundingClientRect();
                    return {footerScroll:bar.scrollLeft,footerOverflow:getComputedStyle(bar).overflowX,footerBottom:f.bottom,consoleTop:b.top,consoleBottom:b.bottom,footerTop:f.top,
                      workspaceBottom:r.bottom,dockTop:d.top,bodyScroll:document.documentElement.scrollHeight,
                      bodyWidth:document.documentElement.scrollWidth,scrollTop:w.scrollTop,workspaceOverflow:w.scrollHeight>w.clientHeight};
                }""")
                assert layout['footerScroll']==0 and layout['footerOverflow']=='clip', layout
                assert abs(layout['footerBottom']-height)<=2 and layout['consoleTop']>=0, (width,height,opened,layout)
                assert layout['consoleBottom']<=layout['footerTop']+2, (width,height,opened,layout)
                assert layout['workspaceBottom']<=layout['dockTop']+2, layout
                assert layout['bodyScroll']<=height+2 and layout['bodyWidth']<=width+2, layout
                if layout['workspaceOverflow']: assert layout['scrollTop']>0, layout
        page.locator(".console-toggle").click()
        page.set_viewport_size({"width":1440,"height":900})
        page.locator(".workspace").evaluate("el=>el.scrollTop=0")
        composer_bounds = page.evaluate("""() => {
          const composer=document.querySelector('.chat-composer-dock').getBoundingClientRect();
          const workspace=document.querySelector('.workspace').getBoundingClientRect();
          return {top:composer.top,bottom:composer.bottom,workspaceTop:workspace.top,workspaceBottom:workspace.bottom};
        }""")
        assert composer_bounds['top'] >= composer_bounds['workspaceTop'] - 2, composer_bounds
        assert composer_bounds['bottom'] <= composer_bounds['workspaceBottom'] + 2, composer_bounds
        page.screenshot(path=str(OUT/"s08-12-chat-glass.png"),full_page=True,animations="disabled")
        page.screenshot(path=str(OUT/"chat-workspace-fixture.png"),full_page=True,animations="disabled")
        page.get_by_role("button",name="◈ Обзор",exact=True).click()
        expect(page.get_by_role("heading",name="Центр управления")).to_be_visible()
        for test_id, content_id in (("timers-panel", "dashboard-timers-content"), ("skins-panel", "dashboard-skins-content")):
            section = page.get_by_test_id(test_id)
            toggle = section.get_by_role("button", name="Свернуть", exact=True)
            expect(toggle).to_have_attribute("aria-expanded", "true")
            expect(page.locator("#" + content_id)).to_be_visible()
            toggle.click()
            expect(section).to_have_attribute("data-open", "false")
            expect(section.get_by_role("button", name="Развернуть", exact=True)).to_have_attribute("aria-expanded", "false")
            expect(page.locator("#" + content_id)).to_have_count(0)
            if test_id == "timers-panel":
                page.screenshot(path=str(OUT/"s08-12-collapsible.png"),full_page=True,animations="disabled")
            section.get_by_role("button", name="Развернуть", exact=True).click()
            expect(page.locator("#" + content_id)).to_be_visible()
        expect(page.locator(".mini-live-meters")).to_have_count(7)
        expect(page.get_by_role("main").get_by_role("button",name="Обновить",exact=True)).to_be_enabled()
        page.get_by_role("main").get_by_role("button",name="Обновить",exact=True).click()
        expect(page.get_by_text("Fixture CPU",exact=False).first).to_be_visible()
        expect(page.get_by_role("button",name="Отправить",exact=True)).to_be_disabled()
        expect(page.get_by_role("button", name="Остановить генерацию")).to_be_disabled()
        expect(page.get_by_label("Ввод сообщения недоступен")).to_be_disabled()
        expect(page.get_by_text("Локальный механизм недоступен", exact=True)).to_be_visible()
        expect(page.get_by_text("Генерация не подключена", exact=True)).to_be_visible()
        # The Stop control must not squeeze the other labels into broken words.
        for width in (320, 390, 720, 800, 1024, 1100, 1440):
            page.set_viewport_size({"width": width, "height": 900})
            layout = page.locator(".history-controls button, .composer button").evaluate_all("""
                buttons => buttons.map(button => {
                  const label = document.createRange();
                  label.selectNodeContents(button);
                  const rect = button.getBoundingClientRect();
                  const row = button.parentElement.getBoundingClientRect();
                  return label.getClientRects().length === 1 &&
                    button.scrollWidth <= button.clientWidth &&
                    rect.left >= row.left - 1 && rect.right <= row.right + 1;
                })
            """)
            assert layout == [True] * 6, (width, layout)
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), width
        page.screenshot(path=str(OUT/"control-center-fixture.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="Найти сессии").click()
        session = page.get_by_label("Локальная сессия")
        expect(session.locator("option")).to_have_count(6)
        history = page.get_by_role("button", name="История", exact=True)
        session.select_option("A")
        history.click()
        page.wait_for_function("window.historyReads?.length === 1")
        session.select_option("B")
        history.click()
        page.wait_for_function("window.historyReads?.length === 2")
        page.evaluate("window.historyReads[1]([{generationId:'answer-B',state:'completed',persistedSeq:'2'}])")
        expect(page.get_by_text("answer-B",exact=False)).to_be_visible()
        page.evaluate("window.historyReads[0]([{generationId:'late-A',state:'completed',persistedSeq:'1'}])")
        expect(page.get_by_text("late-A",exact=False)).to_have_count(0)
        expect(page.get_by_text("answer-B",exact=False)).to_be_visible()
        page.get_by_role("button", name="Диалоги", exact=True).click()
        page.get_by_role("button", name="Fixture prompt", exact=True).click()
        expect(page.get_by_text("Fixture reply", exact=True)).to_be_visible()
        session.select_option("C")
        expect(page.get_by_text("Fixture reply", exact=True)).to_have_count(0)
        expect(page.get_by_text("answer-B",exact=False)).to_have_count(0)
        history.click()
        page.wait_for_function("window.historyReads.length === 3")
        page.evaluate("window.historyReads[2](Array.from({length:101},(_,i)=>({generationId:'page-'+i,state:'completed',persistedSeq:'1'})))")
        expect(page.get_by_text("page-100 ·",exact=False)).to_have_count(0)
        page.get_by_role("button",name="Следующая страница").click()
        page.wait_for_function("window.historyReads.length === 4")
        assert page.evaluate("window.historyArgs[3].after") == "page-99"
        page.evaluate("window.historyReads[3]([{generationId:'page-100',state:'completed',persistedSeq:'1'}])")
        expect(page.get_by_text("page-100 ·",exact=False)).to_be_visible()
        expect(page.get_by_role("button",name="Следующая страница")).to_have_count(0)
        session.select_option("D")
        history.click()
        page.wait_for_function("window.historyReads.length === 5")
        session.select_option("E")
        history.click()
        page.wait_for_function("window.historyReads.length === 6")
        page.evaluate("window.historyReads[5]([{generationId:'answer-E',state:'completed',persistedSeq:'1'}])")
        expect(page.get_by_text("answer-E", exact=False)).to_be_visible()
        page.evaluate("window.historyRejects[4](Error('fixture stale denial'))")
        expect(page.get_by_text("answer-E", exact=False)).to_be_visible()
        history.click()
        page.wait_for_function("window.historyReads.length === 7")
        page.evaluate("window.historyRejects[6](Error('fixture current denial'))")
        expect(history).to_be_enabled()
        expect(page.get_by_text("answer-E", exact=False)).to_have_count(0)
        expect(page.get_by_role("button", name="Следующая страница")).to_have_count(0)
        page.evaluate("window.largeDialogues=true")
        session.select_option("A")
        for page_index in range(25):
            page.get_by_role("button", name="Диалоги" if page_index == 0 else "Ещё диалоги", exact=True).click()
            expect(page.locator("[data-dialogue-total]")).to_have_attribute("data-dialogue-total", str((page_index + 1) * 20))
        virtual = page.locator(".virtual-dialogue-list")
        expect(virtual).to_have_attribute("data-dialogue-total", "500")
        assert 0 < virtual.locator(".virtual-dialogue-row").count() <= 20
        expect(page.get_by_role("button", name="Ещё диалоги", exact=True)).to_have_count(0)
        virtual.evaluate("el=>el.scrollTop=el.scrollHeight")
        last_dialogue = page.get_by_role("button", name="Bulk prompt 499", exact=True)
        expect(last_dialogue).to_be_visible()
        last_dialogue.click()
        expect(page.get_by_text("Bulk answer 499", exact=True)).to_be_visible()
        page.screenshot(path=str(OUT/"s08-12-dialogs-virtual.png"),full_page=True,animations="disabled")
        page.evaluate("window.largeDialogues=false")
        page.evaluate("window.fixtureInference = true")
        page.keyboard.press("Control+k")
        expect(page.get_by_role("dialog")).to_be_visible()
        expect(page.get_by_role("dialog").locator(".command-group")).to_have_count(4)
        page.screenshot(path=str(OUT/"s08-12-command-palette.png"),full_page=True,animations="disabled")
        expect(page.get_by_role("group", name="Навигация", exact=True).get_by_role("button", name="Чат", exact=True)).to_be_visible()
        command_search = page.get_by_label("Поиск команды", exact=True)
        command_search.fill("аудит")
        expect(page.get_by_role("dialog").locator(".command-group")).to_have_count(1)
        expect(page.get_by_role("group", name="Интерфейс", exact=True).get_by_role("button", name="Аудит оформления", exact=True)).to_be_visible()
        command_search.fill("")
        page.get_by_role("dialog").get_by_role("button", name="Обновить состояние", exact=True).click()
        expect(page.get_by_role("dialog")).not_to_be_visible()
        expect(page.get_by_text("Локальный механизм доступен; модель и GPU не проверены", exact=True)).to_be_visible()
        expect(page.get_by_label("Ввод сообщения недоступен")).to_be_disabled()
        expect(page.get_by_role("button", name="Отправить", exact=True)).to_be_disabled()
        expect(page.get_by_role("button", name="Остановить генерацию")).to_be_disabled()
        # Window IPC rejections must reach the visible notification drawer.
        # Chromium fixture only; native Windows/WebView2 acceptance remains separate.
        for command,button_name in (
            ("plugin:window|minimize","Свернуть окно"),
            ("plugin:window|toggle_maximize","Развернуть окно"),
            ("plugin:window|close","Закрыть окно"),
        ):
            page.evaluate("window.fixtureRejectWindowControl = true")
            page.get_by_role("button",name=button_name,exact=True).click()
            drawer = page.get_by_label("Уведомления",exact=True)
            expect(drawer).to_be_visible()
            event = drawer.locator('[data-testid="notification-events"] article[data-level="error"]').first
            expect(event).to_contain_text("Окно")
            expect(event).to_contain_text("Fixture window control denied: "+command)
            assert page.evaluate("window.fixtureCalls.at(-1)") == command
            page.get_by_role("button",name="Закрыть уведомления",exact=True).click()
            expect(drawer).not_to_be_visible()
        page.evaluate("window.fixtureRejectWindowControl = false")
        assert set(page.evaluate("window.fixtureCalls")) <= {"read_status", "read_hardware", "read_history", "list_sessions", "read_dialogue_page", "check_portable_update", "list_preview_releases", "plugin:window|minimize", "plugin:window|toggle_maximize", "plugin:window|close"}
        assert page.evaluate("window.fixtureCalls.filter(x=>x===\'list_preview_releases\').length") == 1
        page.keyboard.press("Control+k")
        expect(page.get_by_role("dialog")).to_be_visible()
        page.keyboard.press("Escape")
        page.get_by_label("Навигация").get_by_role("button",name="▣ Чат",exact=True).click()
        performance_panel = page.locator("section.panel").filter(has_text="Performance Inspector")
        performance_panel.get_by_role("button",name="Показать",exact=True).click()
        simulator = page.get_by_test_id("resource-simulator")
        expect(simulator).to_be_visible()
        expect(simulator.locator("[data-calibration-status='unknown']")).to_be_visible()
        expect(simulator.locator("[data-warning-id='unknown']")).to_be_visible()
        expect(simulator.locator("[data-metric-id='ttft'][data-status='unknown']")).to_be_visible()
        page.get_by_role("button",name="Настройки",exact=True).click()
        expect(page.get_by_role("heading",name="Настройки интерфейса")).to_be_visible()
        shell = page.locator(".visual-shell")
        page.get_by_role("button", name="Поведение", exact=True).click()
        interval = page.get_by_role("spinbutton", name=re.compile("Интервал"))
        expect(interval).to_have_value("30")
        interval.fill("60")
        studio = page.locator(".skin-studio")
        summary = page.locator("summary").filter(has_text="drmSkin Studio")
        summary.click()
        studio.get_by_label("Имя темы").fill("Custom")
        studio.get_by_role("button", name="Применить", exact=True).click()
        expect(studio.locator(".skin-studio-status")).to_contain_text("Custom")
        expect(interval).to_have_value("60")
        interval.fill("90")
        studio.get_by_role("button", name="Откатить").click()
        expect(studio.locator(".skin-studio-status")).not_to_contain_text("Custom")
        expect(interval).to_have_value("90")
        expect(studio.locator(".skin-studio-profile-card")).to_have_count(7)
        expect(studio.locator(".rule-editor legend")).to_have_text("Редактор правил 2.0 · визуальный аудитор")
        expect(studio.locator(".skin-studio-preview-head")).to_contain_text("Готово")
        severity_filter = studio.get_by_label("Фильтр критичности")
        severity_filter.select_option("CRITICAL")
        assert studio.locator(".rule-editor-list li").count() > 0
        assert studio.locator(".rule-editor-list li").evaluate_all("nodes => nodes.every(node => node.dataset.severity === 'CRITICAL')")
        severity_filter.select_option("ALL")
        panel_order = studio.locator(".skin-studio-preview-panels article small")
        order_before_dnd = panel_order.all_inner_texts()
        studio.locator('.skin-studio-panel-row[data-panel-id="hardware"]').drag_to(
            studio.locator('.skin-studio-panel-row[data-panel-id="status"]'))
        assert panel_order.all_inner_texts() != order_before_dnd
        studio.get_by_role("button", name="Отменить", exact=True).click()
        expect(interval).to_have_value("90")
        summary.click()
        page.get_by_role("button", name="Внешний вид", exact=True).click()
        page.get_by_role("button", name="Расширенный редактор", exact=True).click()
        expect(page.get_by_role("heading", name="Семантический цветовой движок")).to_be_visible()
        expect(page.get_by_role("heading", name="Редактор компонентов · глобальный уровень")).to_be_visible()
        page.get_by_role("button", name="Свернуть", exact=True).click()
        preview_code = page.get_by_test_id("settings-preview-code")
        expect(preview_code).to_be_visible()
        expect(preview_code).to_contain_text("function ready()")
        expect(page.get_by_test_id("settings-preview-metric-cards").locator("span")).to_have_count(2)
        check_glass_code(preview_code)
        preview_code.screenshot(path=str(OUT/"s08-12-settings-code-glass.png"),animations="disabled")
        expect(page.locator(".settings-main .mini-live-meters")).to_have_count(7)
        page.screenshot(path=str(OUT/"s08-12-settings-preview.png"),full_page=True,animations="disabled")
        motion_toggle = page.get_by_label("Разрешить декоративные переходы", exact=True)
        motion_toggle.check()
        page.emulate_media(reduced_motion="no-preference")
        selected_skin = page.locator(".settings-main .skin-card").first
        selected_skin.click()
        animated_skin = page.locator(".settings-main .skin-card[data-theme-match=true] .mini-skin").first
        assert animated_skin.evaluate("el=>getComputedStyle(el).animationName") == "skin-theme-change"
        assert all(value == "0.28s" for value in animated_skin.evaluate("el=>getComputedStyle(el).transitionDuration").split(", "))
        page.screenshot(path=str(OUT/"s08-12-skin-motion.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="◈ Обзор", exact=True).click()
        expect(page.get_by_role("heading", name="Центр управления")).to_be_visible()
        expect(shell).to_have_class(re.compile(r"(^| )motion( |$)"))
        check_surface_motion(page, True)
        page.screenshot(path=str(OUT/"s08-12-theme-before.png"),full_page=True,animations="disabled")
        page.get_by_test_id("overview-skin-gallery").get_by_role("button", name=re.compile("Cyber Grid")).click()
        expect(shell).to_have_css("--accent", "#bf9fff")
        check_surface_motion(page, True)
        page.screenshot(path=str(OUT/"s08-12-theme-after.png"),full_page=True,animations="disabled")
        page.emulate_media(reduced_motion="reduce")
        animated_overview_skin = page.locator(".skin-card[data-theme-match=true] .mini-skin").first
        assert animated_overview_skin.evaluate("el=>getComputedStyle(el).animationName") == "none"
        assert all(value == "0s" for value in animated_overview_skin.evaluate("el=>getComputedStyle(el).transitionDuration").split(", "))
        check_surface_motion(page, False)
        page.emulate_media(reduced_motion="no-preference")
        page.get_by_role("button", name="◫ Производительность", exact=True).click()
        performance_settings = page.locator(".setting-block").filter(has_text="Adaptive UI Performance Engine")
        expect(performance_settings).to_be_visible()
        render_profile = performance_settings.locator("select").first
        render_profile.select_option("economy")
        page.get_by_role("button", name="Применить", exact=True).click()
        expect(shell).to_have_class(re.compile(r"(^| )economy( |$)"))
        page.get_by_role("button", name="◈ Обзор", exact=True).click()
        check_surface_motion(page, False)
        assert page.locator(".metric, .panel").evaluate_all("""nodes => nodes.every(node => {
          const style = getComputedStyle(node);
          return style.boxShadow === 'none' && style.backdropFilter === 'none';
        })""")
        page.screenshot(path=str(OUT/"s08-12-theme-economy.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="◫ Производительность", exact=True).click()
        render_profile.select_option("quality")
        page.get_by_role("button", name="Применить", exact=True).click()
        expect(shell).not_to_have_class(re.compile(r"(^| )economy( |$)"))
        page.get_by_role("button", name="◈ Обзор", exact=True).click()
        page.get_by_test_id("overview-skin-gallery").get_by_role("button", name=re.compile("Industrial Glass")).click()
        expect(shell).to_have_css("--accent", "#48b7ff")
        page.get_by_role("button", name="Настройки", exact=True).click()
        motion_toggle.uncheck()
        for profile, accent in (("Cyber Grid", "#bf9fff"), ("Terminal Classic", "#79ef8e")):
            before = shell.evaluate("el => el.style.getPropertyValue('--accent')")
            page.get_by_role("button", name=re.compile(profile)).click()
            # skin card applies the full preset immediately (skin + layout), no separate Apply needed
            expect(shell).to_have_css("--accent", accent)
            assert shell.evaluate("el => el.style.getPropertyValue('--accent')") != before
            page.get_by_role("button", name="Экспорт / Импорт", exact=True).click()
            expect(page.get_by_text("Выберите файл", exact=True)).to_be_visible()
            page.get_by_role("button", name="Откат", exact=True).click()
            page.get_by_role("button", name="Внешний вид", exact=True).click()
            expect(shell).to_have_css("--accent", before)
        page.get_by_role("button",name=re.compile("Semantic Minimalism")).click()
        page.get_by_role("button",name="Применить",exact=True).click()
        expect(page.get_by_role("status").filter(has_text="Настройки применены")).to_be_visible()
        page.screenshot(path=str(OUT/"settings-fixture.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="План разработки", exact=True).click()
        plan = page.get_by_role("region", name="План разработки")
        expect(plan.locator("details")).to_have_count(168)
        plan.get_by_role("combobox", name="Раздел").select_option("G")
        expect(plan.locator("details")).to_have_count(54)
        plan.get_by_role("combobox", name="Раздел").select_option("S")
        expect(plan.locator("details")).to_have_count(114)
        plan.get_by_role("combobox", name="Статус Preview").select_option("Граница")
        plan.get_by_role("searchbox").fill("s05-04")
        expect(plan.locator("details")).to_have_count(1)
        plan.locator("summary").click()
        expect(plan.get_by_text("crates/drm-contracts/src/dto.rs", exact=False)).to_be_visible()
        plan.get_by_role("searchbox").fill("no-such-item")
        plan.get_by_role("button", name="Сбросить фильтры").click()
        expect(plan.locator("details")).to_have_count(168)
        page.screenshot(path=str(OUT/"roadmap.png"), animations="disabled")
        page.set_viewport_size({"width": 390, "height": 844})
        assert plan.evaluate("node => node.scrollWidth <= node.clientWidth + 2")
        page.set_viewport_size({"width": 1440, "height": 900})
        page.get_by_role("button", name="◔ Наблюдаемость", exact=True).click()
        expect(page.get_by_role("heading", name="Наблюдаемость", exact=True)).to_be_visible()
        expect(page.get_by_role("region", name="Метрики наблюдаемости")).to_be_visible()
        expect(page.get_by_text("obs.test.events", exact=False)).to_be_visible()
        expect(page.get_by_text("Панель наблюдаемости открыта", exact=False)).to_be_visible()
        # locked chat renders as unified grid with two slots (no jump vs edit mode)
        assert page.locator(".chat-workspace .panel-slot").count() == 2
        lock = page.get_by_role("button", name="Редактировать блоки", exact=True)
        expect(lock).to_be_visible()
        # locked: no resize handles visible
        expect(page.locator(".resize-handle")).to_have_count(0)
        lock.click()
        expect(page.get_by_role("button", name="Заблокировать раскладку", exact=True)).to_be_visible()
        expect(page.get_by_role("button", name="Закрепить", exact=True)).to_be_visible()
        # WP edit mode: undo/redo/sброс доступны, изначально undo/redo disabled
        undo_btn = page.get_by_role("button", name="↶ Назад", exact=True)
        redo_btn = page.get_by_role("button", name="↷ Вперёд", exact=True)
        expect(undo_btn).to_be_visible()
        expect(redo_btn).to_be_visible()
        expect(undo_btn).to_be_disabled()
        expect(redo_btn).to_be_disabled()
        expect(page.get_by_role("button", name="Сброс", exact=True)).to_be_visible()
        # Pro editor: автоупорядочить + align/distribute (disabled без multi-select)
        expect(page.locator(".edit-bar").get_by_role("button", name="Авто", exact=True)).to_be_visible()
        align_btns = page.locator(".edit-bar button.al")
        assert align_btns.count() == 6
        assert align_btns.first.is_disabled()
        assert page.locator(".edit-bar").get_by_role("button", name="⇆", exact=True).is_disabled()
        # on overview in edit mode: resize handles + drag grips + metric cells visible
        page.get_by_role("button", name="◈ Обзор", exact=True).click()
        assert page.locator(".panel-grid .resize-handle").count() > 0
        assert page.locator(".panel-grid .drag-handle").count() > 0
        assert page.locator(".metrics .metric-cell").count() == 7
        page.get_by_role("button", name="⚙ Настройки", exact=True).click()
        page.get_by_role("button", name="⊞ Компоновка", exact=True).click()
        expect(page.get_by_role("button", name="🔓 Заблокировать раскладку", exact=True)).to_be_visible()
        expect(page.get_by_text("Перетаскивайте блоки по сетке", exact=False)).to_be_visible()
        page.get_by_role("button",name="Раскладка",exact=True).click()
        expect(page.get_by_role("heading",name="Компоновщик рабочего пространства")).to_be_visible()
        page.get_by_role("button",name="Уведомления",exact=False).first.click()
        expect(page.get_by_label("Уведомления",exact=True)).to_be_visible()
        notification_filter = page.get_by_label("Фильтр уведомлений", exact=True)
        for level in ("error", "info", "warning"):
            notification_filter.select_option(level)
            filtered_events = page.get_by_test_id("notification-events").locator(".event")
            if level in ("error", "info"):
                expect(filtered_events.first).to_be_visible()
            assert filtered_events.evaluate_all("(nodes, level) => nodes.every(node => node.dataset.level === level)", level), level
            if level == "error":
                page.screenshot(path=str(OUT/"s08-12-notification-filter.png"),full_page=True,animations="disabled")
        notification_filter.select_option("all")
        expect(page.get_by_test_id("notification-events").locator(".event").first).to_be_visible()
        page.get_by_role("button",name="Закрыть уведомления").click()
        page.get_by_role("button", name="Доступность", exact=True).click()
        preset_audit = page.get_by_test_id("preset-contrast-audit")
        expect(preset_audit.locator("tbody tr")).to_have_count(7)
        expect(preset_audit.locator("tbody tr[data-status=PASS]")).to_have_count(7)
        expect(page.get_by_test_id("preset-audit-summary")).to_contain_text("7/7 PASS")
        expect(page.get_by_test_id("draft-auto-fix-notes")).to_contain_text("Авто-fix")
        page.screenshot(path=str(OUT/"s08-12-contrast-presets.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="Внешний вид", exact=True).click()
        page.get_by_role("button", name="Расширенный редактор", exact=True).click()
        background_input = page.get_by_label(re.compile("^Фон ·"))
        muted_input = page.get_by_label(re.compile("^Вторичный текст ·"))
        original_muted = muted_input.input_value()
        low_contrast = background_input.input_value()
        muted_input.fill(low_contrast)
        page.get_by_role("button", name="Доступность", exact=True).click()
        fix_notes = page.get_by_test_id("draft-auto-fix-notes")
        expect(fix_notes).to_contain_text("Авто-fix note")
        expect(fix_notes).to_contain_text("не применён автоматически")
        expect(fix_notes).to_contain_text("Предложение #")
        page.get_by_role("button", name="Внешний вид", exact=True).click()
        expect(muted_input).to_have_value(low_contrast)
        muted_input.fill(original_muted)
        page.get_by_role("button", name="Свернуть", exact=True).click()
        page.get_by_role("button", name="Раскладка", exact=True).click()
        page.set_viewport_size({"width": 390, "height": 844})
        assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 2"), "Horizontal overflow"
        page.screenshot(path=str(OUT/"settings-narrow-fixture.png"),full_page=True,animations="disabled")
        # Exercise the actual separately bundled same-origin module; never enable it
        # in production merely because the browser fixture passed.
        result = page.evaluate("""async () => {
          const canvas = document.createElement('canvas');
          canvas.width = canvas.height = 64;
          const worker = new Worker(new URL('./render-worker.js', location.href), {type:'module'});
          try {
            const off = canvas.transferControlToOffscreen();
            const reply = new Promise((resolve,reject) => {
              const timer = setTimeout(()=>reject(Error('worker timeout')),4000);
              worker.onmessage = e => { clearTimeout(timer); resolve(e.data); };
              worker.onerror = e => { clearTimeout(timer); reject(Error(e.message || 'worker error')); };
            });
            worker.postMessage({type:'init',canvas:off},[off]);
            worker.postMessage({type:'draw',id:7,w:64,h:64,points:[{x:0,y:0},{x:1,y:1}],color:'#ff0000'});
            return await reply;
          } finally { worker.terminate(); }
        }""")
        assert result == {"id": 7}, result
        # Browser accessibility modes are separate from an actual DarkReader extension.
        page.emulate_media(forced_colors="active", reduced_motion="reduce")
        expect(page.get_by_role("heading",name="Компоновщик рабочего пространства")).to_be_visible()
        assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 2"), "Forced-colors overflow"
        page.screenshot(path=str(OUT/"settings-forced-colors-fixture.png"),full_page=True,animations="disabled")

        # Explicit UI->Tauri IPC regression: the old fixture never admitted
        # model selection, so it could not catch missing configure permissions.
        # This is simulated IPC only, not a claim of real model inference.
        ipc_page = browser.new_page(viewport={"width": 900, "height": 700})
        ipc_page.add_init_script("""window.__TAURI_INTERNALS__ = {transformCallback: (()=>{let id=0;return ()=>++id;})(), unregisterCallback:()=>{}, invoke: async (cmd, args) => {
          (window.ipcCalls ||= []).push({cmd,args});
          if (cmd === 'plugin:event|listen') return 1;
          if (cmd === 'plugin:event|unlisten') return null;
          if (cmd === 'read_status') return {state:'ready', modelRequired:false, inferenceAvailable:window.fixtureInference!==false};
          if (cmd === 'select_local_model') return {name:'fixture.gguf',sizeBytes:'1048576',sha256:'a'.repeat(64),mode:'cpu'};
          if (cmd === 'create_session') return 'ipc-session';
          if (cmd === 'configure_local_inference') {
            if (window.fixtureRejectConfigure) throw Error('Fixture IPC denied');
            return args.settings;
          }
          if (cmd === 'generate_local') return {generationId:'fixture-generation',sessionId:'ipc-session',streamEpoch:'fixture-epoch'};
          if (cmd === 'cancel_generation') return {generationId:args.generationId,outcome:'cancelled'};
          throw Error('Unexpected IPC fixture command: '+cmd);
        }}; window.fixtureRejectConfigure = true; window.fixtureInference = true;""")
        ipc_page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        ipc_page.get_by_role("button",name="◈ Обзор",exact=True).click()
        expect(ipc_page.get_by_role("button",name="Подключить GGUF")).to_be_disabled()
        expect(ipc_page.get_by_text("Локальный механизм доступен; модель и GPU не проверены",exact=True)).to_be_visible()
        ipc_page.get_by_label("Путь к GGUF").fill("C:/models/fixture.gguf")
        ipc_page.get_by_role("button",name="Подключить GGUF").click()
        expect(ipc_page.get_by_text("fixture.gguf",exact=False).first).to_be_visible()
        # Editing the path invalidates the previously selected model. No stale Send.
        ipc_page.get_by_label("Путь к GGUF").fill("C:/models/other.gguf")
        expect(ipc_page.get_by_role("button",name="Отправить",exact=True)).to_be_disabled()
        ipc_page.get_by_label("Путь к GGUF").fill("C:/models/fixture.gguf")
        ipc_page.get_by_role("button",name="Подключить GGUF").click()
        expect(ipc_page.get_by_text("fixture.gguf",exact=False).first).to_be_visible()
        ipc_page.get_by_label("Ввод сообщения",exact=True).fill("Проверь IPC")
        send = ipc_page.get_by_role("button",name="Отправить",exact=True)
        send.click()
        expect(ipc_page.get_by_role("alert")).to_contain_text("Fixture IPC denied")
        expect(ipc_page.get_by_label("Локальная сессия")).to_have_value("ipc-session")
        expect(ipc_page.get_by_label("Ввод сообщения",exact=True)).to_have_value("Проверь IPC")
        assert len(ipc_page.evaluate("window.ipcCalls.filter(x=>x.cmd==='create_session')")) == 1
        assert not ipc_page.evaluate("window.ipcCalls.some(x=>x.cmd==='generate_local')"), "Generation dispatched after denied configuration"
        ipc_page.evaluate("window.fixtureRejectConfigure=false")
        send.click()
        ipc_page.wait_for_function("window.ipcCalls.some(x=>x.cmd==='generate_local')")
        calls = ipc_page.evaluate("window.ipcCalls.filter(x=>['configure_local_inference','generate_local'].includes(x.cmd))")
        assert [x["cmd"] for x in calls] == [
            "configure_local_inference","configure_local_inference","generate_local"
        ], calls
        assert calls[-1]["args"]["sessionId"] == "ipc-session", calls
        assert calls[-1]["args"]["prompt"] == "Проверь IPC", calls
        assert calls[-2]["args"]["settings"]["backend"] == "auto", calls
        assert calls[-2]["args"]["settings"]["responseMode"] == "fast", calls
        expect(ipc_page.get_by_role("alert")).to_have_count(0)
        expect(ipc_page.get_by_text("Генерация ответа…")).to_be_visible()
        ipc_page.evaluate("window.fixtureInference=false")
        ipc_page.get_by_role("button",name="Статус",exact=True).click()
        expect(ipc_page.get_by_role("button",name="Остановить генерацию")).to_be_enabled()
        ipc_page.get_by_role("button",name="Остановить генерацию").click()
        assert len(ipc_page.evaluate("window.ipcCalls.filter(x=>x.cmd==='cancel_generation')")) == 1
        expect(ipc_page.get_by_role("button",name="Остановить генерацию")).to_be_disabled()

        # P0 stream regressions use mocked Tauri callbacks only; no real GGUF.
        # The bridge stores listeners so a terminal can arrive before generate_local resolves.
        stream_page = browser.new_page(viewport={"width": 900, "height": 700})
        stream_page.add_init_script("""(() => {
          const callbacks = new Map(), listeners = new Map();
          let nextId = 0;
          window.__TAURI_INTERNALS__ = {
            transformCallback: fn => { const id = ++nextId; callbacks.set(id, fn); return id; },
            unregisterCallback: id => callbacks.delete(id),
            invoke: async (cmd, args = {}) => {
              (window.streamCalls ||= []).push({cmd,args});
              if (cmd === 'plugin:event|listen') {
                listeners.set(args.event, args.handler);
                return ++nextId;
              }
              if (cmd === 'plugin:event|unlisten') return null;
              if (cmd === 'read_status') return {state:'ready', modelRequired:false, inferenceAvailable:true};
              if (cmd === 'list_sessions') return ['stream-session','other-session'];
              if (cmd === 'read_dialogue_page') {
                if (args.after === 'old-cursor') return {entries:[{generationId:'stream-generation',sessionId:args.sessionId,prompt:'Quick terminal',text:'<think></think>Fixture streamed reply',state:'completed'}],nextCursor:null};
                return {entries:window.fixtureEntries || JSON.parse(sessionStorage.getItem('fixture-saved-dialogue') || '[]'),nextCursor:window.fixtureCursor || null};
              }
              if (cmd === 'cancel_generation') return {generationId:args.generationId,outcome:'requested'};
              if (cmd === 'read_hardware') return {cpu:null,logicalCpus:null,ramTotalBytes:null,ramAvailableBytes:null,gpus:null,os:null,architecture:'x86_64'};
              if (cmd === 'select_local_model') return {name:'fixture.gguf',sizeBytes:'1048576',sha256:'a'.repeat(64),mode:'cpu'};
              if (cmd === 'create_session') return 'stream-session';
              if (cmd === 'configure_local_inference') return args.settings;
              if (cmd === 'generate_local') {
                const turn = (window.streamTurn = (window.streamTurn || 0) + 1);
                const identity = {generationId:turn===1?'stream-generation':'stream-generation-'+turn,sessionId:'stream-session',streamEpoch:'stream-epoch-'+turn};
                window.streamIdentity = identity;
                return new Promise(resolve => { window.completeStreamInvoke = () => resolve(identity); });
              }
              throw Error('Unexpected stream fixture command: '+cmd);
            }
          };
          window.emitStream = (event, payload) => {
            const id = listeners.get(event); const fn = callbacks.get(id);
            if (!fn) throw Error('No registered stream listener for '+event);
            fn({event,id:0,payload});
          };
          window.streamListeners = () => Array.from(listeners.keys());
          window.streamCalls = [];
        })();""")
        stream_page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        expect(stream_page.locator("[data-audit=chat-model]")).to_be_visible()
        stream_page.wait_for_function("window.streamListeners().length === 3")
        stream_page.get_by_label("Путь к GGUF").fill("C:/models/fixture.gguf")
        stream_page.get_by_role("button",name="Подключить GGUF").click()
        mode = stream_page.get_by_label("Режим ответа", exact=True)
        expect(mode).to_have_value("fast")
        mode.select_option("fast")
        stream_page.get_by_label("Ввод сообщения",exact=True).fill("Quick terminal")
        stream_page.get_by_role("button",name="Отправить",exact=True).click()
        stream_page.wait_for_function("typeof window.completeStreamInvoke === 'function'")
        settings = stream_page.evaluate("window.streamCalls.filter(x=>x.cmd==='configure_local_inference').at(-1).args.settings")
        assert settings["responseMode"] == "fast", settings
        expect(mode).to_be_disabled()
        # A burst of >512 metrics must not silently discard the terminal.
        stream_page.evaluate("""() => {
          for (let i=0;i<513;i++) window.emitStream('local-generation-metrics',{
            generationId:'stream-generation',sessionId:'stream-session',
            streamEpoch:window.streamIdentity.streamEpoch,report:'fixture-metric-'+i
          });
          window.emitStream('local-generation-metrics',{...window.streamIdentity,report:'stage=decoding\\nbackend=vulkan\\ndevice=Fixture GPU\\ngpu_total_bytes=17179869184\\ngpu_free_bytes=5368709120\\ntokens_per_second=12.34'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:'<thi',persistedSeq:'1'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:'nk>\\n\\n</think>\\nFixture streamed reply\\n```js\\nfunction ready() {\\n  return true;\\n}\\n```',persistedSeq:'2'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:' DUPLICATE',persistedSeq:'2'});
          window.fixtureEntries=[{generationId:'old-0',sessionId:'stream-session',prompt:'Oldest prompt',text:'Oldest reply',state:'completed'},{generationId:'old-1',sessionId:'stream-session',prompt:'Earlier prompt',text:'Earlier reply',state:'completed'}];
          window.fixtureCursor='old-cursor';
          window.emitStream('local-generation-terminal',{...window.streamIdentity,state:'completed',error:null});
          window.completeStreamInvoke();
        }""")
        expect(stream_page.get_by_text("Генерация ответа…",exact=True)).to_have_count(0)
        expect(stream_page.get_by_role("button",name="Остановить генерацию")).to_be_disabled()
        expect(stream_page.get_by_text("Fixture streamed reply",exact=True)).to_be_visible()
        glass_message = stream_page.locator(".chat-message.assistant").filter(has_text="Fixture streamed reply")
        expect(glass_message).to_be_visible()
        # WP A1: user and assistant messages carry distinct classes/styles
        user_message = stream_page.locator(".chat-message.user").last
        expect(user_message).to_be_visible()
        assert user_message.evaluate("el=>getComputedStyle(el).justifySelf") == "end"
        assert glass_message.evaluate("el=>getComputedStyle(el).justifySelf") == "start"
        assert "blur" in glass_message.evaluate("el=>getComputedStyle(el).backdropFilter")
        reply_code = glass_message.locator(".reply-markdown pre").filter(has_text="function ready()")
        expect(reply_code).to_be_visible()
        check_glass_code(reply_code)
        reply_code.screenshot(path=str(OUT/"s08-12-reply-code-glass.png"),animations="disabled")
        stream_page.screenshot(path=str(OUT/"chat-stream-fixture.png"),full_page=True,animations="disabled")
        assert stream_page.evaluate("window.streamCalls.filter(x=>x.cmd==='generate_local').length") == 1
        expect(stream_page.locator('[data-audit="chat-model"] .model-summary small')).to_have_text("Завершено")
        expect(stream_page.get_by_text("<think>",exact=False)).to_have_count(0)
        expect(stream_page.get_by_text("DUPLICATE",exact=False)).to_have_count(0)
        # Oldest-first storage is rendered in chronological order, later
        # pages remain available and no duplicate turn is introduced.
        expect(stream_page.get_by_role("button",name="Следующие сообщения")).to_be_visible()
        stream_page.get_by_role("button",name="Следующие сообщения").click()
        expect(stream_page.get_by_role("button",name="Следующие сообщения")).to_have_count(0)
        expect(stream_page.get_by_text("Oldest prompt",exact=True)).to_be_visible()
        prompts = stream_page.locator(".chat-message.user p").all_text_contents()
        assert prompts == ["Oldest prompt","Earlier prompt","Quick terminal"], prompts
        stream_page.get_by_label("Ввод сообщения",exact=True).fill("Stop test")
        stream_page.get_by_role("button",name="Отправить",exact=True).click()
        stream_page.wait_for_function("window.streamTurn===2")
        stream_page.evaluate("window.completeStreamInvoke()")
        expect(stream_page.get_by_role("button",name="Остановить генерацию")).to_be_enabled()
        stream_page.evaluate("""() => {
          window.emitStream('local-generation-metrics',{...window.streamIdentity,report:'stage=decoding\\nbackend=vulkan\\ndevice=Fixture GPU\\ngpu_total_bytes=17179869184\\ngpu_free_bytes=5368709120\\ntokens_per_second=12.34'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:'<thi',persistedSeq:'1'});
        }""")
        expect(stream_page.get_by_text("<thi",exact=True)).to_have_count(0)
        expect(stream_page.locator('[data-audit="chat-metrics"]').get_by_text("12.34",exact=True)).to_have_count(0)
        stream_page.get_by_role("button", name="◈ Обзор", exact=True).click()
        native_metrics = stream_page.locator(".native-metrics")
        expect(native_metrics).to_be_visible()
        check_glass_code(native_metrics)
        native_metrics.screenshot(path=str(OUT/"s08-12-native-metrics-glass.png"),animations="disabled")
        native_dimensions = native_metrics.evaluate("el=>({scrollWidth:el.scrollWidth,clientWidth:el.clientWidth,scrollHeight:el.scrollHeight,clientHeight:el.clientHeight})")
        assert native_dimensions["scrollWidth"] <= native_dimensions["clientWidth"] + 2, native_dimensions
        if native_dimensions["scrollHeight"] > native_dimensions["clientHeight"]:
            native_metrics.evaluate("el=>el.scrollTop=el.scrollHeight")
            assert native_metrics.evaluate("el=>el.scrollTop") > 0, native_dimensions
        stream_page.get_by_label("Навигация").get_by_role("button", name="▣ Чат", exact=True).click()
        footer=stream_page.locator(".status-bar")
        expect(footer).to_contain_text("Backend: VULKAN")
        expect(footer).to_contain_text("12.34 т/с")
        expect(footer).to_contain_text("VRAM: 11.00 GiB / 16.00 GiB")
        expect(footer).to_contain_text("Контекст: 8192")
        # A partial report from another backend is not permission to reuse
        # the previous device's measured speed, device name or GPU memory.
        stream_page.evaluate("""window.emitStream('local-generation-metrics',{
          ...window.streamIdentity,report:'stage=decoding\\nbackend=cpu'})""")
        expect(footer).to_contain_text("Backend: CPU")
        expect(footer).not_to_contain_text("12.34")
        expect(footer).not_to_contain_text("Fixture GPU")
        expect(footer).to_contain_text("VRAM: —")
        stream_page.evaluate("""window.emitStream('local-generation-metrics',{
          ...window.streamIdentity,report:'stage=decoding\\nbackend=vulkan\\ndevice=Fixture GPU\\ngpu_total_bytes=17179869184\\ngpu_free_bytes=5368709120\\ntokens_per_second=12.34'})""")
        expect(footer).to_contain_text("Backend: VULKAN")
        stream_page.evaluate("""() => {
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:'nk>real reasoning</think>Partial answer',persistedSeq:'2'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:' DUPLICATE',persistedSeq:'2'});
          window.emitStream('local-generation-delta',{...window.streamIdentity,streamEpoch:'wrong',text:' FOREIGN',persistedSeq:'3'});
        }""")
        expect(stream_page.get_by_text("Partial answer",exact=True)).to_be_visible()
        expect(stream_page.get_by_text("Размышления модели",exact=True)).to_be_visible()
        expect(stream_page.get_by_text("DUPLICATE",exact=False)).to_have_count(0)
        expect(stream_page.get_by_text("FOREIGN",exact=False)).to_have_count(0)
        stream_page.get_by_role("button",name="Остановить генерацию").click()
        expect(stream_page.get_by_role("button",name="Остановить генерацию")).to_be_disabled()
        expect(stream_page.get_by_label("Ввод сообщения",exact=True)).to_be_disabled()
        expect(stream_page.locator('[data-audit="chat-model"] .model-summary small')).to_have_text("Остановка…")
        stream_page.evaluate("""() => {
          window.emitStream('local-generation-terminal',{...window.streamIdentity,state:'cancelled',error:'stage=cancelled: exchange cancelled'});
        }""")
        expect(stream_page.locator('[data-audit="chat-model"] .model-summary small')).to_have_text("Остановлено")
        expect(stream_page.get_by_label("Ввод сообщения",exact=True)).to_be_enabled()
        expect(stream_page.get_by_role("alert")).to_have_count(0)
        assert stream_page.evaluate("window.streamCalls.filter(x=>x.cmd==='cancel_generation').length") == 1
        # Session-scoped metrics must not leak into another conversation.
        session_control = stream_page.get_by_label("Локальная сессия")
        expect(footer).to_contain_text("Backend: VULKAN")
        session_control.select_option("other-session")
        expect(footer).to_contain_text("Backend: —")
        expect(footer).not_to_contain_text("12.34")
        expect(footer).not_to_contain_text("Fixture GPU")
        expect(stream_page.get_by_text("Partial answer", exact=True)).to_have_count(0)
        # A host response bearing a foreign session ID must not enter the UI.
        stream_page.evaluate("""window.fixtureEntries = [{generationId:'foreign-record',
          sessionId:'stream-session',prompt:'FOREIGN HISTORY',text:'foreign data',state:'completed'}]""")
        stream_page.get_by_role("button", name="Обновить диалог").click()
        expect(stream_page.get_by_role("status").filter(has_text="другой сессии")).to_be_visible()
        expect(stream_page.get_by_text("FOREIGN HISTORY", exact=True)).to_have_count(0)
        stream_page.evaluate("window.fixtureEntries = null")
        session_control.select_option("stream-session")
        # Reasoning-only completion at the native token cap must not be called
        # a successful answer, including after canonical history reconciliation.
        stream_page.get_by_role("button",name="Настроить модель").click()
        limit = stream_page.get_by_label("Максимум токенов",exact=True)
        context = stream_page.get_by_label("Контекст",exact=True)
        limit.select_option("2048")
        context.select_option("2048")
        expect(limit).to_have_value("1024")
        expect(limit.locator('option[value="2048"]')).to_have_attribute("disabled","")
        context.select_option("8192")
        limit.select_option("4096")
        context.select_option("4096")
        expect(limit).to_have_value("2048")
        expect(limit.locator('option[value="4096"]')).to_have_attribute("disabled","")
        limit.select_option("512")
        stream_page.get_by_role("button",name="Свернуть",exact=True).click()
        stream_page.get_by_label("Ввод сообщения",exact=True).fill("Reasoning cap test")
        stream_page.get_by_role("button",name="Отправить",exact=True).click()
        stream_page.wait_for_function("window.streamTurn===3")
        stream_page.evaluate("window.completeStreamInvoke()")
        expect(stream_page.get_by_role("button",name="Остановить генерацию")).to_be_enabled()
        stream_page.evaluate("""() => {
          window.emitStream('local-generation-delta',{...window.streamIdentity,text:'<think>Long reasoning only',persistedSeq:'1'});
        }""")
        expect(stream_page.get_by_text("Модель размышляет…",exact=True)).to_be_visible()
        stream_page.evaluate("""() => {
          window.emitStream('local-generation-metrics',{...window.streamIdentity,report:'stage=decoding\\ngenerated_tokens=512\\noutput_token_limit=512\\nfinish_reason=token_limit'});
          window.fixtureEntries=[{generationId:'stream-generation-3',sessionId:'stream-session',prompt:'Reasoning cap test',text:'<think>Long reasoning only',state:'completed'}];
          window.fixtureCursor=null;
          sessionStorage.setItem('fixture-saved-dialogue',JSON.stringify(window.fixtureEntries));
          window.emitStream('local-generation-terminal',{...window.streamIdentity,state:'completed',error:null});
        }""")
        expect(stream_page.locator('[data-audit="chat-model"] .model-summary small')).to_have_text("Лимит токенов")
        expect(stream_page.get_by_text("Модель · Лимит токенов",exact=True)).to_be_visible()
        expect(stream_page.get_by_text("Лимит токенов исчерпан; итоговый ответ не сформирован.",exact=False)).to_be_visible()
        runtime = stream_page.locator('[data-audit="chat-metrics"]')
        runtime.get_by_role("button", name="Показать", exact=True).click()
        expect(runtime.get_by_text("512",exact=True)).to_be_visible()
        benchmark_input = runtime.get_by_label("Импорт Benchmark Lab report", exact=True)
        benchmark_input.set_input_files({"name": "measured.json", "mimeType": "application/json", "buffer": json.dumps(benchmark_report()).encode("utf-8")})
        expect(runtime.get_by_text("measured.json · suite v1 · полное покрытие", exact=False)).to_be_visible()
        benchmark = runtime.locator("[data-testid=benchmark-lab]")
        expect(benchmark.get_by_text("TTFT worker · measured", exact=True)).to_have_count(6)
        expect(benchmark.get_by_text("TTFT worker · measured", exact=True).first).to_be_visible()
        expect(benchmark.get_by_text("100 мс / 100 мс · n=2/2", exact=True).first).to_be_visible()
        expect(benchmark.get_by_text("Actual placement: vulkan/Radeon RX 7800 XT (n=2)", exact=True).first).to_be_visible()
        expect(benchmark.locator("article h4").filter(has_text="small")).to_have_count(1)
        expect(benchmark.get_by_text("131.0.0.0", exact=True)).to_be_visible()
        expect(benchmark.get_by_text("19045 · WindowsPowerShell 5.1.19045.1", exact=True)).to_be_visible()
        simulator = runtime.locator("[data-testid=resource-simulator]")
        expect(simulator.get_by_label("Benchmark cache")).to_be_visible()
        simulator.get_by_role("button", name="cold", exact=True).click()
        expect(simulator.get_by_role("button", name="cold", exact=True)).to_have_attribute("aria-pressed", "true")
        expect(simulator.get_by_text("Источник: validated Benchmark report · cold.", exact=False)).to_be_visible()
        runtime.screenshot(path=str(OUT/"benchmark-lab-import.png"), animations="disabled")
        rejected_report = benchmark_report()
        rejected_report["status"] = "ESTIMATED"
        benchmark_input.set_input_files({"name": "estimated.json", "mimeType": "application/json", "buffer": json.dumps(rejected_report).encode("utf-8")})
        expect(runtime.get_by_role("alert").filter(has_text="Не удалось импортировать отчёт")).to_be_visible()
        expect(stream_page.get_by_role("button",name="Скопировать размышления",exact=True)).to_be_visible()
        expect(stream_page.get_by_role("button",name="Остановить генерацию")).to_be_disabled()
        expect(stream_page.get_by_label("Ввод сообщения",exact=True)).to_be_enabled()
        stream_page.get_by_role("button", name="Подготовить быстрый повтор", exact=True).click()
        expect(stream_page.get_by_label("Режим ответа", exact=True)).to_have_value("fast")
        expect(stream_page.get_by_label("Ввод сообщения", exact=True)).to_have_value("Reasoning cap test")
        assert stream_page.evaluate("window.streamTurn") == 3, "Retry must wait for an explicit Send"
        # Selected owned session survives a reload. Fixture native storage is
        # deliberately read-only; the previous real IPC acceptance covers writes.
        stream_page.reload()
        expect(stream_page.get_by_label("Локальная сессия")).to_have_value("stream-session")
        expect(stream_page.get_by_text("Модель · Ответ не сформирован",exact=True)).to_be_visible()
        expect(stream_page.get_by_text("Модель завершила генерацию без итогового ответа.",exact=False)).to_be_visible()
        # CHAT-01: out-of-order persisted deltas must be reconciled in seq order,
        # and a late delta after the terminal must not corrupt the final text.
        stream_page.get_by_label("Ввод сообщения",exact=True).fill("Order test")
        stream_page.get_by_role("button",name="Отправить",exact=True).click()
        stream_page.wait_for_function("typeof window.completeStreamInvoke === 'function'")
        stream_page.evaluate("""() => {
          const id = window.streamIdentity;
          window.emitStream('local-generation-delta',{...id,text:'cond ',persistedSeq:'2'});
          window.emitStream('local-generation-delta',{...id,text:'first ',persistedSeq:'1'});
          window.emitStream('local-generation-terminal',{...id,state:'completed',error:null});
          window.completeStreamInvoke();
          window.emitStream('local-generation-delta',{...id,text:' LATE',persistedSeq:'3'});
        }""")
        expect(stream_page.get_by_text("first cond ",exact=False)).to_be_visible()
        assert "cond first " not in stream_page.locator(".chat-message.assistant").last.inner_text()
        expect(stream_page.get_by_text("LATE",exact=False)).to_have_count(0)
        stream_page.close()

        # Failed stream subscription must surface an actionable error and
        # must not silently dispatch a generation with no event listeners.
        denied_page = browser.new_page(viewport={"width": 900, "height": 700})
        denied_page.add_init_script("""(() => {
          let nextId = 0;
          window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener:()=>{}};
          window.rejectStream = true;
          window.__TAURI_INTERNALS__ = {
            transformCallback: () => ++nextId,
            unregisterCallback: () => {},
            invoke: async (cmd, args = {}) => {
              (window.deniedStreamCalls ||= []).push({cmd,args});
              if (cmd === 'plugin:event|listen') {
                if (window.rejectStream && args.event === 'local-generation-metrics')
                  throw Error('Fixture stream subscription denied');
                return ++nextId;
              }
              if (cmd === 'plugin:event|unlisten') return null;
              if (cmd === 'read_status') return {state:'ready',modelRequired:false,inferenceAvailable:true};
              if (cmd === 'read_dialogue_page') return {entries:[],nextCursor:null};
              if (cmd === 'select_local_model') return {name:'fixture.gguf',sizeBytes:'1048576',sha256:'a'.repeat(64),mode:'cpu'};
              if (cmd === 'create_session') return 'denied-session';
              if (cmd === 'configure_local_inference') return args.settings;
              if (cmd === 'generate_local') {
                if (window.rejectStream) throw Error('Generation must not be sent without subscription');
                return {generationId:'retry-generation',sessionId:'denied-session',streamEpoch:'retry-epoch'};
              }
              throw Error('Unexpected denied-stream command: '+cmd);
            }
          };
          window.deniedStreamCalls = [];
        })();""")
        denied_page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        denied_page.get_by_role("button",name="◈ Обзор",exact=True).click()
        expect(denied_page.get_by_role("alert")).to_contain_text("Fixture stream subscription denied")
        denied_page.get_by_label("Путь к GGUF").fill("C:/models/fixture.gguf")
        denied_page.get_by_role("button",name="Подключить GGUF").click()
        denied_page.get_by_label("Ввод сообщения",exact=True).fill("Retry the same prompt")
        denied_page.get_by_role("button",name="Отправить",exact=True).click()
        expect(denied_page.get_by_role("alert")).to_contain_text("Fixture stream subscription denied")
        assert not denied_page.evaluate("window.deniedStreamCalls.some(x=>x.cmd==='generate_local')")
        assert denied_page.evaluate("window.deniedStreamCalls.filter(x=>x.cmd==='plugin:event|unlisten').length") >= 2
        expect(denied_page.get_by_label("Ввод сообщения",exact=True)).to_have_value("Retry the same prompt")
        denied_page.evaluate("window.rejectStream=false")
        denied_page.get_by_role("button",name="Отправить",exact=True).click()
        denied_page.wait_for_function("window.deniedStreamCalls.some(x=>x.cmd==='generate_local')")
        call=denied_page.evaluate("window.deniedStreamCalls.filter(x=>x.cmd==='generate_local')")
        assert len(call)==1 and call[0]["args"]["prompt"]=="Retry the same prompt", call
        expect(denied_page.get_by_role("alert")).to_have_count(0)
        denied_page.close()

        ux_page = browser.new_page(viewport={"width": 1280, "height": 900})
        ux_page.on("pageerror", lambda e: errors.append(str(e)))
        ux_page.add_init_script("""(() => {
          let nextId = 0;
          const callbacks = new Map();
          const candidate = (name, path, adapter) => ({
            name, path, sizeBytes:'1048576',
            catalog:{adapter,name,revision:'latest',architecture:'llama',contextLength:2048,layers:1,
              parameterCount:'1000000',fileType:2,quantization:'Q4_K_M',
              declaredSha256:'a'.repeat(64),declaredSizeBytes:'1048576'}
          });
          const cached = candidate('Cached GGUF','C:/models/cached.gguf','ollama');
          try {
            localStorage.setItem('drmLLMstudio.modelCatalogCache', JSON.stringify({
              version:1,scope:'',savedAtUnixMs:1700000000000,candidates:[cached]
            }));
          } catch {}
          window.fixtureSha = 'a'.repeat(64);
          window.catalogMode = 'offline';
          window.fixtureCatalog = [candidate('Fixture GGUF','C:/models/fixture.gguf','huggingFace')];
          window.historyMode = 'empty';
          window.mutateOnGenerate = false;
          window.rejectClipboard = false;
          window.fixturePerformance = null;
          window.__TAURI_INTERNALS__ = {
            transformCallback: fn => { const id = ++nextId; callbacks.set(id, fn); return id; },
            unregisterCallback: id => callbacks.delete(id),
            invoke: async (cmd, args = {}) => {
              (window.uxCalls ||= []).push({cmd,args});
              if (cmd === 'plugin:event|listen') return ++nextId;
              if (cmd === 'plugin:event|unlisten') return null;
              if (cmd === 'read_status') return {state:'ready',modelRequired:false,inferenceAvailable:true,appVersion:'0.1.9',releaseTag:'fixture'};
              if (cmd === 'read_hardware') return {cpu:'Fixture CPU',logicalCpus:8,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',gpus:[{name:'Fixture GPU',dedicatedBytes:'4294967296',software:false}],os:'Fixture OS',architecture:'x86_64'};
              if (cmd === 'read_performance') return window.fixturePerformance;
              if (cmd === 'check_portable_update') return {status:'current',message:'Fixture current',version:null};
              if (cmd === 'list_preview_releases') return [];
              if (cmd === 'list_sessions') return ['ux-session'];
              if (cmd === 'list_local_models') {
                if (window.catalogMode === 'offline') throw Error('Fixture catalog offline');
                return window.fixtureCatalog;
              }
              if (cmd === 'select_local_model') return {name:'fixture.gguf',sizeBytes:'1048576',sha256:window.fixtureSha,mode:'local'};
              if (cmd === 'read_dialogue_page') {
                if (window.historyMode === 'error') throw Error('Fixture history unavailable');
                if (window.historyMode === 'pages') {
                  if (args.after === 'cursor-1') return {entries:[{generationId:'ux-2',sessionId:args.sessionId,prompt:'Second question',text:'Second answer',state:'completed'}],nextCursor:null};
                  return {entries:[{generationId:'ux-1',sessionId:args.sessionId,prompt:'First question',text:'First answer',state:'completed'}],nextCursor:'cursor-1'};
                }
                return {entries:[],nextCursor:null};
              }
              if (cmd === 'create_session') return 'ux-session';
              if (cmd === 'configure_local_inference') return args.settings;
              if (cmd === 'generate_local') {
                if (window.mutateOnGenerate) throw Error('GGUF изменился после регистрации SHA-256; выберите файл заново');
                throw Error('Unexpected generation in UX fixture');
              }
              throw Error('Unexpected UX fixture command: '+cmd);
            }
          };
          Object.defineProperty(navigator, 'clipboard', {configurable:true,value:{writeText:async text => {
            if (window.rejectClipboard) throw Error('Fixture clipboard denied');
            window.copiedText = text;
          }}});
        })();""")
        ux_page.goto("http://127.0.0.1:"+str(server.server_port)+"/")
        expect(ux_page.get_by_role("status").filter(has_text="Offline: известные каталоги недоступны")).to_be_visible()
        expect(ux_page.get_by_role("status").filter(has_text="Показан локальный кэш")).to_be_visible()
        expect(ux_page.get_by_label("Найденные модели GGUF")).to_contain_text("Cached GGUF")
        ux_page.evaluate("window.catalogMode='ready'")
        ux_page.get_by_role("button",name="Ollama / Hugging Face / LM Studio",exact=True).click()
        expect(ux_page.get_by_role("status").filter(has_text="только чтение, без network")).to_be_visible()
        assert ux_page.evaluate("JSON.parse(localStorage.getItem('drmLLMstudio.modelCatalogCache')).candidates[0].catalog.adapter") == "huggingFace"
        ux_page.get_by_label("Найденные модели GGUF").select_option("C:/models/fixture.gguf")
        expect(ux_page.get_by_text("a" * 64,exact=True)).to_be_visible()
        ux_page.get_by_role("button",name="Настроить модель",exact=True).click()
        expect(ux_page.get_by_test_id("catalog-metadata")).to_contain_text("huggingFace")
        expect(ux_page.get_by_test_id("catalog-metadata")).to_contain_text("не перепроверен")
        ux_page.evaluate("window.catalogMode='offline'")
        ux_page.get_by_role("button",name="Ollama / Hugging Face / LM Studio",exact=True).click()
        expect(ux_page.get_by_role("status").filter(has_text="Offline: каталог недоступен")).to_be_visible()
        expect(ux_page.get_by_label("Найденные модели GGUF")).to_contain_text("Fixture GGUF")

        ux_page.get_by_label("Локальная сессия").select_option("ux-session")
        expect(ux_page.get_by_role("heading",name="Сохранённых сообщений пока нет",exact=True)).to_be_visible()
        ux_page.evaluate("window.historyMode='error'")
        ux_page.get_by_role("button",name="Обновить диалог",exact=True).click()
        expect(ux_page.get_by_role("status").filter(has_text="Не удалось загрузить диалоги")).to_be_visible()
        ux_page.evaluate("window.historyMode='pages'")
        ux_page.get_by_role("button",name="Повторить загрузку",exact=True).click()
        expect(ux_page.get_by_text("First question",exact=True)).to_be_visible()
        ux_page.get_by_role("button",name="Следующие сообщения",exact=True).click()
        expect(ux_page.get_by_text("Second question",exact=True)).to_be_visible()
        expect(ux_page.get_by_role("button",name="Следующие сообщения",exact=True)).to_have_count(0)
        first_turn = ux_page.locator(".chat-turn").filter(has_text="First question")
        first_turn.get_by_role("button",name="Скопировать ответ",exact=True).click()
        expect(ux_page.get_by_role("status").filter(has_text="Ответ скопирован.")).to_be_visible()
        assert ux_page.evaluate("window.copiedText") == "First answer"
        second_turn = ux_page.locator(".chat-turn").filter(has_text="Second question")
        ux_page.evaluate("window.rejectClipboard=true")
        second_turn.get_by_role("button",name="Скопировать ответ",exact=True).click()
        expect(ux_page.get_by_role("alert").filter(has_text="Fixture clipboard denied")).to_be_visible()
        ux_page.evaluate("window.rejectClipboard=false")
        first_turn.get_by_role("button",name="Скопировать ответ",exact=True).click()
        expect(ux_page.get_by_role("status").filter(has_text="Ответ скопирован.")).to_be_visible()

        ux_page.evaluate("window.mutateOnGenerate=true")
        ux_page.get_by_label("Ввод сообщения",exact=True).fill("Mutation check")
        ux_page.get_by_role("button",name="Отправить",exact=True).click()
        expect(ux_page.get_by_role("alert").filter(has_text="GGUF изменился после регистрации")).to_be_visible()
        expect(ux_page.get_by_text("a" * 64,exact=True)).to_have_count(0)
        ux_page.evaluate("window.mutateOnGenerate=false; window.fixtureSha='b'.repeat(64)")
        ux_page.get_by_role("button",name="Перерегистрировать GGUF",exact=True).click()
        expect(ux_page.get_by_role("alert").filter(has_text="GGUF изменился после регистрации")).to_have_count(0)
        expect(ux_page.get_by_text("b" * 64,exact=True)).to_be_visible()
        assert ux_page.get_by_text("b" * 64,exact=True).evaluate("el => el.getBoundingClientRect().right <= el.closest('.panel').getBoundingClientRect().right + 2")

        ux_page.get_by_label("Навигация").get_by_role("button",name="▤ Ресурсы",exact=True).click()
        expect(ux_page.get_by_text("Fixture CPU",exact=False).first).to_be_visible()
        ux_page.get_by_label("Навигация").get_by_role("button",name="▣ Чат",exact=True).click()
        performance_panel = ux_page.locator("section.panel").filter(has_text="Performance Inspector")
        performance_panel.get_by_role("button",name="Показать",exact=True).click()
        expect(ux_page.get_by_text("До matching snapshot measured-значения недоступны.",exact=False)).to_be_visible()
        ux_page.get_by_role("link",name="Перейти к замеру Performance Inspector",exact=True).click()
        assert ux_page.evaluate("location.hash") == "#performance-inspector-measurement"
        ux_page.evaluate("""() => {
          window.fixturePerformance = {
            generationId:'ux-measurement',sessionId:'ux-session',stage:'completed',backend:'cpu',device:null,
            firstTokenMs:100,prefillMs:50,decodeMs:100,generatedTokens:10,decodeTokensPerSecond:20,
            gpuTotalBytes:null,gpuFreeBytes:null,ramTotalBytes:'17179869184',ramAvailableBytes:'8589934592',
            modelSha256:'b'.repeat(64),contextLength:2048,gpuLayers:0,gpuModelBufferMib:0,
            hostModelBufferMib:1,promptTokens:5,sampledAtUnixMs:Date.now()-601000
          };
        }""")
        expect(ux_page.get_by_text("Snapshot старше 10 минут. Выполните новый замер в Performance Inspector",exact=False)).to_be_visible()
        assert ux_page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2")
        ux_page.screenshot(path=str(OUT/"discovery-history-ux-fixture.png"),full_page=True,animations="disabled")
        ux_page.close()
        page.emulate_media(forced_colors="none", reduced_motion="no-preference")
        page.set_viewport_size({"width": 1440, "height": 1000})
        page.get_by_role("button", name="Настройки", exact=True).click()
        tabs = page.locator("nav.tabs")
        for tab, filename in (("Внешний вид", "localization-appearance.png"),
                              ("Раскладка", "localization-layout.png"),
                              ("Поведение", "localization-behavior.png"),
                              ("Уведомления", "localization-notifications.png"),
                              ("Доступность", "localization-accessibility.png"),
                              ("Экспорт / Импорт", "localization-configuration.png")):
            tabs.get_by_role("button", name=tab, exact=True).click()
            if tab == "Внешний вид":
                page.get_by_role("button", name="Расширенный редактор", exact=True).click()
                page.screenshot(path=str(OUT / "localization-advanced.png"), full_page=True, animations="disabled")
                page.get_by_role("button", name="Свернуть", exact=True).click()
            page.screenshot(path=str(OUT / filename), full_page=True, animations="disabled")
        page.set_viewport_size({"width": 390, "height": 844})
        page.get_by_label("Навигация").get_by_role("button", name="▣ Чат", exact=True).click()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), "Mobile chat overflow"
        expect(page.locator(".chat-composer-dock")).to_be_visible()
        page.screenshot(path=str(OUT/"s08-12-mobile-chat-390.png"),full_page=True,animations="disabled")
        page.get_by_label("Навигация").get_by_role("button", name="◈ Обзор", exact=True).click()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), "Mobile overview overflow"
        expect(page.locator(".virtual-dialogue-list")).to_be_visible()
        page.screenshot(path=str(OUT/"s08-12-mobile-overview-390.png"),full_page=True,animations="disabled")
        page.get_by_role("button", name="Настройки", exact=True).click()
        mobile_tabs = page.locator("nav.tabs")
        for tab in ("Внешний вид", "Раскладка", "Поведение", "Производительность", "Уведомления", "Доступность", "Экспорт / Импорт", "План разработки"):
            mobile_tabs.get_by_role("button", name=tab, exact=True).click()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), "Mobile settings overflow: " + tab
            if tab == "Доступность":
                page.screenshot(path=str(OUT/"s08-12-mobile-settings-390.png"),full_page=True,animations="disabled")
        page.keyboard.press("Control+k")
        expect(page.get_by_role("dialog")).to_be_visible()
        assert page.get_by_role("dialog").evaluate("el=>el.getBoundingClientRect().width <= innerWidth + 2")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), "Mobile palette overflow"
        page.keyboard.press("Escape")
        page.get_by_role("button", name="Уведомления", exact=False).first.click()
        expect(page.get_by_label("Фильтр уведомлений", exact=True)).to_be_visible()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 2"), "Mobile notifications overflow"
        page.get_by_role("button", name="Закрыть уведомления").click()
        ipc_page.close()
        assert not errors, errors
        print("PASS: desktop React fixture; screenshots are not native/real telemetry evidence; Chromium",browser.version)
        browser.close()
finally:
    server.shutdown()
    server.server_close()
