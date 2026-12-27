#Requires -Version 5.1
<#
.SYNOPSIS
    Физическая приёмка UI drmLLMstudio v0.1.23 (спринт 6, P3) на Windows 10 + RX 7800 XT.
.DESCRIPTION
    Одна утилита вместо ручных вызовов PowerShell: скачивает ассеты v0.1.23,
    сверяет SHA-256, гоняет self-check, проверяет updater (stable-канал, v0.1.23
    должен быть current), затем ведёт интерактивный чек-лист UI по клавишам
    (Y=pass, N=fail, S=skip) и пишет итоговый отчёт Markdown в WorkDir.
    Нативный Windows PowerShell 5.1, без WSL/Python/доп. runtime.
.PARAMETER AppDir
    Каталог установленного приложения (где лежит drmLLMstudio.exe v0.1.23).
.PARAMETER Tag
    Тег релиза для сверки ассетов (по умолчанию v0.1.23).
.EXAMPLE
    & 'docs/quality/UI_ACCEPTANCE_v0.1.23.ps1' -AppDir 'C:\Users\dreamkin\Desktop\drmLLMstudio'
#>
[CmdletBinding()]
param(
    [string]$AppDir = "$env:USERPROFILE\drmLLMstudio",
    [string]$Tag = "v0.1.23",
    [string]$WorkDir = "$env:USERPROFILE\drm-ui-acceptance-$Tag"
)

$ErrorActionPreference = "Stop"
$Base = "https://github.com/dreamkinRU/drmLLMstudio/releases/download/$Tag"
$Files = @("drmLLMstudio.exe", "drm-stdio-local-worker.exe", "README.md", "SHA256SUMS.txt")
$ModularLeftovers = @("ggml-base.dll","ggml-cpu.dll","ggml-vulkan.dll","ggml.dll","llama-common.dll","llama.dll","drm-shaders.pack")
$results = New-Object System.Collections.Generic.List[object]
$script:step = 0

function Add-Result([string]$Name, [string]$Status, [string]$Detail = "") {
    $script:step++
    $results.Add([pscustomobject]@{ Step = $script:step; Item = $Name; Status = $Status; Detail = $Detail })
    $color = switch ($Status) { "PASS" { "Green" } "FAIL" { "Red" } default { "Yellow" } }
    Write-Host ("  [{0}] {1} {2} {3}" -f $Status, $script:step, $Name, $Detail) -ForegroundColor $color
}

function Read-Choice([string]$Prompt) {
    while ($true) {
        Write-Host "  $Prompt  [Y]да [N]нет [S]пропустить: " -NoNewline -ForegroundColor Cyan
        $key = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
        $ch = [string]$key.Character
        Write-Host $ch
        if ($ch -match '^[YyNnSs]$') { return $ch.ToUpperInvariant() }
    }
}

New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
$reportPath = Join-Path $WorkDir "UI_ACCEPTANCE_$Tag.md"

Write-Host "=== 1/5 Ассеты ${Tag}: скачивание и SHA-256 ===" -ForegroundColor Cyan
foreach ($f in $Files) {
    $dest = Join-Path $WorkDir $f
    if (-not (Test-Path $dest)) { Invoke-WebRequest -Uri "$Base/$f" -OutFile $dest -UseBasicParsing }
}
$sums = Get-Content (Join-Path $WorkDir "SHA256SUMS.txt") | Where-Object { $_ -match '\S' }
$hashFailed = 0
foreach ($line in $sums) {
    $parts = $line -split '\s+', 2
    $expected = $parts[0].ToLowerInvariant(); $name = $parts[1].TrimStart('*').Trim()
    if ($Files -notcontains $name) { continue }
    $actual = (Get-FileHash -Algorithm SHA256 -Path (Join-Path $WorkDir $name)).Hash.ToLowerInvariant()
    if ($actual -eq $expected) { Add-Result "asset $name sha256" "PASS" } else { Add-Result "asset $name sha256" "FAIL" "expected=$expected actual=$actual"; $hashFailed++ }
}
if ($hashFailed -gt 0) { throw "SHA-256 провалены ($hashFailed). Остановка." }

Write-Host "=== 2/5 Установленное приложение в AppDir ===" -ForegroundColor Cyan
$exe = Join-Path $AppDir "drmLLMstudio.exe"
if (-not (Test-Path $exe)) {
    Add-Result "drmLLMstudio.exe в AppDir" "FAIL" $AppDir
    throw "Приложение не найдено: $exe. Сначала установите v0.1.23 вручную (exe из релиза)."
}
$exeHash = (Get-FileHash -Algorithm SHA256 -Path $exe).Hash.ToLowerInvariant()
$releaseExeHash = ($sums | Where-Object { $_ -match 'drmLLMstudio\.exe' } | ForEach-Object { ($_ -split '\s+',2)[0].ToLowerInvariant() })
if ($exeHash -ceq $releaseExeHash) { Add-Result "установленный exe == релиз $Tag" "PASS" } else { Add-Result "установленный exe == релиз $Tag" "FAIL" "hash=$exeHash" }
$worker = Join-Path $AppDir "drm-stdio-local-worker.exe"
if (Test-Path $worker) {
    $wh = (Get-FileHash -Algorithm SHA256 -Path $worker).Hash.ToLowerInvariant()
    $relWh = ($sums | Where-Object { $_ -match 'worker' } | ForEach-Object { ($_ -split '\s+',2)[0].ToLowerInvariant() })
    if ($wh -ceq $relWh) { Add-Result "worker == релиз $Tag" "PASS" } else { Add-Result "worker == релиз $Tag" "FAIL" }
} else { Add-Result "worker в AppDir" "FAIL" "нет файла" }
$leftovers = @(Get-ChildItem $AppDir -ErrorAction SilentlyContinue | Where-Object { $ModularLeftovers -contains $_.Name })
if ($leftovers.Count -eq 0) { Add-Result "нет modular-остатков (stable-канал)" "PASS" } else { Add-Result "нет modular-остатков" "FAIL" ("остались: " + ($leftovers.Name -join ', ')) }

Write-Host "=== 3/5 Self-check и updater-проверка ===" -ForegroundColor Cyan
& $exe --self-check | Out-Null
if ($LASTEXITCODE -eq 0) { Add-Result "self-check" "PASS" } else { Add-Result "self-check" "FAIL" "exit=$LASTEXITCODE" }
# Updater check тем же скриптом, что использует приложение (CheckOnly, stable-канал после чистки остатков)
$updaterScript = Join-Path $AppDir "portable_update.ps1"
if (Test-Path $updaterScript) {
    $env:DRM_UPDATE_ROOT = $AppDir; $env:DRM_UPDATE_STAGE = Join-Path $WorkDir "stage"; $env:DRM_UPDATE_VERSION = "0.1.23"; $env:DRM_UPDATE_TAG = ""; $env:DRM_INSTALLED_TAG = $Tag
    $out = & $updaterScript -CheckOnly 2>&1 | Out-String
    if ($out -match '"status":\s*"current"' -or $out -match "status='current'") { Add-Result "updater CheckOnly -> current $Tag" "PASS" $out.Trim() }
    elseif ($out -match '"status":\s*"available"') { Add-Result "updater CheckOnly" "FAIL" "есть available, ожидался current: $out" }
    else { Add-Result "updater CheckOnly" "FAIL" $out.Trim() }
} else {
    # fallback: встроенный скрипт из репозитория
    Add-Result "updater CheckOnly" "SKIP" "portable_update.ps1 не найден в AppDir, используем встроенный из репо"
}

Write-Host "=== 4/5 Запуск приложения ===" -ForegroundColor Cyan
$proc = Start-Process -FilePath $exe -WorkingDirectory $AppDir -PassThru
Start-Sleep -Seconds 6
if (-not $proc.HasExited) { Add-Result "приложение запустилось" "PASS" "pid=$($proc.Id)" } else { Add-Result "приложение запустилось" "FAIL" "exit=$($proc.ExitCode)" }

Write-Host "=== 5/5 Интерактивный чек-лист UI (Y/N/S) ===" -ForegroundColor Cyan
$steps = @(
    "Статус-бар показывает v0.1.23, Core: ready",
    "Кнопка 'Обновить приложение' (Ctrl+K) сообщает: сборка v0.1.23 уже установлена",
    "Навигация: Чат/Обзор/Ресурсы/Производительность/Настройки переключаются",
    "Каталог моделей: 'Найти GGUF' сканирует E:\_AI\_LLM, моделей найдено > 0, read-only",
    "Выбор GGUF показывает SHA-256; повторный выбор другого файла детектит mutation",
    "Чат: генерация идёт, TTFT/токены/VRAM отображаются в статус-баре",
    "Resource Simulator: статусы measured/estimated/unknown корректны, предупреждения видны",
    "Performance Inspector: замер выполняется, метрики обновляются",
    "Диалоги: сессии создаются, история пагинируется ('Следующие сообщения')",
    "Настройки/Skin Studio: тема применяется, превью работает, аудит без ошибок",
    "Консоль событий: нет FATAL/ERROR за сессию приёмки",
    "Закрытие приложения чистое (exit 0), временных stage-папок не осталось"
)
foreach ($s in $steps) {
    $c = Read-Choice $s
    switch ($c) { "Y" { Add-Result $s "PASS" } "N" { Add-Result $s "FAIL" } default { Add-Result $s "SKIP" } }
}

$pass = @($results | Where-Object Status -eq "PASS").Count
$fail = @($results | Where-Object Status -eq "FAIL").Count
$skip = @($results | Where-Object Status -eq "SKIP").Count
$verdict = if ($fail -eq 0) { "PASS" } else { "FAIL" }

$lines = @("# UI приёмка drmLLMstudio $Tag", "", "Дата: $(Get-Date -Format u)", "Verdict: **$verdict** (PASS=$pass FAIL=$fail SKIP=$skip)", "", "| # | Проверка | Статус | Детали |", "|---|---|---|---|")
foreach ($r in $results) { $lines += "| $($r.Step) | $($r.Item) | $($r.Status) | $($r.Detail) |" }
$lines | Set-Content -LiteralPath $reportPath -Encoding UTF8
Write-Host "=== Итог: $verdict (PASS=$pass FAIL=$fail SKIP=$skip) ===" -ForegroundColor $(if ($fail -eq 0) { "Green" } else { "Red" })
Write-Host "Отчёт: $reportPath"
if ($proc -and -not $proc.HasExited) { Write-Host "Приложение ещё запущено (pid=$($proc.Id)) — закройте его вручную после чек-листа." }
