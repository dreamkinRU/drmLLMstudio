#Requires -Version 5.1
<#
.SYNOPSIS
    Физическая приёмка drmLLMstudio v0.1.19 на Windows 10 x64 + RX 7800 XT.
.DESCRIPTION
    Нативный PowerShell 5.1, без внешних зависимостей. Скачивает Portable-ассеты
    релиза v0.1.19, сверяет SHA-256 со встроенным SHA256SUMS.txt через Get-FileHash,
    запускает --self-check и выводит ручной чек-лист 13 сценариев из
    docs/visual/SKIN_STUDIO_ACCEPTANCE.md. Запускать на целевой машине с WebView2.
.NOTES
    Автор: lead-агент спринта 2026-12-26. Результаты сохраняйте вручную в
    docs/quality/SPRINT_ACCEPTANCE_2026-12-26.md или отдельным отчётом.
#>
[CmdletBinding()]
param(
    [string]$WorkDir = "$env:USERPROFILE\drm-acceptance",
    [string]$Tag = "v0.1.19"
)

$ErrorActionPreference = "Stop"
$Base = "https://github.com/dreamkinRU/drmLLMstudio/releases/download/$Tag"
$Files = @("drmLLMstudio.exe", "drm-stdio-local-worker.exe", "README.md", "SHA256SUMS.txt")

Write-Host "=== 1/4 Скачивание ассетов $Tag ===" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
foreach ($f in $Files) {
    $dest = Join-Path $WorkDir $f
    if (-not (Test-Path $dest)) {
        Invoke-WebRequest -Uri "$Base/$f" -OutFile $dest -UseBasicParsing
    }
    Write-Host "  OK $f"
}

Write-Host "=== 2/4 Проверка SHA-256 по SHA256SUMS.txt ===" -ForegroundColor Cyan
$sums = Get-Content (Join-Path $WorkDir "SHA256SUMS.txt") | Where-Object { $_ -match '\S' }
$failed = 0
foreach ($line in $sums) {
    $parts = $line -split '\s+', 2
    $expected = $parts[0].ToLowerInvariant()
    $name = $parts[1].TrimStart('*').Trim()
    if ($Files -notcontains $name) { continue }
    $actual = (Get-FileHash -Algorithm SHA256 -Path (Join-Path $WorkDir $name)).Hash.ToLowerInvariant()
    if ($actual -eq $expected) {
        Write-Host "  PASS $name" -ForegroundColor Green
    } else {
        Write-Host "  FAIL $name expected=$expected actual=$actual" -ForegroundColor Red
        $failed++
    }
}
if ($failed -gt 0) { throw "SHA-256 проверка провалена: $failed файлов не совпали. Остановка." }

Write-Host "=== 3/4 Self-check ===" -ForegroundColor Cyan
& (Join-Path $WorkDir "drmLLMstudio.exe") --self-check
if ($LASTEXITCODE -ne 0) { throw "Self-check завершился с кодом $LASTEXITCODE" }
Write-Host "  PASS self-check" -ForegroundColor Green

Write-Host "=== 4/4 Ручная приёмка (13 сценариев) ===" -ForegroundColor Cyan
Write-Host @"
Запустите приложение двойным кликом по drmLLMstudio.exe в каталоге:
  $WorkDir

Требования окружения (зафиксируйте перед началом):
  Windows build : (Get-CimInstance Win32_OperatingSystem).BuildNumber
  WebView2      : версия из Edge WebView2 Runtime в 'Программы и компоненты'
  GPU/driver    : RX 7800 XT + версия драйвера из Radeon Software
  DPI           : масштаб в Параметрах дисплея

Чек-лист (подробно в docs/visual/SKIN_STUDIO_ACCEPTANCE.md):
  [ ] LOC-01  Локализация всех вкладок Skin Studio, Rule Editor, FilePicker с клавиатуры
  [ ] BOOT-01 Запуск standalone + Desktop, все секции Skin Studio видимы, нет ошибок WebView2
  [ ] PROF-01 4 встроенных профиля: Предпросмотр / Отменить
  [ ] PROF-02 3 сохранённых профиля, переключение без перезапуска
  [ ] PROF-03 Перезагрузка standalone: тема и профили из localStorage
  [ ] DND-01  Перетаскивание панелей местами
  [ ] DND-02  Escape / потеря фокуса во время drag — порядок не меняется
  [ ] DND-03  Drop за пределы зоны — ничего не меняется
  [ ] DND-04  Профиль в preview и вне его; prefers-reduced-motion
  [ ] RULE-01  Фильтр критичности INFO..CRITICAL в Rule Editor
  [ ] RULE-02  Импорт темы с низким контрастом блокируется (CRITICAL)
  [ ] EDIT-01  Apply / Restore / Cancel
  [ ] FILE-01  Экспорт/импорт .drmskin, отказ для >64 КБ и битого JSON
  [ ] LAYOUT-01 1920x1080, 1280x720, 390x844 при DPI 100% и 150%
  [ ] GPU-01  На RX 7800 XT: Обзор/Настройки/Skin Studio отзывчивы, телеметрия реальная

Для каждого: PASS / FAIL + комментарий. Общий PASS — только если все PASS.
"@

Write-Host "Готово. Каталог приёмки: $WorkDir" -ForegroundColor Green
