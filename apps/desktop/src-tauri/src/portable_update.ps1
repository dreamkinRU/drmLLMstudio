# Embedded updater functions. No downloaded script or caller-controlled URL is run.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$script:PortableNames = @('drmLLMstudio.exe','drm-stdio-local-worker.exe','README.md','SHA256SUMS.txt')
$script:ZipName = 'drmLLMstudio-Portable.zip'
$script:Limit = 512MB

function Assert-RegularFile([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Not a regular package file: $Path"
    }
}

function Read-Checksum([string]$Path, [string]$Name) {
    Assert-RegularFile $Path
    if ((Get-Item -LiteralPath $Path).Length -gt 1024) { throw 'Checksum file too large' }
    $pattern = '^([0-9a-fA-F]{64})[ \t]+\*?' + [regex]::Escape($Name) + '$'
    $line = [IO.File]::ReadAllText($Path).Trim()
    if ($line -notmatch $pattern) { throw "Invalid checksum for $Name" }
    return $Matches[1].ToLowerInvariant()
}

function Assert-Hash([string]$Path, [string]$Expected) {
    Assert-RegularFile $Path
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ine $Expected) {
        throw "SHA-256 mismatch: $Path"
    }
}

function Read-PortableManifest([string]$Path, [switch]$RequireReadme) {
    Assert-RegularFile $Path
    if ((Get-Item -LiteralPath $Path).Length -gt 1024) { throw 'Package manifest too large' }
    $hashes = @{}
    foreach ($line in @(Get-Content -LiteralPath $Path)) {
        if ($line -notmatch '^([0-9a-fA-F]{64})[ \t]+\*?([A-Za-z0-9_.-]+)$') { throw 'Invalid package checksum' }
        $hash = $Matches[1]; $name = $Matches[2]
        if ($script:PortableNames[0..2] -cnotcontains $name -or $hashes.ContainsKey($name)) { throw "Unexpected or duplicate hash: $name" }
        $hashes[$name] = $hash
    }
    foreach ($name in $script:PortableNames[0..1]) {
        if (!$hashes.ContainsKey($name)) { throw "Missing hash: $name" }
    }
    if ($RequireReadme -and !$hashes.ContainsKey('README.md')) { throw 'README hash missing' }
    return $hashes
}

function Assert-PortableFiles([string]$Folder) {
    foreach ($name in $script:PortableNames) { Assert-RegularFile (Join-Path $Folder $name) }
    $hashes = Read-PortableManifest (Join-Path $Folder 'SHA256SUMS.txt')
    foreach ($name in $hashes.Keys) { Assert-Hash (Join-Path $Folder $name) $hashes[$name] }
}

# DRM_PREPARE_SECTION
function Expand-VerifiedPortable([string]$Zip, [string]$Checksum, [string]$Folder) {
    Assert-Hash $Zip (Read-Checksum $Checksum $script:ZipName)
    if ((Get-Item -LiteralPath $Zip).Length -gt $script:Limit) { throw 'Portable ZIP too large' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($Zip)
    try {
        $seen = @()
        [long]$total = 0
        foreach ($entry in $archive.Entries) {
            if ($script:PortableNames -cnotcontains $entry.FullName -or $seen -contains $entry.FullName) {
                throw "Unexpected or duplicate ZIP entry: $($entry.FullName)"
            }
            $seen += $entry.FullName
            $total += $entry.Length
            if ($entry.Length -le 0 -or $total -gt $script:Limit) { throw 'Invalid expanded package size' }
        }
        if ($seen.Count -ne $script:PortableNames.Count) { throw 'Incomplete Portable ZIP' }
        foreach ($entry in $archive.Entries) {
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $Folder $entry.FullName), $false)
        }
    } finally { $archive.Dispose() }
    Assert-PortableFiles $Folder
}

function Save-ReleaseAsset($Asset, [string]$Tag, [string]$Destination, [long]$Limit) {
    if ($Asset.state -ne 'uploaded' -or $Asset.size -le 0 -or $Asset.size -gt $Limit) {
        throw "Invalid release asset: $($Asset.name)"
    }
    $url = 'https://github.com/dreamkinRU/drmLLMstudio/releases/download/' + $Tag + '/' + $Asset.name
    if ($Asset.browser_download_url -cne $url) { throw 'Unexpected release asset URL' }
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $Destination -TimeoutSec 180
    if ((Get-Item -LiteralPath $Destination).Length -ne $Asset.size) { throw 'Incomplete release download' }
    if ($Asset.digest) {
        if ($Asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw 'Unsupported release asset digest' }
        Assert-Hash $Destination $Matches[1]
    }
}

# Stage a complete verified inventory, but download only changed files.
function Stage-ChangedFiles([string]$Root, [string]$Next, [scriptblock]$Download) {
    $hashes = Read-PortableManifest (Join-Path $Next 'SHA256SUMS.txt') -RequireReadme
    $downloaded = 0; $reused = 0; [long]$bytes = 0
    foreach ($name in $script:PortableNames[0..2]) {
        $old = Join-Path $Root $name; $target = Join-Path $Next $name
        Assert-RegularFile $old
        if ((Get-FileHash -LiteralPath $old -Algorithm SHA256).Hash -ieq $hashes[$name]) {
            Copy-Item -LiteralPath $old -Destination $target
            $reused++
        } else {
            & $Download $name $target
            $downloaded++
            $bytes += (Get-Item -LiteralPath $target).Length
        }
        Assert-Hash $target $hashes[$name]
    }
    Assert-PortableFiles $Next
    return @{downloaded=$downloaded;reused=$reused;bytes=$bytes}
}

function Prepare-Portable([string]$Root, [string]$Stage, [string]$Current, [switch]$CheckOnly) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{'User-Agent'='drmLLMstudio-Portable'; 'Accept'='application/vnd.github+json'}
    try {
        $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest' -Headers $headers -TimeoutSec 20
    } catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
            return @{status='noRelease';version=$null;message='No published stable GitHub Release.'}
        }
        throw
    }
    if ($release.draft -or $release.prerelease -or $release.tag_name -cnotmatch '^v?[0-9]+\.[0-9]+\.[0-9]+$') {
        throw 'No supported stable release version'
    }
    if ($Current -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Invalid installed version' }
    $tag = [string]$release.tag_name
    if ([version]($tag.TrimStart('v')) -le [version]$Current) {
        return @{status='current';version=$tag;message='No newer stable Portable version.'}
    }
    $assets = @{}
    foreach ($name in $script:PortableNames) {
        $matchesForName = @($release.assets | Where-Object { $_.name -ceq $name })
        if ($matchesForName.Count -eq 1) { $assets[$name] = $matchesForName[0] }
        elseif ($matchesForName.Count -gt 1) { throw "Duplicate release asset: $name" }
    }
    $delta = $assets.Count -eq $script:PortableNames.Count
    if ($delta) {
        [long]$total = 0
        foreach ($asset in $assets.Values) {
            if ($asset.state -ne 'uploaded' -or $asset.size -le 0 -or $asset.size -gt $script:Limit) { throw 'Invalid file update size' }
            $total += [long]$asset.size
        }
        if ($total -gt $script:Limit) { throw 'File update inventory too large' }
    }
    $zipAsset = @($release.assets | Where-Object { $_.name -ceq $script:ZipName })
    $shaAsset = @($release.assets | Where-Object { $_.name -ceq ($script:ZipName + '.sha256') })
    if (!$delta -and ($zipAsset.Count -ne 1 -or $shaAsset.Count -ne 1)) {
        throw 'Release has no complete file-update inventory or legacy Portable ZIP'
    }
    if ($CheckOnly) { return @{status='available';version=$tag;message="Update available: $tag"} }
    Assert-PortableFiles $Root
    $next = Join-Path $Stage 'next'
    New-Item -ItemType Directory -Path $next | Out-Null
    if ($delta) {
        $manifest = $assets['SHA256SUMS.txt']
        if ($manifest.digest -notmatch '^sha256:[0-9a-fA-F]{64}$') { throw 'Release manifest digest missing' }
        Save-ReleaseAsset $manifest $tag (Join-Path $next 'SHA256SUMS.txt') 1024
        $stats = Stage-ChangedFiles $Root $next {
            param($name,$destination)
            Save-ReleaseAsset $assets[$name] $tag $destination $script:Limit
        }
        return @{status='staged';version=$tag;message="Downloaded $($stats.downloaded) files ($($stats.bytes) bytes), reused $($stats.reused).";downloadedFiles=$stats.downloaded;reusedFiles=$stats.reused;downloadedBytes=$stats.bytes}
    }
    # Compatibility only: older releases may have only a full ZIP.
    $zip = Join-Path $Stage $script:ZipName
    $sha = $zip + '.sha256'
    Save-ReleaseAsset $zipAsset[0] $tag $zip $script:Limit
    Save-ReleaseAsset $shaAsset[0] $tag $sha 1024
    Expand-VerifiedPortable $zip $sha $next
    return @{status='staged';version=$tag;message='Verified legacy Portable update.'}
}

# DRM_APPLY_SECTION
# Only the fixed package inventory is replaced. Backups remain in the stage until commit.
function Replace-PortableFiles([string]$Root, [string]$Next, [string]$Backup) {
    Assert-PortableFiles $Root
    Assert-PortableFiles $Next
    foreach ($name in $script:PortableNames) {
        $incoming = Join-Path $Next $name; $installed = Join-Path $Root $name
        if ((Get-FileHash -LiteralPath $incoming).Hash -ieq (Get-FileHash -LiteralPath $installed).Hash) { continue }
        [IO.File]::Replace($incoming, $installed, (Join-Path $Backup $name))
    }
    Assert-PortableFiles $Root
}
function Restore-PortableFiles([string]$Root, [string]$Backup) {
    foreach ($name in $script:PortableNames) {
        $old = Join-Path $Backup $name
        $target = Join-Path $Root $name
        if ([IO.File]::Exists($old)) {
            if ([IO.File]::Exists($target)) { [IO.File]::Replace($old, $target, ($old + ".failed")) }
            else { [IO.File]::Move($old, $target) }
        }
    }
    Assert-PortableFiles $Root
}

function Write-UpdateResult([string]$Root, [string]$Message) {
    [IO.File]::WriteAllText((Join-Path $Root '.drm-portable-update-result.txt'), $Message)
}

function Apply-Portable([string]$Root, [string]$Stage, [int]$AppProcessId, [string]$Version) {
    $backup = Join-Path $Stage 'backup'
    $app = Join-Path $Root 'drmLLMstudio.exe'
    $exited = $false
    $replacementStarted = $false
    $keepStage = $false
    try {
        $parent = Get-Process -Id $AppProcessId -ErrorAction SilentlyContinue
        if ($parent -and -not $parent.WaitForExit(60000)) {
            throw 'Application did not close within 60 seconds'
        }
        $exited = $true
        New-Item -ItemType Directory -Path $backup | Out-Null
        $replacementStarted = $true
        Replace-PortableFiles $Root (Join-Path $Stage 'next') $backup
        $check = Start-Process -FilePath $app -ArgumentList '--self-check' -WorkingDirectory $Root -PassThru
        if (-not $check.WaitForExit(60000)) {
            $check.Kill()
            $check.WaitForExit()
            throw 'New executable self-check timed out'
        }
        if ($check.ExitCode -ne 0) { throw "New executable self-check failed: $($check.ExitCode)" }
        Write-UpdateResult $Root "Updated to $Version. Executable self-check passed. $env:DRM_UPDATE_REPORT"
        $started = Start-Process -FilePath $app -WorkingDirectory $Root -PassThru
        if ($started.WaitForExit(2000)) { throw "New application exited during restart: $($started.ExitCode)" }
    } catch {
        $failure = $_.Exception.Message
        try {
            if ($replacementStarted) { Restore-PortableFiles $Root $backup }
            Write-UpdateResult $Root "Update failed; original files retained/restored. $failure"
            if ($exited) { Start-Process -FilePath $app -WorkingDirectory $Root }
        } catch {
            $keepStage = $true
            $message = "Update recovery needs attention. Backups: $backup. Error: $($_.Exception.Message). Original: $failure"
            try { Write-UpdateResult $Root $message } catch {}
            # The GUI may not be restartable; report the recovery path visibly.
            Add-Type -AssemblyName System.Windows.Forms
            [Windows.Forms.MessageBox]::Show($message, 'drmLLMstudio Portable') | Out-Null
        }
    } finally {
        if (-not $keepStage) { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
