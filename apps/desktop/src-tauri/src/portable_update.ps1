# Embedded updater functions. No downloaded script or caller-controlled URL is run.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$script:PortableNames = @('drmLLMstudio.exe','drm-stdio-local-worker.exe','README.md','SHA256SUMS.txt')
$script:RuntimeNames = @('ggml-base.dll','ggml-cpu.dll','ggml-vulkan.dll','ggml.dll','llama-common.dll','llama.dll','drm-shaders.pack')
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
        if (($script:PortableNames[0..2] + $script:RuntimeNames) -cnotcontains $name -or $hashes.ContainsKey($name)) { throw "Unexpected or duplicate hash: $name" }
        $hashes[$name] = $hash
    }
    foreach ($name in $script:PortableNames[0..1]) {
        if (!$hashes.ContainsKey($name)) { throw "Missing hash: $name" }
    }
    if ($RequireReadme -and !$hashes.ContainsKey('README.md')) { throw 'README hash missing' }
    $modules = @($script:RuntimeNames | Where-Object { $hashes.ContainsKey($_) })
    if ($modules.Count -ne 0 -and $modules.Count -ne $script:RuntimeNames.Count) { throw 'Incomplete modular runtime manifest' }
    return $hashes
}

function Assert-PortableFiles([string]$Folder) {
    foreach ($name in $script:PortableNames) { Assert-RegularFile (Join-Path $Folder $name) }
    $hashes = Read-PortableManifest (Join-Path $Folder 'SHA256SUMS.txt')
    foreach ($name in $hashes.Keys) { Assert-Hash (Join-Path $Folder $name) $hashes[$name] }
    foreach ($name in $script:RuntimeNames) { if (!$hashes.ContainsKey($name) -and (Test-Path -LiteralPath (Join-Path $Folder $name))) { throw "Unlisted runtime module: $name" } }
}

function Test-InstalledFile([string]$Path) {
    if (!(Test-Path -LiteralPath $Path)) { return $false }
    Assert-RegularFile $Path
    return $true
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
    foreach ($name in @($hashes.Keys | Sort-Object)) {
        $old = Join-Path $Root $name; $target = Join-Path $Next $name
        if ((Test-InstalledFile $old) -and (Get-FileHash -LiteralPath $old -Algorithm SHA256).Hash -ieq $hashes[$name]) {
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

# Shared ordering for automatic update and the Preview picker.
# A stable tag (vX.Y.Z) has no numeric run suffix; never cast it to Int64.
function Get-SortedPortableReleases($Releases) {
    $Releases |
        Where-Object { !$_.draft -and $_.tag_name -cmatch '^(preview-)?v?[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$' } |
        Sort-Object -Property @{Expression={[version](($_.tag_name -replace '^(preview-)?v?','') -split '-')[0]};Descending=$true},
            @{Expression={!$_.prerelease};Descending=$true},
            @{Expression={if ($_.tag_name -cmatch '-([0-9]+)$') { [long]$Matches[1] } else { [long]0 }};Descending=$true},
            @{Expression={[datetime]$_.published_at};Descending=$true}
}

function Prepare-Portable([string]$Root, [string]$Stage, [string]$Current, [switch]$CheckOnly, [string]$Tag = '') {
    if (-not $Tag) { $Tag = [string]$env:DRM_UPDATE_TAG }
    $explicitTag = [bool]$Tag
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{'User-Agent'='drmLLMstudio-Portable'; 'Accept'='application/vnd.github+json'}
    $releases = Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases?per_page=100' -Headers $headers -TimeoutSec 20
    $candidates = @(Get-SortedPortableReleases $releases)
    if ($Tag) {
        $release = $candidates | Where-Object { [string]$_.tag_name -ceq $Tag -and $_.prerelease -and $_.tag_name -cmatch '^preview-v' } | Select-Object -First 1
        if (!$release) { return @{status='noRelease';version=$null;message="Preview $Tag не опубликован."} }
    } else {
        $release = $candidates | Where-Object { !$_.prerelease -and $_.tag_name -cmatch '^v[0-9]+\.[0-9]+\.[0-9]+
    }
    if (!$release) { return @{status='noRelease';version=$null;message='No published Stable.'} }
    $tag = [string]$release.tag_name
    if ($tag -cmatch '^(?:preview-)?v?([0-9]+\.[0-9]+\.[0-9]+)') { $tagVersion = [version]$Matches[1] } else { $tagVersion = [version]'0.0.0' }
    if ($tagVersion -lt [version]$Current) {
        return @{status='older';version=$tag;message='Installed version is newer.'}
    }
    # Stable outranks every Preview of the same version. Manual choice is explicit.
    if (!$explicitTag -and $tagVersion -eq [version]$Current -and $release.prerelease) {
        $installed = $env:DRM_INSTALLED_TAG
        $targetRun = if ($tag -cmatch '-([0-9]+)$') { [long]$Matches[1] } else { [long]0 }
        if ($installed -ceq "v$Current" -or ($installed -cmatch '-([0-9]+)$' -and $targetRun -lt [long]$Matches[1])) {
            return @{status='older';version=$tag;message='Installed build is newer.'}
        }
    }
    $assets = @{}
    [long]$total = 0
    [long]$bytes = 0
    $modules = @($script:RuntimeNames | Where-Object { $release.assets.name -ccontains $_ })
    if ($modules.Count -ne 0 -and $modules.Count -ne $script:RuntimeNames.Count) { throw 'Incomplete modular release' }
    $inventory = $script:PortableNames + $modules
    foreach ($name in $inventory) {
        $matchesForName = @($release.assets | Where-Object { $_.name -ceq $name })
        if ($matchesForName.Count -ne 1) { throw "Missing or duplicate Preview asset: $name" }
        $asset = $matchesForName[0]
        if ($asset.state -ne 'uploaded' -or $asset.size -le 0 -or $asset.size -gt $script:Limit) { throw 'Invalid Preview asset size' }
        if ($asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw 'Preview asset digest missing' }
        $hash = $Matches[1]
        $assets[$name] = $asset
        $total += [long]$asset.size
        $local = Join-Path $Root $name
        if (!(Test-InstalledFile $local) -or (Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash -ine $hash) { $bytes += [long]$asset.size }
    }
    if ($total -gt $script:Limit -or $assets['SHA256SUMS.txt'].size -gt 1024) { throw 'Preview inventory too large' }
    $removed = @($script:RuntimeNames | Where-Object { $modules -cnotcontains $_ -and (Test-InstalledFile (Join-Path $Root $_)) }).Count
    if ($bytes -eq 0 -and $removed -eq 0) { return @{status='current';version=$tag;message='Preview already installed.';downloadBytes=0} }
    if ($CheckOnly) { return @{status='available';version=$tag;message="Update available: $tag";downloadBytes=$bytes;removedFiles=$removed} }
    $next = Join-Path $Stage 'next'
    New-Item -ItemType Directory -Path $next | Out-Null
    $manifest = $assets['SHA256SUMS.txt']
    $manifestPath = Join-Path $next 'SHA256SUMS.txt'
    $localManifest = Join-Path $Root 'SHA256SUMS.txt'
    [long]$manifestBytes = 0
    if ((Test-InstalledFile $localManifest) -and (Get-FileHash -LiteralPath $localManifest -Algorithm SHA256).Hash -ieq $manifest.digest.Substring(7)) {
        Copy-Item -LiteralPath $localManifest -Destination $manifestPath
    } else {
        Save-ReleaseAsset $manifest $tag $manifestPath 1024
        $manifestBytes = $manifest.size
    }
    $hashes = Read-PortableManifest $manifestPath -RequireReadme
    if ($hashes.Count -ne ($inventory.Count - 1)) { throw 'Manifest inventory mismatch' }
    foreach ($name in $inventory) { if ($name -ne 'SHA256SUMS.txt' -and !$hashes.ContainsKey($name)) { throw 'Missing inventory hash' } }
    foreach ($name in @($hashes.Keys | Sort-Object)) {
        if ($hashes[$name] -ine $assets[$name].digest.Substring(7)) { throw "Preview manifest mismatch: $name" }
    }
    $stats = Stage-ChangedFiles $Root $next {
        param($name,$destination)
        Save-ReleaseAsset $assets[$name] $tag $destination $script:Limit
    }
    return @{status='staged';version=$tag;message="Preview staged: $tag";downloadedFiles=$stats.downloaded;reusedFiles=$stats.reused;downloadedBytes=($stats.bytes + $manifestBytes);downloadBytes=$bytes}
}

# DRM_APPLY_SECTION
# Only the fixed package inventory is replaced. Backups remain in the stage until commit.
function Replace-PortableFiles([string]$Root, [string]$Next, [string]$Backup) {
    Assert-PortableFiles $Next
    foreach ($name in ($script:PortableNames + $script:RuntimeNames)) {
        $incoming = Join-Path $Next $name; $installed = Join-Path $Root $name
        if (!(Test-InstalledFile $incoming)) {
            if ($script:RuntimeNames -cnotcontains $name) { throw "Missing required file: $name" }
            if (Test-InstalledFile $installed) { [IO.File]::Move($installed, (Join-Path $Backup $name)) }
            continue
        }
        if (!(Test-InstalledFile $installed)) {
            [IO.File]::WriteAllText((Join-Path $Backup ($name + '.absent')), '')
            [IO.File]::Move($incoming, $installed)
            continue
        }
        if ((Get-FileHash -LiteralPath $incoming).Hash -ieq (Get-FileHash -LiteralPath $installed).Hash) { continue }
        [IO.File]::Replace($incoming, $installed, (Join-Path $Backup $name))
    }
    Assert-PortableFiles $Root
}
function Restore-PortableFiles([string]$Root, [string]$Backup) {
    foreach ($name in ($script:PortableNames + $script:RuntimeNames)) {
        $old = Join-Path $Backup $name
        $target = Join-Path $Root $name
        if ([IO.File]::Exists((Join-Path $Backup ($name + '.absent')))) {
            if (Test-InstalledFile $target) { Remove-Item -LiteralPath $target -Force }
        } elseif ([IO.File]::Exists($old)) {
            if ([IO.File]::Exists($target)) { [IO.File]::Replace($old, $target, ($old + ".failed")) }
            else { [IO.File]::Move($old, $target) }
        }
    }
    Assert-RegularFile (Join-Path $Root 'drmLLMstudio.exe')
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
 } | Select-Object -First 1
    }
    if (!$release) { return @{status='noRelease';version=$null;message='No published Preview.'} }
    $tag = [string]$release.tag_name
    if ($tag -cmatch '^(?:preview-)?v?([0-9]+\.[0-9]+\.[0-9]+)') { $tagVersion = [version]$Matches[1] } else { $tagVersion = [version]'0.0.0' }
    if ($tagVersion -lt [version]$Current) {
        return @{status='older';version=$tag;message='Installed version is newer.'}
    }
    # Stable outranks every Preview of the same version. Manual choice is explicit.
    if (!$explicitTag -and $tagVersion -eq [version]$Current -and $release.prerelease) {
        $installed = $env:DRM_INSTALLED_TAG
        $targetRun = if ($tag -cmatch '-([0-9]+)$') { [long]$Matches[1] } else { [long]0 }
        if ($installed -ceq "v$Current" -or ($installed -cmatch '-([0-9]+)$' -and $targetRun -lt [long]$Matches[1])) {
            return @{status='older';version=$tag;message='Installed build is newer.'}
        }
    }
    $assets = @{}
    [long]$total = 0
    [long]$bytes = 0
    $modules = @($script:RuntimeNames | Where-Object { $release.assets.name -ccontains $_ })
    if ($modules.Count -ne 0 -and $modules.Count -ne $script:RuntimeNames.Count) { throw 'Incomplete modular release' }
    $inventory = $script:PortableNames + $modules
    foreach ($name in $inventory) {
        $matchesForName = @($release.assets | Where-Object { $_.name -ceq $name })
        if ($matchesForName.Count -ne 1) { throw "Missing or duplicate Preview asset: $name" }
        $asset = $matchesForName[0]
        if ($asset.state -ne 'uploaded' -or $asset.size -le 0 -or $asset.size -gt $script:Limit) { throw 'Invalid Preview asset size' }
        if ($asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw 'Preview asset digest missing' }
        $hash = $Matches[1]
        $assets[$name] = $asset
        $total += [long]$asset.size
        $local = Join-Path $Root $name
        if (!(Test-InstalledFile $local) -or (Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash -ine $hash) { $bytes += [long]$asset.size }
    }
    if ($total -gt $script:Limit -or $assets['SHA256SUMS.txt'].size -gt 1024) { throw 'Preview inventory too large' }
    foreach ($name in $script:RuntimeNames) { if ($modules -cnotcontains $name -and (Test-InstalledFile (Join-Path $Root $name))) { $bytes = [Math]::Max(1, $bytes) } }
    if ($bytes -eq 0) { return @{status='current';version=$tag;message='Preview already installed.';downloadBytes=0} }
    if ($CheckOnly) { return @{status='available';version=$tag;message="Preview available: $tag";downloadBytes=$bytes} }
    $next = Join-Path $Stage 'next'
    New-Item -ItemType Directory -Path $next | Out-Null
    $manifest = $assets['SHA256SUMS.txt']
    $manifestPath = Join-Path $next 'SHA256SUMS.txt'
    $localManifest = Join-Path $Root 'SHA256SUMS.txt'
    [long]$manifestBytes = 0
    if ((Test-InstalledFile $localManifest) -and (Get-FileHash -LiteralPath $localManifest -Algorithm SHA256).Hash -ieq $manifest.digest.Substring(7)) {
        Copy-Item -LiteralPath $localManifest -Destination $manifestPath
    } else {
        Save-ReleaseAsset $manifest $tag $manifestPath 1024
        $manifestBytes = $manifest.size
    }
    $hashes = Read-PortableManifest $manifestPath -RequireReadme
    if ($hashes.Count -ne ($inventory.Count - 1)) { throw 'Manifest inventory mismatch' }
    foreach ($name in $inventory) { if ($name -ne 'SHA256SUMS.txt' -and !$hashes.ContainsKey($name)) { throw 'Missing inventory hash' } }
    foreach ($name in @($hashes.Keys | Sort-Object)) {
        if ($hashes[$name] -ine $assets[$name].digest.Substring(7)) { throw "Preview manifest mismatch: $name" }
    }
    $stats = Stage-ChangedFiles $Root $next {
        param($name,$destination)
        Save-ReleaseAsset $assets[$name] $tag $destination $script:Limit
    }
    return @{status='staged';version=$tag;message="Preview staged: $tag";downloadedFiles=$stats.downloaded;reusedFiles=$stats.reused;downloadedBytes=($stats.bytes + $manifestBytes);downloadBytes=$bytes}
}

# DRM_APPLY_SECTION
# Only the fixed package inventory is replaced. Backups remain in the stage until commit.
function Replace-PortableFiles([string]$Root, [string]$Next, [string]$Backup) {
    Assert-PortableFiles $Next
    foreach ($name in ($script:PortableNames + $script:RuntimeNames)) {
        $incoming = Join-Path $Next $name; $installed = Join-Path $Root $name
        if (!(Test-InstalledFile $incoming)) {
            if ($script:RuntimeNames -cnotcontains $name) { throw "Missing required file: $name" }
            if (Test-InstalledFile $installed) { [IO.File]::Move($installed, (Join-Path $Backup $name)) }
            continue
        }
        if (!(Test-InstalledFile $installed)) {
            [IO.File]::WriteAllText((Join-Path $Backup ($name + '.absent')), '')
            [IO.File]::Move($incoming, $installed)
            continue
        }
        if ((Get-FileHash -LiteralPath $incoming).Hash -ieq (Get-FileHash -LiteralPath $installed).Hash) { continue }
        [IO.File]::Replace($incoming, $installed, (Join-Path $Backup $name))
    }
    Assert-PortableFiles $Root
}
function Restore-PortableFiles([string]$Root, [string]$Backup) {
    foreach ($name in ($script:PortableNames + $script:RuntimeNames)) {
        $old = Join-Path $Backup $name
        $target = Join-Path $Root $name
        if ([IO.File]::Exists((Join-Path $Backup ($name + '.absent')))) {
            if (Test-InstalledFile $target) { Remove-Item -LiteralPath $target -Force }
        } elseif ([IO.File]::Exists($old)) {
            if ([IO.File]::Exists($target)) { [IO.File]::Replace($old, $target, ($old + ".failed")) }
            else { [IO.File]::Move($old, $target) }
        }
    }
    Assert-RegularFile (Join-Path $Root 'drmLLMstudio.exe')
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
