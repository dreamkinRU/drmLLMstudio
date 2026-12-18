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
try {
    $installed = Join-Path $root 'old installation'
    $source = Join-Path $root 'release payload'
    $next = Join-Path $root 'next'
    $backup = Join-Path $root 'backup'
    New-Fixture $installed 'old'
    New-Fixture $source 'new'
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
    Remove-Item -LiteralPath $next,$backup -Recurse -Force
    New-Item -ItemType Directory -Path $next,$backup | Out-Null
    Expand-VerifiedPortable $zip $sha $next
    Replace-PortableFiles $installed $next $backup
    if ((Get-FileHash -LiteralPath (Join-Path $installed 'drmLLMstudio.exe')).Hash -ne $after) { throw 'New EXE missing' }
    if ([IO.File]::ReadAllText((Join-Path $installed 'user-data.txt')) -ne 'preserve me') { throw 'User data changed' }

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
