[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'BenchmarkLab.psm1') -Force

function Assert-Equal {
  param($Expected, $Actual, [string]$Because)
  if ($Expected -ne $Actual) { throw "Assertion failed: $Because; expected=$Expected actual=$Actual" }
}

function Assert-Throws {
  param([scriptblock]$Action, [string]$Because)
  $rejected = $false
  try { & $Action } catch { $rejected = $true }
  if (-not $rejected) { throw "Expected rejection: $Because" }
}

function New-TestProcess {
  param([int]$Run, [double]$Ttft, [double]$Rate, [double]$Vram)
  $turn = [pscustomobject]@{
    ttftMs = $Ttft
    prefillMs = 50 + $Run
    decodeMs = 500 + $Run
    decodeTokensPerSecond = $Rate
    prefillTokensPerSecond = 20 + $Run
  }
  return [pscustomobject]@{
    load = [pscustomobject]@{ modelLoadMs = 100 + $Run; loadWallMs = 200 + $Run; backend = 'vulkan'; device = 'RX 7800 XT' }
    turns = @($turn)
    process = [pscustomobject]@{
      peakRamBytes = 1000 + $Run
      steadyRamBytes = 900 + $Run
      deviceVramPeakUsedBytes = $Vram
      deviceVramSteadyUsedBytes = $Vram - 1
      unloadProcessMs = 20 + $Run
    }
  }
}

$tokens = $null
$parseErrors = $null
foreach ($path in @((Join-Path $PSScriptRoot 'BenchmarkLab.psm1'), (Join-Path $PSScriptRoot 'Invoke-BenchmarkLab.ps1'), (Join-Path $PSScriptRoot 'Test-BenchmarkLab.ps1'))) {
  $bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $path).Path)
  if ($bytes.Length -lt 3 -or $bytes[0] -ne 0xEF -or $bytes[1] -ne 0xBB -or $bytes[2] -ne 0xBF) { throw "UTF-8 BOM is required for Windows PowerShell 5.1: $path" }
  [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path -LiteralPath $path).Path, [ref]$tokens, [ref]$parseErrors) | Out-Null
  if (@($parseErrors).Count -gt 0) { throw "PowerShell parse failed for $path`: $parseErrors" }
}

$webView2 = Get-BenchmarkWebView2Version
if ([string]::IsNullOrWhiteSpace($webView2)) { throw 'WebView2 environment query returned an empty value' }

$suite = Read-BenchmarkSuite -Path (Join-Path $PSScriptRoot 'suite.v1.example.json')
$tierCount = @($suite.tiers).Count
Assert-Equal 2 $tierCount 'two pinned GGUF tiers in the budgeted example'
Assert-Equal 6 @($suite.prompts).Count 'six fixed prompts'
Assert-Equal 6 ([int]$suite.repetitions) 'six repetitions cover every fixed prompt'
$budget = Get-BenchmarkSuiteBudget -Suite $suite
Assert-Equal 28 $budget.turns 'budgeted example turn count'
Assert-Equal 3584 $budget.outputTokens 'budgeted example output token count'
$suite.seed = 1
Assert-Throws { Assert-BenchmarkSuite -Suite $suite } 'nonzero seed must be rejected'
$suite.seed = 0
$suite.tiers[1].tier = 'small'
Assert-Throws { Assert-BenchmarkSuite -Suite $suite } 'duplicate tier must be rejected'
$suite.tiers[1].tier = 'medium'
$suite.repetitions = 20
$suite.warmupRepetitions = 5
Assert-Throws { Assert-BenchmarkSuite -Suite $suite } 'excessive turn budget must be rejected'
$suite.repetitions = 6
$suite.warmupRepetitions = 1

Assert-Equal 2 (Get-BenchmarkPercentile -Values @(1, 2, 3, 4) -Probability 0.5) 'nearest-rank p50'
Assert-Equal 4 (Get-BenchmarkPercentile -Values @(1, 2, 3, 4) -Probability 0.95) 'nearest-rank p95'
$stats = Get-BenchmarkStats -Values @(1, 2, 3, 4) -Source 'measured' -ExpectedCount 4
Assert-Equal 2 $stats.median 'median equals p50'
Assert-Equal 2 $stats.p50 'p50 value'
Assert-Equal 4 $stats.p95 'p95 value'
Assert-Equal 'MEASURED' $stats.status 'complete stats'
$partial = Get-BenchmarkStats -Values @(1, 2) -Source 'measured' -ExpectedCount 3
Assert-Equal 'PARTIAL' $partial.status 'partial stats'
$unknown = Get-BenchmarkStats -Values @() -Source 'measured' -ExpectedCount 1
Assert-Equal 'UNKNOWN' $unknown.status 'unknown stats'
Assert-Equal 0 $unknown.sampleCount 'unknown sample count'
Assert-Equal $null $unknown.median 'unknown median stays null'

$stream = [IO.MemoryStream]::new()
$request = [pscustomobject]@{
  type = 'generate'
  id = 1
  prompt = 'fixed prompt'
  history = @()
  response_mode = 'model_default'
  sampling = [pscustomobject]@{ temperature = 0.7; top_k = 0; top_p = 1.0; repeat_penalty = 1.0 }
}
Send-BenchmarkFrame -Stream $stream -Value $request -TimeoutMs 1000
$frameBytes = $stream.ToArray()
$stream.Position = 0
$decoded = Read-BenchmarkFrame -Stream $stream -TimeoutMs 1000
Assert-Equal 1 $decoded.id 'wire generation id'
Assert-Equal 'fixed prompt' $decoded.prompt 'wire prompt'
Assert-Equal 0 $decoded.sampling.top_k 'wire sampling'
$truncated = [IO.MemoryStream]::new($frameBytes[0..($frameBytes.Length - 2)])
Assert-Throws { Read-BenchmarkFrame -Stream $truncated -TimeoutMs 1000 } 'truncated frame must be rejected'
$stream.Dispose()
$truncated.Dispose()

$metrics = ConvertTo-BenchmarkMetrics -Report "stage=decoding`ngpu_total_bytes=1000`ngpu_free_bytes=250"
$usage = Get-BenchmarkVramUsage -Metrics $metrics
Assert-Equal 750 $usage.usedBytes 'derived device VRAM used'
$badMetrics = ConvertTo-BenchmarkMetrics -Report "gpu_total_bytes=1000`ngpu_free_bytes=1001"
Assert-Throws { Get-BenchmarkVramUsage -Metrics $badMetrics } 'free VRAM above total must be rejected'

$cold = @(New-TestProcess -Run 1 -Ttft 100 -Rate 10 -Vram 8000; New-TestProcess -Run 2 -Ttft 200 -Rate 20 -Vram 9000)
$coldReport = New-BenchmarkRunReport -Processes $cold -Cache 'cold' -ExpectedTurns 2 -ExpectedProcesses 2
Assert-Equal 'MEASURED_COMPLETE' $coldReport.status 'cold report complete'
Assert-Equal 100 $coldReport.metrics.ttftMs.median 'cold nearest-rank median'
Assert-Equal 200 $coldReport.metrics.ttftMs.p95 'cold p95'
Assert-Equal 2 $coldReport.metrics.peakRamBytes.sampleCount 'cold process samples'
Assert-Equal 'derived' $coldReport.metrics.deviceVramPeakUsedBytes.source 'VRAM remains derived'
Assert-Equal 1 @($coldReport.placements).Count 'cold placement inventory'
Assert-Equal 2 ($coldReport.placements[0].processSamples) 'cold placement process coverage'
$warmProcess = New-TestProcess -Run 1 -Ttft 100 -Rate 10 -Vram 8000
$secondTurn = [pscustomobject]@{ ttftMs = 200; prefillMs = 60; decodeMs = 600; decodeTokensPerSecond = 20; prefillTokensPerSecond = 30 }
$warmProcess.turns = @($warmProcess.turns[0], $secondTurn)
$warmReport = New-BenchmarkRunReport -Processes @($warmProcess) -Cache 'warm' -ExpectedTurns 2 -ExpectedProcesses 1
Assert-Equal 2 $warmReport.metrics.ttftMs.sampleCount 'warm turn samples'
Assert-Equal 1 $warmReport.metrics.peakRamBytes.sampleCount 'warm process samples'
Assert-Equal 1 @($warmReport.placements).Count 'warm placement inventory'
Assert-Equal 'RX 7800 XT' ($warmReport.placements[0].device) 'actual ready device is exported'
$warmProcess.turns[0].ttftMs = $null
$partialReport = New-BenchmarkRunReport -Processes @($warmProcess) -Cache 'warm' -ExpectedTurns 2 -ExpectedProcesses 1
Assert-Equal 'MEASURED_PARTIAL' $partialReport.status 'missing metric makes report partial'
Assert-Equal 1 $partialReport.metrics.ttftMs.sampleCount 'partial metric coverage'
Assert-Throws { New-BenchmarkRunReport -Processes @() -Cache 'cold' -ExpectedTurns 1 -ExpectedProcesses 1 } 'missing process must be rejected'

$root = Join-Path ([IO.Path]::GetTempPath()) ('drm-benchmark-self-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$sampler = $null
try {
  $modelPath = Join-Path $root 'model.gguf'
  [IO.File]::WriteAllBytes($modelPath, [byte[]](1, 2, 3, 4))
  $identity = Get-BenchmarkFileIdentity -Path $modelPath
  $tier = $suite.tiers[0]
  $tier.tier = 'small'
  $tier.model.path = $modelPath
  $tier.model.sha256 = $identity.sha256
  $tier.model.bytes = $identity.bytes
  $actual = Test-BenchmarkModelIdentity -Tier $tier
  Assert-Equal $identity.sha256 $actual.sha256 'pinned file identity'
  [IO.File]::WriteAllBytes($modelPath, [byte[]](4, 3, 2, 1))
  Assert-Throws { Test-BenchmarkModelIdentity -Tier $tier } 'tampered model must be rejected'

  Add-BenchmarkMemorySamplerType
  $sampler = [BenchmarkLab.ProcessMemorySampler]::new($PID)
  Start-Sleep -Milliseconds 350
  $sampler.Dispose()
  $memory = $sampler.Report()
  $csv = $sampler.Csv()
  $sampler.Dispose()
  $sampler = $null
  $parts = $memory.Split('|')
  Assert-Equal 3 $parts.Count 'memory report fields'
  if ([long]($parts[0]) -le 0 -or [long]($parts[1]) -le 0 -or [int]($parts[2]) -le 0) { throw 'Memory sampler returned no measured samples' }
  $csvLines = @($csv -split "`r?`n" | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
  Assert-Equal 'sample_index,working_set_bytes,os_peak_working_set_bytes' ($csvLines[0]) 'RAM CSV header'
  if ($csvLines.Count -lt 2) { throw 'RAM CSV contains no samples' }
  $firstSample = $csvLines[1].Split(',')
  Assert-Equal 3 $firstSample.Count 'RAM CSV sample fields'
  if ([long]($firstSample[1]) -le 0 -or [long]($firstSample[2]) -le 0) { throw 'RAM CSV sample is not measured' }
} finally {
  if ($null -ne $sampler) { $sampler.Dispose() }
  Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host 'BENCHMARK_LAB_SELF_TEST_PASS synthetic only; no inference, GGUF model or GPU benchmark executed'
