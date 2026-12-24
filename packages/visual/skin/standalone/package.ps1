[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$InputDirectory,
  [Parameter(Mandatory = $true)]
  [string]$OutputDirectory,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{40}$')]
  [string]$SourceSha,
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
  [string]$AppVersion
)

$ErrorActionPreference = 'Stop'
$source = $PSScriptRoot
$repo = (Resolve-Path (Join-Path $source '../../../..')).Path
$input = (Resolve-Path -LiteralPath $InputDirectory).Path
$output = [IO.Path]::GetFullPath($OutputDirectory)
$comparison = [StringComparison]::OrdinalIgnoreCase
$inputPrefix = $input.TrimEnd([char]'\') + [char]'\'
if ($output.Equals($input, $comparison) -or $output.StartsWith($inputPrefix, $comparison)) {
  throw 'Output directory must be outside the frontend input directory'
}

function Assert-PackageFile {
  param([string]$Path)
  $item = Get-Item -LiteralPath $Path -Force
  if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw "Not a regular package file: $Path"
  }
}

$required = @('app.css', 'app.js', 'index.html')
$items = @(Get-ChildItem -LiteralPath $input -Force)
if ($items.Count -ne $required.Count) {
  throw "Expected exactly three frontend files: $($required -join ', ')"
}
foreach ($item in $items) {
  if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $required -notcontains $item.Name) {
    throw "Unexpected frontend input: $($item.FullName)"
  }
}
foreach ($name in $required) {
  Assert-PackageFile (Join-Path $input $name)
}

New-Item -ItemType Directory -Force -Path $output | Out-Null
$output = (Resolve-Path -LiteralPath $output).Path
$zip = Join-Path $output 'drmSkinStudio.zip'
$checksum = Join-Path $output 'drmSkinStudio.zip.sha256'
if ((Test-Path -LiteralPath $zip) -or (Test-Path -LiteralPath $checksum)) {
  throw 'Skin Studio output already exists; refusing to reuse a stale artifact'
}

$stage = Join-Path ([IO.Path]::GetTempPath()) ('drm-skin-package-' + [guid]::NewGuid().ToString('N'))
$completed = $false
New-Item -ItemType Directory -Path $stage | Out-Null
try {
  foreach ($name in $required) {
    Copy-Item -LiteralPath (Join-Path $input $name) -Destination (Join-Path $stage $name)
  }
  Copy-Item -LiteralPath (Join-Path $source 'README.md') -Destination (Join-Path $stage 'README.md')
  Copy-Item -LiteralPath (Join-Path $source 'serve.ps1') -Destination (Join-Path $stage 'serve.ps1')
  Copy-Item -LiteralPath (Join-Path $repo 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt')
  foreach ($name in @('README.md', 'serve.ps1', 'LICENSE.txt')) {
    Assert-PackageFile (Join-Path $stage $name)
  }

  $payload = @('app.css', 'app.js', 'index.html', 'README.md', 'serve.ps1', 'LICENSE.txt') | Sort-Object
  $records = @($payload | ForEach-Object {
    [ordered]@{
      name = $_
      sha256 = (Get-FileHash -LiteralPath (Join-Path $stage $_) -Algorithm SHA256).Hash.ToLowerInvariant()
    }
  })
  $buildInfo = [ordered]@{
    format = 'drmSkinStudio'
    version = 1
    sourceSha = $SourceSha.ToLowerInvariant()
    appVersion = $AppVersion
    files = $records
  }
  $buildInfoPath = Join-Path $stage 'BUILD-INFO.json'
  [IO.File]::WriteAllText($buildInfoPath, ($buildInfo | ConvertTo-Json -Depth 4), [Text.UTF8Encoding]::new($false))

  $manifestNames = @($payload + 'BUILD-INFO.json') | Sort-Object
  $manifestLines = @($manifestNames | ForEach-Object {
    $hash = (Get-FileHash -LiteralPath (Join-Path $stage $_) -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $_"
  })
  [IO.File]::WriteAllLines((Join-Path $stage 'SHA256SUMS.txt'), [string[]]$manifestLines, [Text.ASCIIEncoding]::new())
  $entryNames = @($manifestNames + 'SHA256SUMS.txt') | Sort-Object

  Add-Type -AssemblyName System.IO.Compression
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
  try {
    foreach ($name in $entryNames) {
      $entry = $archive.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal)
      $entry.LastWriteTime = [DateTimeOffset]::new(1980, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
      $fileStream = [IO.File]::OpenRead((Join-Path $stage $name))
      $entryStream = $entry.Open()
      try {
        $fileStream.CopyTo($entryStream)
      } finally {
        $entryStream.Dispose()
        $fileStream.Dispose()
      }
    }
  } finally {
    $archive.Dispose()
  }

  $verification = [IO.Compression.ZipFile]::OpenRead($zip)
  try {
    $actualNames = @($verification.Entries | ForEach-Object { $_.FullName } | Sort-Object)
    if (($actualNames -join "`n") -cne ($entryNames -join "`n")) {
      throw 'Skin Studio ZIP inventory mismatch'
    }
    foreach ($entry in $verification.Entries) {
      if ($entry.Length -le 0) { throw "Empty ZIP entry: $($entry.FullName)" }
    }
  } finally {
    $verification.Dispose()
  }

  $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
  [IO.File]::WriteAllText($checksum, "$hash  drmSkinStudio.zip`n", [Text.ASCIIEncoding]::new())
  $completed = $true
  Write-Host "Skin Studio package: $zip"
  Write-Host "SHA256: $hash"
  Write-Host "Source: $($SourceSha.ToLowerInvariant()) AppVersion: $AppVersion"
} finally {
  Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
  if (-not $completed) {
    Remove-Item -LiteralPath $zip, $checksum -Force -ErrorAction SilentlyContinue
  }
}
