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

function Assert-PortableFiles([string]$Folder) {
    foreach ($name in $script:PortableNames) { Assert-RegularFile (Join-Path $Folder $name) }
    $manifest = Join-Path $Folder 'SHA256SUMS.txt'
    if ((Get-Item -LiteralPath $manifest).Length -gt 1024) { throw 'Package manifest too large' }
    $lines = @(Get-Content -LiteralPath $manifest)
    if ($lines.Count -ne 2) { throw 'Package must contain two EXE checksums' }
    foreach ($name in $script:PortableNames[0..1]) {
        $pattern = '^([0-9a-fA-F]{64})[ \t]+\*?' + [regex]::Escape($name) + '$'
        $matched = @($lines | Where-Object { $_ -match $pattern })
        if ($matched.Count -ne 1 -or $matched[0] -notmatch $pattern) { throw "Missing or duplicate hash: $name" }
        Assert-Hash (Join-Path $Folder $name) $Matches[1]
    }
}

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
    $zipAsset = @($release.assets | Where-Object { $_.name -ceq $script:ZipName })
    $shaAsset = @($release.assets | Where-Object { $_.name -ceq ($script:ZipName + '.sha256') })
    if ($zipAsset.Count -ne 1 -or $shaAsset.Count -ne 1) { throw 'Release has no unique Portable ZIP and SHA-256' }
    if ($CheckOnly) { return @{status="available";version=$tag;message="Update available: $tag"} }
    # The current installation must itself be an intact Portable package;
    # do not modify an IDE/debug/target executable or a partial unpack.
    Assert-PortableFiles $Root
    $zip = Join-Path $Stage $script:ZipName
    $sha = $zip + '.sha256'
    Save-ReleaseAsset $zipAsset[0] $tag $zip $script:Limit
    Save-ReleaseAsset $shaAsset[0] $tag $sha 1024
    $next = Join-Path $Stage 'next'
    New-Item -ItemType Directory -Path $next | Out-Null
    Expand-VerifiedPortable $zip $sha $next
    return @{status='staged';version=$tag;message='Verified Portable update. Restarting.'}
}

# Only the fixed package inventory is replaced. Backups remain in the stage until commit.
function Replace-PortableFiles([string]$Root, [string]$Next, [string]$Backup) {
    Assert-PortableFiles $Root
    Assert-PortableFiles $Next
    foreach ($name in $script:PortableNames) {
        [IO.File]::Replace((Join-Path $Next $name), (Join-Path $Root $name), (Join-Path $Backup $name))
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
        Write-UpdateResult $Root "Updated to $Version. Executable self-check passed."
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
