Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:BenchmarkSuiteSchema = 'drm.benchmark-lab.suite.v1'
$script:BenchmarkReportSchema = 'drm.benchmark-lab.report.v1'
$script:BenchmarkWireVersion = 2
$script:BenchmarkMaxFrame = 1024 * 1024

function Get-BenchmarkWireVersion {
  return $script:BenchmarkWireVersion
}

function Get-BenchmarkReportSchema {
  return $script:BenchmarkReportSchema
}

function Get-BenchmarkWebView2Version {
  $clientId = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  $paths = @(
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$clientId",
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$clientId",
    "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$clientId",
    "HKCU:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$clientId"
  )
  foreach ($path in $paths) {
    $property = Get-ItemProperty -LiteralPath $path -Name 'pv' -ErrorAction SilentlyContinue
    if ($null -ne $property -and -not [string]::IsNullOrWhiteSpace([string]$property.pv)) { return [string]$property.pv }
  }
  return 'NOT_CAPTURED'
}

function Test-BenchmarkProperty {
  param([object]$InputObject, [string]$Name)
  if ($null -eq $InputObject) { return $false }
  return [bool]($InputObject.PSObject.Properties[$Name])
}

function Get-BenchmarkSuiteBudget {
  param([Parameter(Mandatory = $true)][object]$Suite)
  $turns = 0
  $outputTokens = 0
  $turnsPerCache = [int]$Suite.warmupRepetitions + [int]$Suite.repetitions
  foreach ($tier in @($Suite.tiers)) {
    $tierTurns = 0
    if (@($Suite.cacheModes) -contains 'cold') { $tierTurns += $turnsPerCache }
    if (@($Suite.cacheModes) -contains 'warm') { $tierTurns += $turnsPerCache }
    $turns += $tierTurns
    $outputTokens += $tierTurns * [int]$tier.settings.outputTokens
  }
  return [pscustomobject]@{ turns = $turns; outputTokens = $outputTokens }
}

function Assert-BenchmarkSuite {
  param([Parameter(Mandatory = $true)][object]$Suite)
  if ((Test-BenchmarkProperty $Suite 'schema') -eq $false -or $Suite.schema -cne $script:BenchmarkSuiteSchema) { throw 'Unsupported benchmark suite schema' }
  if ((Test-BenchmarkProperty $Suite 'suiteVersion') -eq $false -or [int]$Suite.suiteVersion -ne 1) { throw 'Unsupported benchmark suite version' }
  if ($Suite.sourceSha -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid sourceSha' }
  if ($Suite.workerSha256 -cnotmatch '^[0-9a-f]{64}$') { throw 'Invalid workerSha256' }
  if (@($Suite.prompts).Count -lt 1 -or @($Suite.prompts).Count -gt 16) { throw 'Expected 1..16 fixed prompts' }
  foreach ($prompt in @($Suite.prompts)) {
    if ([string]::IsNullOrWhiteSpace([string]$prompt) -or [Text.Encoding]::UTF8.GetByteCount([string]$prompt) -gt 128 * 1024) { throw 'Invalid fixed prompt' }
  }
  if ([int]$Suite.seed -ne 0) { throw 'The resident worker fixes sampler seed to zero; suite seed must be zero' }
  if ($Suite.responseMode -notin @('model_default', 'fast')) { throw 'Invalid responseMode' }
  $sampling = $Suite.sampling
  if ($null -eq $sampling -or [double]$sampling.temperature -lt 0 -or [double]$sampling.temperature -gt 2 -or [int]$sampling.topK -lt 0 -or [int]$sampling.topK -gt 256 -or [double]$sampling.topP -lt 0 -or [double]$sampling.topP -gt 1 -or [double]$sampling.repeatPenalty -lt 0 -or [double]$sampling.repeatPenalty -gt 2) {
    throw 'Invalid sampling parameters'
  }
  if ([int]$Suite.repetitions -lt 1 -or [int]$Suite.repetitions -gt 20 -or [int]$Suite.warmupRepetitions -lt 0 -or [int]$Suite.warmupRepetitions -gt 5) { throw 'Invalid repetition counts' }
  $cacheModes = @($Suite.cacheModes | Sort-Object)
  if (($cacheModes -join ',') -notin @('cold', 'cold,warm', 'warm')) { throw 'Invalid cacheModes' }
  if (@($Suite.tiers).Count -lt 1 -or @($Suite.tiers).Count -gt 3) { throw 'Expected one to three small/medium/large tiers' }
  $tierNames = @($Suite.tiers | ForEach-Object { [string]$_.tier })
  if (@($tierNames | Where-Object { $_ -cnotin @('small', 'medium', 'large') }).Count -gt 0) { throw 'Tier names must be small/medium/large' }
  if (@($tierNames | Select-Object -Unique).Count -ne $tierNames.Count) { throw 'Tier names must be unique small/medium/large' }
  foreach ($tier in @($Suite.tiers)) {
    if ($tier.model.sha256 -cnotmatch '^[0-9a-f]{64}$' -or [long]$tier.model.bytes -le 0) { throw "Invalid model identity for $($tier.tier)" }
    if ([string]::IsNullOrWhiteSpace([string]$tier.model.path) -or -not [IO.Path]::IsPathRooted([string]$tier.model.path)) { throw "Model path must be absolute for $($tier.tier)" }
    $settings = $tier.settings
    if ($settings.backend -notin @('auto', 'cpu', 'vulkan') -or [int]$settings.context -lt 1024 -or [int]$settings.context -gt 32768 -or [int]$settings.outputTokens -lt 1 -or [int]$settings.outputTokens -ge [int]$settings.context -or [int]$settings.outputTokens -gt 16384 -or [int]$settings.threads -lt 1 -or [int]$settings.threads -gt 256 -or [int]$settings.gpuLayers -lt 1 -or [int]$settings.gpuLayers -gt 1024) {
      throw "Invalid worker settings for $($tier.tier)"
    }
  }
  $budget = Get-BenchmarkSuiteBudget -Suite $Suite
  if ($budget.turns -gt 64 -or $budget.outputTokens -gt 131072) { throw "Benchmark budget exceeds 64 turns or 131072 output tokens: $($budget.turns) turns, $($budget.outputTokens) tokens" }
  return $true
}

function Read-BenchmarkSuite {
  param([Parameter(Mandatory = $true)][string]$Path)
  $suite = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
  Assert-BenchmarkSuite -Suite $suite | Out-Null
  return $suite
}

function Get-BenchmarkFileIdentity {
  param([Parameter(Mandatory = $true)][string]$Path)
  $item = Get-Item -LiteralPath $Path -Force
  if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Not a regular non-reparse file: $Path" }
  return [pscustomobject]@{
    sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    bytes = [long]$item.Length
  }
}

function Test-BenchmarkModelIdentity {
  param([Parameter(Mandatory = $true)][object]$Tier)
  $actual = Get-BenchmarkFileIdentity -Path ([string]$Tier.model.path)
  if ($actual.sha256 -cne ([string]$Tier.model.sha256).ToLowerInvariant() -or $actual.bytes -ne [long]$Tier.model.bytes) { throw "Pinned GGUF identity mismatch for $($Tier.tier)" }
  return $actual
}

function Get-BenchmarkPercentile {
  param([double[]]$Values, [double]$Probability)
  if ($Probability -lt 0 -or $Probability -gt 1) { throw 'Invalid percentile probability' }
  if ($null -eq $Values -or $Values.Count -eq 0) { return $null }
  $ordered = @($Values | Sort-Object)
  $index = [int][Math]::Ceiling($Probability * $ordered.Count) - 1
  $index = [Math]::Max(0, [Math]::Min($ordered.Count - 1, $index))
  return [double]($ordered[$index])
}

function Get-BenchmarkStats {
  param([AllowEmptyCollection()][object[]]$Values, [Parameter(Mandatory = $true)][string]$Source, [Parameter(Mandatory = $true)][int]$ExpectedCount)
  if ($ExpectedCount -lt 1) { throw 'ExpectedCount must be positive' }
  $numbers = @()
  foreach ($value in $Values) {
    if ($null -eq $value -or [string]::IsNullOrWhiteSpace([string]$value)) { continue }
    $number = 0.0
    if (-not [double]::TryParse([string]$value, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$number) -or [double]::IsNaN($number) -or [double]::IsInfinity($number) -or $number -lt 0) {
      throw "Invalid metric value: $value"
    }
    $numbers += $number
  }
  $count = $numbers.Count
  $status = 'PARTIAL'
  if ($count -eq 0) { $status = 'UNKNOWN' }
  elseif ($count -eq $ExpectedCount) { $status = 'MEASURED' }
  $median = Get-BenchmarkPercentile -Values $numbers -Probability 0.5
  $p95 = Get-BenchmarkPercentile -Values $numbers -Probability 0.95
  $minimum = $null
  $maximum = $null
  if ($count -gt 0) {
    $minimum = ($numbers | Measure-Object -Minimum).Minimum
    $maximum = ($numbers | Measure-Object -Maximum).Maximum
  }
  return [pscustomobject]@{
    sampleCount = $count
    expectedCount = $ExpectedCount
    median = $median
    p50 = $median
    p95 = $p95
    min = $minimum
    max = $maximum
    source = $Source
    status = $status
  }
}

function ConvertTo-BenchmarkMetrics {
  param([AllowEmptyString()][string]$Report)
  $metrics = @{}
  foreach ($line in ([string]$Report -split "`r?`n")) {
    $parts = $line.Split([char[]]@('='), 2)
    if ($parts.Count -eq 2) { $metrics[$parts[0].Trim()] = $parts[1].Trim() }
  }
  return $metrics
}

function Get-BenchmarkMetricInt64 {
  param([hashtable]$Metrics, [string]$Name)
  if (-not $Metrics.ContainsKey($Name) -or [string]::IsNullOrWhiteSpace([string]($Metrics[$Name]))) { return $null }
  $value = 0L
  if (-not [long]::TryParse([string]($Metrics[$Name]), [Globalization.NumberStyles]::Integer, [Globalization.CultureInfo]::InvariantCulture, [ref]$value) -or $value -lt 0) { throw "Invalid integer metric $Name" }
  return $value
}

function Get-BenchmarkMetricDouble {
  param([hashtable]$Metrics, [string]$Name)
  if (-not $Metrics.ContainsKey($Name) -or [string]::IsNullOrWhiteSpace([string]($Metrics[$Name]))) { return $null }
  $value = 0.0
  if (-not [double]::TryParse([string]($Metrics[$Name]), [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$value) -or [double]::IsNaN($value) -or [double]::IsInfinity($value) -or $value -lt 0) { throw "Invalid numeric metric $Name" }
  return $value
}

function Get-BenchmarkVramUsage {
  param([hashtable]$Metrics)
  $total = Get-BenchmarkMetricInt64 -Metrics $Metrics -Name 'gpu_total_bytes'
  $free = Get-BenchmarkMetricInt64 -Metrics $Metrics -Name 'gpu_free_bytes'
  if ($null -eq $total -or $null -eq $free) { return $null }
  if ($total -le 0 -or $free -lt 0 -or $free -gt $total) { throw 'Invalid device VRAM sample' }
  return [pscustomobject]@{
    totalBytes = $total
    freeBytes = $free
    usedBytes = $total - $free
  }
}

function Send-BenchmarkFrame {
  param([Parameter(Mandatory = $true)][IO.Stream]$Stream, [Parameter(Mandatory = $true)][object]$Value, [Parameter(Mandatory = $true)][int]$TimeoutMs)
  $json = ConvertTo-Json -InputObject $Value -Compress -Depth 8
  $payload = [Text.Encoding]::UTF8.GetBytes($json)
  if ($payload.Length -eq 0 -or $payload.Length -gt $script:BenchmarkMaxFrame) { throw 'Benchmark frame length out of bounds' }
  $header = [BitConverter]::GetBytes([uint32]$payload.Length)
  $headerWrite = $Stream.WriteAsync($header, 0, $header.Length)
  if (-not $headerWrite.Wait($TimeoutMs)) { throw 'Benchmark frame header write timeout' }
  $payloadWrite = $Stream.WriteAsync($payload, 0, $payload.Length)
  if (-not $payloadWrite.Wait($TimeoutMs)) { throw 'Benchmark frame payload write timeout' }
  $flush = $Stream.FlushAsync()
  if (-not $flush.Wait($TimeoutMs)) { throw 'Benchmark frame flush timeout' }
}

function Read-BenchmarkExact {
  param([Parameter(Mandatory = $true)][IO.Stream]$Stream, [Parameter(Mandatory = $true)][int]$Count, [Parameter(Mandatory = $true)][int]$TimeoutMs, [switch]$AllowEof)
  $buffer = New-Object byte[] $Count
  $offset = 0
  while ($offset -lt $Count) {
    $task = $Stream.ReadAsync($buffer, $offset, $Count - $offset)
    if (-not $task.Wait($TimeoutMs)) { throw 'Benchmark frame read timeout' }
    $read = [int]$task.Result
    if ($read -le 0) {
      if ($AllowEof -and $offset -eq 0) { return $null }
      throw 'Truncated benchmark frame'
    }
    $offset += $read
  }
  return ,$buffer
}

function Read-BenchmarkFrame {
  param([Parameter(Mandatory = $true)][IO.Stream]$Stream, [Parameter(Mandatory = $true)][int]$TimeoutMs)
  $header = Read-BenchmarkExact -Stream $Stream -Count 4 -TimeoutMs $TimeoutMs -AllowEof
  if ($null -eq $header) { return $null }
  $length = [BitConverter]::ToUInt32([byte[]]$header, 0)
  if ($length -eq 0 -or $length -gt $script:BenchmarkMaxFrame) { throw 'Benchmark frame length out of bounds' }
  $payload = Read-BenchmarkExact -Stream $Stream -Count ([int]$length) -TimeoutMs $TimeoutMs
  $json = [Text.Encoding]::UTF8.GetString([byte[]]$payload)
  return ConvertFrom-Json -InputObject $json
}

function Write-BenchmarkRecord {
  param([Parameter(Mandatory = $true)][string]$Path, [Parameter(Mandatory = $true)][object]$Record)
  $json = ConvertTo-Json -InputObject $Record -Compress -Depth 10
  [IO.File]::AppendAllText($Path, $json + "`n", [Text.UTF8Encoding]::new($false))
}

function New-BenchmarkRunReport {
  param([Parameter(Mandatory = $true)][object[]]$Processes, [Parameter(Mandatory = $true)][string]$Cache, [Parameter(Mandatory = $true)][int]$ExpectedTurns, [Parameter(Mandatory = $true)][int]$ExpectedProcesses)
  if ($Cache -notin @('cold', 'warm') -or $ExpectedTurns -lt 1 -or $ExpectedProcesses -lt 1) { throw 'Invalid run report expectations' }
  if (@($Processes).Count -ne $ExpectedProcesses) { throw "Expected $ExpectedProcesses processes, got $(@($Processes).Count)" }
  $turnSources = [ordered]@{
    ttftMs = 'measured'
    prefillMs = 'measured'
    decodeMs = 'measured'
    decodeTokensPerSecond = 'measured'
    prefillTokensPerSecond = 'derived'
  }
  $processSources = [ordered]@{
    peakRamBytes = 'measured'
    steadyRamBytes = 'measured'
    deviceVramPeakUsedBytes = 'derived'
    deviceVramSteadyUsedBytes = 'derived'
    modelLoadMs = 'measured'
    loadWallMs = 'measured'
    unloadProcessMs = 'measured'
  }
  $metrics = [ordered]@{}
  foreach ($name in $turnSources.Keys) {
    $values = @($Processes | ForEach-Object { $_.turns } | ForEach-Object { $_ } | ForEach-Object { $_.PSObject.Properties[$name].Value })
    $metrics[$name] = Get-BenchmarkStats -Values $values -Source $turnSources[$name] -ExpectedCount $ExpectedTurns
  }
  foreach ($name in $processSources.Keys) {
    if ($name -in @('modelLoadMs', 'loadWallMs')) { $values = @($Processes | ForEach-Object { $_.load.PSObject.Properties[$name].Value }) }
    else { $values = @($Processes | ForEach-Object { $_.process.PSObject.Properties[$name].Value }) }
    $metrics[$name] = Get-BenchmarkStats -Values $values -Source $processSources[$name] -ExpectedCount $ExpectedProcesses
  }
  $status = 'MEASURED_COMPLETE'
  foreach ($metric in $metrics.Values) {
    if ($metric.status -ne 'MEASURED') { $status = 'MEASURED_PARTIAL'; break }
  }
  $placements = @()
  foreach ($process in $Processes) {
    $backend = [string]$process.load.backend
    $device = [string]$process.load.device
    $matched = $null
    foreach ($placement in $placements) {
      if ($placement.backend -ceq $backend -and $placement.device -ceq $device) { $matched = $placement; break }
    }
    if ($null -eq $matched) {
      $matched = [pscustomobject]@{ backend = $backend; device = $device; processSamples = 0 }
      $placements += $matched
    }
    $matched.processSamples = [int]$matched.processSamples + 1
  }
  return [pscustomobject]@{
    cache = $Cache
    turnSamplesExpected = $ExpectedTurns
    processSamplesExpected = $ExpectedProcesses
    status = $status
    placements = $placements
    metrics = [pscustomobject]$metrics
  }
}

function Add-BenchmarkMemorySamplerType {
  if ($null -ne ('BenchmarkLab.ProcessMemorySampler' -as [type])) { return }
  $source = @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Threading;

namespace BenchmarkLab
{
    public sealed class ProcessMemorySampler : IDisposable
    {
        private const int MaxSamples = 100000;
        private readonly int pid;
        private readonly object sync = new object();
        private readonly List<long> samples = new List<long>();
        private readonly List<long> osPeakSamples = new List<long>();
        private readonly Timer timer;
        private bool overflow;
        private int disposed;

        public ProcessMemorySampler(int pid)
        {
            this.pid = pid;
            Sample(null);
            timer = new Timer(Sample, null, 100, 100);
        }

        private void Sample(object state)
        {
            try
            {
                using (Process process = Process.GetProcessById(pid))
                {
                    long current = process.WorkingSet64;
                    long osPeak = process.PeakWorkingSet64;
                    lock (sync)
                    {
                        if (samples.Count >= MaxSamples)
                        {
                            overflow = true;
                            return;
                        }
                        samples.Add(current);
                        osPeakSamples.Add(osPeak);
                    }
                }
            }
            catch (Exception) { }
        }

        public string Report()
        {
            lock (sync)
            {
                if (overflow) throw new InvalidOperationException("RAM sample capacity exceeded");
                long peak = 0;
                for (int index = 0; index < samples.Count; index++)
                {
                    peak = Math.Max(peak, Math.Max(samples[index], osPeakSamples[index]));
                }
                long steady = 0;
                int start = Math.Max(0, samples.Count - 10);
                int count = samples.Count - start;
                if (count > 0)
                {
                    long[] ordered = samples.GetRange(start, count).OrderBy(value => value).ToArray();
                    int index = (int)Math.Ceiling(0.5 * ordered.Length) - 1;
                    steady = ordered[Math.Max(0, index)];
                }
                return string.Format(CultureInfo.InvariantCulture, "{0}|{1}|{2}", peak, steady, samples.Count);
            }
        }

        public string Csv()
        {
            lock (sync)
            {
                if (overflow) throw new InvalidOperationException("RAM sample capacity exceeded");
                StringBuilder csv = new StringBuilder();
                csv.AppendLine("sample_index,working_set_bytes,os_peak_working_set_bytes");
                for (int index = 0; index < samples.Count; index++)
                {
                    csv.Append(index.ToString(CultureInfo.InvariantCulture));
                    csv.Append(',');
                    csv.Append(samples[index].ToString(CultureInfo.InvariantCulture));
                    csv.Append(',');
                    csv.Append(osPeakSamples[index].ToString(CultureInfo.InvariantCulture));
                    csv.AppendLine();
                }
                return csv.ToString();
            }
        }

        public void Dispose()
        {
            if (Interlocked.Exchange(ref disposed, 1) != 0) return;
            using (ManualResetEvent stopped = new ManualResetEvent(false))
            {
                timer.Dispose(stopped);
                stopped.WaitOne();
            }
        }
    }
}
'@
  Add-Type -TypeDefinition $source -Language CSharp
}
