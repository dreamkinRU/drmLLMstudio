$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../src-tauri/src/portable_update.ps1')
$root = Join-Path ([IO.Path]::GetTempPath()) ('drm-update-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
function New-Fixture([string]$Folder, [string]$Label) {
    New-Item -ItemType Directory -Path $Folder | Out-Null
    foreach ($name in $script:PortableNames[0..2]) {
        [IO.File]::WriteAllText((Join-Path $Folder $name), "$Label $name")
    }
    $script:PortableNames[0..1] | ForEach-Object {
        "$((Get-FileHash -LiteralPath (Join-Path $Folder $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $Folder 'SHA256SUMS.txt')
}
function Assert-Throws([scriptblock]$Action, [string]$Reason) {
    $rejected = $false
    try { & $Action } catch { $rejected = $true }
    if (-not $rejected) { throw "Expected rejection: $Reason" }
}
function Invoke-SqliteAcceptance([string[]]$Arguments) {
    $output = & python (Join-Path $PSScriptRoot 'update_sqlite_acceptance.py') @Arguments
    if ($LASTEXITCODE -ne 0) { throw "SQLite acceptance helper failed: $output" }
    return $output
}
function Test-AcceptRollbackScope([string]$TestRoot) {
    $root = Join-Path $TestRoot 'accept-source'
    $rollback = Join-Path $TestRoot 'accept-rollback'
    $next = Join-Path $TestRoot 'accept-next'
    New-Fixture $root 'target'
    New-Fixture $rollback 'baseline'
    New-Item -ItemType Directory -Path $next | Out-Null
    $script:PortableNames[0..2] | ForEach-Object {
        "$((Get-FileHash -LiteralPath (Join-Path $root $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $next 'SHA256SUMS.txt')
    $acceptSourceRoot = $root
    $acceptText = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'accept_modular_release.ps1'))
    $match = [regex]::Match($acceptText, '\$null = Stage-ChangedFiles \$rollback \$next \{(?<body>.*?)\}', [Text.RegularExpressions.RegexOptions]::Singleline)
    if (!$match.Success) { throw 'Accept rollback scriptblock missing' }
    $download = [scriptblock]::Create($match.Groups['body'].Value)
    $null = Stage-ChangedFiles $rollback $next $download
    foreach ($name in $script:PortableNames[0..2]) {
        Assert-Hash (Join-Path $next $name) (Get-FileHash -LiteralPath (Join-Path $root $name)).Hash
    }
}
try {
    # Mixed real release tag shapes: stable tags are not Int64, numeric run
    # numbers sort numerically, and drafts/non-version tags never participate.
    $releases = @(
        @{tag_name='v0.1.8'; draft=$false; prerelease=$false; published_at='2026-01-02T00:00:00Z'},
        @{tag_name='preview-v0.1.9-9'; draft=$false; prerelease=$true; published_at='2026-01-04T00:00:00Z'},
        @{tag_name='preview-v0.1.9-10'; draft=$false; prerelease=$true; published_at='2026-01-03T00:00:00Z'},
        @{tag_name='v0.1.9'; draft=$false; prerelease=$false; published_at='2026-01-05T00:00:00Z'},
        @{tag_name='v0.1.20'; draft=$false; prerelease=$false; published_at='2026-01-08T00:00:00Z'},
        @{tag_name='v0.1.21'; draft=$false; prerelease=$false; published_at='2026-01-09T00:00:00Z'},
        @{tag_name='v0.2.0'; draft=$true; prerelease=$false; published_at='2026-01-06T00:00:00Z'},
        @{tag_name='nightly'; draft=$false; prerelease=$true; published_at='2026-01-07T00:00:00Z'}
    )
    $sorted = @(Get-SortedPortableReleases $releases | ForEach-Object { $_.tag_name })
    if (($sorted -join ',') -cne 'v0.1.21,v0.1.20,v0.1.9,preview-v0.1.9-10,preview-v0.1.9-9,v0.1.8') {
        throw ('Incorrect mixed release ordering: ' + ($sorted -join ','))
    }
    $stableOnly = @(Get-SortedPortableReleases @($releases[0],$releases[3]))
    if ($stableOnly.Count -ne 2 -or $stableOnly[0].tag_name -cne 'v0.1.9') { throw 'Stable-only release ordering failed' }
    Write-Host 'PASS mixed stable and Preview release ordering, numeric suffixes and draft filtering'

    # Regression: installed local manifest may list extra files (e.g. app.css
    # from a Skin Studio drop); tolerant read must skip them, strict must throw.
    $localDir = Join-Path $root 'local-install'
    New-Fixture $localDir 'installed'
    $localManifest = Join-Path $localDir 'SHA256SUMS.txt'
    $extra = Join-Path $localDir 'app.css'
    [IO.File]::WriteAllText($extra, 'body{}')
    $extraHash = (Get-FileHash -LiteralPath $extra).Hash.ToLowerInvariant()
    $lines = @(Get-Content -LiteralPath $localManifest)
    $lines += "$extraHash  app.css"
    [IO.File]::WriteAllText($localManifest, ($lines -join "`r`n"))
    $tolerant = Read-PortableManifest $localManifest -Tolerant
    if ($tolerant.ContainsKey('app.css')) { throw 'Tolerant read must skip unexpected entries' }
    if ($tolerant.Count -ne 2 -or !$tolerant.ContainsKey('drmLLMstudio.exe') -or !$tolerant.ContainsKey('drm-stdio-local-worker.exe')) {
        throw 'Tolerant read dropped valid installed hashes'
    }
    $threw = $false
    try { Read-PortableManifest $localManifest | Out-Null } catch { $threw = $true }
    if (-not $threw) { throw 'Strict read must still reject unexpected entries' }
    Write-Host 'PASS tolerant local manifest read skips unexpected entries, strict still rejects'

    $installed = Join-Path $root 'old installation'
    $source = Join-Path $root 'release payload'
    $next = Join-Path $root 'next'
    $backup = Join-Path $root 'backup'
    New-Fixture $installed 'old'
    New-Fixture $source 'new'
    # Exercise exact selected tag and actual files, not only semantic version.
    $mockAssets = @($script:PortableNames | ForEach-Object {
        $path = Join-Path $source $_
        @{name=$_; state='uploaded'; size=(Get-Item $path).Length; digest=('sha256:'+(Get-FileHash $path).Hash.ToLowerInvariant())}
    })
    $mockAssets += @(
        @{name='drmSkinStudio.zip'; state='uploaded'; size=128; digest='sha256:0000000000000000000000000000000000000000000000000000000000000000'},
        @{name='drmSkinStudio.zip.sha256'; state='uploaded'; size=80; digest='sha256:1111111111111111111111111111111111111111111111111111111111111111'}
    )
    $mockReleases = @(@{tag_name='preview-v0.1.9-10';draft=$false;prerelease=$true;published_at='2026-01-03T00:00:00Z';assets=$mockAssets})
    function Invoke-RestMethod { param($Uri,$Headers,$TimeoutSec); $mockReleases }
    $savedTag = $env:DRM_UPDATE_TAG; $savedInstalled = $env:DRM_INSTALLED_TAG
    try {
        $env:DRM_UPDATE_TAG = ''; $env:DRM_INSTALLED_TAG = 'preview-v0.1.9-11'
        $automatic = Prepare-Portable $installed $root '0.1.9' -CheckOnly
        if ($automatic.status -ne 'noRelease') { throw 'Automatic Preview downgrade was not blocked' }
        $manual = Prepare-Portable $installed $root '0.1.9' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($manual.status -ne 'available' -or $manual.version -ne 'preview-v0.1.9-10' -or $manual.downloadBytes -le 0) { throw 'Manual same-version different build not offered' }
        $identical = Prepare-Portable $source $root '0.1.9' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($identical.status -ne 'current' -or $identical.version -ne 'preview-v0.1.9-10' -or $identical.downloadBytes -ne 0) { throw 'Exact installed tag not recognized' }
        $extra = Join-Path $source $script:RuntimeNames[0]
        [IO.File]::WriteAllText($extra, 'obsolete runtime')
        $cleanup = Prepare-Portable $source $root '0.1.9' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($cleanup.status -ne 'available' -or $cleanup.downloadBytes -ne 0 -or $cleanup.removedFiles -ne 1) { throw 'Removal-only must not invent download bytes' }
        Remove-Item -LiteralPath $extra
        $again = Prepare-Portable $source $root '0.1.9' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($again.status -ne 'current') { throw 'Repeated check must be current' }
        $older = Prepare-Portable $source $root '0.2.0' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($older.status -ne 'older') { throw 'Semantic downgrade not blocked' }
        $env:DRM_INSTALLED_TAG = 'v0.1.9'
        $noStable = Prepare-Portable $installed $root '0.1.9' -CheckOnly
        if ($noStable.status -ne 'noRelease') { throw 'Stable must not switch to a same-version Preview when the stable asset is absent' }
        $mockReleases += @{tag_name='v0.1.9';draft=$false;prerelease=$false;published_at='2026-01-02T00:00:00Z';assets=$mockAssets}
        $current = Prepare-Portable $source $root '0.1.9' -CheckOnly
        if ($current.status -ne 'current' -or $current.version -ne 'v0.1.9' -or $current.downloadBytes -ne 0) { throw 'Stable must stay on stable' }
        Write-Host 'PASS optional Skin Studio assets stay outside Portable inventory'
        $selected = Prepare-Portable $installed $root '0.1.9' -CheckOnly -Tag 'preview-v0.1.9-10'
        if ($selected.status -ne 'available' -or $selected.version -ne 'preview-v0.1.9-10') { throw 'Manual Preview selection lost' }
        $env:DRM_INSTALLED_TAG = 'preview-v0.1.9-11'
        $promote = Prepare-Portable $installed $root '0.1.9' -CheckOnly
        if ($promote.status -ne 'available' -or $promote.version -ne 'v0.1.9' -or $promote.downloadBytes -le 0) { throw 'Preview to stable promotion blocked' }
        Write-Host 'PASS stable preference, explicit Preview choice and same-version promotion'
        Write-Host 'PASS exact manual Preview selection, hash equality and automatic downgrade guard'
    } finally {
        Remove-Item Function:\Invoke-RestMethod
        $env:DRM_UPDATE_TAG = $savedTag; $env:DRM_INSTALLED_TAG = $savedInstalled
    }
    New-Item -ItemType Directory -Path $next,$backup | Out-Null
    [IO.File]::WriteAllText((Join-Path $installed 'user-data.txt'), 'preserve me')
    $zip = Join-Path $root $script:ZipName
    $sha = $zip + '.sha256'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($source, $zip)
    "0000000000000000000000000000000000000000000000000000000000000000  $script:ZipName" | Set-Content -Encoding ascii $sha
    Assert-Throws { Expand-VerifiedPortable $zip $sha $next } 'altered outer hash'
    "$((Get-FileHash -LiteralPath $zip).Hash)  $script:ZipName" | Set-Content -Encoding ascii $sha
    Expand-VerifiedPortable $zip $sha $next
    $historyDir = Join-Path $root 'appdata/drmLLMstudio'
    New-Item -ItemType Directory -Path $historyDir | Out-Null
    $historyDb = Join-Path $historyDir 'history.sqlite3'
    $historyBefore = Invoke-SqliteAcceptance @('create', $historyDb) | ConvertFrom-Json
    $before = (Get-FileHash -LiteralPath (Join-Path $installed 'drmLLMstudio.exe')).Hash
    $after = (Get-FileHash -LiteralPath (Join-Path $source 'drmLLMstudio.exe')).Hash
    # Deny replacement of README after the two executable replacements.
    $locked = [IO.File]::Open((Join-Path $installed 'README.md'), 'Open', 'Read', 'None')
    try {
        Assert-Throws { Replace-PortableFiles $installed $next $backup } 'locked third file'
        if ((Get-FileHash -LiteralPath (Join-Path $installed 'drmLLMstudio.exe')).Hash -ne $after) {
            throw 'Test did not reach partial replacement'
        }
    } finally { $locked.Dispose() }
    Restore-PortableFiles $installed $backup
    if ((Get-FileHash -LiteralPath (Join-Path $installed 'drmLLMstudio.exe')).Hash -ne $before) { throw 'Rollback failed' }
    Assert-PortableFiles $installed
    $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)
    Remove-Item -LiteralPath $next,$backup -Recurse -Force
    New-Item -ItemType Directory -Path $next,$backup | Out-Null
    Expand-VerifiedPortable $zip $sha $next
    Replace-PortableFiles $installed $next $backup
    if ((Get-FileHash -LiteralPath (Join-Path $installed 'drmLLMstudio.exe')).Hash -ne $after) { throw 'New EXE missing' }
    if ([IO.File]::ReadAllText((Join-Path $installed 'user-data.txt')) -ne 'preserve me') { throw 'User data changed' }
    $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)
    Write-Host 'PASS schema-v3 SQLite history and exact bytes survive replacement and rollback'

    # A new release changes Desktop only; worker and README are read locally.
    $delta = Join-Path $root 'delta'
    $deltaNext = Join-Path $root 'delta-next'
    $deltaBackup = Join-Path $root 'delta-backup'
    New-Item -ItemType Directory -Path $delta,$deltaNext,$deltaBackup | Out-Null
    foreach ($name in $script:PortableNames[0..2]) {
        Copy-Item -LiteralPath (Join-Path $installed $name) -Destination (Join-Path $delta $name)
    }
    [IO.File]::WriteAllText((Join-Path $delta 'drmLLMstudio.exe'), 'changed desktop only')
    $script:PortableNames[0..2] | ForEach-Object {
        "$((Get-FileHash -LiteralPath (Join-Path $delta $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $deltaNext 'SHA256SUMS.txt')
    $stats = Stage-ChangedFiles $installed $deltaNext {
        param($name,$target)
        if ($name -ne 'drmLLMstudio.exe') { throw "Unchanged file downloaded: $name" }
        Copy-Item -LiteralPath (Join-Path $delta $name) -Destination $target
    }
    $expectedDeltaBytes = (Get-Item (Join-Path $delta 'drmLLMstudio.exe')).Length
    if ($stats.downloaded -ne 1 -or $stats.reused -ne 2 -or $stats.bytes -ne $expectedDeltaBytes -or (@($stats.files) -join ',') -cne 'drmLLMstudio.exe') {
        throw "Incorrect differential download evidence: $($stats | ConvertTo-Json -Compress); expected bytes=$expectedDeltaBytes"
    }
    $workerBefore = (Get-Item (Join-Path $installed 'drm-stdio-local-worker.exe')).LastWriteTimeUtc
    Replace-PortableFiles $installed $deltaNext $deltaBackup
    if (Test-Path (Join-Path $deltaBackup 'drm-stdio-local-worker.exe')) { throw 'Unchanged worker was replaced' }
    if ((Get-Item (Join-Path $installed 'drm-stdio-local-worker.exe')).LastWriteTimeUtc -ne $workerBefore) { throw 'Unchanged worker timestamp changed' }
    Assert-PortableFiles $installed
    Restore-PortableFiles $installed $deltaBackup
    Assert-PortableFiles $installed
    Write-Host 'PASS differential file staging, no worker download/replacement, rollback'
    Test-AcceptRollbackScope $root
    Write-Host 'PASS accept rollback scriptblock preserves target source scope'

    $routing = @(
        @{tag_name='preview-v0.1.17-707';draft=$false;prerelease=$true;published_at='2026-12-23T00:00:00Z'},
        @{tag_name='preview-modular-v0.1.18-1';draft=$false;prerelease=$true;published_at='2026-12-24T00:00:00Z'}
    )
    if (@(Get-SortedPortableReleases $routing)[0].tag_name -cne 'preview-modular-v0.1.18-1') { throw 'Modular tag routing failed' }
    $legacyRouting = @($routing | Where-Object { $_.tag_name -cmatch '^(preview-)?v?[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$' })
    if ($legacyRouting.Count -ne 1 -or $legacyRouting[0].tag_name -cne 'preview-v0.1.17-707') { throw 'Legacy routing isolation failed' }
    Write-Host 'PASS modular tag routing and legacy isolation'

    # Exercise both directions with actual filesystem operations and rollback.
    $mod = Join-Path $root 'modular'
    New-Fixture $mod 'modular'
    foreach ($name in $script:RuntimeNames) {
        [IO.File]::WriteAllText((Join-Path $mod $name), "module $name")
    }
    ($script:PortableNames[0..2] + $script:RuntimeNames) | ForEach-Object {
        "$((Get-FileHash (Join-Path $mod $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $mod 'SHA256SUMS.txt')
    Assert-PortableFiles $mod

    $channelInstalled = Join-Path $root 'channel-installed'
    $channelTarget = Join-Path $root 'channel-target'
    Copy-Item -LiteralPath $mod -Destination $channelInstalled -Recurse
    Copy-Item -LiteralPath $mod -Destination $channelTarget -Recurse
    $channelExeBefore = (Get-FileHash (Join-Path $channelInstalled 'drmLLMstudio.exe')).Hash
    [IO.File]::WriteAllText((Join-Path $channelTarget 'drmLLMstudio.exe'), 'new modular desktop')
    ($script:PortableNames[0..2] + $script:RuntimeNames) | ForEach-Object {
        "$((Get-FileHash (Join-Path $channelTarget $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $channelTarget 'SHA256SUMS.txt')
    $channelTag = 'preview-modular-v0.1.20-1'
    $channelAssets = @($script:PortableNames + $script:RuntimeNames | ForEach-Object {
        $path = Join-Path $channelTarget $_
        @{
            name=$_; state='uploaded'; size=(Get-Item $path).Length
            digest=('sha256:'+(Get-FileHash $path).Hash.ToLowerInvariant())
            browser_download_url=("https://github.com/dreamkinRU/drmLLMstudio/releases/download/$channelTag/$_")
        }
    })
    $channelAssets += @(
        @{name='drmSkinStudio.zip'; state='uploaded'; size=128; digest='sha256:0000000000000000000000000000000000000000000000000000000000000000'},
        @{name='drmSkinStudio.zip.sha256'; state='uploaded'; size=80; digest='sha256:1111111111111111111111111111111111111111111111111111111111111111'}
    )
    $stableChannelRelease = @{tag_name='v0.1.20';draft=$false;prerelease=$false;published_at='2026-12-24T00:00:00Z';assets=$mockAssets}
    $modularChannelRelease = @{tag_name=$channelTag;draft=$false;prerelease=$true;published_at='2026-12-24T01:00:00Z';assets=$channelAssets}
    $channelReleases = @($stableChannelRelease, $modularChannelRelease)
    function Invoke-RestMethod { param($Uri,$Headers,$TimeoutSec); $channelReleases }
    function Invoke-WebRequest {
        param($Uri,$OutFile,$TimeoutSec,[switch]$UseBasicParsing)
        $name = $Uri.Split('/')[-1]
        Copy-Item -LiteralPath (Join-Path $channelTarget $name) -Destination $OutFile
    }
    $savedChannelTag = $env:DRM_UPDATE_TAG
    $savedChannelInstalled = $env:DRM_INSTALLED_TAG
    try {
        $env:DRM_UPDATE_TAG = ''
        $env:DRM_INSTALLED_TAG = 'preview-modular-v0.1.18-731'
        $runtimeBefore = @{}
        foreach ($name in $script:RuntimeNames) {
            $path = Join-Path $channelInstalled $name
            $runtimeBefore[$name] = @{
                Hash=(Get-FileHash $path).Hash
                Timestamp=(Get-Item $path).LastWriteTimeUtc
            }
        }
        $sentinel = Join-Path $channelInstalled 'user-data.txt'
        [IO.File]::WriteAllText($sentinel, 'preserve modular channel')
        [long]$expectedChannelBytes = (Get-Item (Join-Path $channelTarget 'drmLLMstudio.exe')).Length + (Get-Item (Join-Path $channelTarget 'SHA256SUMS.txt')).Length
        $expectedChannelNames = 'drmLLMstudio.exe,SHA256SUMS.txt'
        $channelCheck = Prepare-Portable $channelInstalled $root '0.1.19' -CheckOnly
        if ($channelCheck.status -ne 'available' -or $channelCheck.version -cne $channelTag -or $channelCheck.removedFiles -ne 1 -or $channelCheck.downloadBytes -ne $expectedChannelBytes -or (@($channelCheck.downloadedFileNames) -join ',') -cne $expectedChannelNames) {
            throw ("Modular channel selected wrong release or network evidence: " + ($channelCheck | ConvertTo-Json -Compress) + "; expected bytes=$expectedChannelBytes names=$expectedChannelNames")
        }
        $channelReleases = @($stableChannelRelease)
        $noModular = Prepare-Portable $channelInstalled $root '0.1.19' -CheckOnly
        if ($noModular.status -ne 'noRelease' -or $noModular.message -notmatch 'Modular Preview') {
            throw ("Missing modular release did not fail closed: " + ($noModular | ConvertTo-Json -Compress))
        }
        foreach ($name in $script:RuntimeNames) {
            if (!(Test-Path (Join-Path $channelInstalled $name))) { throw "No-release check removed $name" }
        }
        $channelReleases = @($stableChannelRelease, $modularChannelRelease)
        $partialInstalled = Join-Path $root 'channel-partial'
        New-Fixture $partialInstalled 'partial modular recovery'
        [IO.File]::WriteAllText((Join-Path $partialInstalled $script:RuntimeNames[0]), 'partial runtime')
        Assert-Throws { Prepare-Portable $partialInstalled $root '0.1.19' -CheckOnly } 'incomplete automatic modular channel'
        $partialManual = Prepare-Portable $partialInstalled $root '0.1.19' -CheckOnly -Tag $channelTag
        if ($partialManual.status -ne 'available' -or $partialManual.version -cne $channelTag) { throw 'Manual modular recovery was blocked' }
        $channelStage = Join-Path $root 'channel-stage'
        $channelBackup = Join-Path $root 'channel-backup'
        New-Item -ItemType Directory -Path $channelStage,$channelBackup -Force | Out-Null
        $channelResult = Prepare-Portable $channelInstalled $channelStage '0.1.19'
        if ($channelResult.status -ne 'staged' -or $channelResult.version -cne $channelTag -or $channelResult.downloadedFiles -ne 1 -or $channelResult.reusedFiles -ne 9 -or $channelResult.downloadedBytes -ne $expectedChannelBytes -or $channelResult.downloadBytes -ne $expectedChannelBytes -or (@($channelResult.downloadedFileNames) -join ',') -cne $expectedChannelNames) {
            throw ("Modular differential staging failed: " + ($channelResult | ConvertTo-Json -Compress) + "; expected bytes=$expectedChannelBytes names=$expectedChannelNames")
        }
        Replace-PortableFiles $channelInstalled (Join-Path $channelStage 'next') $channelBackup
        Assert-PortableFiles $channelInstalled
        if ((Get-FileHash (Join-Path $channelInstalled 'drmLLMstudio.exe')).Hash -ne (Get-FileHash (Join-Path $channelTarget 'drmLLMstudio.exe')).Hash) {
            throw 'Modular target EXE was not installed'
        }
        foreach ($name in $script:RuntimeNames) {
            $path = Join-Path $channelInstalled $name
            if ((Get-FileHash $path).Hash -ne $runtimeBefore[$name].Hash -or (Get-Item $path).LastWriteTimeUtc -ne $runtimeBefore[$name].Timestamp) {
                throw "Modular runtime changed: $name"
            }
        }
        if ([IO.File]::ReadAllText($sentinel) -cne 'preserve modular channel') { throw 'Modular channel changed user data' }
        Restore-PortableFiles $channelInstalled $channelBackup
        Assert-PortableFiles $channelInstalled
        if ((Get-FileHash (Join-Path $channelInstalled 'drmLLMstudio.exe')).Hash -ne $channelExeBefore) { throw 'Modular channel rollback failed' }
        Write-Host 'PASS modular channel preserves runtime, fails closed without modular release and ignores optional Skin assets'
    } finally {
        Remove-Item Function:\Invoke-RestMethod -ErrorAction SilentlyContinue
        Remove-Item Function:\Invoke-WebRequest -ErrorAction SilentlyContinue
        $env:DRM_UPDATE_TAG = $savedChannelTag
        $env:DRM_INSTALLED_TAG = $savedChannelInstalled
    }

    $legacy = Join-Path $root 'legacy'
    New-Fixture $legacy 'legacy'
    $original = (Get-FileHash (Join-Path $legacy 'drmLLMstudio.exe')).Hash
    [IO.File]::WriteAllText((Join-Path $legacy 'user-data.txt'), 'preserve')
    $mn = Join-Path $root 'mod-next'
    $mb = Join-Path $root 'mod-backup'
    New-Item -ItemType Directory -Path $mn,$mb | Out-Null
    Copy-Item (Join-Path $mod '*') $mn
    Replace-PortableFiles $legacy $mn $mb
    Assert-PortableFiles $legacy
    Restore-PortableFiles $legacy $mb
    Assert-PortableFiles $legacy
    if ((Get-FileHash (Join-Path $legacy 'drmLLMstudio.exe')).Hash -ne $original) { throw 'Legacy rollback hash mismatch' }
    foreach ($name in $script:RuntimeNames) {
        if (Test-Path (Join-Path $legacy $name)) { throw 'Rollback left module' }
    }
    Remove-Item $mn,$mb -Recurse -Force
    New-Item -ItemType Directory -Path $mn,$mb | Out-Null
    Copy-Item (Join-Path $mod '*') $mn
    Replace-PortableFiles $legacy $mn $mb
    $ln = Join-Path $root 'legacy-next'
    $lb = Join-Path $root 'legacy-backup'
    New-Fixture $ln 'legacy'
    New-Item -ItemType Directory -Path $lb | Out-Null
    Replace-PortableFiles $legacy $ln $lb
    Assert-PortableFiles $legacy
    foreach ($name in $script:RuntimeNames) {
        if (Test-Path (Join-Path $legacy $name)) { throw 'Legacy migration left module' }
    }
    Restore-PortableFiles $legacy $lb
    Assert-PortableFiles $legacy
    foreach ($name in $script:RuntimeNames) {
        Assert-Hash (Join-Path $legacy $name) (Get-FileHash (Join-Path $mod $name)).Hash
    }
    if ([IO.File]::ReadAllText((Join-Path $legacy 'user-data.txt')) -ne 'preserve') { throw 'Migration changed user data' }
    Remove-Item (Join-Path $mod 'drm-shaders.pack')
    Assert-Throws { Assert-PortableFiles $mod } 'missing shader pack'
    Write-Host 'PASS modular migration, reverse migration, rollback and user data'

    $acceptInstalled = Join-Path $root 'stable-accept-installed'
    $acceptTarget = Join-Path $root 'stable-accept-target'
    $acceptBaseline = Join-Path $root 'stable-accept-baseline'
    $acceptStage = Join-Path $acceptInstalled '.drm-portable-update'
    New-Fixture $acceptInstalled 'stable-old'
    New-Fixture $acceptTarget 'stable-new'
    $script:PortableNames[0..2] | ForEach-Object {
        "$((Get-FileHash -LiteralPath (Join-Path $acceptTarget $_)).Hash)  $_"
    } | Set-Content -Encoding ascii (Join-Path $acceptTarget 'SHA256SUMS.txt')
    New-Item -ItemType Directory -Path $acceptBaseline, $acceptStage | Out-Null
    Copy-Item -Path (Join-Path $acceptInstalled '*') -Destination $acceptBaseline
    $appliedVersion = (Get-Content (Join-Path $PSScriptRoot '../src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json).version
    $acceptTag = "v$appliedVersion"
    $acceptAssets = @($script:PortableNames | ForEach-Object {
        $path = Join-Path $acceptTarget $_
        @{
            name=$_; state='uploaded'; size=(Get-Item $path).Length
            digest=('sha256:'+(Get-FileHash $path).Hash.ToLowerInvariant())
            browser_download_url=("https://github.com/dreamkinRU/drmLLMstudio/releases/download/$acceptTag/$_")
        }
    })
    $acceptRelease = @{tag_name=$acceptTag;draft=$false;prerelease=$false;published_at='2026-12-26T18:39:52Z';assets=$acceptAssets}
    $script:acceptCorruptDownload = $false
    $script:acceptStartCalls = @()
    $script:acceptSelfCheckExit = 0
    $script:acceptProcessId = 1000
    function Invoke-RestMethod { param($Uri,$Headers,$TimeoutSec); $acceptRelease }
    function Invoke-WebRequest {
        param($Uri,$OutFile,$TimeoutSec,[switch]$UseBasicParsing)
        $name = $Uri.Split('/')[-1]
        Copy-Item -LiteralPath (Join-Path $acceptTarget $name) -Destination $OutFile
        if ($script:acceptCorruptDownload -and $name -ceq 'drmLLMstudio.exe') {
            $bytes = [IO.File]::ReadAllBytes($OutFile)
            $bytes[0] = $bytes[0] -bxor 0xff
            [IO.File]::WriteAllBytes($OutFile, $bytes)
        }
    }
    function Start-Process {
        param($FilePath,$ArgumentList,$WorkingDirectory,[switch]$PassThru,[switch]$Wait)
        $arguments = @($ArgumentList) -join ' '
        $script:acceptStartCalls += @{file=$FilePath;arguments=$arguments;workingDirectory=$WorkingDirectory}
        $isCheck = $arguments -ceq '--self-check'
        $script:acceptProcessId++
        $process = [pscustomobject]@{
            Id=$script:acceptProcessId
            ExitCode=$(if ($isCheck) { $script:acceptSelfCheckExit } else { 0 })
            HasExited=$isCheck
        }
        $process | Add-Member -MemberType ScriptMethod -Name WaitForExit -Value { param($Milliseconds) return $this.HasExited }
        $process | Add-Member -MemberType ScriptMethod -Name Kill -Value { $this.HasExited=$true; $this.ExitCode=1 }
        return $process
    }
    function Get-Process { param($Id,$ErrorAction) return $null }
    function Get-AcceptHashes([string]$Folder) {
        $hashes = @{}
        foreach ($name in $script:PortableNames) { $hashes[$name] = (Get-FileHash -LiteralPath (Join-Path $Folder $name)).Hash }
        return $hashes
    }
    function Assert-AcceptHashes([string]$Folder, $Expected) {
        foreach ($name in $script:PortableNames) {
            if ((Get-FileHash -LiteralPath (Join-Path $Folder $name)).Hash -cne $Expected[$name]) { throw "Stable acceptance hash mismatch: $name" }
        }
    }
    function Reset-AcceptInstalled {
        foreach ($name in $script:PortableNames) {
            Copy-Item -LiteralPath (Join-Path $acceptBaseline $name) -Destination (Join-Path $acceptInstalled $name) -Force
        }
        Remove-Item -LiteralPath (Join-Path $acceptInstalled '.drm-portable-update-result.txt') -Force -ErrorAction SilentlyContinue
    }
    function Reset-AcceptStage {
        Remove-Item -LiteralPath $acceptStage -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path (Join-Path $acceptStage 'next') -Force | Out-Null
        foreach ($name in $script:PortableNames) {
            Copy-Item -LiteralPath (Join-Path $acceptTarget $name) -Destination (Join-Path (Join-Path $acceptStage 'next') $name)
        }
    }
    $savedAcceptInstalled = $env:DRM_INSTALLED_TAG
    $savedAcceptUpdate = $env:DRM_UPDATE_TAG
    try {
        $env:DRM_INSTALLED_TAG = 'v0.1.20'
        $env:DRM_UPDATE_TAG = ''
        $acceptBaselineHashes = Get-AcceptHashes $acceptInstalled
        $acceptTargetHashes = Get-AcceptHashes $acceptTarget
        $script:acceptCorruptDownload = $true
        $corruptFailure = $null
        try { Prepare-Portable $acceptInstalled $acceptStage '0.1.20' | Out-Null } catch { $corruptFailure = $_.Exception.Message }
        if ($corruptFailure -notmatch 'SHA-256 mismatch') { throw "Corrupted download was not rejected by hash: $corruptFailure" }
        Assert-AcceptHashes $acceptInstalled $acceptBaselineHashes
        if (Test-Path (Join-Path $acceptInstalled '.drm-portable-update-result.txt')) { throw 'Corrupted download reached apply.' }
        if (!(Test-Path $acceptStage)) { throw 'Corrupted download did not exercise partial stage cleanup' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)

        $script:acceptCorruptDownload = $false
        Reset-AcceptStage
        Remove-Item -LiteralPath (Join-Path $acceptStage 'next') -Recurse -Force
        $stagedAccept = Prepare-Portable $acceptInstalled $acceptStage '0.1.20'
        $expectedAcceptBytes = @($script:PortableNames | ForEach-Object { (Get-Item (Join-Path $acceptTarget $_)).Length } | Measure-Object -Sum).Sum
        if ($stagedAccept.status -ne 'staged' -or $stagedAccept.downloadedFiles -ne 3 -or $stagedAccept.reusedFiles -ne 0 -or $stagedAccept.downloadedBytes -ne $expectedAcceptBytes -or @($stagedAccept.downloadedFileNames).Count -ne 4) {
            throw ("Stable acceptance staging failed: " + ($stagedAccept | ConvertTo-Json -Compress))
        }
        Apply-Portable $acceptInstalled $acceptStage 0 $acceptTag
        $acceptReport = [IO.File]::ReadAllText((Join-Path $acceptInstalled '.drm-portable-update-result.txt'))
        if (-not $acceptReport.StartsWith("Updated to $acceptTag.")) { throw $acceptReport }
        Assert-AcceptHashes $acceptInstalled $acceptTargetHashes
        if ($acceptTag -cne "v$appliedVersion") { throw "Applied tag $acceptTag does not match tauri.conf.json version $appliedVersion" }
        $appliedManifest = Read-PortableManifest (Join-Path $acceptInstalled 'SHA256SUMS.txt') -RequireReadme
        if ($appliedManifest.Count -ne ($script:PortableNames.Count - 1)) { throw 'Applied manifest inventory mismatch' }
        foreach ($name in $script:PortableNames[0..2]) {
            if ($appliedManifest[$name] -ine $acceptTargetHashes[$name]) { throw "Applied manifest hash mismatch: $name" }
        }
        if ($script:acceptStartCalls.Count -ne 2 -or $script:acceptStartCalls[0].arguments -cne '--self-check') { throw 'Stable acceptance self-check/restart sequence missing.' }
        if (Test-Path $acceptStage) { throw 'Successful apply left stage behind.' }
        $env:DRM_INSTALLED_TAG = $acceptTag
        $checkPortableUpdateSource = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '../src-tauri/src/portable_update.rs'))
        if ($checkPortableUpdateSource -notmatch [regex]::Escape('Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION -CheckOnly')) {
            throw 'check_portable_update no longer uses the tested CheckOnly payload'
        }
        $idle = Prepare-Portable $acceptInstalled $acceptInstalled $appliedVersion -CheckOnly
        if ($idle.status -ne 'current' -or $idle.downloadBytes -ne 0) { throw 'Stable acceptance is not idempotent.' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)

        Reset-AcceptInstalled
        Reset-AcceptStage
        $script:acceptStartCalls = @()
        $script:acceptSelfCheckExit = 23
        Apply-Portable $acceptInstalled $acceptStage 0 $acceptTag
        $acceptReport = [IO.File]::ReadAllText((Join-Path $acceptInstalled '.drm-portable-update-result.txt'))
        if (-not $acceptReport.StartsWith('Update failed; original files retained/restored.')) { throw $acceptReport }
        Assert-AcceptHashes $acceptInstalled $acceptBaselineHashes
        if ($script:acceptStartCalls.Count -ne 2) { throw 'Self-check failure did not restart the restored application.' }
        if (Test-Path $acceptStage) { throw 'Failed self-check left stage behind.' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)

        Reset-AcceptInstalled
        Reset-AcceptStage
        $script:acceptStartCalls = @()
        $script:acceptSelfCheckExit = 0
        $faultExe = Join-Path $acceptStage 'next/drmLLMstudio.exe'
        $bytes = [IO.File]::ReadAllBytes($faultExe)
        $bytes[0] = $bytes[0] -bxor 0xff
        [IO.File]::WriteAllBytes($faultExe, $bytes)
        Apply-Portable $acceptInstalled $acceptStage 0 $acceptTag
        $acceptReport = [IO.File]::ReadAllText((Join-Path $acceptInstalled '.drm-portable-update-result.txt'))
        if (-not $acceptReport.StartsWith('Update failed; original files retained/restored.')) { throw $acceptReport }
        Assert-AcceptHashes $acceptInstalled $acceptBaselineHashes
        if ($script:acceptStartCalls.Count -ne 1) { throw 'Hash fault should restart without running the corrupted self-check.' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)

        Reset-AcceptInstalled
        Reset-AcceptStage
        $script:acceptStartCalls = @()
        $lockedManifest = [IO.File]::Open((Join-Path $acceptInstalled 'SHA256SUMS.txt'), 'Open', 'Read', 'None')
        try { Apply-Portable $acceptInstalled $acceptStage 0 $acceptTag } finally { $lockedManifest.Dispose() }
        $acceptReport = [IO.File]::ReadAllText((Join-Path $acceptInstalled '.drm-portable-update-result.txt'))
        if (-not $acceptReport.StartsWith('Update failed; original files retained/restored.')) { throw $acceptReport }
        Assert-AcceptHashes $acceptInstalled $acceptBaselineHashes
        Assert-PortableFiles $acceptInstalled
        if ($script:acceptStartCalls.Count -ne 1) { throw 'Interrupted apply did not restart the restored application.' }
        if (Test-Path $acceptStage) { throw 'Interrupted apply left stage behind.' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)

        $leftoverInstalled = Join-Path $root 'stable-leftover-installed'
        $leftoverStage = Join-Path $leftoverInstalled '.drm-portable-update'
        New-Item -ItemType Directory -Path $leftoverInstalled, (Join-Path $leftoverStage 'next'), (Join-Path $leftoverStage 'backup') -Force | Out-Null
        foreach ($name in $script:PortableNames) {
            Copy-Item -LiteralPath (Join-Path $acceptBaseline $name) -Destination (Join-Path $leftoverInstalled $name)
            Copy-Item -LiteralPath (Join-Path $acceptBaseline $name) -Destination (Join-Path (Join-Path $leftoverStage 'backup') $name)
            Copy-Item -LiteralPath (Join-Path $acceptTarget $name) -Destination (Join-Path (Join-Path $leftoverStage 'next') $name)
        }
        $leftoverMarker = Join-Path $leftoverStage 'backup/INTERRUPTED.marker'
        [IO.File]::WriteAllText($leftoverMarker, 'preserve interrupted apply evidence')
        $env:DRM_INSTALLED_TAG = 'v0.1.20'
        $leftoverFailure = $null
        try { Prepare-Portable $leftoverInstalled $leftoverStage '0.1.20' | Out-Null } catch { $leftoverFailure = $_.Exception.Message }
        if ($null -eq $leftoverFailure) { throw 'Existing interrupted stage was overwritten instead of rejected' }
        if (!(Test-Path -LiteralPath $leftoverMarker)) { throw 'Interrupted stage backup was removed' }
        Assert-AcceptHashes $leftoverInstalled $acceptBaselineHashes
        Restore-PortableFiles $leftoverInstalled (Join-Path $leftoverStage 'backup')
        Assert-AcceptHashes $leftoverInstalled $acceptBaselineHashes
        Assert-PortableFiles $leftoverInstalled
        if (!(Test-Path -LiteralPath $leftoverMarker)) { throw 'Recovery removed interrupted stage evidence' }
        $null = Invoke-SqliteAcceptance @('verify', $historyDb, $historyBefore.sha256)
        Remove-Item -LiteralPath $leftoverStage -Recurse -Force
        if (Test-Path $leftoverStage) { throw 'Explicit leftover recovery did not clean stage' }
        Write-Host "PASS stable $acceptTag post-apply version/manifest, CheckOnly payload current, corrupted/interrupted recovery and SQLite schema v3; process facade simulated"
    } finally {
        Remove-Item Function:\Invoke-RestMethod -ErrorAction SilentlyContinue
        Remove-Item Function:\Invoke-WebRequest -ErrorAction SilentlyContinue
        Remove-Item Function:\Start-Process -ErrorAction SilentlyContinue
        Remove-Item Function:\Get-Process -ErrorAction SilentlyContinue
        $env:DRM_INSTALLED_TAG = $savedAcceptInstalled
        $env:DRM_UPDATE_TAG = $savedAcceptUpdate
    }

    # A correctly hashed archive with an extra entry still must not be extracted.
    [IO.File]::WriteAllText((Join-Path $source 'unexpected.txt'), 'extra')
    Remove-Item -LiteralPath $zip -Force
    [IO.Compression.ZipFile]::CreateFromDirectory($source, $zip)
    "$((Get-FileHash -LiteralPath $zip).Hash)  $script:ZipName" | Set-Content -Encoding ascii $sha
    Assert-Throws { Expand-VerifiedPortable $zip $sha $next } 'unexpected archive entry'
    Remove-Item -LiteralPath (Join-Path $source 'unexpected.txt'),$zip -Force
    [IO.File]::WriteAllText((Join-Path $source 'drmLLMstudio.exe'), 'tampered EXE')
    [IO.Compression.ZipFile]::CreateFromDirectory($source, $zip)
    "$((Get-FileHash -LiteralPath $zip).Hash)  $script:ZipName" | Set-Content -Encoding ascii $sha
    Remove-Item -LiteralPath $next -Recurse -Force
    New-Item -ItemType Directory -Path $next | Out-Null
    Assert-Throws { Expand-VerifiedPortable $zip $sha $next } 'incorrect inner EXE hash'
    Write-Host 'PASS Portable ZIP validation, partial replacement rollback, successful replacement and user data preservation'
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
