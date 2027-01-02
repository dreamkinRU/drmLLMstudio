<#
.SYNOPSIS
    drm-voice-scale-test.ps1 — one-click scale-тест STT (tinyasr vs whisper.cpp) на Windows 10, PowerShell 5.1.

.DESCRIPTION
    НИЧЕГО скачивать вручную не надо. Скрипт сам поднимает все зависимости в
    %USERPROFILE%\Downloads\drm-voice-ru-50353f7f (сверяет SHA-256 / git blob SHA-1),
    синтезирует 24 RU + 16 EN фиксированных фраз ВСТРОЕННЫМ SAPI-голосом Windows
    (SpVoice + SpFileStream, 22 кГц моно PCM16), пересэмплирует в 16 кГц,
    скачивает benchmark.mjs из репозитория и гоняет node benchmark.mjs manifest.json.
    Печатает VERDICT KEEP: <tinyasr|whisper.cpp> и пишет scale-report.json + scale-test.log
    в %USERPROFILE%\Downloads\drm-voice-scale. Пишет только внутри Downloads.

    Запуск: двойной клик по scale-test.cmd рядом с этим файлом
    (или: powershell -NoProfile -ExecutionPolicy Bypass -File scale-test.ps1).

    ВАЖНО: файл должен остаться в UTF-8 С BOM (в нём русские литералы), иначе PS 5.1
    неверно прочитает кириллицу.

.PARAMETER Threads       Потоки CPU (1..8, по умолчанию 4).
.PARAMETER RuCount       Сколько RU фраз (по умолчанию 24).
.PARAMETER EnCount       Сколько EN фраз (по умолчанию 16).
.PARAMETER SkipDownload  Не скачивать зависимости заново (использовать то, что уже лежит в Downloads).
.PARAMETER TtsEngine     auto (default): SAPI-голос языка, иначе piper/sherpa-onnx модель из VoiceRoot; sapi — только SAPI; piper — только piper.
#>
[CmdletBinding()]
param(
    [int]$Threads = 4,
    [int]$RuCount = 24,
    [int]$EnCount = 16,
    [switch]$SkipDownload,
    [string]$TtsEngine = 'auto'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# PS 5.1 на Windows 10: принудительно TLS 1.2 для скачиваний (GitHub/HF/nodejs требуют)
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

$VoiceRoot = Join-Path $env:USERPROFILE 'Downloads\drm-voice-ru-50353f7f'
$OutDir    = Join-Path $env:USERPROFILE 'Downloads\drm-voice-scale'
$ToolsDir  = Join-Path $OutDir '_tools'
$Samples   = Join-Path $OutDir 'samples'
$null = New-Item -ItemType Directory -Force -Path $VoiceRoot, $OutDir, $ToolsDir, $Samples
$VoiceRoot = (Resolve-Path -LiteralPath $VoiceRoot).Path
$OutDir    = (Resolve-Path -LiteralPath $OutDir).Path
$ToolsDir  = (Resolve-Path -LiteralPath $ToolsDir).Path
$Samples   = (Resolve-Path -LiteralPath $Samples).Path
$LogFile = Join-Path $OutDir 'scale-test.log'

function Write-Log([string]$m) {
    $line = (Get-Date -Format 'HH:mm:ss.fff') + ' ' + $m
    try { [IO.File]::AppendAllText($LogFile, $line + [Environment]::NewLine, $Utf8NoBom) } catch {}
    Write-Host $line
}
trap {
    $fatal = ('FATAL line=' + $_.InvocationInfo.ScriptLineNumber + ' :: ' + $_.Exception.GetType().FullName + ': ' + $_.Exception.Message + "`nLINE: " + $_.InvocationInfo.Line.Trim() + "`nSTACK:`n" + $_.ScriptStackTrace)
    try { [IO.File]::AppendAllText($LogFile, (Get-Date -Format 'HH:mm:ss.fff') + ' ' + $fatal + [Environment]::NewLine, $Utf8NoBom) } catch {}
    Write-Host $fatal
    exit 1
}

$acp = [System.Text.Encoding]::Default.CodePage
Write-Log ('start ps=' + $PSVersionTable.PSVersion.ToString() + ' ansiCP=' + $acp + ' consoleCP=' + (& chcp | Out-String).Trim() + ' threads=' + $Threads + ' skipDownload=' + $SkipDownload.IsPresent)

# ---------- pinned зависимости ----------
$RepoSha   = '0728c5a133aa2225fab59d7984770109e423fd6d'   # main после merge PR #561
$Pin = @{
    BenchUrl      = "https://raw.githubusercontent.com/dreamkinRU/drmLLMstudio/$RepoSha/tools/voice-probe/benchmark.mjs"
    BenchSha256   = 'd48a05658d62341fc256366f0288076b05c0117c8b151e397429e2d27a7f2486'
    ProbeUrl      = 'https://github.com/dreamkinRU/drmLLMstudio/releases/download/u07-voice-probe/drm-voice-probe.exe'
    ProbeShaUrl   = 'https://github.com/dreamkinRU/drmLLMstudio/releases/download/u07-voice-probe/drm-voice-probe.exe.sha256'
    TinyGzUrl     = 'https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/en-ru-uk.tzf.gz'
    TinyGzBlobSha1= 'b3c9fc7d8f0270eaeae847dfb85d43e81450308f'
    VadGzUrl      = 'https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/silero_vad.onnx.gz'
    VadGzBlobSha1 = 'a7c248644718ed29544de783889463a292995045'
    WhisperZipUrl = 'https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip'
    WhisperModelUrl = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/0b364b566045a405be7225ee1e415a073e04da77/ggml-base.bin'
    WhisperModelSha256 = '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe'
    NodeVer       = 'v22.24.0'
    NodeShasumsUrl = 'https://nodejs.org/download/release/v22.24.0/SHASUMS256.txt'
    NodeZipUrl    = 'https://nodejs.org/download/release/v22.24.0/node-v22.24.0-win-x64.zip'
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
# скачать и проверить (sha256 или git blob sha1), если файла нет или он не совпал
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
    Write-Log ('downloaded+verified: ' + $Path + ' sha256=' + (Get-Sha256 $Path))
}

# ---------- bootstrap зависимостей ----------
# 1. STT-раннер drm-voice-probe.exe (prerelease-ассет репозитория, sha256 рядом)
$ProbeExe = Join-Path $VoiceRoot 'drm-voice-probe.exe'
if (-not $SkipDownload -or -not (Test-Path -LiteralPath $ProbeExe)) {
    $shaPath = Join-Path $ToolsDir 'drm-voice-probe.exe.sha256'
    Ensure-File $ProbeExe $Pin.ProbeUrl $null $null
    Invoke-Download $Pin.ProbeShaUrl $shaPath
    $expected = ((Get-Content -LiteralPath $shaPath -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
    if ((Get-Sha256 $ProbeExe) -ne $expected) { throw "SHA256 mismatch для drm-voice-probe.exe (ожидался $expected)" }
    Write-Log ('probe verified sha256=' + $expected)
} else { Write-Log ('have ok: ' + $ProbeExe) }

# 2. tinyasr модель + VAD (gz, пин по git blob sha1, распаковка через GZipStream)
$TinyModel = Join-Path $VoiceRoot 'en-ru-uk.tzf'
$Vad       = Join-Path $VoiceRoot 'silero_vad.onnx'
if (-not (Test-Path -LiteralPath $TinyModel)) {
    if ($SkipDownload) { throw 'нет модели tinyasr и скачивание выключено' }
    $gz = Join-Path $ToolsDir 'en-ru-uk.tzf.gz'
    Ensure-File $gz $Pin.TinyGzUrl $null $Pin.TinyGzBlobSha1
    Expand-Gz $gz $TinyModel
    Write-Log ('gunzip ok: ' + $TinyModel)
} else { Write-Log ('have ok: ' + $TinyModel) }
if (-not (Test-Path -LiteralPath $Vad)) {
    if ($SkipDownload) { throw 'нет VAD и скачивание выключено' }
    $gz = Join-Path $ToolsDir 'silero_vad.onnx.gz'
    Ensure-File $gz $Pin.VadGzUrl $null $Pin.VadGzBlobSha1
    Expand-Gz $gz $Vad
    Write-Log ('gunzip ok: ' + $Vad)
} else { Write-Log ('have ok: ' + $Vad) }

# 3. whisper-cli.exe + DLL (zip из nightly b5907, распаковка через Expand-Archive)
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
    Write-Log ('whisper-cli.exe: ' + $WhisperExe)
} else { Write-Log ('have ok: ' + $WhisperExe) }

# 4. ggml-base.bin (sha256 пин)
$WhisperModel = Join-Path $VoiceRoot 'ggml-base.bin'
Ensure-File $WhisperModel $Pin.WhisperModelUrl $Pin.WhisperModelSha256 $null

# 5. node (системный или скачанный из nodejs.org с проверкой по SHASUMS256.txt)
$NodeExe = $null
$cmd = Get-Command node -ErrorAction SilentlyContinue
if ($cmd) { $NodeExe = $cmd.Source; Write-Log ('node from PATH: ' + $NodeExe) }
else {
    if ($SkipDownload) { throw 'node не найден в PATH и скачивание выключено' }
    $shasums = Join-Path $ToolsDir 'SHASUMS256.txt'
    $zip = Join-Path $ToolsDir ('node-' + $Pin.NodeVer + '-win-x64.zip')
    Invoke-Download $Pin.NodeShasumsUrl $shasums
    $line = Select-String -LiteralPath $shasums -Pattern ('node-' + $Pin.NodeVer + '-win-x64\.zip') | Select-Object -First 1
    if (-not $line) { throw 'win-x64 zip не найден в SHASUMS256.txt' }
    $expected = ($line.Line -split '\s+')[0].ToLowerInvariant()
    Ensure-File $zip $Pin.NodeZipUrl $expected $null
    $dest = Join-Path $ToolsDir 'node'
    if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Recurse -Force }
    Expand-Archive -LiteralPath $zip -DestinationPath $dest -Force
    $NodeExe = Join-Path $dest ('node-' + $Pin.NodeVer + '-win-x64') 'node.exe'
    if (-not (Test-Path -LiteralPath $NodeExe)) { throw 'node.exe не найден после распаковки' }
    Write-Log ('node downloaded: ' + $NodeExe)
}

# 6. benchmark.mjs из репозитория (sha256 пин)
$BenchJs = Join-Path $ToolsDir 'benchmark.mjs'
Ensure-File $BenchJs $Pin.BenchUrl $Pin.BenchSha256 $null

Write-Log ('bootstrap done: probe=' + $ProbeExe + ' tinyModel=' + $TinyModel + ' vad=' + $Vad + ' whisperExe=' + $WhisperExe + ' whisperModel=' + $WhisperModel + ' node=' + $NodeExe + ' bench=' + $BenchJs)

# ---------- фиксированные фразы (неприватные) ----------
$ruPhrases = @(
    'Привет, студия, проверяю распознавание речи на русском языке.',
    'Сейчас двадцать один час сорок пять минут.',
    'Открой настройки звука и выбери микрофон по умолчанию.',
    'Какая погода будет завтра в Москве?',
    'Включи будильник на семь часов утра в понедельник.',
    'Прочитай вслух третий абзац этой статьи.',
    'Найди в заметках слово локальный и выдели его.',
    'Отправь короткое сообщение коллеге по имени Анна.',
    'Прибавь к сумме двести пятьдесят рублей и скажи результат.',
    'Запусти таймер на десять минут и сообщи, когда он закончится.',
    'Распознай фразу: быстрая сортировка чисел в массиве.',
    'Слово проверка должно быть распознано первым.',
    'Переключи язык ввода на английский.',
    'Посчитай, сколько будет тридцать семь умножить на четыре.',
    'Напомни мне позвонить врачу в среду после обеда.',
    'Установи громкость на половину.',
    'Закрой все вкладки, кроме текущей.',
    'Покажи баланс счёта за прошлый месяц.',
    'Найди письмо от банка за вчерашний день.',
    'Повтори за мной: раз, два, три, четыре, пять.',
    'Какой сегодня день недели и какое число?',
    'Сохрани документ и закрой редактор.',
    'Вопрос: сколько стоит проезд в метро?',
    'Отлично, тест завершён, спасибо.'
)
$enPhrases = @(
    'Hello studio, I am testing speech recognition in English.',
    'Set a timer for ten minutes and tell me when it ends.',
    'What is the weather forecast for tomorrow morning?',
    'Open the sound settings and select the default microphone.',
    'Read the third paragraph of this article aloud.',
    'Add two hundred fifty dollars to the total and say the result.',
    'How much is thirty seven multiplied by four?',
    'Remind me to call the doctor on Wednesday afternoon.',
    'Switch the input language to Russian.',
    'Find the word local in my notes and highlight it.',
    'Send a short message to my colleague Anna.',
    'Close all tabs except the current one.',
    'Show the account balance for last month.',
    'What day of the week is it today?',
    'Recognize the phrase: fast sorting of numbers in an array.',
    'Great, the test is finished, thank you.'
)

# ---------- синтез сэмплов встроенным SAPI (никаких внешних TTS-зависимостей) ----------
$sapi = New-Object -ComObject SAPI.SpVoice
function Select-SapiVoice([string]$lang) {
    $lcid = @{ ru = '419'; en = '409' }[$lang]
    $v = $sapi.GetVoices(('Language=' + $lcid))
    if ($v.Count -gt 0) { return $v.Item(0) }
    return $null
}
$ruVoice = Select-SapiVoice 'ru'
$enVoice = Select-SapiVoice 'en'
if ($ruVoice) { Write-Log ('SAPI voice ru=' + $ruVoice.GetDescription()) } else { Write-Log 'SAPI: русский голос (Language=419) не найден — попробуем piper' }
if ($enVoice) { Write-Log ('SAPI voice en=' + $enVoice.GetDescription()) } else { Write-Log 'SAPI: английский голос (Language=409) не найден — попробуем piper' }
function Invoke-SapiWav([string]$Text, [string]$OutWav, $Voice) {
    if (Test-Path -LiteralPath $OutWav) { Remove-Item -LiteralPath $OutWav -Force }
    $sapi.Voice = $Voice
    $stream = New-Object -ComObject SAPI.SpFileStream
    $stream.Open($OutWav, 3, $false)   # SSFMCreateForWrite; формат по умолчанию SAFT22kHz16BitMono
    $sapi.AudioOutputStream = $stream
    $null = $sapi.Speak($Text, 0)      # синхронно
    $sapi.AudioOutputStream = $null
    $stream.Close()
    [Runtime.Interopservices.Marshal]::ReleaseComObject($stream) | Out-Null
    if (-not (Test-Path -LiteralPath $OutWav)) { throw "SAPI не создал WAV: $OutWav" }
    $sz = (Get-Item -LiteralPath $OutWav).Length
    if ($sz -le 44) { throw "SAPI WAV пустой ($sz байт): $OutWav" }
}

# ---------- fallback TTS: piper/sherpa-onnx из VoiceRoot (если SAPI-голоса нет) ----------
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
    } else { Write-Log 'piper: sherpa-onnx-offline-tts.exe не найден в VoiceRoot' }
}
$script:ttsUsed = @{}
function Invoke-PiperWav($Model, [string]$Text, [string]$OutWav) {
    # sherpa-onnx-offline-tts (piper VITS): модель + tokens + espeak-ng-data, текст через argv-doubleenc
    $textArg = ConvertTo-AcpArg $Text
    $args = '--vits-model=' + (Quote-Arg $Model.ModelFile) +
            ' --vits-tokens=' + (Quote-Arg $Model.TokensFile) +
            ' --vits-data-dir=' + (Quote-Arg $Model.DataDir) +
            ' --sid=0 --length-scale=1.0 --noise-scale=0.667 --noise-w=0.8' +
            ' --output-filename=' + (Quote-Arg $OutWav) +
            ' ' + (Quote-Arg $textArg)
    $r = Invoke-Native $TtsExe $args 300 (Split-Path -Parent $Model.Dir)
    if ($r.timedOut) {
        Write-Log ('piper TIMEOUT 300s model=' + $Model.Name + ' stderr=' + ($r.stderr -replace "`r`n",' | '))
        throw ('piper timeout для модели ' + $Model.Name)
    }
    if ($r.exitCode -ne 0) {
        Write-Log ('piper exit=' + $r.exitCode + ' model=' + $Model.Name + ' stderr=' + ($r.stderr -replace "`r`n",' | '))
        throw ('piper exit ' + $r.exitCode + ' (' + $Model.Name + ')')
    }
    if (-not (Test-Path -LiteralPath $OutWav -PathType Leaf)) { throw ('piper не создал WAV: ' + $OutWav) }
}
function Invoke-SampleWav([string]$Lang, [string]$Text, [string]$OutWav) {
    $v = $null
    if ($Lang -eq 'ru') { $v = $ruVoice } else { $v = $enVoice }
    if ($v) {
        Invoke-SapiWav $Text $OutWav $v
        $script:ttsUsed[$Lang] = 'sapi:' + $v.GetDescription()
        return
    }
    if ($TtsEngine -ne 'sapi' -and $piperModels.Count -gt 0) {
        $candidates = @($piperModels | Where-Object { $_.Lang -eq $Lang })
        if ($candidates.Count -eq 0) { $candidates = @($piperModels) }
        $lastError = $null
        foreach ($m in $candidates) {
            try {
                Invoke-PiperWav $m $Text $OutWav
                $script:ttsUsed[$Lang] = 'piper:' + $m.Name
                return
            } catch { $lastError = $_; Write-Log ('piper fallback: ' + $m.Name + ' -> ' + $_.Exception.Message) }
        }
        throw $lastError
    }
    $lcid = '409'
    if ($Lang -eq 'ru') { $lcid = '419' }
    throw ('нет TTS для языка ' + $Lang + ': ни SAPI-голоса (Language=' + $lcid + '), ни piper-модели в ' + $VoiceRoot + '. Установите RU-голос SAPI или положите модель piper (tokens.txt+*.onnx+espeak-ng-data) в VoiceRoot.')
}

# ---------- пересэмплирование WAV в 16000 Гц моно PCM16 (линейная интерполяция) ----------
function Convert-WavTo16k([string]$In, [string]$Out) {
    $b = [IO.File]::ReadAllBytes($In)
    if ($b.Length -lt 44 -or [Text.Encoding]::ASCII.GetString($b,0,4) -ne 'RIFF') { throw "Не RIFF: $In" }
    $fmt = -1; $data = -1; $dataLen = 0
    $p = 12
    while ($p + 8 -le $b.Length) {
        $tag = [Text.Encoding]::ASCII.GetString($b,$p,4)
        $sz = [BitConverter]::ToInt32($b,$p+4)
        if ($sz -lt 0) { throw "Отрицательный размер chunk ${tag}: $In" }
        if ($tag -eq 'fmt ') { $fmt = $p + 8 }
        elseif ($tag -eq 'data') { $data = $p + 8; $dataLen = $sz; break }
        $p += 8 + $sz + ($sz % 2)
    }
    if ($fmt -lt 0 -or $data -lt 0) { throw "Нет fmt/data: $In" }
    if ($fmt + 16 -gt $b.Length) { throw "Обрезан fmt chunk: $In" }
    $ch = [BitConverter]::ToInt16($b,$fmt+2)
    $sr = [BitConverter]::ToInt32($b,$fmt+4)
    $bits = [BitConverter]::ToInt16($b,$fmt+14)
    if ($bits -ne 16 -or $ch -ne 1) { throw "Ожидается моно PCM16, получено ch=$ch bits=$bits : $In" }
    if ($sr -le 0) { throw "Некорректный sample rate sr=$sr : $In" }
    if ($data + $dataLen -gt $b.Length) { $dataLen = $b.Length - $data }
    $nIn = [int]($dataLen / 2)
    if ($nIn -lt 2) { throw "Слишком короткое аудио (nIn=$nIn): $In" }
    $ratio = 16000.0 / $sr
    $nOut = [int]($nIn * $ratio)
    $outBytes = New-Object byte[] (44 + $nOut * 2)
    $ascii = [Text.Encoding]::ASCII
    $ascii.GetBytes('RIFF').CopyTo($outBytes,0)
    [BitConverter]::GetBytes(36 + $nOut*2).CopyTo($outBytes,4)
    $ascii.GetBytes('WAVE').CopyTo($outBytes,8)
    $ascii.GetBytes('fmt ').CopyTo($outBytes,12)
    [BitConverter]::GetBytes(16).CopyTo($outBytes,16)
    [BitConverter]::GetBytes([int16]1).CopyTo($outBytes,20)
    [BitConverter]::GetBytes([int16]1).CopyTo($outBytes,22)
    [BitConverter]::GetBytes(16000).CopyTo($outBytes,24)
    [BitConverter]::GetBytes(32000).CopyTo($outBytes,28)
    [BitConverter]::GetBytes([int16]2).CopyTo($outBytes,32)
    [BitConverter]::GetBytes([int16]16).CopyTo($outBytes,34)
    $ascii.GetBytes('data').CopyTo($outBytes,36)
    [BitConverter]::GetBytes($nOut*2).CopyTo($outBytes,40)
    for ($i = 0; $i -lt $nOut; $i++) {
        $pos = $i / $ratio
        $i0 = [int][Math]::Floor($pos)
        if ($i0 -ge $nIn - 1) { $i0 = $nIn - 2 }
        $frac = $pos - $i0
        $s0 = [BitConverter]::ToInt16($b, $data + $i0*2)
        $s1 = [BitConverter]::ToInt16($b, $data + ($i0+1)*2)
        $v = [int16][Math]::Round($s0 * (1.0 - $frac) + $s1 * $frac)
        [BitConverter]::GetBytes($v).CopyTo($outBytes, 44 + $i*2)
    }
    [IO.File]::WriteAllBytes($Out, $outBytes)
}

# ---------- генерация сэмплов ----------
$refs = @()
$idx = 0
function Add-Sample([string]$Lang, [string]$Text) {
    $script:idx++
    $id = ('s{0:d3}-{1}' -f $script:idx, $Lang)
    $raw = Join-Path $Samples ($id + '.22k.wav')
    $wav = Join-Path $Samples ($id + '.wav')
    Write-Log ("synth " + $id + ' ' + $Text)
    Invoke-SampleWav $Lang $Text $raw
    Convert-WavTo16k $raw $wav
    Remove-Item -LiteralPath $raw -Force
    $script:refs += [ordered]@{ id = $id; lang = $Lang; wav = $wav; reference = $Text }
}
for ($i = 0; $i -lt [Math]::Min($RuCount, $ruPhrases.Count); $i++) { Add-Sample 'ru' $ruPhrases[$i] }
for ($i = 0; $i -lt [Math]::Min($EnCount, $enPhrases.Count); $i++) { Add-Sample 'en' $enPhrases[$i] }
Write-Log ('samples=' + $refs.Count)

# ---------- manifest + benchmark ----------
$manifest = [ordered]@{
    tinyExe = $ProbeExe; vad = $Vad; whisperExe = $WhisperExe; whisperModel = $WhisperModel
    whisperMode = 'cpu'; threads = $Threads
    samples = @($refs | ForEach-Object { [ordered]@{ id = $_.id; lang = $_.lang; wav = $_.wav; tinyModel = $TinyModel; reference = $_.reference } })
}
$manifestPath = Join-Path $OutDir 'manifest.json'
[IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 6), $Utf8NoBom)
$cmpPath = Join-Path $OutDir 'comparison.json'
Write-Log ('run benchmark: ' + $NodeExe + ' ' + $BenchJs + ' ' + $manifestPath)
& $NodeExe $BenchJs $manifestPath | Set-Content -LiteralPath $cmpPath -Encoding utf8
if ($null -eq $LASTEXITCODE -or $LASTEXITCODE -ne 0) { throw "benchmark.mjs exit ${LASTEXITCODE}" }

# ---------- агрегация и вердикт ----------
$cmp = Get-Content -Raw -LiteralPath $cmpPath | ConvertFrom-Json
if (-not $cmp -or -not $cmp.rows) { throw 'comparison.json не содержит rows' }
$rows = @($cmp.rows)
function Mean($xs) { $a = @($xs | Where-Object { $null -ne $_ }); if ($a.Count -eq 0) { return 0 } ; return ($a | Measure-Object -Average).Average }
$byLang = $rows | Group-Object { ($_.lang) }
$agg = foreach ($g in $byLang) {
    $lang = $g.Name
    $audio = ($g.Group | Measure-Object -Property audioSeconds -Sum).Sum
    if (-not $audio) { $audio = 0 }
    $tinyWallSum = ($g.Group | Measure-Object -Property { $_.tinyasr.wallMs } -Sum).Sum
    $whWallSum = ($g.Group | Measure-Object -Property { $_.whisper.wallMs } -Sum).Sum
    if (-not $tinyWallSum) { $tinyWallSum = 0 }
    if (-not $whWallSum) { $whWallSum = 0 }
    $tinyRtf = 0; $whisperRtf = 0
    if ($audio -gt 0) {
        $tinyRtf = [math]::Round($tinyWallSum / ($audio * 1000), 3)
        $whisperRtf = [math]::Round($whWallSum / ($audio * 1000), 3)
    }
    [ordered]@{
        lang = $lang; n = $g.Count
        tinyWer = [math]::Round((Mean @($g.Group | ForEach-Object { $_.tinyasr.wer })), 4)
        whisperWer = [math]::Round((Mean @($g.Group | ForEach-Object { $_.whisper.wer })), 4)
        tinyWall = [math]::Round((Mean @($g.Group | ForEach-Object { $_.tinyasr.wallMs })), 1)
        whisperWall = [math]::Round((Mean @($g.Group | ForEach-Object { $_.whisper.wallMs })), 1)
        tinyRtf = $tinyRtf
        whisperRtf = $whisperRtf
    }
}
$overallTiny = [math]::Round((Mean @($rows | ForEach-Object { $_.tinyasr.wer })), 4)
$overallWh = [math]::Round((Mean @($rows | ForEach-Object { $_.whisper.wer })), 4)
$audioAll = ($rows | Measure-Object -Property audioSeconds -Sum).Sum
if (-not $audioAll) { $audioAll = 0 }
$tinySumAll = ($rows | Measure-Object -Property { $_.tinyasr.wallMs } -Sum).Sum
$whSumAll = ($rows | Measure-Object -Property { $_.whisper.wallMs } -Sum).Sum
if (-not $tinySumAll) { $tinySumAll = 0 }
if (-not $whSumAll) { $whSumAll = 0 }
$rtfTiny = 0; $rtfWh = 0
if ($audioAll -gt 0) {
    $rtfTiny = [math]::Round($tinySumAll / ($audioAll * 1000), 3)
    $rtfWh = [math]::Round($whSumAll / ($audioAll * 1000), 3)
}
$keep = 'whisper.cpp'
if ($overallTiny -lt $overallWh - 0.02) { $keep = 'tinyasr' }
elseif ([math]::Abs($overallTiny - $overallWh) -le 0.02 -and $rtfTiny -lt $rtfWh) { $keep = 'tinyasr' }
$verdict = [ordered]@{
    keep = $keep
    rule = 'ниже mean WER побеждает; при разнице <= 0.02 победитель по меньшему RTF'
    overallMeanWer = [ordered]@{ tinyasr = $overallTiny; whisper = $overallWh }
    overallRtf = [ordered]@{ tinyasr = $rtfTiny; whisper = $rtfWh }
    byLang = $agg
    samples = $rows.Count
}
$report = [ordered]@{
    schema = 2; tool = 'drm-voice-scale-test.ps1 (one-click)'; finishedUtc = (Get-Date).ToUniversalTime().ToString('o')
    host = [ordered]@{ consoleCodePage = (& chcp | Out-String).Trim(); ansiCodePage = $acp; psVersion = $PSVersionTable.PSVersion.ToString(); threads = $Threads }
    tts = $script:ttsUsed
    engines = [ordered]@{ tinyasr = [ordered]@{ exe = $ProbeExe; model = $TinyModel; vad = $Vad }; whisper = [ordered]@{ exe = $WhisperExe; model = $WhisperModel } }
    fingerprints = $cmp.fingerprints
    verdict = $verdict
}
$reportPath = Join-Path $OutDir 'scale-report.json'
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $reportPath -Encoding utf8

Write-Host ''
Write-Host '=== per-language ==='
$agg | Format-Table -AutoSize | Out-Host
Write-Host ('=== overall: tinyasr meanWER=' + $overallTiny + ' rtf=' + $rtfTiny + ' | whisper meanWER=' + $overallWh + ' rtf=' + $rtfWh + ' | samples=' + $rows.Count + ' ===')
Write-Host ('VERDICT KEEP: ' + $keep)
Write-Host ('report: ' + $reportPath)
Write-Log ('VERDICT KEEP: ' + $keep)
exit 0
