[CmdletBinding()]
param(
  [ValidateRange(1, 65535)]
  [int]$Port = 8080
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$allowed = @{
  '/' = 'index.html'
  '/index.html' = 'index.html'
  '/app.js' = 'app.js'
  '/app.css' = 'app.css'
}

function Send-Response {
  param(
    [IO.Stream]$Stream,
    [string]$Method,
    [int]$Status,
    [string]$Reason,
    [string]$ContentType,
    [byte[]]$Body
  )
  $headers = @(
    "HTTP/1.1 $Status $Reason"
    "Content-Type: $ContentType"
    "Content-Length: $($Body.Length)"
    "Cache-Control: no-store"
    "X-Content-Type-Options: nosniff"
    "Referrer-Policy: no-referrer"
    "Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"
    "Connection: close"
  ) -join "`r`n"
  $headerBytes = [Text.Encoding]::ASCII.GetBytes($headers + "`r`n`r`n")
  $Stream.Write($headerBytes, 0, $headerBytes.Length)
  if ($Method -eq 'GET' -and $Body.Length -gt 0) {
    $Stream.Write($Body, 0, $Body.Length)
  }
}

function Send-Error {
  param(
    [IO.Stream]$Stream,
    [string]$Method,
    [int]$Status,
    [string]$Reason
  )
  Send-Response -Stream $Stream -Method $Method -Status $Status -Reason $Reason -ContentType 'text/plain; charset=utf-8' -Body ([Text.Encoding]::ASCII.GetBytes($Reason))
}

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, $Port)
try {
  $listener.Start()
  Write-Host "drmSkin Studio: http://127.0.0.1:$Port/ (loopback only; Ctrl+C to stop)"
  while ($true) {
    $client = $listener.AcceptTcpClient()
    $reader = $null
    $stream = $null
    $method = 'GET'
    try {
      $client.ReceiveTimeout = 5000
      $client.SendTimeout = 5000
      $stream = $client.GetStream()
      $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::ASCII)
      $requestLine = $reader.ReadLine()
      if ($null -eq $requestLine -or $requestLine.Length -gt 2048) {
        Send-Error -Stream $stream -Method $method -Status 400 -Reason 'Bad Request'
        continue
      }
      $parts = $requestLine -split ' '
      if ($parts.Count -ne 3 -or $parts[2] -notmatch '^HTTP/1\.[01]$') {
        Send-Error -Stream $stream -Method $method -Status 400 -Reason 'Bad Request'
        continue
      }
      $method = $parts[0]
      if ($method -cnotin @('GET', 'HEAD')) {
        Send-Error -Stream $stream -Method $method -Status 405 -Reason 'Method Not Allowed'
        continue
      }
      $headersComplete = $false
      for ($index = 0; $index -lt 64; $index++) {
        $line = $reader.ReadLine()
        if ($null -eq $line) { break }
        if ($line.Length -eq 0) {
          $headersComplete = $true
          break
        }
      }
      if (-not $headersComplete) {
        Send-Error -Stream $stream -Method $method -Status 400 -Reason 'Bad Request'
        continue
      }
      $target = $parts[1]
      if (-not $target.StartsWith('/')) {
        Send-Error -Stream $stream -Method $method -Status 400 -Reason 'Bad Request'
        continue
      }
      $path = $target.Split([char]'?')[0]
      try {
        $path = [Uri]::UnescapeDataString($path)
      } catch {
        Send-Error -Stream $stream -Method $method -Status 400 -Reason 'Bad Request'
        continue
      }
      if (-not $allowed.ContainsKey($path)) {
        Send-Error -Stream $stream -Method $method -Status 404 -Reason 'Not Found'
        continue
      }
      $name = $allowed[$path]
      $file = Join-Path $root $name
      if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        Send-Error -Stream $stream -Method $method -Status 404 -Reason 'Not Found'
        continue
      }
      $contentType = switch ($name) {
        'index.html' { 'text/html; charset=utf-8' }
        'app.js' { 'text/javascript; charset=utf-8' }
        'app.css' { 'text/css; charset=utf-8' }
        default { 'application/octet-stream' }
      }
      $body = [IO.File]::ReadAllBytes($file)
      Send-Response -Stream $stream -Method $method -Status 200 -Reason 'OK' -ContentType $contentType -Body $body
    } catch {
      try {
        Send-Error -Stream $stream -Method $method -Status 500 -Reason 'Internal Server Error'
      } catch {
      }
    } finally {
      if ($null -ne $reader) {
        $reader.Dispose()
      } elseif ($null -ne $stream) {
        $stream.Dispose()
      }
      $client.Dispose()
    }
  }
} finally {
  $listener.Stop()
}
