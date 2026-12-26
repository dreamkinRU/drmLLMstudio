[CmdletBinding()]
param(
  [ValidatePattern('^preview-(?:modular-)?v[0-9]+\.[0-9]+\.[0-9]+-[0-9]+$')]
  [string]$BaselineTag = 'preview-v0.1.17-716',
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^preview-(?:modular-)?v[0-9]+\.[0-9]+\.[0-9]+-[0-9]+$')]
  [string]$TargetTag,
  [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
  [string]$CurrentVersion = '0.1.17',
  [string]$ExpectedSourceSha = ''
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
Set-Location $repo
. ./apps/desktop/src-tauri/src/portable_update.ps1
function Invoke-SqliteAcceptance([string[]]$Arguments) {
  $output = & python (Join-Path $PSScriptRoot 'update_sqlite_acceptance.py') @Arguments
  if ($LASTEXITCODE -ne 0) { throw "SQLite acceptance helper failed: $output" }
  return $output
}
if ($ExpectedSourceSha -and $ExpectedSourceSha -notmatch '^[0-9a-f]{40}$') {
  throw 'Invalid expected source SHA'
}
$work = Join-Path $env:RUNNER_TEMP ('drm-modular-accept-' + [guid]::NewGuid().ToString('N'))
$root = Join-Path $work 'installed'
$stage = Join-Path $root '.drm-portable-update'
New-Item -ItemType Directory -Path $root, $stage | Out-Null
$savedAppData = $env:APPDATA

try {
  $env:APPDATA = Join-Path $work 'appdata'
  $historyDir = Join-Path $env:APPDATA 'drmLLMstudio'
  New-Item -ItemType Directory -Path $historyDir | Out-Null
  $headers = @{'User-Agent' = 'drmLLMstudio-Portable'; 'Accept' = 'application/vnd.github+json'}
  if ($env:GH_TOKEN) { $headers.Authorization = "Bearer $env:GH_TOKEN" }
  $old = Invoke-RestMethod -Uri "https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/$BaselineTag" -Headers $headers
  if ($old.draft -or !$old.prerelease -or $old.tag_name -cne $BaselineTag) { throw 'Invalid Preview baseline' }
  $stableBefore = (Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest' -Headers $headers).tag_name
  $env:DRM_INSTALLED_TAG = $old.tag_name
  $baselineNames = if ($old.tag_name -cmatch '^preview-modular-') { @($script:PortableNames + $script:RuntimeNames) } else { @($script:PortableNames) }
  foreach ($name in $baselineNames) {
    $asset = @($old.assets | Where-Object { $_.name -ceq $name })
    if ($asset.Count -ne 1) { throw "Missing baseline asset: $name" }
    Save-ReleaseAsset $asset[0] $old.tag_name (Join-Path $root $name) $script:Limit
  }
  Assert-PortableFiles $root
  $sentinel = Join-Path $root 'user-data.txt'
  [IO.File]::WriteAllText($sentinel, 'preserve')
  $historyDb = Join-Path $historyDir 'history.sqlite3'
  $historyBefore = Invoke-SqliteAcceptance @('create', $historyDb) | ConvertFrom-Json
  $baselineCopy = Join-Path $work 'baseline'
  New-Item -ItemType Directory -Path $baselineCopy | Out-Null
  foreach ($name in $baselineNames) {
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination (Join-Path $baselineCopy $name)
  }
  Copy-Item -LiteralPath $sentinel -Destination (Join-Path $baselineCopy 'user-data.txt')
  Copy-Item -LiteralPath $historyDb -Destination (Join-Path $baselineCopy 'history.sqlite3')
  $baselineExeHash = (Get-FileHash -LiteralPath (Join-Path $baselineCopy 'drmLLMstudio.exe') -Algorithm SHA256).Hash
  $rollbackRuntimeNames = @($script:PortableNames[1]) + $script:RuntimeNames

  $version = (Get-Content ./apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
  if ([version]$version -lt [version]$CurrentVersion) { throw 'Target is older than baseline' }
  $target = Invoke-RestMethod -Uri "https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/$TargetTag" -Headers $headers
  if (!$target.prerelease -or $target.draft -or $target.tag_name -cne $TargetTag) { throw 'Expected published Preview target' }
  if ($ExpectedSourceSha -and $target.target_commitish -cne $ExpectedSourceSha) { throw 'Target source SHA mismatch' }
  $latest = Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest' -Headers $headers
  if ($latest.tag_name -ne $stableBefore) { throw 'Stable changed during Preview acceptance' }
  $updaterNames = @($script:PortableNames + $script:RuntimeNames)
  foreach ($name in $updaterNames) {
    $asset = @($target.assets | Where-Object { $_.name -ceq $name })
    if ($asset.Count -ne 1) { throw "Missing target asset: $name" }
  }
  $skinAssets = @($target.assets | Where-Object { $_.name -ceq 'drmSkinStudio.zip' -or $_.name -ceq 'drmSkinStudio.zip.sha256' })
  if ($skinAssets.Count -ne 0 -and $skinAssets.Count -ne 2) { throw 'Incomplete optional Skin assets' }

  $expectedDownloaded = 0
  $expectedReused = 0
  $expectedNames = @()
  [long]$expectedBytes = 0
  foreach ($name in $updaterNames) {
    $asset = @($target.assets | Where-Object { $_.name -ceq $name })[0]
    if ($asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw "Target digest missing: $name" }
    $digest = $Matches[1]
    if ((Test-Path (Join-Path $root $name)) -and (Get-FileHash (Join-Path $root $name)).Hash -ieq $digest) {
      if ($name -ne 'SHA256SUMS.txt') { $expectedReused++ }
    } else {
      $expectedBytes += [long]$asset.size
      $expectedNames += $name
      if ($name -ne 'SHA256SUMS.txt') { $expectedDownloaded++ }
    }
  }
  $expectedNameList = @($expectedNames | Sort-Object) -join ','
  $check = Prepare-Portable $root $stage $CurrentVersion -CheckOnly -Tag $TargetTag
  if ($check.status -ne 'available' -or $check.downloadBytes -ne $expectedBytes -or $expectedBytes -le 0 -or (@($check.downloadedFileNames | Sort-Object) -join ',') -cne $expectedNameList) {
    throw ("Expected changed Preview: " + ($check | ConvertTo-Json -Compress) + "; expected bytes=$expectedBytes names=$expectedNameList")
  }
  $result = Prepare-Portable $root $stage $CurrentVersion -Tag $TargetTag
  if ($result.status -ne 'staged' -or $result.downloadedFiles -ne $expectedDownloaded -or $result.reusedFiles -ne $expectedReused -or $result.downloadedBytes -ne $expectedBytes -or $result.downloadBytes -ne $expectedBytes -or (@($result.downloadedFileNames | Sort-Object) -join ',') -cne $expectedNameList) {
    throw ("Differential network update failed: " + ($result | ConvertTo-Json -Compress) + "; expected bytes=$expectedBytes names=$expectedNameList")
  }
  $env:DRM_UPDATE_REPORT = "Downloaded files=$(@($result.downloadedFileNames).Count); reused files=$($result.reusedFiles); downloaded bytes=$($result.downloadedBytes). Files: $($result.downloadedFileNames -join ', ')."
  $parent = Start-Process -FilePath (Join-Path $env:SystemRoot 'System32\cmd.exe') -ArgumentList '/c exit 0' -PassThru
  $parent.WaitForExit()
  Apply-Portable $root $stage $parent.Id $result.version
  $report = Get-Content (Join-Path $root '.drm-portable-update-result.txt') -Raw
  if (!$report.StartsWith("Updated to $($result.version).")) { throw $report }
  Assert-PortableFiles $root
  foreach ($name in $updaterNames) {
    $asset = @($target.assets | Where-Object { $_.name -ceq $name })[0]
    if ($asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw "Target digest missing: $name" }
    if ((Get-FileHash (Join-Path $root $name)).Hash -ine $Matches[1]) { throw "Installed digest mismatch: $name" }
  }
  if ([IO.File]::ReadAllText($sentinel) -cne 'preserve') { throw 'User data changed during update' }
  $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)
  $after = Prepare-Portable $root $root $version -CheckOnly -Tag $TargetTag
  if ($after.status -ne 'current' -or $after.version -ne $TargetTag -or $after.downloadBytes -ne 0) { throw 'Update is not idempotent for exact tag' }
  $identity = Start-Process -FilePath (Join-Path $root 'drmLLMstudio.exe') -ArgumentList @('--verify-build-tag', $TargetTag) -WorkingDirectory $root -Wait -PassThru
  if ($identity.ExitCode -ne 0) { throw 'Updated binary reports wrong build tag' }
  Write-Host "PASS real network differential update, exact files/bytes, restart, idempotence, SQLite history and preserved data: $report"

  $rollback = Join-Path $work 'rollback'
  $next = Join-Path $work 'rollback-next'
  $backup = Join-Path $work 'rollback-backup'
  New-Item -ItemType Directory -Path $rollback, $next, $backup | Out-Null
  foreach ($name in $baselineNames) {
    Copy-Item -LiteralPath (Join-Path $baselineCopy $name) -Destination (Join-Path $rollback $name)
  }
  $rollbackSentinel = Join-Path $rollback 'user-data.txt'
  Copy-Item -LiteralPath (Join-Path $baselineCopy 'user-data.txt') -Destination $rollbackSentinel
  $rollbackHistoryDb = Join-Path $rollback 'history.sqlite3'
  Copy-Item -LiteralPath (Join-Path $baselineCopy 'history.sqlite3') -Destination $rollbackHistoryDb
  $timestamps = @{}
  foreach ($name in $rollbackRuntimeNames) {
    $path = Join-Path $rollback $name
    if (Test-Path -LiteralPath $path) { $timestamps[$name] = (Get-Item -LiteralPath $path).LastWriteTimeUtc }
  }
  Copy-Item -LiteralPath (Join-Path $root 'SHA256SUMS.txt') -Destination (Join-Path $next 'SHA256SUMS.txt')
  $acceptSourceRoot = $root
  $null = Stage-ChangedFiles $rollback $next {
    param($name, $destination)
    Copy-Item -LiteralPath (Join-Path $acceptSourceRoot $name) -Destination $destination -Force
  }
  Replace-PortableFiles $rollback $next $backup
  Assert-PortableFiles $rollback
  Restore-PortableFiles $rollback $backup
  Assert-PortableFiles $rollback
  if ((Get-FileHash -LiteralPath (Join-Path $rollback 'drmLLMstudio.exe') -Algorithm SHA256).Hash -cne $baselineExeHash) {
    throw 'Rollback executable hash mismatch'
  }
  foreach ($name in $timestamps.Keys) {
    if ((Get-Item -LiteralPath (Join-Path $rollback $name)).LastWriteTimeUtc -ne $timestamps[$name]) {
      throw "Rollback runtime timestamp changed: $name"
    }
  }
  if ([IO.File]::ReadAllText($rollbackSentinel) -cne 'preserve') { throw 'User data changed during rollback' }
  $null = Invoke-SqliteAcceptance @('verify', $rollbackHistoryDb, $historyBefore.sha256)
  Write-Host 'PASS real network rollback, runtime timestamps, SQLite history and preserved data'
  Write-Host "MODULAR_ACCEPTANCE_PASS baseline=$BaselineTag target=$TargetTag"
} finally {
  Get-Process drmLLMstudio -ErrorAction SilentlyContinue | Stop-Process -Force
  $env:APPDATA = $savedAppData
  Write-Host "Acceptance evidence: $work"
}
