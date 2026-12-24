[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$packageScript = Join-Path $repo 'packages/visual/skin/standalone/package.ps1'
$serveSource = Join-Path $repo 'packages/visual/skin/standalone/serve.ps1'
$sourceSha = '0123456789abcdef0123456789abcdef01234567'
$root = Join-Path ([IO.Path]::GetTempPath()) ('drm-skin-package-test-' + [guid]::NewGuid().ToString('N'))
$process = $null

function Assert-Throws {
  param([scriptblock]$Action, [string]$Reason)
  $rejected = $false
  try { & $Action } catch { $rejected = $true }
  if (-not $rejected) { throw "Expected rejection: $Reason" }
}

function Get-RawHttpStatus {
  param([int]$Port, [string]$Method, [string]$Path)
  $client = [Net.Sockets.TcpClient]::new()
  try {
    $client.ReceiveTimeout = 5000
    $client.SendTimeout = 5000
    $client.Connect([Net.IPAddress]::Loopback, $Port)
    $stream = $client.GetStream()
    $writer = [IO.StreamWriter]::new($stream, [Text.Encoding]::ASCII)
    $writer.Write("$Method $Path HTTP/1.1`r`n")
    $writer.Write("Host: 127.0.0.1:$Port`r`n")
    $writer.Write("Connection: close`r`n`r`n")
    $writer.Flush()
    $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::ASCII)
    $statusLine = $reader.ReadLine()
    if ($statusLine -notmatch '^HTTP/1\.[01] ([0-9]{3})(?: |$)') {
      throw "Invalid HTTP status line: $statusLine"
    }
    return [int]$Matches[1]
  } finally {
    $client.Dispose()
  }
}

function Assert-HttpError {
  param([int]$Port, [string]$Path, [string]$Method, [int]$Expected)
  $actual = Get-RawHttpStatus -Port $Port -Path $Path -Method $Method
  if ($actual -ne $Expected) {
    throw "Unexpected HTTP $actual from $Method $Path; expected $Expected"
  }
}

New-Item -ItemType Directory -Path $root | Out-Null
try {
  $input = Join-Path $root 'input'
  New-Item -ItemType Directory -Path $input | Out-Null
  [IO.File]::WriteAllText((Join-Path $input 'index.html'), '<html><body>skin-fixture</body></html>')
  [IO.File]::WriteAllText((Join-Path $input 'app.js'), "console.log('skin-fixture');")
  [IO.File]::WriteAllText((Join-Path $input 'app.css'), 'body{color:red}')

  $out1 = Join-Path $root 'out1'
  $out2 = Join-Path $root 'out2'
  & $packageScript -InputDirectory $input -OutputDirectory $out1 -SourceSha $sourceSha -AppVersion '0.1.19'
  & $packageScript -InputDirectory $input -OutputDirectory $out2 -SourceSha $sourceSha -AppVersion '0.1.19'
  $zip1 = Join-Path $out1 'drmSkinStudio.zip'
  $zip2 = Join-Path $out2 'drmSkinStudio.zip'
  $hash1 = (Get-FileHash -LiteralPath $zip1 -Algorithm SHA256).Hash.ToLowerInvariant()
  $hash2 = (Get-FileHash -LiteralPath $zip2 -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($hash1 -cne $hash2) { throw 'Deterministic package hash mismatch' }
  $checksum1 = [IO.File]::ReadAllText((Join-Path $out1 'drmSkinStudio.zip.sha256'))
  $checksum2 = [IO.File]::ReadAllText((Join-Path $out2 'drmSkinStudio.zip.sha256'))
  if ($checksum1 -cne $checksum2 -or $checksum1.Trim() -cne "$hash1  drmSkinStudio.zip") {
    throw 'External checksum mismatch'
  }

  Add-Type -AssemblyName System.IO.Compression
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $extract = Join-Path $root 'extracted'
  New-Item -ItemType Directory -Path $extract | Out-Null
  $archive = [IO.Compression.ZipFile]::OpenRead($zip1)
  try {
    $entries = @($archive.Entries)
    $expected = @('app.css', 'app.js', 'index.html', 'README.md', 'serve.ps1', 'LICENSE.txt', 'BUILD-INFO.json', 'SHA256SUMS.txt') | Sort-Object
    $actual = @($entries | ForEach-Object { $_.FullName } | Sort-Object)
    if (($actual -join "`n") -cne ($expected -join "`n")) { throw 'ZIP inventory mismatch' }
    foreach ($entry in $entries) {
      if ($entry.FullName.Contains('/') -or $entry.FullName.Contains('\') -or $entry.FullName.Contains('..')) {
        throw "Unsafe ZIP entry: $($entry.FullName)"
      }
      [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $extract $entry.FullName), $false)
    }
  } finally {
    $archive.Dispose()
  }

  $manifestNames = @()
  foreach ($line in @(Get-Content -LiteralPath (Join-Path $extract 'SHA256SUMS.txt'))) {
    if ($line -notmatch '^([0-9a-f]{64})  ([A-Za-z0-9_.-]+)$') { throw 'Invalid internal checksum line' }
    $expectedHash = $Matches[1]
    $name = $Matches[2]
    $actualHash = (Get-FileHash -LiteralPath (Join-Path $extract $name) -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -cne $expectedHash) { throw "Internal checksum mismatch: $name" }
    $manifestNames += $name
  }
  $expectedManifest = @($expected | Where-Object { $_ -ne 'SHA256SUMS.txt' } | Sort-Object)
  if ((@($manifestNames | Sort-Object) -join "`n") -cne ($expectedManifest -join "`n")) {
    throw 'Internal manifest inventory mismatch'
  }
  $info = Get-Content -LiteralPath (Join-Path $extract 'BUILD-INFO.json') -Raw | ConvertFrom-Json
  if ($info.format -cne 'drmSkinStudio' -or $info.version -ne 1 -or $info.sourceSha -cne $sourceSha -or $info.appVersion -cne '0.1.19' -or @($info.files).Count -ne 6) {
    throw 'BUILD-INFO identity mismatch'
  }
  Write-Host 'PASS deterministic ZIP, inventory, BUILD-INFO and internal/external SHA-256'

  $badInput = Join-Path $root 'bad-input'
  New-Item -ItemType Directory -Path $badInput | Out-Null
  Copy-Item -LiteralPath (Join-Path $input 'index.html') -Destination $badInput
  Copy-Item -LiteralPath (Join-Path $input 'app.js') -Destination $badInput
  Assert-Throws {
    & $packageScript -InputDirectory $badInput -OutputDirectory (Join-Path $root 'bad-out') -SourceSha $sourceSha -AppVersion '0.1.19'
  } 'missing app.css'
  [IO.File]::WriteAllText((Join-Path $input 'unexpected.txt'), 'unexpected')
  Assert-Throws {
    & $packageScript -InputDirectory $input -OutputDirectory (Join-Path $root 'unexpected-out') -SourceSha $sourceSha -AppVersion '0.1.19'
  } 'unexpected frontend input'
  Remove-Item -LiteralPath (Join-Path $input 'unexpected.txt')
  Write-Host 'PASS missing and unexpected frontend input rejection'

  $serverText = [IO.File]::ReadAllText($serveSource)
  if ($serverText.Contains('[Net.IPAddress]::Any') -or $serverText.Contains('0.0.0.0') -or -not $serverText.Contains('[Net.IPAddress]::Loopback')) {
    throw 'Server must bind explicitly to loopback'
  }
  $probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
  $probe.Start()
  $port = $probe.LocalEndpoint.Port
  $probe.Stop()
  $serverPath = Join-Path $extract 'serve.ps1'
  $stdout = Join-Path $root 'server.stdout.txt'
  $stderr = Join-Path $root 'server.stderr.txt'
  $arguments = @('-NoLogo', '-NoProfile', '-File', ('"{0}"' -f $serverPath), '-Port', [string]$port)
  $powerShell = (Get-Process -Id $PID).Path
  $process = Start-Process -FilePath $powerShell -ArgumentList $arguments -WorkingDirectory $extract -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru -NoNewWindow
  $ready = $false
  for ($index = 0; $index -lt 60; $index++) {
    if ($process.HasExited) { break }
    try {
      $response = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$port/" -TimeoutSec 1
      $ready = $true
      break
    } catch {
      Start-Sleep -Milliseconds 100
    }
  }
  if (-not $ready) {
    $details = if (Test-Path $stderr) { Get-Content -LiteralPath $stderr -Raw } else { '' }
    throw "Loopback server did not start: $details"
  }
  if ($response.StatusCode -ne 200 -or $response.Content -notmatch 'skin-fixture') { throw 'Index response mismatch' }
  $js = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$port/app.js" -TimeoutSec 5
  $css = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$port/app.css" -TimeoutSec 5
  if ($js.Content -notmatch 'skin-fixture' -or $css.Content -notmatch 'color:red') { throw 'Frontend asset response mismatch' }
  $head = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$port/" -Method Head -TimeoutSec 5
  if ($head.StatusCode -ne 200) { throw 'HEAD request failed' }
  foreach ($path in @('/README.md', '/serve.ps1', '/../LICENSE.txt', '/%2e%2e/LICENSE.txt')) {
    Assert-HttpError -Port $port -Path $path -Method 'GET' -Expected 404
  }
  Assert-HttpError -Port $port -Path '/' -Method 'POST' -Expected 405
  Write-Host 'PASS loopback GET/HEAD, frontend allowlist, traversal denial and POST 405'
} finally {
  if ($null -ne $process -and -not $process.HasExited) {
    Stop-Process -Id $process.Id -Force
    $process.WaitForExit()
  }
  Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}
