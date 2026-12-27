#Requires -Version 5.1
[CmdletBinding()]
param(
    [ValidatePattern('^v[0-9]+\.[0-9]+\.[0-9]+$')]
    [string]$BaselineTag = 'v0.1.20',
    [ValidatePattern('^v[0-9]+\.[0-9]+\.[0-9]+$')]
    [string]$TargetTag = 'v0.1.21',
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
    [string]$CurrentVersion = '0.1.20',
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedBaselineSha = '2104fac1224b9ac48cad085d59ca7e29906c9447',
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceSha = 'b1ef83cc9d08fee3c98575e79679a398014cceee',
    [Parameter(Mandatory = $true)]
    [string]$SourceSqlite,
    [string]$WorkDir = '',
    [string]$EvidenceDir = (Join-Path $env:USERPROFILE 'drm-updater-acceptance'),
    [switch]$KeepPayload
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if ($PSVersionTable.PSEdition -ne 'Desktop' -or $PSVersionTable.PSVersion -lt [version]'5.1') {
    throw 'Run this acceptance with Windows PowerShell 5.1.'
}
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitOperatingSystem) {
    throw 'Stable Portable acceptance requires Windows x64.'
}

$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
. (Join-Path $repo 'apps/desktop/src-tauri/src/portable_update.ps1')

if ($BaselineTag.Substring(1) -cne $CurrentVersion) { throw 'CurrentVersion does not match BaselineTag.' }
$repoVersion = (Get-Content (Join-Path $repo 'apps/desktop/src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json).version
if ($TargetTag -cne "v$repoVersion") { throw "TargetTag does not match repository version $repoVersion." }
$sourceItem = Get-Item -LiteralPath $SourceSqlite -Force
$sourceSqlitePath = $sourceItem.FullName
if ($sourceItem.PSIsContainer -or ($sourceItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $sourceItem.Length -lt 100) {
    throw 'SourceSqlite must be a regular SQLite database file.'
}
$wal = $sourceSqlitePath + '-wal'
if ((Test-Path -LiteralPath $wal) -and (Get-Item -LiteralPath $wal).Length -gt 0) {
    throw 'Close the application and checkpoint/remove the SQLite WAL before acceptance.'
}
$stream = [IO.File]::OpenRead($sourceSqlitePath)
try {
    $header = New-Object byte[] 16
    if ($stream.Read($header, 0, $header.Length) -ne $header.Length) { throw 'SQLite header is truncated.' }
} finally { $stream.Dispose() }
$sqliteHeader = [byte[]]@(83,81,108,105,116,101,32,102,111,114,109,97,116,32,51,0)
for ($i = 0; $i -lt $sqliteHeader.Length; $i++) {
    if ($header[$i] -ne $sqliteHeader[$i]) { throw 'SourceSqlite does not have a SQLite 3 header.' }
}
$sourceHashBefore = (Get-FileHash -LiteralPath $sourceSqlitePath -Algorithm SHA256).Hash

if (-not $WorkDir) {
    $WorkDir = Join-Path ([IO.Path]::GetTempPath()) ('drm-stable-accept-' + [guid]::NewGuid().ToString('N'))
}
if (Test-Path -LiteralPath $WorkDir) {
    if (@(Get-ChildItem -LiteralPath $WorkDir -Force).Count -ne 0) { throw 'WorkDir must be absent or empty.' }
} else {
    New-Item -ItemType Directory -Path $WorkDir -Force | Out-Null
}
$work = (Resolve-Path $WorkDir).Path
New-Item -ItemType Directory -Path $EvidenceDir -Force | Out-Null
$evidenceRoot = (Resolve-Path $EvidenceDir).Path
if ($sourceSqlitePath.StartsWith($work + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'SourceSqlite must be outside WorkDir.'
}
if ($evidenceRoot -eq $work -or $evidenceRoot.StartsWith($work + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'EvidenceDir must be outside WorkDir.'
}
$evidencePath = Join-Path $evidenceRoot ('UPDATER_ACCEPTANCE_{0}_{1}.json' -f $TargetTag, [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssffffZ'))
$evidence = @{
    status = 'RUNNING'
    baselineTag = $BaselineTag
    targetTag = $TargetTag
    expectedBaselineSha = $ExpectedBaselineSha
    expectedTargetSha = $ExpectedSourceSha
    workDir = $work
    sourceSqliteSha256 = $sourceHashBefore.ToLowerInvariant()
    scenarios = @()
}

function Get-StableRelease([string]$Tag) {
    $headers = @{'User-Agent' = 'drmLLMstudio-Portable-Acceptance'; 'Accept' = 'application/vnd.github+json'}
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/$Tag" -Headers $headers -TimeoutSec 30
    if ($release.draft -or $release.prerelease -or $release.tag_name -cne $Tag) { throw "Invalid Stable release: $Tag" }
    return $release
}
function Assert-ReleaseSha($Release, [string]$Expected, [string]$Role) {
    if ($Release.target_commitish -cne $Expected) { throw "$Role source SHA mismatch: $($Release.target_commitish)" }
}
function Get-Asset($Release, [string]$Name) {
    $asset = @($Release.assets | Where-Object { $_.name -ceq $Name })
    if ($asset.Count -ne 1) { throw "Missing or duplicate asset: $Name" }
    if ($asset[0].state -ne 'uploaded' -or $asset[0].digest -notmatch '^sha256:([0-9a-fA-F]{64})$') {
        throw "Invalid asset identity: $Name"
    }
    return $asset[0]
}
function Assert-LatestStable([string]$ExpectedTag) {
    $headers = @{'User-Agent' = 'drmLLMstudio-Portable-Acceptance'; 'Accept' = 'application/vnd.github+json'}
    $releases = Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases?per_page=100' -Headers $headers -TimeoutSec 30
    $latest = @(Get-SortedPortableReleases $releases | Where-Object { !$_.prerelease -and $_.tag_name -cmatch '^v[0-9]+\.[0-9]+\.[0-9]+$' } | Select-Object -First 1)
    if ($latest.Count -ne 1 -or $latest[0].tag_name -cne $ExpectedTag) {
        throw "Automatic Stable selection is not pinned to $ExpectedTag; refusing to test another release."
    }
}
function Copy-Inventory([string]$Source, [string]$Destination) {
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($name in $script:PortableNames) {
        Copy-Item -LiteralPath (Join-Path $Source $name) -Destination (Join-Path $Destination $name) -Force
    }
}
function Get-InventoryHashes([string]$Root) {
    $hashes = @{}
    foreach ($name in $script:PortableNames) {
        $hashes[$name] = (Get-FileHash -LiteralPath (Join-Path $Root $name) -Algorithm SHA256).Hash
    }
    return $hashes
}
function Assert-InventoryHashes([string]$Root, $Expected) {
    foreach ($name in $script:PortableNames) {
        $actual = (Get-FileHash -LiteralPath (Join-Path $Root $name) -Algorithm SHA256).Hash
        if ($actual -ine $Expected[$name]) { throw "Inventory hash mismatch: $name" }
    }
}
function Get-OwnedProcess([string]$Root) {
    $app = Join-Path $Root 'drmLLMstudio.exe'
    return @(Get-Process -Name 'drmLLMstudio' -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -eq $app } catch { $false }
    })
}
function Wait-OwnedProcess([string]$Root) {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $processes = @(Get-OwnedProcess $Root)
        if ($processes.Count -gt 0) { return $processes }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "No restarted process found for $Root"
}
function Stop-OwnedProcess([string]$Root) {
    foreach ($process in @(Get-OwnedProcess $Root)) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
}
function Invoke-Apply([string]$Root, [string]$Stage, [string]$Version) {
    $parent = Start-Process -FilePath (Join-Path $env:SystemRoot 'System32\cmd.exe') -ArgumentList '/c exit 0' -PassThru
    $parent.WaitForExit()
    Apply-Portable $Root $Stage $parent.Id $Version
    return [IO.File]::ReadAllText((Join-Path $Root '.drm-portable-update-result.txt'))
}
function Assert-RollbackResult([string]$Name, [string]$Root, [string]$Stage, [string]$Report, $ExpectedHashes, [string]$HistoryDb, [string]$ExpectedDbHash) {
    if (-not $Report.StartsWith('Update failed; original files retained/restored.')) { throw "$Name did not roll back: $Report" }
    Assert-InventoryHashes $Root $ExpectedHashes
    Assert-PortableFiles $Root
    if ((Get-FileHash -LiteralPath $HistoryDb -Algorithm SHA256).Hash -cne $ExpectedDbHash) { throw "$Name changed SQLite bytes." }
    $restarted = @(Wait-OwnedProcess $Root)
    Stop-OwnedProcess $Root
    if (Test-Path -LiteralPath $Stage) { throw "$Name left stage after successful recovery." }
    return @{ scenario = $Name; status = 'PASS'; restartProcessIds = @($restarted | ForEach-Object { $_.Id }); report = $Report }
}

$root = Join-Path $work 'installed'
$stage = Join-Path $root '.drm-portable-update'
$baselineCopy = Join-Path $work 'baseline'
$historyDir = Join-Path $work 'appdata/drmLLMstudio'
$historyDb = Join-Path $historyDir 'history.sqlite3'
$processRoots = @($root)
$savedAppData = $env:APPDATA
$savedInstalledTag = $env:DRM_INSTALLED_TAG
$savedUpdateTag = $env:DRM_UPDATE_TAG
$savedUpdateReport = $env:DRM_UPDATE_REPORT
$completed = $false

try {
    New-Item -ItemType Directory -Path $root, $stage, $baselineCopy, $historyDir -Force | Out-Null
    $env:APPDATA = Join-Path $work 'appdata'
    $env:DRM_UPDATE_TAG = ''
    $env:DRM_INSTALLED_TAG = $BaselineTag
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    $baseline = Get-StableRelease $BaselineTag
    Assert-ReleaseSha $baseline $ExpectedBaselineSha 'Baseline'
    foreach ($name in $script:PortableNames) {
        $asset = Get-Asset $baseline $name
        Save-ReleaseAsset $asset $BaselineTag (Join-Path $root $name) $script:Limit
    }
    Assert-PortableFiles $root
    $baselineHashes = Get-InventoryHashes $root
    Copy-Inventory $root $baselineCopy
    $sentinel = Join-Path $root 'user-data.txt'
    [IO.File]::WriteAllText($sentinel, 'preserve')
    Copy-Item -LiteralPath $sentinel -Destination (Join-Path $baselineCopy 'user-data.txt')
    Copy-Item -LiteralPath $sourceSqlitePath -Destination $historyDb
    if ((Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash -cne $sourceHashBefore) { throw 'SQLite copy hash mismatch.' }

    $baselineCheck = Start-Process -FilePath (Join-Path $root 'drmLLMstudio.exe') -ArgumentList '--self-check' -WorkingDirectory $root -Wait -PassThru
    if ($baselineCheck.ExitCode -ne 0) { throw "Baseline self-check failed: $($baselineCheck.ExitCode)" }
    $sqliteBefore = (Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash

    $extra = Join-Path $root 'app.css'
    [IO.File]::WriteAllText($extra, 'body{}')
    $extraHash = (Get-FileHash -LiteralPath $extra -Algorithm SHA256).Hash.ToLowerInvariant()
    $localManifest = Join-Path $root 'SHA256SUMS.txt'
    $lines = @([IO.File]::ReadAllLines($localManifest))
    $lines += "$extraHash  app.css"
    [IO.File]::WriteAllLines($localManifest, $lines, (New-Object System.Text.ASCIIEncoding))

    $target = Get-StableRelease $TargetTag
    Assert-ReleaseSha $target $ExpectedSourceSha 'Target'
    Assert-LatestStable $TargetTag
    $targetHashes = @{}
    $expectedNames = @()
    $reusedNames = @()
    [long]$totalBytes = 0
    [long]$expectedBytes = 0
    [long]$reusedBytes = 0
    foreach ($name in $script:PortableNames) {
        $asset = Get-Asset $target $name
        $digest = $asset.digest.Substring(7)
        $targetHashes[$name] = $digest
        $totalBytes += [long]$asset.size
        $local = Join-Path $root $name
        if ((Test-InstalledFile $local) -and (Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash -ieq $digest) {
            $reusedNames += $name
            $reusedBytes += [long]$asset.size
        } else {
            $expectedNames += $name
            $expectedBytes += [long]$asset.size
        }
    }
    $expectedList = @($expectedNames | Sort-Object) -join ','
    $check = Prepare-Portable $root $stage $CurrentVersion -CheckOnly
    if ($check.status -ne 'available' -or $check.version -cne $TargetTag -or $check.downloadBytes -ne $expectedBytes -or (@($check.downloadedFileNames | Sort-Object) -join ',') -cne $expectedList) {
        throw ("Stable check metrics mismatch: " + ($check | ConvertTo-Json -Compress))
    }
    $staged = Prepare-Portable $root $stage $CurrentVersion
    $expectedPayloadDownloads = @($expectedNames | Where-Object { $_ -cne 'SHA256SUMS.txt' }).Count
    $expectedPayloadReuses = @($reusedNames | Where-Object { $_ -cne 'SHA256SUMS.txt' }).Count
    if ($staged.status -ne 'staged' -or $staged.version -cne $TargetTag -or $staged.downloadedFiles -ne $expectedPayloadDownloads -or $staged.reusedFiles -ne $expectedPayloadReuses -or $staged.downloadedBytes -ne $expectedBytes -or $staged.downloadBytes -ne $expectedBytes -or (@($staged.downloadedFileNames | Sort-Object) -join ',') -cne $expectedList) {
        throw ("Stable staging metrics mismatch: " + ($staged | ConvertTo-Json -Compress))
    }
    $env:DRM_UPDATE_REPORT = "Downloaded files=$(@($staged.downloadedFileNames).Count); reused files=$($staged.reusedFiles); downloaded bytes=$($staged.downloadedBytes). Files: $($staged.downloadedFileNames -join ', ')."
    $evidence.metrics = @{
        targetTotalBytes = $totalBytes
        downloadBytes = [long]$staged.downloadedBytes
        downloadedPayloadFiles = [int]$staged.downloadedFiles
        downloadedFileNames = @($staged.downloadedFileNames)
        reusedPayloadFiles = [int]$staged.reusedFiles
        reusedFileNames = @($reusedNames)
        reusedBytes = $reusedBytes
    }

    $report = Invoke-Apply $root $stage $TargetTag
    if (-not $report.StartsWith("Updated to $TargetTag.")) { throw $report }
    Assert-InventoryHashes $root $targetHashes
    Assert-PortableFiles $root
    $appliedVersion = (Get-Content (Join-Path $repo 'apps/desktop/src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json).version
    if ($TargetTag -cne "v$appliedVersion") { throw "Applied tag $TargetTag does not match tauri.conf.json version $appliedVersion" }
    $appliedManifest = Read-PortableManifest (Join-Path $root 'SHA256SUMS.txt') -RequireReadme
    if ($appliedManifest.Count -ne ($script:PortableNames.Count - 1)) { throw 'Applied manifest inventory mismatch' }
    foreach ($name in $script:PortableNames[0..2]) {
        if ($appliedManifest[$name] -ine $targetHashes[$name]) { throw "Applied manifest hash mismatch: $name" }
    }
    $evidence.postApply = @{
        tauriConfigVersion = $appliedVersion
        manifestEntries = $appliedManifest.Count
        manifestSha256 = (Get-FileHash -LiteralPath (Join-Path $root 'SHA256SUMS.txt') -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $restarted = @(Wait-OwnedProcess $root)
    $identity = Start-Process -FilePath (Join-Path $root 'drmLLMstudio.exe') -ArgumentList @('--verify-build-tag', $TargetTag) -WorkingDirectory $root -Wait -PassThru
    if ($identity.ExitCode -ne 0) { throw 'Updated binary reports wrong build tag.' }
    if ([IO.File]::ReadAllText($sentinel) -cne 'preserve') { throw 'User sentinel changed during update.' }
    if ((Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash -cne $sqliteBefore) { throw 'SQLite bytes changed during update/restart.' }
    $evidence.scenarios += @{ scenario = 'download-check-stage-apply-self-check-restart'; status = 'PASS'; restartProcessIds = @($restarted | ForEach-Object { $_.Id }); report = $report }

    $env:DRM_INSTALLED_TAG = $TargetTag
    $targetVersion = $appliedVersion
    $after = Prepare-Portable $root $root $targetVersion -CheckOnly
    if ($after.status -ne 'current' -or $after.version -cne $TargetTag -or $after.downloadBytes -ne 0) { throw 'Stable update is not idempotent.' }
    Assert-LatestStable $TargetTag
    $evidence.scenarios += @{ scenario = 'idempotence'; status = 'PASS'; downloadBytes = 0; checkPayload = 'Prepare-Portable -CheckOnly'; tauriIpc = 'NOT RUN - manual UI checklist required' }
    Stop-OwnedProcess $root

    $rollback = Join-Path $work 'rollback'
    $rollbackNext = Join-Path $work 'rollback-next'
    $rollbackBackup = Join-Path $work 'rollback-backup'
    Copy-Inventory $baselineCopy $rollback
    New-Item -ItemType Directory -Path $rollbackNext, $rollbackBackup | Out-Null
    Copy-Item -LiteralPath (Join-Path $baselineCopy 'user-data.txt') -Destination (Join-Path $rollback 'user-data.txt')
    Copy-Item -LiteralPath (Join-Path $root 'SHA256SUMS.txt') -Destination (Join-Path $rollbackNext 'SHA256SUMS.txt')
    $acceptSourceRoot = $root
    $null = Stage-ChangedFiles $rollback $rollbackNext {
        param($name, $destination)
        Copy-Item -LiteralPath (Join-Path $acceptSourceRoot $name) -Destination $destination -Force
    }
    Replace-PortableFiles $rollback $rollbackNext $rollbackBackup
    Restore-PortableFiles $rollback $rollbackBackup
    Assert-InventoryHashes $rollback $baselineHashes
    Assert-PortableFiles $rollback
    if ([IO.File]::ReadAllText((Join-Path $rollback 'user-data.txt')) -cne 'preserve') { throw 'Rollback changed user sentinel.' }
    if ((Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash -cne $sqliteBefore) { throw 'Rollback changed SQLite bytes.' }
    $evidence.scenarios += @{ scenario = 'explicit-rollback'; status = 'PASS' }

    $faultRoot = Join-Path $work 'hash-fault-installed'
    $faultStage = Join-Path $faultRoot '.drm-portable-update'
    $processRoots += $faultRoot
    Copy-Inventory $baselineCopy $faultRoot
    Copy-Inventory $root (Join-Path $faultStage 'next')
    $faultExe = Join-Path $faultStage 'next/drmLLMstudio.exe'
    $bytes = [IO.File]::ReadAllBytes($faultExe)
    $bytes[0] = $bytes[0] -bxor 0xff
    [IO.File]::WriteAllBytes($faultExe, $bytes)
    $faultReport = Invoke-Apply $faultRoot $faultStage $TargetTag
    $rollbackEvidence = Assert-RollbackResult 'corrupted-staged-hash-rollback-restart' $faultRoot $faultStage $faultReport $baselineHashes $historyDb $sqliteBefore
    $evidence.scenarios += $rollbackEvidence

    $leftoverRoot = Join-Path $work 'leftover-installed'
    $leftoverStage = Join-Path $leftoverRoot '.drm-portable-update'
    Copy-Inventory $baselineCopy $leftoverRoot
    Copy-Inventory $root (Join-Path $leftoverStage 'next')
    Copy-Inventory $baselineCopy (Join-Path $leftoverStage 'backup')
    $leftoverMarker = Join-Path $leftoverStage 'backup/INTERRUPTED.marker'
    [IO.File]::WriteAllText($leftoverMarker, 'preserve interrupted apply evidence')
    $env:DRM_INSTALLED_TAG = $BaselineTag
    $leftoverFailure = $null
    try { Prepare-Portable $leftoverRoot $leftoverStage $CurrentVersion | Out-Null } catch { $leftoverFailure = $_.Exception.Message }
    if ($null -eq $leftoverFailure) { throw 'Existing interrupted stage was overwritten instead of rejected.' }
    if (!(Test-Path -LiteralPath $leftoverMarker)) { throw 'Interrupted stage backup was removed.' }
    Assert-InventoryHashes $leftoverRoot $baselineHashes
    Restore-PortableFiles $leftoverRoot (Join-Path $leftoverStage 'backup')
    Assert-InventoryHashes $leftoverRoot $baselineHashes
    Assert-PortableFiles $leftoverRoot
    if ((Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash -cne $sqliteBefore) { throw 'Stage leftover recovery changed SQLite bytes.' }
    if (!(Test-Path -LiteralPath $leftoverMarker)) { throw 'Recovery removed interrupted stage evidence.' }
    Remove-Item -LiteralPath $leftoverStage -Recurse -Force
    $evidence.scenarios += @{ scenario = 'interrupted-apply-stage-leftovers-recovery'; status = 'PASS'; rejectedError = $leftoverFailure }

    if ((Get-FileHash -LiteralPath $sourceSqlitePath -Algorithm SHA256).Hash -cne $sourceHashBefore) { throw 'Source SQLite was modified.' }
    $evidence.sqlite = @{
        sourceSha256 = $sourceHashBefore.ToLowerInvariant()
        beforeSha256 = $sqliteBefore.ToLowerInvariant()
        afterSha256 = (Get-FileHash -LiteralPath $historyDb -Algorithm SHA256).Hash.ToLowerInvariant()
        bytePreservation = 'PASS'
    }
    $evidence.status = 'PASS'
    $evidence.completedUtc = [DateTime]::UtcNow.ToString('o')
    $evidence | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 -LiteralPath $evidencePath
    $completed = $true
    Write-Host "PASS Stable updater acceptance: $BaselineTag -> $TargetTag; bytes=$expectedBytes; files=$expectedList; SQLite=$sqliteBefore"
    Write-Host "STABLE_UPDATER_ACCEPTANCE_PASS evidence=$evidencePath"
} catch {
    $evidence.status = 'FAIL'
    $evidence.error = $_.Exception.Message
    $evidence.completedUtc = [DateTime]::UtcNow.ToString('o')
    $evidence | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 -LiteralPath $evidencePath
    throw
} finally {
    foreach ($processRoot in $processRoots) {
        if (Test-Path -LiteralPath $processRoot) { Stop-OwnedProcess $processRoot }
    }
    $env:APPDATA = $savedAppData
    $env:DRM_INSTALLED_TAG = $savedInstalledTag
    $env:DRM_UPDATE_TAG = $savedUpdateTag
    $env:DRM_UPDATE_REPORT = $savedUpdateReport
    if ($completed -and -not $KeepPayload) {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    } else {
        Write-Host "Payload preserved for recovery: $work (contains a copy of the supplied SQLite database)."
    }
    Write-Host "Evidence: $evidencePath"
}
