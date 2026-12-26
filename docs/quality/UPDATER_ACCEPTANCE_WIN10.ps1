#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$SourceSqlite,
    [string]$WorkDir = (Join-Path $env:USERPROFILE 'drm-updater-acceptance-v0.1.21'),
    [string]$EvidenceDir = (Join-Path $env:USERPROFILE 'drm-updater-acceptance')
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSEdition -ne 'Desktop' -or $PSVersionTable.PSVersion -lt [version]'5.1') {
    throw 'Запускайте runbook через Windows PowerShell 5.1.'
}
$os = Get-CimInstance Win32_OperatingSystem
$webView = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -Name pv -ErrorAction SilentlyContinue
if ($os.Version -notlike '10.0.*') { throw 'Этот runbook закреплён за Windows 10 x64.' }
if (-not [Environment]::Is64BitOperatingSystem) { throw 'Требуется Windows 10 x64.' }

$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$runDir = Join-Path $WorkDir ('run-' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssffffZ'))
Write-Host '=== 1/2 Automated local Stable v0.1.20 -> v0.1.21 acceptance ===' -ForegroundColor Cyan
Write-Host "Windows build: $($os.BuildNumber); WebView2: $($webView.pv); PowerShell: $($PSVersionTable.PSVersion)"
& (Join-Path $repo 'apps/desktop/scripts/accept_stable_release.ps1') `
    -BaselineTag 'v0.1.20' `
    -TargetTag 'v0.1.21' `
    -CurrentVersion '0.1.20' `
    -ExpectedBaselineSha '2104fac1224b9ac48cad085d59ca7e29906c9447' `
    -ExpectedSourceSha 'b1ef83cc9d08fee3c98575e79679a398014cceee' `
    -SourceSqlite $SourceSqlite `
    -WorkDir $runDir `
    -EvidenceDir $EvidenceDir

Write-Host '=== 2/2 Физическая проверка UI и независимое acceptance ===' -ForegroundColor Cyan
Write-Host @"
Automated harness завершился PASS. Он не закрывает ручные пункты:
  [ ] В перезапущенном окне Visible version = 0.1.21, WebView2 открылся без ошибки.
  [ ] Existing session и сообщения из copied SQLite открываются; prompt/response/chunks читаются.
  [ ] Повторный Ctrl+K / «Обновить приложение»: actual check_portable_update возвращает status=current и downloadBytes=0; raw result сохранён, повторной загрузки нет.
  [ ] Worker и GGUF не загружались повторно; downloaded files/bytes совпали с JSON evidence.
  [ ] Зафиксированы Windows build, WebView2, GPU/driver, DPI, exact SourceSqlite SHA256 и evidence JSON.
  [ ] Независимый reviewer сверил raw log/JSON и exact release SHA; owner acceptance записан отдельно.

Общий physical acceptance = PARTIAL, пока каждый ручной пункт не отмечен PASS.
При FAIL сохраните payload и .drm-portable-update для recovery; не удаляйте release и не публикуйте ничего.
Evidence directory: $EvidenceDir
Payload run directory: $runDir
"@
