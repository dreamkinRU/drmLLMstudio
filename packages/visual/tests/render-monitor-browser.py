"""Chromium smoke test for the original plugin's two monitor surfaces, not React/Tauri."""
from pathlib import Path
import os
import re
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1] / 'plugins' / 'drmrender' / 'dist'
order = ['contracts','configuration','cache','profiler','resource-guard','hardware-profiler','visibility','data-pipeline','scheduler','compatibility','backends','recovery','benchmark','optimizer','inspector','index']
def flatten(src):
    return re.sub(r'\bexport\s+(?=(class|function|const|async)\b)', '', re.sub(r'(?m)^\s*(?:import|export\s*\*)[^;]*;', '', src)).replace('import.meta.url','location.href')
bundle = '\n'.join(flatten((root / (name + '.js')).read_text()) for name in order)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH','/usr/bin/chromium'), headless=True, args=['--no-sandbox','--disable-gpu','--disable-dev-shm-usage'])
    page = browser.new_page(viewport={'width': 900, 'height': 600})
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.set_content('<div id="value"></div><div id="series" style="width:300px;height:80px" hidden></div>')
    page.add_script_tag(content=bundle + '\nwindow.Plugin=DrmRenderPlugin;window.defaults=DEFAULT_PROFILE;')
    page.evaluate('''() => {
      const p=window.plugin=new window.Plugin();
      p.setProfile({...window.defaults,mode:'adaptive',worker:false,allowVisibleChanges:false});
      p.mount({id:'ram-value',kind:'text',element:document.getElementById('value'),priority:1,backend:'dom'});
      p.mount({id:'ram-series',kind:'svg',element:document.getElementById('series'),priority:2,backend:'svg'});
      p.update('ram-value',{kind:'text',text:'60.0%'});
      p.update('ram-series',{kind:'svg',points:[{x:1,y:60}],label:'fixture 1'});
    }''')
    page.wait_for_function("document.getElementById('value').textContent==='60.0%'")
    page.evaluate('''() => {
      document.getElementById('series').hidden=false;
      window.plugin.updatePressure({ram:.96,timestamp:performance.now()});
      window.plugin.update('ram-value',{kind:'text',text:'96.0%'});
      window.plugin.update('ram-series',{kind:'svg',points:[{x:1,y:60},{x:2,y:96}],label:'fixture 2'});
    }''')
    page.wait_for_function("document.getElementById('value').textContent==='96.0%' && document.querySelector('#series svg').getAttribute('aria-label')==='fixture 2'")
    result = page.evaluate('''() => {const p=window.plugin;return {policy:p.getPolicy(),metrics:p.getMetrics(),points:document.querySelector('#series polyline').getAttribute('points')}}''')
    assert result['policy']['level'] == 3 and result['policy']['effects'] == 'full', result
    assert result['metrics']['surfaceCount'] == 2 and result['metrics']['errors'] == 0, result
    assert len(result['points'].split(' ')) == 2, result
    page.evaluate('window.plugin.shutdown()')
    assert page.locator('#value span, #series svg').count() == 0
    assert not errors, errors
    print('PASS: original DOM/SVG surfaces, hidden-to-visible update, RAM pressure policy, metrics, shutdown; Chromium', browser.version)
    browser.close()
