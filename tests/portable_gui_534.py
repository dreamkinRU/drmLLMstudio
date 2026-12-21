"""One-off release evidence on a fresh Windows runner. No source/IPC substitution."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
from http.client import HTTPConnection
from contextlib import closing

from playwright.sync_api import sync_playwright, expect

TARGET = 'preview-v0.1.9-534'
BINARY = 'drmLLMstudio.exe'
WORKER = 'drm-stdio-local-worker.exe'
SUMS = 'SHA256SUMS.txt'
RELEASES = {
    'v0.1.8': ('8fcc04b6002e2e8a6666ffec51967b92bf9efba1891c040d4a6733774edccb56',
               '74d80a658846ac0d96f7da7970fdfea9401438b9bcf177903a36920a5e5c51f7'),
    'preview-v0.1.9-531': ('083dbe12d61708af98f6b9f1aaadcbb4d33052736fc9062c9a9030e3e9ca4f4c',
                           'd7dcdd16a64a52b9118511bc029fc294b4ab6b99a4404dc46c9764f673477393'),
    TARGET: ('2aa24d14f6e349be9c14fd9fb90ef584c0f1901a323ee7cf59adf7b7295b53a2',
             'ad1d0d008119814b3397c08128eaea5922c987a5b935401c58b509fd8c7cc1cf'),
}
COMMON = {WORKER: 'afb4bb64af2c1d48e7a3aef38a531b6360290485cb4f960974a43b177282edbb',
          'README.md': '709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f'}
PROMPT = 'Once upon a time'


def assets(tag):
    exe, sums = RELEASES[tag]
    return {BINARY: exe, SUMS: sums, **COMMON}


def verify(path, expected):
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f'Unexpected SHA-256 for {path.name}')


def download(url, path, digest):
    subprocess.run(['curl.exe', '-fsSL', '--retry', '2', '--max-time', '90', url, '-o', str(path)], check=True)
    verify(path, digest)


def view(pw, process=None):
    # Only the isolated WebView2 launched in this test job gets debugging flags.
    endpoint = 'http://127.0.0.1:9234'
    deadline = time.monotonic() + 50
    last = None
    while time.monotonic() < deadline:
        if process and process.poll() is not None:
            raise RuntimeError(f'Desktop exited before rendering: {process.returncode}')
        try:
            with closing(HTTPConnection("127.0.0.1", 9234, timeout=2)) as conn:
                conn.request('GET', '/json/list')
                targets = json.load(conn.getresponse())
            pages = [t['url'] for t in targets if t.get('type') in ('page', 'webview')]
            if pages != last:
                print('Test WebView pages:', pages)
                last = pages
            if any('tauri.localhost' in url or url.startswith('tauri://') for url in pages):
                break
        except OSError as exc:
            last = str(exc)
        time.sleep(0.5)
    else:
        raise TimeoutError(f'Desktop WebView2 did not appear: {last}')
    browser = pw.chromium.connect_over_cdp(endpoint, timeout=15000)
    page = next(p for c in browser.contexts for p in c.pages
                if 'tauri.localhost' in p.url or p.url.startswith('tauri://'))
    page.set_default_timeout(30000)
    page.locator('.update-action').wait_for()
    return page


def record(db):
    with closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)) as con:
        rows = con.execute('SELECT id,session_id,prompt,state,persisted_seq,bytes_written FROM generations').fetchall()
        fragments = con.execute('SELECT generation_id,seq,text FROM checkpoints ORDER BY rowid').fetchall()
    assert len(rows) == 1 and rows[0][2:4] == (PROMPT, 'completed') and rows[0][5] > 0, rows
    assert fragments and all(r[0] == rows[0][0] for r in fragments)
    return rows, fragments


def run(pw, source):
    root = Path(tempfile.mkdtemp(prefix='portable-gui-'))
    proof = Path('gui-proof')
    proof.mkdir(exist_ok=True)
    data = root / 'isolated'
    data.mkdir()
    model = data / 'stories260K.gguf'
    db = data / 'drmLLMstudio' / 'history.sqlite3'
    for name, digest in assets(source).items():
        download(f'https://github.com/dreamkinRU/drmLLMstudio/releases/download/{source}/{name}', root/name, digest)
    download('https://huggingface.co/ggml-org/tiny-llamas/resolve/def3e2dd70df35ecbf6403ea347de4c5977220c1/stories260K.gguf',
             model, '047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b')
    print('Verified source files and model', source)
    env = dict(os.environ, APPDATA=str(data), WEBVIEW2_USER_DATA_FOLDER=str(data/'browser'),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9234')
    old = subprocess.Popen([str(root/BINARY)], env=env, cwd=root)
    print('Launched test Desktop', old.pid)
    page = None
    try:
        page = view(pw, old)
        print('Original UI ready', page.locator('.branch-label').inner_text())
        page.locator('select:has(option[value=cpu])').select_option('cpu')
        page.get_by_label('Контекст', exact=True).select_option('2048')
        page.get_by_label('Максимум токенов', exact=True).select_option('128')
        page.get_by_label('Путь к GGUF', exact=True).fill(str(model))
        page.get_by_role('button', name='Подключить GGUF', exact=True).click()
        page.locator('.composer textarea').fill(PROMPT)
        page.get_by_role('button', name='Отправить', exact=True).click()
        page.locator('.chat-turn .copy-saved').wait_for(timeout=90000)
        before = record(db)
        reply = page.locator('.chat-turn .reply-markdown').inner_text()
        assert reply.strip()
        page.screenshot(path=proof/'before.png')
        print('PASS generated chat in old GUI. Clicking embedded update action.')
        action = page.locator('.update-action')
        expect(action).to_contain_text('534', timeout=45000)
        action.click()
        old.wait(timeout=150)
        report = root/'.drm-portable-update-result.txt'
        deadline = time.monotonic() + 90
        while not report.exists() and time.monotonic() < deadline:
            time.sleep(0.5)
        status = report.read_text(encoding='utf-8-sig')
        print(status)
        assert f'Updated to {TARGET}.' in status
        assert 'Downloaded files=1' in status and 'reused files=2' in status
        for name, digest in assets(TARGET).items():
            verify(root/name, digest)
        page = view(pw)
        expect(page.locator('.status-version')).to_contain_text(TARGET)
        expect(page.locator('.branch-label')).to_contain_text(TARGET)
        expect(page.locator('.chat-turn')).to_have_count(1, timeout=30000)
        assert page.locator('.chat-turn .reply-markdown').inner_text() == reply
        assert record(db) == before
        print('PASS automatic restart with exact target EXE and identical SQLite turn, checkpoints and visible answer')
        print('WebView CSS viewport', page.evaluate('() => [innerWidth, innerHeight, devicePixelRatio]'))
        page.screenshot(path=proof/'restarted.png')
        page.get_by_role('button', name='Превью', exact=True).click()
        item = page.locator('.preview-panel li').filter(has_text=TARGET)
        item.get_by_role('button', name='Проверить', exact=True).click()
        expect(page.locator('.status-update')).to_contain_text('уже установлена', timeout=30000)
        page.screenshot(path=proof/'repeat.png')
        print('PASS exact-tag GUI recheck')
    finally:
        if page and not page.is_closed():
            print('Footer:', page.locator('.status-update').inner_text(timeout=3000))
            page.screenshot(path=proof/'last.png', timeout=5000)
        if old.poll() is None:
            print('Window state before test cleanup:')
            subprocess.run(['powershell.exe', '-NoProfile', '-Command',
                            f'Get-Process -Id {old.pid} | Format-List MainWindowTitle,Responding,StartTime'])
            old.terminate()


if __name__ == '__main__':
    if os.environ.get('GITHUB_ACTIONS') != 'true' or sys.platform != 'win32':
        raise SystemExit('Disposable Windows GitHub runner required')
    sys.stdout.reconfigure(encoding='utf-8')
    with sync_playwright() as runtime:
        run(runtime, sys.argv[1])
