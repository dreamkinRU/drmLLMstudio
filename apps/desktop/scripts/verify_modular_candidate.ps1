[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$Root,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{40}$')]
  [string]$ExpectedSourceSha,
  [Parameter(Mandatory = $true)]
  [string]$ExpectedTag,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
  [string]$ExpectedAppVersion,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{64}$')]
  [string]$ExpectedExeSha,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{64}$')]
  [string]$ExpectedSkinSha,
  [switch]$SkipExecutable
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../src-tauri/src/portable_update.ps1')
$rootPath = (Resolve-Path -LiteralPath $Root).Path
$expectedNames = @($script:PortableNames + $script:RuntimeNames + @('drmSkinStudio.zip', 'drmSkinStudio.zip.sha256')) | Sort-Object
$items = @(Get-ChildItem -LiteralPath $rootPath -Force)
if (@($items | Where-Object { $_.PSIsContainer }).Count -ne 0) {
  throw 'Modular candidate must contain only top-level files'
}
$actualNames = @($items | ForEach-Object { $_.Name } | Sort-Object)
if ($actualNames.Count -ne 13 -or ($actualNames -join "`n") -cne ($expectedNames -join "`n")) {
  throw "Modular candidate inventory mismatch: $($actualNames -join ', ')"
}
foreach ($item in $items) {
  if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw "Reparse point is not allowed: $($item.FullName)"
  }
}
Assert-PortableFiles $rootPath
$manifest = Read-PortableManifest (Join-Path $rootPath 'SHA256SUMS.txt') -RequireReadme
if ($manifest.Count -ne 10) { throw "Expected 10 updater hashes, got $($manifest.Count)" }
$exePath = Join-Path $rootPath 'drmLLMstudio.exe'
$skinPath = Join-Path $rootPath 'drmSkinStudio.zip'
$skinChecksumPath = Join-Path $rootPath 'drmSkinStudio.zip.sha256'
if ((Get-FileHash -LiteralPath $exePath -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedExeSha) {
  throw 'Executable identity mismatch'
}
if ((Get-FileHash -LiteralPath $skinPath -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedSkinSha) {
  throw 'Skin Studio identity mismatch'
}
$externalChecksum = [IO.File]::ReadAllText($skinChecksumPath).Trim()
if ($externalChecksum -cne "$ExpectedSkinSha  drmSkinStudio.zip") {
  throw 'Skin Studio external checksum mismatch'
}

$temp = Join-Path ([IO.Path]::GetTempPath()) ('drm-modular-verify-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
try {
  Add-Type -AssemblyName System.IO.Compression
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $archive = [IO.Compression.ZipFile]::OpenRead($skinPath)
  try {
    $entries = @($archive.Entries)
    $expectedEntries = @('app.css', 'app.js', 'index.html', 'README.md', 'serve.ps1', 'LICENSE.txt', 'BUILD-INFO.json', 'SHA256SUMS.txt') | Sort-Object
    $entryNames = @($entries | ForEach-Object { $_.FullName } | Sort-Object)
    if ($entryNames.Count -ne 8 -or ($entryNames -join "`n") -cne ($expectedEntries -join "`n")) {
      throw 'Skin Studio ZIP inventory mismatch'
    }
    foreach ($entry in $entries) {
      if ($entry.Length -le 0 -or $entry.FullName.Contains('/') -or $entry.FullName.Contains('\') -or $entry.FullName.Contains('..')) {
        throw "Unsafe Skin Studio ZIP entry: $($entry.FullName)"
      }
      [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $temp $entry.FullName), $false)
    }
  } finally {
    $archive.Dispose()
  }

  $internal = @{}
  $lines = @(Get-Content -LiteralPath (Join-Path $temp 'SHA256SUMS.txt'))
  if ($lines.Count -ne 7) { throw "Expected 7 Skin internal hashes, got $($lines.Count)" }
  foreach ($line in $lines) {
    if ($line -notmatch '^([0-9a-f]{64})  ([A-Za-z0-9_.-]+)$') { throw 'Invalid Skin internal checksum line' }
    $hash = $Matches[1]
    $name = $Matches[2]
    if ($internal.ContainsKey($name)) { throw "Duplicate Skin internal hash: $name" }
    $actualHash = (Get-FileHash -LiteralPath (Join-Path $temp $name) -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -cne $hash) { throw "Skin internal checksum mismatch: $name" }
    $internal[$name] = $hash
  }
  $expectedInternal = @($expectedEntries | Where-Object { $_ -ne 'SHA256SUMS.txt' } | Sort-Object)
  if ((@($internal.Keys | Sort-Object) -join "`n") -cne ($expectedInternal -join "`n")) {
    throw 'Skin internal manifest inventory mismatch'
  }
  $info = Get-Content -LiteralPath (Join-Path $temp 'BUILD-INFO.json') -Raw | ConvertFrom-Json
  if ($info.format -cne 'drmSkinStudio' -or [int]$info.version -ne 1 -or $info.sourceSha -cne $ExpectedSourceSha -or $info.appVersion -cne $ExpectedAppVersion -or @($info.files).Count -ne 6) {
    throw 'Skin Studio BUILD-INFO identity mismatch'
  }
  foreach ($record in @($info.files)) {
    $name = [string]$record.name
    if (!$internal.ContainsKey($name) -or $internal[$name] -cne ([string]$record.sha256).ToLowerInvariant()) {
      throw "Skin BUILD-INFO hash mismatch: $name"
    }
  }
} finally {
  Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}

if (!$SkipExecutable) {
  $process = Start-Process -FilePath $exePath -ArgumentList '--self-check' -WorkingDirectory $rootPath -Wait -PassThru
  if ($process.ExitCode -ne 0) { throw "Executable self-check failed: $($process.ExitCode)" }
  $process = Start-Process -FilePath $exePath -ArgumentList @('--verify-build-tag', $ExpectedTag) -WorkingDirectory $rootPath -Wait -PassThru
  if ($process.ExitCode -ne 0) { throw "Executable build tag mismatch: $ExpectedTag" }
}
Write-Host "MODULAR_CANDIDATE_VERIFY_PASS files=13 manifest=10 runtime=7 skin_internal=7 sourceSha=$ExpectedSourceSha tag=$ExpectedTag skipExecutable=$SkipExecutable"
