<#
.SYNOPSIS
    drm-voice-listen.ps1 — интерактивная прослушка и диагностика образцов по этапам (Windows 10, PowerShell 5.1).

.DESCRIPTION
    Для каждого сэмпла строит варианты (этапы) и даёт кнопки:
      orig  — оригинальный WAV (как синтезировал TTS)
      r16     — ресемпл в 16 кГц (то, что реально ест STT)
      norm  — нормализация gain до peak 31000 (сжатие по уровню, исходная частота)
      r16norm — norm, ресемплённый в 16 кГц
      low8    — узкополосный 8 кГц (проверка живучести)
    Кнопки: [1..5] проиграть вариант, [p] проиграть все, [a] прогнать STT по всем
    вариантам (плюс whisper на "сыром" orig — диагностика mismatch частоты vs 16000),
    [n]/[b] next/back, [q] выход. После каждого шага пишется listen-report.json.
    Присылаете этот JSON — я решаю, какой этап виноват.

    Сэмплы: по умолчанию синтезирует 4 RU + 2 EN фразы встроенным SAPI-голосом в
    %USERPROFILE%\Downloads\drm-voice-listen\samples. Можно указать -SamplesDir с
    готовыми WAV (тогда reference берётся из manifest.json рядом, как у scale-test).
    STT-зависимости (drm-voice-probe.exe из релиза u07-voice-probe, tinyasr модель+VAD,
    whisper-cli + ggml-base.bin) скачиваются сами и сверяются по хэшам в
    %USERPROFILE%\Downloads\drm-voice-ru-50353f7f. Пишет только внутри Downloads.

    ВАЖНО: файл должен остаться UTF-8 С BOM (в нём русские литералы), иначе PS 5.1
    неверно прочитает кириллицу. Никакого PS7-синтаксиса (тернарник, ??, ?., &&, ||) —
    CI-линтер ps1-lint.test.mjs это проверяет.

.PARAMETER SamplesDir   Каталог с готовыми *.wav (иначе синтезируем сами).
.PARAMETER OutDir       Куда писать (по умолчанию %USERPROFILE%\Downloads\drm-voice-listen).
.PARAMETER Threads      Потоки CPU для STT (по умолчанию 4).
.PARAMETER RuCount      Сколько RU фраз синтезировать (по умолчанию 4).
.PARAMETER EnCount      Сколько EN фраз синтезировать (по умолчанию 2).
.PARAMETER SkipDownload Не скачивать зависимости заново.
.PARAMETER NoPlay       Не проигрывать аудио (только STT/метрики).
.PARAMETER AutoAll      Без меню: сразу STT по всем вариантам всех сэмплов и выход.
#>
[CmdletBinding()]
param(
    [string]$SamplesDir = '',
    [string]$OutDir = '',
    [int]$Threads = 4,
    [int]$RuCount = 4,
    [int]$EnCount = 2,
    [switch]$SkipDownload,
    [switch]$NoPlay,
    [switch]$AutoAll,
    [string]$TtsEngine = 'auto'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

if (-not $OutDir) { $OutDir = Join-Path $env:USERPROFILE 'Downloads\drm-voice-listen' }
$VoiceRoot = Join-Path $env:USERPROFILE 'Downloads\drm-voice-ru-50353f7f'
$ToolsDir  = Join-Path $OutDir '_tools'
if (-not $SamplesDir) { $SamplesDir = Join-Path $OutDir 'samples' }
$null = New-Item -ItemType Directory -Force -Path $VoiceRoot, $OutDir, $ToolsDir, $SamplesDir
$VoiceRoot = (Resolve-Path -LiteralPath $VoiceRoot).Path
$OutDir    = (Resolve-Path -LiteralPath $OutDir).Path
$ToolsDir  = (Resolve-Path -LiteralPath $ToolsDir).Path
$SamplesDir = (Resolve-Path -LiteralPath $SamplesDir).Path
$LogFile = Join-Path $OutDir 'listen.log'
$ReportPath = Join-Path $OutDir 'listen-report.json'

function Write-Log([string]$m) {
    $line = (Get-Date -Format 'HH:mm:ss.fff') + ' ' + $m
    try { [IO.File]::AppendAllText($LogFile, $line + [Environment]::NewLine, $Utf8NoBom) } catch {}
    Write-Host $line
}
trap {
    $fatal = ('FATAL line=' + $_.InvocationInfo.ScriptLineNumber + ' :: ' + $_.Exception.GetType().FullName + ': ' + $_.Exception.Message + "`nLINE: " + $_.InvocationInfo.Line.Trim())
    try { [IO.File]::AppendAllText($LogFile, (Get-Date -Format 'HH:mm:ss.fff') + ' ' + $fatal + [Environment]::NewLine, $Utf8NoBom) } catch {}
    Write-Host $fatal
    exit 1
}
$acp = [System.Text.Encoding]::Default.CodePage
Write-Log ('start ps=' + $PSVersionTable.PSVersion.ToString() + ' ansiCP=' + $acp + ' threads=' + $Threads + ' noPlay=' + $NoPlay.IsPresent + ' autoAll=' + $AutoAll.IsPresent)

# ---------- pinned зависимости (те же, что у scale-test v3; node/benchmark не нужны) ----------
$Pin = @{
    ProbeUrl      = 'https://github.com/dreamkinRU/drmLLMstudio/releases/download/u07-voice-probe/drm-voice-probe.exe'
    ProbeShaUrl   = 'https://github.com/dreamkinRU/drmLLMstudio/releases/download/u07-voice-probe/drm-voice-probe.exe.sha256'
    TinyGzUrl     = 'https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/en-ru-uk.tzf.gz'
    TinyGzBlobSha1= 'b3c9fc7d8f0270eaeae847dfb85d43e81450308f'
    VadGzUrl      = 'https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/silero_vad.onnx.gz'
    VadGzBlobSha1 = 'a7c248644718ed29544de783889463a292995045'
    WhisperZipUrl = 'https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip'
    WhisperModelUrl = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/0b364b566045a405be7225ee1e415a073e04da77/ggml-base.bin'
    WhisperModelSha256 = '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe'
}

function Invoke-Download([string]$Url, [string]$Out) {
    Write-Log ('download ' + $Url)
    $wc = New-Object System.Net.WebClient
    try { $wc.DownloadFile($Url, $Out) } finally { $wc.Dispose() }
    if (-not (Test-Path -LiteralPath $Out)) { throw "download failed: $Url" }
}
function Get-Sha256([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Get-GitBlobSha1([byte[]]$b) {
    $sha1 = [Security.Cryptography.SHA1]::Create()
    try {
        $hdr = [Text.Encoding]::ASCII.GetBytes(('blob ' + $b.Length + [char]0))
        $all = New-Object byte[] ($hdr.Length + $b.Length)
        [Array]::Copy($hdr, $all, $hdr.Length)
        [Array]::Copy($b, 0, $all, $hdr.Length, $b.Length)
        ([BitConverter]::ToString($sha1.ComputeHash($all))).Replace('-', '').ToLowerInvariant()
    } finally { $sha1.Dispose() }
}
function Expand-Gz([string]$In, [string]$Out) {
    $fs = [IO.File]::OpenRead($In)
    try {
        $gz = [IO.Compression.GZipStream]::new($fs, [IO.Compression.CompressionMode]::Decompress)
        try {
            $os = [IO.File]::Create($Out)
            try { $gz.CopyTo($os) } finally { $os.Dispose() }
        } finally { $gz.Dispose() }
    } finally { $fs.Dispose() }
}
function Ensure-File([string]$Path, [string]$Url, [string]$Sha256, [string]$BlobSha1) {
    if (Test-Path -LiteralPath $Path) {
        $ok = $true
        if ($Sha256) { $ok = (Get-Sha256 $Path) -eq $Sha256 }
        elseif ($BlobSha1) { $ok = (Get-GitBlobSha1 ([IO.File]::ReadAllBytes($Path))) -eq $BlobSha1 }
        if ($ok) { Write-Log ('have ok: ' + $Path); return }
        Write-Log ('pin mismatch, re-download: ' + $Path)
        Remove-Item -LiteralPath $Path -Force
    }
    if ($SkipDownload) { throw "нет проверенного файла и скачивание выключено: $Path" }
    Invoke-Download $Url $Path
    if ($Sha256 -and (Get-Sha256 $Path) -ne $Sha256) { throw "SHA256 mismatch для $Path (ожидался $Sha256)" }
    if ($BlobSha1 -and (Get-GitBlobSha1 ([IO.File]::ReadAllBytes($Path))) -ne $BlobSha1) { throw "git blob SHA-1 mismatch для $Path (ожидался $BlobSha1)" }
    Write-Log ('downloaded+verified: ' + $Path)
}

# ---------- bootstrap STT-зависимостей ----------
$ProbeExe = Join-Path $VoiceRoot 'drm-voice-probe.exe'
if (-not $SkipDownload -or -not (Test-Path -LiteralPath $ProbeExe)) {
    Ensure-File $ProbeExe $Pin.ProbeUrl $null $null
    $shaPath = Join-Path $ToolsDir 'drm-voice-probe.exe.sha256'
    Invoke-Download $Pin.ProbeShaUrl $shaPath
    $expected = ((Get-Content -LiteralPath $shaPath -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
    if ((Get-Sha256 $ProbeExe) -ne $expected) { throw "SHA256 mismatch для drm-voice-probe.exe (ожидался $expected)" }
} else { Write-Log ('have ok: ' + $ProbeExe) }

$TinyModel = Join-Path $VoiceRoot 'en-ru-uk.tzf'
$Vad       = Join-Path $VoiceRoot 'silero_vad.onnx'
if (-not (Test-Path -LiteralPath $TinyModel)) {
    if ($SkipDownload) { throw 'нет модели tinyasr и скачивание выключено' }
    $gz = Join-Path $ToolsDir 'en-ru-uk.tzf.gz'
    Ensure-File $gz $Pin.TinyGzUrl $null $Pin.TinyGzBlobSha1
    Expand-Gz $gz $TinyModel
} else { Write-Log ('have ok: ' + $TinyModel) }
if (-not (Test-Path -LiteralPath $Vad)) {
    if ($SkipDownload) { throw 'нет VAD и скачивание выключено' }
    $gz = Join-Path $ToolsDir 'silero_vad.onnx.gz'
    Ensure-File $gz $Pin.VadGzUrl $null $Pin.VadGzBlobSha1
    Expand-Gz $gz $Vad
} else { Write-Log ('have ok: ' + $Vad) }

$WhisperExe = $null
foreach ($c in (Get-ChildItem -LiteralPath $VoiceRoot -Recurse -Filter 'whisper-cli.exe' -ErrorAction SilentlyContinue)) {
    if ($c.FullName -match '\\Release\\whisper-cli\.exe$') { $WhisperExe = $c.FullName; break }
    if (-not $WhisperExe) { $WhisperExe = $c.FullName }
}
if (-not $WhisperExe) {
    if ($SkipDownload) { throw 'нет whisper-cli.exe и скачивание выключено' }
    $zip = Join-Path $ToolsDir 'whisper-bin-x64.zip'
    Ensure-File $zip $Pin.WhisperZipUrl $null $null
    $dest = Join-Path $VoiceRoot 'whisper-bin'
    if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Recurse -Force }
    Expand-Archive -LiteralPath $zip -DestinationPath $dest -Force
    foreach ($c in (Get-ChildItem -LiteralPath $dest -Recurse -Filter 'whisper-cli.exe')) {
        if ($c.FullName -match '\\Release\\whisper-cli\.exe$') { $WhisperExe = $c.FullName; break }
        if (-not $WhisperExe) { $WhisperExe = $c.FullName }
    }
    if (-not $WhisperExe) { throw 'whisper-cli.exe не найден в zip' }
} else { Write-Log ('have ok: ' + $WhisperExe) }
$WhisperModel = Join-Path $VoiceRoot 'ggml-base.bin'
Ensure-File $WhisperModel $Pin.WhisperModelUrl $Pin.WhisperModelSha256 $null
Write-Log ('bootstrap done: probe=' + $ProbeExe + ' whisperExe=' + $WhisperExe)

# ---------- WAV-хелперы ----------
function Read-WavRaw([string]$Path) {
    $b = [IO.File]::ReadAllBytes($Path)
    if ($b.Length -lt 44 -or [Text.Encoding]::ASCII.GetString($b,0,4) -ne 'RIFF') { throw "Не RIFF: $Path" }
    $fmt = -1; $data = -1; $dataLen = 0
    $p = 12
    while ($p + 8 -le $b.Length) {
        $tag = [Text.Encoding]::ASCII.GetString($b,$p,4)
        $sz = [BitConverter]::ToInt32($b,$p+4)
        if ($sz -lt 0) { throw "Отрицательный размер chunk ${tag}: $Path" }
        if ($tag -eq 'fmt ') { $fmt = $p + 8 }
        elseif ($tag -eq 'data') { $data = $p + 8; $dataLen = $sz; break }
        $p += 8 + $sz + ($sz % 2)
    }
    if ($fmt -lt 0 -or $data -lt 0) { throw "Нет fmt/data: $Path" }
    if ($fmt + 16 -gt $b.Length) { throw "Обрезан fmt chunk: $Path" }
    $o = [ordered]@{
        Bytes = $b; DataOff = $data; DataSize = $dataLen
        Fmt = [ordered]@{
            audioFormat = [BitConverter]::ToInt16($b,$fmt)
            channels = [BitConverter]::ToInt16($b,$fmt+2)
            sampleRate = [BitConverter]::ToInt32($b,$fmt+4)
            bitsPerSample = [BitConverter]::ToInt16($b,$fmt+14)
        }
    }
    if ($data + $dataLen -gt $b.Length) { $o.DataSize = $b.Length - $data }
    return $o
}
function Get-AudioMetrics([string]$Path) {
    $w = Read-WavRaw $Path
    $f = $w.Fmt
    if ($f.audioFormat -ne 1 -or $f.bitsPerSample -ne 16) { throw "Ожидается PCM16: $Path" }
    $n = [int]($w.DataSize / 2)
    $peak = 0; $sumSq = 0.0; $nz = 0
    for ($i = 0; $i -lt $n; $i++) {
        $s = [BitConverter]::ToInt16($w.Bytes, $w.DataOff + $i*2)
        $a = [math]::Abs([int]$s)
        if ($a -gt $peak) { $peak = $a }
        if ($a -gt 0) { $nz++ }
        $sumSq += [double]$s * [double]$s
    }
    $rms = 0.0
    if ($n -gt 0) { $rms = [math]::Sqrt($sumSq / $n) }
    return [ordered]@{
        sampleRate = $f.sampleRate; channels = $f.channels; bits = $f.bitsPerSample
        samples = $n; seconds = [math]::Round($n / [double]$f.sampleRate, 4)
        peak = $peak; rms = [math]::Round($rms, 4); nonzero = $nz
    }
}
# ресемпл моно PCM16 в целевую частоту (линейная интерполяция)
function Convert-WavToRate([string]$In, [string]$Out, [int]$TargetRate) {
    $w = Read-WavRaw $In
    $f = $w.Fmt
    if ($f.audioFormat -ne 1 -or $f.bitsPerSample -ne 16 -or $f.channels -ne 1) { throw "Ожидается моно PCM16: $In" }
    $sr = $f.sampleRate
    if ($sr -le 0) { throw "Некорректный sr=$sr : $In" }
    $nIn = [int]($w.DataSize / 2)
    if ($nIn -lt 2) { throw "Слишком короткое аудио: $In" }
    $ratio = $TargetRate / [double]$sr
    $nOut = [int]($nIn * $ratio)
    if ($nOut -lt 1) { $nOut = 1 }
    $outBytes = New-Object byte[] (44 + $nOut * 2)
    $ascii = [Text.Encoding]::ASCII
    $ascii.GetBytes('RIFF').CopyTo($outBytes,0)
    [BitConverter]::GetBytes(36 + $nOut*2).CopyTo($outBytes,4)
    $ascii.GetBytes('WAVE').CopyTo($outBytes,8)
    $ascii.GetBytes('fmt ').CopyTo($outBytes,12)
    [BitConverter]::GetBytes(16).CopyTo($outBytes,16)
    [BitConverter]::GetBytes([int16]1).CopyTo($outBytes,20)
    [BitConverter]::GetBytes([int16]1).CopyTo($outBytes,22)
    [BitConverter]::GetBytes($TargetRate).CopyTo($outBytes,24)
    [BitConverter]::GetBytes($TargetRate*2).CopyTo($outBytes,28)
    [BitConverter]::GetBytes([int16]2).CopyTo($outBytes,32)
    [BitConverter]::GetBytes([int16]16).CopyTo($outBytes,34)
    $ascii.GetBytes('data').CopyTo($outBytes,36)
    [BitConverter]::GetBytes($nOut*2).CopyTo($outBytes,40)
    for ($i = 0; $i -lt $nOut; $i++) {
        $pos = $i / $ratio
        $i0 = [int][Math]::Floor($pos)
        if ($i0 -ge $nIn - 1) { $i0 = $nIn - 2 }
        $frac = $pos - $i0
        $s0 = [BitConverter]::ToInt16($w.Bytes, $w.DataOff + $i0*2)
        $s1 = [BitConverter]::ToInt16($w.Bytes, $w.DataOff + ($i0+1)*2)
        $v = [int16][Math]::Round($s0 * (1.0 - $frac) + $s1 * $frac)
        [BitConverter]::GetBytes($v).CopyTo($outBytes, 44 + $i*2)
    }
    [IO.File]::WriteAllBytes($Out, $outBytes)
}
# gain-нормализация до peak (с cap), возвращает применённый gain
function New-GainWav([string]$Src, [string]$Dst, [int]$TargetPeak, [double]$MaxGain) {
    $w = Read-WavRaw $Src
    $f = $w.Fmt
    if ($f.audioFormat -ne 1 -or $f.bitsPerSample -ne 16) { throw "Ожидается PCM16: $Src" }
    $n = [int]($w.DataSize / 2)
    $peak = 0
    for ($i = 0; $i -lt $n; $i++) {
        $a = [math]::Abs([int][BitConverter]::ToInt16($w.Bytes, $w.DataOff + $i*2))
        if ($a -gt $peak) { $peak = $a }
    }
    if ($peak -le 0) { return 0.0 }
    $gain = $TargetPeak / [double]$peak
    if ($gain -gt $MaxGain) { $gain = $MaxGain }
    if ($gain -lt 1.0) { $gain = 1.0 }
    $out = New-Object byte[] $w.Bytes.Length
    [Array]::Copy($w.Bytes, $out, $w.Bytes.Length)
    for ($i = 0; $i -lt $n; $i++) {
        $s = [BitConverter]::ToInt16($w.Bytes, $w.DataOff + $i*2)
        $v = [int][Math]::Round($s * $gain)
        if ($v -gt 32767) { $v = 32767 }
        if ($v -lt -32768) { $v = -32768 }
        [BitConverter]::GetBytes([int16]$v).CopyTo($out, $w.DataOff + $i*2)
    }
    [IO.File]::WriteAllBytes($Dst, $out)
    return $gain
}

# ---------- TTS-движок: SAPI (встроенный) с fallback на piper/sherpa-onnx из VoiceRoot ----------
# (на машине может не быть SAPI-голоса Language=419 — тогда piper; см. playback-диагностику)
$sapi = $null
function Get-SapiVoice([string]$lang) {
    if (-not $script:sapi) { $script:sapi = New-Object -ComObject SAPI.SpVoice }
    $lcid = '409'
    if ($lang -eq 'ru') { $lcid = '419' }
    $v = $sapi.GetVoices(('Language=' + $lcid))
    if ($v.Count -gt 0) { return $v.Item(0) }
    return $null
}
function Find-TtsExe {
    $found = @()
    try { $found = Get-ChildItem -LiteralPath $VoiceRoot -Recurse -Depth 6 -Filter 'sherpa-onnx-offline-tts.exe' -File -ErrorAction SilentlyContinue } catch {}
    if ($found.Count -eq 0) { return $null }
    return ($found | Sort-Object { $_.FullName.Length } | Select-Object -First 1).FullName
}
function New-PiperModelEntry([string]$Dir) {
    $dir = (Resolve-Path -LiteralPath $Dir).Path
    $tokens = Join-Path $dir 'tokens.txt'
    if (-not (Test-Path -LiteralPath $tokens -PathType Leaf)) { return $null }
    $onnx = $null
    foreach ($name in @('model.onnx', 'model.int8.onnx')) {
        $c = Join-Path $dir $name
        if (Test-Path -LiteralPath $c -PathType Leaf) { $onnx = $c; break }
    }
    if (-not $onnx) {
        $c = Get-ChildItem -LiteralPath $dir -Filter '*.onnx' -File -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($c) { $onnx = $c.FullName }
    }
    if (-not $onnx) { return $null }
    $dataDir = Join-Path $dir 'espeak-ng-data'
    if (-not (Test-Path -LiteralPath $dataDir -PathType Container)) { $dataDir = $null }
    if (-not $dataDir) { return $null }
    $lang = 'auto'
    $dn = (Split-Path -Leaf $dir).ToLowerInvariant()
    if ($dn -match 'ru|irina|dmitri|denis|ruslan') { $lang = 'ru' }
    elseif ($dn -match 'en|amy|lessac|ryan|english') { $lang = 'en' }
    return [ordered]@{ Name = (Split-Path -Leaf $dir); Lang = $lang; Dir = $dir; ModelFile = $onnx; TokensFile = $tokens; DataDir = $dataDir }
}
function Find-PiperModels {
    $tokens = @()
    try { $tokens = Get-ChildItem -LiteralPath $VoiceRoot -Recurse -Depth 6 -Filter 'tokens.txt' -File -ErrorAction SilentlyContinue } catch {}
    $models = @(); $seen = @{}
    foreach ($t in $tokens) {
        $dir = $t.DirectoryName
        if ($seen.ContainsKey($dir)) { continue }
        $seen[$dir] = $true
        $m = New-PiperModelEntry $dir
        if ($m) { $models += $m }
    }
    return $models
}
function ConvertTo-AcpArg([string]$Text) {
    # argv-doubleenc: UTF-8 байты фразы как строка ACP; CRT дочернего процесса вернёт ровно те же байты (валидный UTF-8 для sherpa-onnx)
    $enc = [Text.Encoding]::GetEncoding($acp)
    return $enc.GetString([Text.Encoding]::UTF8.GetBytes($Text))
}
function Quote-Arg([string]$S) { return '"' + ($S -replace '"', '""') + '"' }
function Invoke-Native([string]$FileName, [string]$Arguments, [int]$TimeoutSeconds, [string]$WorkDir) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FileName
    $psi.Arguments = $Arguments
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    if ($WorkDir) { $psi.WorkingDirectory = $WorkDir }
    $p = New-Object System.Diagnostics.Process
    $p.StartInfo = $psi
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $null = $p.Start()
    $timedOut = $false
    $finished = $p.WaitForExit([int]($TimeoutSeconds * 1000))
    if (-not $finished) {
        $timedOut = $true
        try { $p.Kill() } catch {}
        try { $null = $p.WaitForExit(5000) } catch {}
    }
    $stdout = ''
    $stderr = ''
    try { $stdout = $p.StandardOutput.ReadToEnd() } catch {}
    try { $stderr = $p.StandardError.ReadToEnd() } catch {}
    $sw.Stop()
    $exitCode = $null
    if (-not $timedOut) { try { $exitCode = $p.ExitCode } catch {} }
    try { $p.Dispose() } catch {}
    return [ordered]@{ exitCode = $exitCode; timedOut = $timedOut; wallMs = [int]$sw.ElapsedMilliseconds; stdout = $stdout; stderr = $stderr }
}
$TtsExe = $null
$piperModels = @()
if ($TtsEngine -ne 'sapi') {
    $TtsExe = Find-TtsExe
    if ($TtsExe) {
        $piperModels = @(Find-PiperModels)
        Write-Log ('piper: exe=' + $TtsExe + ' models=' + $piperModels.Count + ' [' + (($piperModels | ForEach-Object { $_.Name + ':' + $_.Lang }) -join ', ') + ']')
    } else { Write-Log 'piper: sherpa-onnx-offline-tts.exe не найден в VoiceRoot — будет только SAPI' }
} else { Write-Log 'TtsEngine=sapi: piper не ищем' }
function Invoke-PiperWav($Model, [string]$Text, [string]$OutWav) {
    if (Test-Path -LiteralPath $OutWav) { Remove-Item -LiteralPath $OutWav -Force }
    $a = @(
        ('--vits-model=' + $Model.ModelFile),
        ('--vits-tokens=' + $Model.TokensFile),
        ('--vits-data-dir=' + $Model.DataDir),
        '--provider=cpu',
        '--num-threads=2',
        ('--output-filename=' + $OutWav),
        (ConvertTo-AcpArg $Text)
    )
    $argStr = (@($a | ForEach-Object { Quote-Arg $_ })) -join ' '
    $r = Invoke-Native $TtsExe $argStr 180 $Model.Dir
    if ($r.timedOut) { throw "piper timeout: $OutWav" }
    if ($r.exitCode -ne 0) {
        $tail = ($r.stderr -replace "`r?`n", ' ').Trim()
        if ($tail.Length -gt 300) { $tail = $tail.Substring(0, 300) }
        throw ('piper exit=' + $r.exitCode + ' :: ' + $tail)
    }
    if (-not (Test-Path -LiteralPath $OutWav)) { throw "piper не создал WAV: $OutWav" }
    $sz = (Get-Item -LiteralPath $OutWav).Length
    if ($sz -le 44) { throw "piper WAV пустой ($sz байт): $OutWav" }
}
function Invoke-SapiWav([string]$Text, [string]$OutWav, $Voice) {
    if (Test-Path -LiteralPath $OutWav) { Remove-Item -LiteralPath $OutWav -Force }
    $script:sapi.Voice = $Voice
    $stream = New-Object -ComObject SAPI.SpFileStream
    $stream.Open($OutWav, 3, $false)
    $script:sapi.AudioOutputStream = $stream
    $null = $script:sapi.Speak($Text, 0)
    $script:sapi.AudioOutputStream = $null
    $stream.Close()
    [Runtime.Interopservices.Marshal]::ReleaseComObject($stream) | Out-Null
    if (-not (Test-Path -LiteralPath $OutWav)) { throw "SAPI не создал WAV: $OutWav" }
}
function Resolve-Synth([string]$Lang) {
    if ($TtsEngine -ne 'sapi' -and $piperModels.Count -gt 0) {
        $m = @($piperModels | Where-Object { $_.Lang -eq $Lang }) | Select-Object -First 1
        if (-not $m) { $m = $piperModels | Select-Object -First 1 }
        if ($m) { return [ordered]@{ engine = 'piper'; model = $m } }
    }
    $v = Get-SapiVoice $Lang
    if ($v) { return [ordered]@{ engine = 'sapi'; voice = $v } }
    return $null
}
function Invoke-SampleWav([string]$Lang, [string]$Text, [string]$OutWav) {
    $s = Resolve-Synth $Lang
    if (-not $s) {
        $lcid = '409'
        if ($Lang -eq 'ru') { $lcid = '419' }
        throw ('нет TTS для языка ' + $Lang + ': ни SAPI-голоса (Language=' + $lcid + '), ни piper-модели в ' + $VoiceRoot)
    }
    if ($s.engine -eq 'piper') { Invoke-PiperWav $s.model $Text $OutWav; return ('piper:' + $s.model.Name) }
    Invoke-SapiWav $Text $OutWav $s.voice
    return ('sapi:' + $s.voice.GetDescription())
}
$ruPhrases = @(
    'Привет, студия, проверяю распознавание речи на русском языке.',
    'Сейчас двадцать один час сорок пять минут.',
    'Открой настройки звука и выбери микрофон по умолчанию.',
    'Какая погода будет завтра в Москве?'
)
$enPhrases = @(
    'Hello studio, I am testing speech recognition in English.',
    'Set a timer for ten minutes and tell me when it ends.'
)

# ---------- сэмплы: взять готовые или синтезировать ----------
$refs = @()
$existing = @(Get-ChildItem -LiteralPath $SamplesDir -Filter '*.wav' -ErrorAction SilentlyContinue)
$manifestPath = $null
foreach ($cand in @((Join-Path $SamplesDir 'manifest.json'), (Join-Path (Split-Path -Parent $SamplesDir) 'manifest.json'))) {
    if (Test-Path -LiteralPath $cand) { $manifestPath = $cand; break }
}
if ($existing.Count -gt 0 -and $manifestPath) {
    $m = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    foreach ($s in @($m.samples)) {
        if (Test-Path -LiteralPath $s.wav) {
            $refs += [ordered]@{ id = $s.id; lang = $s.lang; wav = $s.wav; reference = $s.reference }
        }
    }
    Write-Log ('samples from manifest: ' + $refs.Count + ' (' + $manifestPath + ')')
}
if ($refs.Count -eq 0) {
    Write-Log ('synthesizing samples into ' + $SamplesDir + ' (TtsEngine=' + $TtsEngine + ')')
    $idx = 0
    for ($i = 0; $i -lt [Math]::Min($RuCount, $ruPhrases.Count); $i++) {
        $idx++
        $id = ('s{0:d3}-ru' -f $idx)
        $wav = Join-Path $SamplesDir ($id + '.wav')
        $tts = Invoke-SampleWav 'ru' $ruPhrases[$i] $wav
        Write-Log ('synth ' + $id + ' via ' + $tts)
        $refs += [ordered]@{ id = $id; lang = 'ru'; wav = $wav; reference = $ruPhrases[$i]; tts = $tts }
    }
    for ($i = 0; $i -lt [Math]::Min($EnCount, $enPhrases.Count); $i++) {
        $idx++
        $id = ('s{0:d3}-en' -f $idx)
        $wav = Join-Path $SamplesDir ($id + '.wav')
        $tts = Invoke-SampleWav 'en' $enPhrases[$i] $wav
        Write-Log ('synth ' + $id + ' via ' + $tts)
        $refs += [ordered]@{ id = $id; lang = 'en'; wav = $wav; reference = $enPhrases[$i]; tts = $tts }
    }
    # manifest совместимый со scale-test, чтобы можно было слушать его сэмплы
    $man = [ordered]@{ tinyExe = $ProbeExe; vad = $Vad; whisperExe = $WhisperExe; whisperModel = $WhisperModel; whisperMode = 'cpu'; threads = $Threads
        samples = @($refs | ForEach-Object { [ordered]@{ id = $_.id; lang = $_.lang; wav = $_.wav; tinyModel = $TinyModel; reference = $_.reference } }) }
    [IO.File]::WriteAllText((Join-Path $SamplesDir 'manifest.json'), ($man | ConvertTo-Json -Depth 6), $Utf8NoBom)
}
if ($refs.Count -eq 0) { throw 'нет сэмплов и нет manifest.json' }

# ---------- STT ----------
function Invoke-ProbeStt([string]$Wav, [string]$Lang) {
    $t0 = Get-Date
    $out = & $ProbeExe $TinyModel $Vad $Lang $Wav $Threads 2>&1 | Out-String
    $wall = [math]::Round(((Get-Date) - $t0).TotalMilliseconds, 0)
    if ($LASTEXITCODE -ne 0) { throw "probe exit=$LASTEXITCODE : $out" }
    $lines = @(($out -split "`r?`n") | Where-Object { $_.Trim().Length -gt 0 -and -not $_.Trim().StartsWith('[') })
    return [ordered]@{ text = ($lines -join ' ').Trim(); wallMs = $wall }
}
function Invoke-WhisperStt([string]$Wav, [string]$Lang) {
    $t0 = Get-Date
    $args = @('-m', $WhisperModel, '-f', $Wav, '-nt', '-np', '-t', "$Threads")
    if ($Lang) { $args += @('-l', $Lang) }
    $out = & $WhisperExe @args 2>&1 | Out-String
    $wall = [math]::Round(((Get-Date) - $t0).TotalMilliseconds, 0)
    if ($LASTEXITCODE -ne 0) { throw "whisper exit=$LASTEXITCODE : $out" }
    $lines = @(($out -split "`r?`n") | Where-Object { $_.Trim().Length -gt 0 -and -not $_.Trim().StartsWith('[') })
    return [ordered]@{ text = ($lines -join ' ').Trim(); wallMs = $wall }
}
function Merge-Kv($a, $b) {
    $o = [ordered]@{}
    foreach ($k in $a.Keys) { $o[$k] = $a[$k] }
    foreach ($k in $b.Keys) { $o[$k] = $b[$k] }
    return $o
}
function Get-WordOverlap([string]$Reference, [string]$Hypothesis) {
    $normRef = ($Reference.ToLowerInvariant().Replace([char]0x0451, [char]0x0435) -replace '[^\p{L}\p{N}]+', ' ').Trim()
    $normHyp = ($Hypothesis.ToLowerInvariant().Replace([char]0x0451, [char]0x0435) -replace '[^\p{L}\p{N}]+', ' ').Trim()
    $rw = @($normRef -split '\s+' | Where-Object { $_ -ne '' })
    $hw = @($normHyp -split '\s+' | Where-Object { $_ -ne '' })
    $hset = @{}
    foreach ($w in $hw) { $hset[$w] = $true }
    $matched = 0
    foreach ($w in $rw) { if ($hset.ContainsKey($w)) { $matched++ } }
    $recall = 0.0
    if ($rw.Count -gt 0) { $recall = [math]::Round($matched / [double]$rw.Count, 3) }
    return [ordered]@{ recall = $recall; matched = $matched; refWords = $rw.Count; hyp = $normHyp }
}
function Play-Wav([string]$Path) {
    if ($NoPlay) { return 'SKIPPED-NoPlay' }
    try {
        $sp = New-Object System.Media.SoundPlayer($Path)
        try { $sp.PlaySync() } finally { $sp.Dispose() }
        return 'PLAYED'
    } catch {
        return 'ERROR: ' + $_.Exception.Message
    }
}

# ---------- построение вариантов ----------
$VariantNames = @('orig', 'r16', 'norm', 'r16norm', 'low8')
$script:report = [ordered]@{
    schema = 1; tool = 'drm-voice-listen.ps1'; startedUtc = (Get-Date).ToUniversalTime().ToString('o')
    host = [ordered]@{ consoleCodePage = (& chcp | Out-String).Trim(); ansiCodePage = $acp; psVersion = $PSVersionTable.PSVersion.ToString(); threads = $Threads }
    samples = @()
}
function Save-Report {
    $sum = [ordered]@{}
    foreach ($v in $VariantNames) { $sum[$v] = [ordered]@{ tinyasrRecall = @(); whisperRecall = @() } }
    $sum['orig_raw_whisper'] = [ordered]@{ whisperRecall = @() }
    foreach ($s in $script:report.samples) {
        if ($s.stt) {
            foreach ($v in $VariantNames) {
                $e = $s.stt[$v]
                if ($e) {
                    if ($e.tinyasr) { $sum[$v].tinyasrRecall += $e.tinyasr.recall }
                    if ($e.whisper) { $sum[$v].whisperRecall += $e.whisper.recall }
                }
            }
            if ($s.stt.orig_raw_whisper -and $s.stt.orig_raw_whisper.whisper) { $sum['orig_raw_whisper'].whisperRecall += $s.stt.orig_raw_whisper.whisper.recall }
        }
    }
    $mean = [ordered]@{}
    foreach ($k in $sum.Keys) {
        $m = [ordered]@{}
        if ($sum[$k].tinyasrRecall.Count -gt 0) { $m.tinyasr = [math]::Round(($sum[$k].tinyasrRecall | Measure-Object -Average).Average, 3) }
        if ($sum[$k].whisperRecall.Count -gt 0) { $m.whisper = [math]::Round(($sum[$k].whisperRecall | Measure-Object -Average).Average, 3) }
        $mean[$k] = $m
    }
    $script:report.summary = [ordered]@{ meanWordRecall = $mean; samples = $script:report.samples.Count }
    $script:report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $ReportPath -Encoding utf8
    Write-Log ('report saved: ' + $ReportPath)
}

function Build-Variants([int]$SampleIdx) {
    $r = $refs[$SampleIdx]
    $base = Join-Path $OutDir $r.id
    $orig = $r.wav
    # если готовый сэмпл уже 16 кГц — orig считаем r16
    $m0 = Get-AudioMetrics $orig
    $files = [ordered]@{}
    $files['orig'] = [ordered]@{ path = $orig; metrics = $m0 }
    $r16 = $base + '.r16.wav'
    if ($m0.sampleRate -eq 16000) { $r16 = $orig } else { Convert-WavToRate $orig $r16 16000 }
    $files['r16'] = [ordered]@{ path = $r16; metrics = (Get-AudioMetrics $r16) }
    $norm = $base + '.norm.wav'
    $gain = New-GainWav $orig $norm 31000 10.0
    $files['norm'] = [ordered]@{ path = $norm; gain = [math]::Round($gain, 4); metrics = (Get-AudioMetrics $norm) }
    $r16norm = $base + '.r16norm.wav'
    if ($m0.sampleRate -eq 16000) { $r16norm = $norm } else { Convert-WavToRate $norm $r16norm 16000 }
    $files['r16norm'] = [ordered]@{ path = $r16norm; metrics = (Get-AudioMetrics $r16norm) }
    $low8 = $base + '.low8.wav'
    if ($m0.sampleRate -eq 8000) { $low8 = $orig } else { Convert-WavToRate $orig $low8 8000 }
    $files['low8'] = [ordered]@{ path = $low8; metrics = (Get-AudioMetrics $low8) }
    return $files
}

function Run-SttAll([int]$SampleIdx, $files) {
    $r = $refs[$SampleIdx]
    $stt = [ordered]@{}
    # STT едят только 16 кГц: r16, r16norm, и low8 -> вверх до 16 кГц
    $low8as16 = Join-Path $OutDir ($r.id + '.low8as16.wav')
    Convert-WavToRate $files['low8'].path $low8as16 16000
    foreach ($v in @('r16', 'r16norm')) {
        $w16 = $files[$v].path
        $tiny = Invoke-ProbeStt $w16 $r.lang
        $wh = Invoke-WhisperStt $w16 $r.lang
        $stt[$v] = [ordered]@{
            tinyasr = (Merge-Kv $tiny (Get-WordOverlap $r.reference $tiny.text))
            whisper = (Merge-Kv $wh (Get-WordOverlap $r.reference $wh.text))
        }
    }
    $tinyLow = Invoke-ProbeStt $low8as16 $r.lang
    $whLow = Invoke-WhisperStt $low8as16 $r.lang
    $stt['low8'] = [ordered]@{
        note = 'low8 resampled up to 16k for STT'
        tinyasr = (Merge-Kv $tinyLow (Get-WordOverlap $r.reference $tinyLow.text))
        whisper = (Merge-Kv $whLow (Get-WordOverlap $r.reference $whLow.text))
    }
    # диагностика "сырого" 22 кГц в whisper (ожидаем garbage при mismatch)
    if ($files['orig'].metrics.sampleRate -ne 16000) {
        try { $whRaw = Invoke-WhisperStt $files['orig'].path $r.lang } catch { $whRaw = [ordered]@{ text = ('ERROR: ' + $_.Exception.Message); wallMs = 0 } }
        $stt['orig_raw_whisper'] = [ordered]@{ whisper = (Merge-Kv $whRaw (Get-WordOverlap $r.reference $whRaw.text)) }
    }
    return $stt
}

# ---------- основной цикл ----------
Write-Host ''
Write-Host '=== LISTEN PROBE: варианты по этапам, кнопки 1..5 play, p все, a STT, n/b, q выход ==='
$idx = 0
while ($true) {
    if ($idx -ge $refs.Count) { $idx = $refs.Count - 1 }
    if ($idx -lt 0) { $idx = 0 }
    $r = $refs[$idx]
    $files = Build-Variants $idx
    $entry = [ordered]@{ id = $r.id; lang = $r.lang; reference = $r.reference; tts = $r.tts; variants = $files; stt = $null }
    # перезаписываем entry в report
    $newSamples = @()
    foreach ($s in $script:report.samples) { if ($s.id -ne $r.id) { $newSamples += $s } }
    $script:report.samples = @($newSamples + $entry)
    Save-Report

    Write-Host ''
    Write-Host ('--- [' + ($idx+1) + '/' + $refs.Count + '] ' + $r.id + ' (' + $r.lang + ') ---')
    Write-Host ('ref: ' + $r.reference)
    foreach ($v in $VariantNames) {
        $mm = $files[$v].metrics
        Write-Host ('  ' + $v + ': ' + $mm.sampleRate + 'Hz peak=' + $mm.peak + ' rms=' + $mm.rms + ' sec=' + $mm.seconds)
    }
    if ($entry.stt) {
        foreach ($k in $entry.stt.Keys) {
            $e = $entry.stt[$k]
            $t = ''; $w = ''
            if ($e.tinyasr) { $t = 'tiny=' + $e.tinyasr.recall }
            if ($e.whisper) { $w = 'whisper=' + $e.whisper.recall }
            Write-Host ('  STT ' + $k + ': ' + $t + ' ' + $w)
        }
    }
    if ($AutoAll) {
        Write-Log ('auto STT ' + $r.id)
        $entry.stt = Run-SttAll $idx $files
        $script:report.samples = @($newSamples + $entry)
        Save-Report
        $idx++
        if ($idx -ge $refs.Count) { break }
        continue
    }
    Write-Host 'Кнопки: [1]orig [2]r16 [3]norm [4]r16norm [5]low8 | [p]play all | [a]STT all | [n]next [b]back [q]quit'
    $key = (Read-Host 'выбор').Trim().ToLowerInvariant()
    if ($key -eq 'q') { break }
    elseif ($key -eq 'n') { $idx++ }
    elseif ($key -eq 'b') { $idx-- }
    elseif ($key -eq 'p') {
        foreach ($v in $VariantNames) { Write-Host ($v + ': ' + (Play-Wav $files[$v].path)) }
    }
    elseif ($key -eq 'a') {
        Write-Log ('STT all ' + $r.id)
        $entry.stt = Run-SttAll $idx $files
        $script:report.samples = @($newSamples + $entry)
        Save-Report
        foreach ($k in $entry.stt.Keys) {
            $e = $entry.stt[$k]
            $t = ''; $w = ''
            if ($e.tinyasr) { $t = 'tinyasr recall=' + $e.tinyasr.recall + ' text="' + $e.tinyasr.text + '"' }
            if ($e.whisper) { $w = 'whisper recall=' + $e.whisper.recall + ' text="' + $e.whisper.text + '"' }
            Write-Host ('STT ' + $k + ': ' + $t + ' | ' + $w)
        }
    }
    elseif ($key -match '^[1-5]$') {
        $v = $VariantNames[[int]$key - 1]
        Write-Host ($v + ': ' + (Play-Wav $files[$v].path))
    }
}
Save-Report
Write-Host ''
Write-Host '=== готово. Скопируйте диагностику: ' + $ReportPath + ' ==='
foreach ($s in $script:report.samples) {
    if ($s.stt) {
        foreach ($k in $s.stt.Keys) {
            $e = $s.stt[$k]
            $t = '-'; $w = '-'
            if ($e.tinyasr) { $t = $e.tinyasr.recall }
            if ($e.whisper) { $w = $e.whisper.recall }
            Write-Host ('LISTEN ' + $s.id + ' ' + $k + ' tinyasr=' + $t + ' whisper=' + $w)
        }
    }
}
exit 0
