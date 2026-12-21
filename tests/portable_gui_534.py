"""One-off release evidence on a fresh Windows runner. No source/IPC substitution."""
import hashlib
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing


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


def desktop(stage, exe, model, proof):
    code = r"""
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$ErrorActionPreference='Stop'
function AppWindow {
    $proc = Get-Process -Name drmLLMstudio -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $env:TEST_APP -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($proc) { return [Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle) }
}
function FindControl([string]$Pattern,[int]$Seconds=20) {
    $until=[DateTime]::UtcNow.AddSeconds($Seconds)
    do {
        $window=AppWindow
        if ($window) {
            $items=$window.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
            foreach ($item in $items) {
                try {
                    if ($item.Current.Name -match $Pattern -and $item.Current.IsEnabled) { return $item }
                } catch [Windows.Automation.ElementNotAvailableException] { }
            }
        }
        Start-Sleep -Milliseconds 400
    } while ([DateTime]::UtcNow -lt $until)
    throw "UI Automation timed out waiting for $Pattern"
}
function ClickControl([string]$Pattern) {
    $button=FindControl $Pattern
    Write-Host "Invoke $($button.Current.Name)"
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function SetField([string]$Pattern,[string]$Value) {
    $field=FindControl $Pattern
    $field.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($Value)
}
function SaveWindow {
    $window=AppWindow
    if (!$window) { return }
    $items=$window.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
    $names=@(foreach($item in $items) {
        if ($item.Current.Name) { "$($item.Current.ControlType.ProgrammaticName): $($item.Current.Name)" }
    })
    Write-Host "UI tree ($($names.Count) names): " ($names -join ' | ')
    Write-Host "Footer: " (($names | Select-Object -Last 10) -join ' | ')
    Write-Host "Window: $($window.Current.BoundingRectangle)"
    try {
        Add-Type -AssemblyName System.Drawing
        Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class WindowCapture { [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags); }'
        $bounds=$window.Current.BoundingRectangle
        $bitmap=New-Object Drawing.Bitmap ([int]$bounds.Width),([int]$bounds.Height)
        $graphics=[Drawing.Graphics]::FromImage($bitmap)
        $dc=$graphics.GetHdc()
        try { $null=[WindowCapture]::PrintWindow([IntPtr]$window.Current.NativeWindowHandle,$dc,2) }
        finally { $graphics.ReleaseHdc($dc) }
        $bitmap.Save($env:TEST_SHOT,[Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose()
        $bitmap.Dispose()
    } catch { Write-Warning "Optional screenshot unavailable: $_" }
}
try {
    if ($env:TEST_STEP -eq 'before') {
        $null=FindControl '^Обновить (до|приложение)' 35
        SetField '^Путь к GGUF$' $env:TEST_MODEL
        ClickControl '^Подключить GGUF        SetField '^Ввод сообщения$' 'Once upon a time'
        ClickControl '^Отправить$'
        $null=FindControl '^Копировать' 100
        SaveWindow
    } elseif ($env:TEST_STEP -eq 'update') {
        ClickControl '^Обновить до .*534'
    } else {
        $null=FindControl 'preview-v0\.1\.9-534' 40
        $null=FindControl 'Once upon a time' 30
        $null=FindControl '^Копировать$'
        SaveWindow
        ClickControl '^Превью$'
        ClickControl '^Проверить$'
        $null=FindControl 'уже установлена'
        SaveWindow
    }
} catch {
    SaveWindow
    throw
}
"""
    script = exe.parent / 'control.ps1'
    script.write_text(code, encoding='utf-8-sig')
    env = dict(os.environ, TEST_STEP=stage, TEST_SHOT=str((proof/f'{stage}.png').resolve()),
               TEST_APP=str(exe), TEST_MODEL=str(model))
    subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-File', str(script)],
                   env=env, timeout=220, check=True)


def record(db):
    with closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)) as con:
        rows = con.execute('SELECT id,session_id,prompt,state,persisted_seq,bytes_written FROM generations').fetchall()
        fragments = con.execute('SELECT generation_id,seq,text FROM checkpoints ORDER BY rowid').fetchall()
    assert len(rows) == 1 and rows[0][2:4] == (PROMPT, 'completed') and rows[0][5] > 0, rows
    assert fragments and all(r[0] == rows[0][0] for r in fragments)
    return rows, fragments


def run(source):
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
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--force-renderer-accessibility')
    old = subprocess.Popen([str(root/BINARY)], env=env, cwd=root)
    print('Launched test Desktop', old.pid)
    try:
        desktop('before', root/BINARY, model, proof)
        before = record(db)
        print('PASS generated chat in old GUI. Clicking embedded update action.')
        desktop('update', root/BINARY, model, proof)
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
        desktop('after', root/BINARY, model, proof)
        assert record(db) == before
        print('PASS automatic restart, exact target EXE, same SQLite turn and checkpoints, visible answer and repeat check')
    finally:
        if old.poll() is None:
            print('Window state before test cleanup:')
            subprocess.run(['powershell.exe', '-NoProfile', '-Command',
                            f'Get-Process -Id {old.pid} | Format-List MainWindowTitle,Responding,StartTime'])
            old.terminate()


if __name__ == '__main__':
    if os.environ.get('GITHUB_ACTIONS') != 'true' or sys.platform != 'win32':
        raise SystemExit('Disposable Windows GitHub runner required')
    sys.stdout.reconfigure(encoding='utf-8')
    run(sys.argv[1])

        Start-Sleep -Seconds 3
        SaveWindow
        SetField '^Ввод сообщения$' 'Once upon a time'
        ClickControl '^Отправить$'
        $null=FindControl '^Копировать$' 75
        SaveWindow
    } elseif ($env:TEST_STEP -eq 'update') {
        ClickControl '^Обновить до .*534'
    } else {
        $null=FindControl 'preview-v0\.1\.9-534' 40
        $null=FindControl 'Once upon a time' 30
        $null=FindControl '^Копировать$'
        SaveWindow
        ClickControl '^Превью$'
        ClickControl '^Проверить$'
        $null=FindControl 'уже установлена'
        SaveWindow
    }
} catch {
    SaveWindow
    throw
}
"""
    script = exe.parent / 'control.ps1'
    script.write_text(code, encoding='utf-8-sig')
    env = dict(os.environ, TEST_STEP=stage, TEST_SHOT=str((proof/f'{stage}.png').resolve()),
               TEST_APP=str(exe), TEST_MODEL=str(model))
    subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-File', str(script)],
                   env=env, timeout=165, check=True)


def record(db):
    with closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)) as con:
        rows = con.execute('SELECT id,session_id,prompt,state,persisted_seq,bytes_written FROM generations').fetchall()
        fragments = con.execute('SELECT generation_id,seq,text FROM checkpoints ORDER BY rowid').fetchall()
    assert len(rows) == 1 and rows[0][2:4] == (PROMPT, 'completed') and rows[0][5] > 0, rows
    assert fragments and all(r[0] == rows[0][0] for r in fragments)
    return rows, fragments


def run(source):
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
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--force-renderer-accessibility')
    old = subprocess.Popen([str(root/BINARY)], env=env, cwd=root)
    print('Launched test Desktop', old.pid)
    try:
        desktop('before', root/BINARY, model, proof)
        before = record(db)
        print('PASS generated chat in old GUI. Clicking embedded update action.')
        desktop('update', root/BINARY, model, proof)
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
        desktop('after', root/BINARY, model, proof)
        assert record(db) == before
        print('PASS automatic restart, exact target EXE, same SQLite turn and checkpoints, visible answer and repeat check')
    finally:
        if old.poll() is None:
            print('Window state before test cleanup:')
            subprocess.run(['powershell.exe', '-NoProfile', '-Command',
                            f'Get-Process -Id {old.pid} | Format-List MainWindowTitle,Responding,StartTime'])
            old.terminate()


if __name__ == '__main__':
    if os.environ.get('GITHUB_ACTIONS') != 'true' or sys.platform != 'win32':
        raise SystemExit('Disposable Windows GitHub runner required')
    sys.stdout.reconfigure(encoding='utf-8')
    run(sys.argv[1])
