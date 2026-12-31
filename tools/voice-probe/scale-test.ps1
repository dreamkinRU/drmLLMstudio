<#
.SYNOPSIS
    drm-voice-scale-test.ps1 — масштабный сравнительный тест STT-кандидатов
    (tinyasr vs whisper.cpp) на фиксированных синтезированных сэмплах, Windows PowerShell 5.1.

.DESCRIPTION
    1. Находит под -VoiceRoot: sherpa-onnx-offline-tts.exe + piper-модель (для синтеза сэмплов),
       tinyasr exe + *.tzf модель + silero VAD, whisper-cli.exe + ggml-*.bin (не .en).
    2. Синтезирует RuCount RU и EnCount EN фиксированных неп приватных фраз через sherpa-onnx
       в режиме argv-doubleenc (UTF-8 через ANSI CP roundtrip), пересэмплирует WAV 22050 -> 16000 Гц
       моно PCM16 (benchmark.mjs требует 16 кГц), пишет samples\*.wav и references.
    3. Собирает manifest.json и запускает node tools/voice-probe/benchmark.mjs из -RepoRoot.
    4. Считает mean WER / wall / RTF по каждому движку и языку, пишет verdict KEEP/REJECT
       и scale-report.json в -OutDir. Пишет только внутри -OutDir.

    ВАЖНО: сохраняйте файл в UTF-8 С BOM, иначе PS 5.1 неверно прочитает русские литералы.

.PARAMETER VoiceRoot   Корень автопоиска движков и моделей (по умолчанию Downloads\drm-voice-ru-50353f7f).
.PARAMETER RepoRoot    Корень checkout ветки с tools/voice-probe (по умолчанию G:\Mega\git\drmLLMstudio).
.PARAMETER OutDir      Куда складывать сэмплы, manifest, отчёты (по умолчанию Downloads\drm-voice-scale).
.PARAMETER Threads     Потоки CPU для tinyasr/whisper/TTS (1..8, по умолчанию 4).
#>
[CmdletBinding()]
param(
    [string]$VoiceRoot = '',
    [string]$RepoRoot = 'G:\Mega\git\drmLLMstudio',
    [string]$OutDir = '',
    [string]$TtsExe = '', [string]$TtsModelDir = '',
    [string]$TinyExe = '', [string]$TinyModel = '', [string]$Vad = '',
    [string]$WhisperExe = '', [string]$WhisperModel = '',
    [int]$Threads = 4,
    [int]$RuCount = 24,
    [int]$EnCount = 16
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

if ([string]::IsNullOrWhiteSpace($VoiceRoot)) { $VoiceRoot = Join-Path $env:USERPROFILE 'Downloads\drm-voice-ru-50353f7f' }
if ([string]::IsNullOrWhiteSpace($OutDir)) { $OutDir = Join-Path $env:USERPROFILE 'Downloads\drm-voice-scale' }
if ($Threads -lt 1 -or $Threads -gt 8) { throw 'Threads должен быть 1..8' }
$null = New-Item -ItemType Directory -Force -Path $OutDir
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$VoiceRoot = (Resolve-Path -LiteralPath $VoiceRoot).Path
$Samples = Join-Path $OutDir 'samples'
$null = New-Item -ItemType Directory -Force -Path $Samples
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
function First-Of($arr) {
    $a = @($arr)
    if ($a.Count -gt 0) { return $a[0] }
    return $null
}
Write-Log ('start ps=' + $PSVersionTable.PSVersion.ToString() + ' voiceRoot=' + $VoiceRoot + ' outDir=' + $OutDir + ' repoRoot=' + $RepoRoot + ' threads=' + $Threads)

# ---------- автопоиск ----------
$allFiles = Get-ChildItem -LiteralPath $VoiceRoot -Recurse -File -ErrorAction SilentlyContinue
Write-Log ('files under VoiceRoot: ' + @($allFiles).Count)
function Find-First([regex]$Rx) {
    return First-Of ($allFiles | Where-Object { $_.Name -match $Rx } | Sort-Object FullName)
}
if ([string]::IsNullOrWhiteSpace($TtsExe)) {
    $h = Find-First 'sherpa-onnx-offline-tts\.exe$'
    if (-not $h) { throw 'Не найден sherpa-onnx-offline-tts.exe под VoiceRoot' }
    $TtsExe = $h.FullName
}
if ([string]::IsNullOrWhiteSpace($TtsModelDir)) {
    $modelDirs = @(Get-ChildItem -LiteralPath (Join-Path $VoiceRoot 'model') -Directory -ErrorAction SilentlyContinue | Where-Object {
        (Get-ChildItem -LiteralPath $_.FullName -Filter *.onnx -ErrorAction SilentlyContinue) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'tokens.txt')) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'espeak-ng-data'))
    })
    $pref = First-Of ($modelDirs | Where-Object { $_.Name -match 'irina-medium-int8' })
    if (-not $pref) { $pref = First-Of ($modelDirs | Where-Object { $_.Name -match 'irina-medium' }) }
    if (-not $pref) { $pref = First-Of $modelDirs }
    if (-not $pref) { throw 'Не найдена piper модель (каталог с *.onnx + tokens.txt + espeak-ng-data) под VoiceRoot\model' }
    $TtsModelDir = $pref.FullName
}
if ([string]::IsNullOrWhiteSpace($TinyExe)) { $h = Find-First '^(tinyasr|drm-voice-probe).*\.exe$'; if (-not $h) { throw 'Не найден STT-раннер (tinyasr*.exe или drm-voice-probe.exe, напр. CI-артефакт voice-probe-cpu-<sha> из voice-probe-cpu.yml) под VoiceRoot. Или укажите -TinyExe' }; $TinyExe = $h.FullName }
if ([string]::IsNullOrWhiteSpace($TinyModel)) { $h = Find-First '\.tzf$'; if (-not $h) { throw 'Не найдена модель tinyasr (*.tzf) под VoiceRoot. Ожидается en-ru-uk.tzf (скачайте и распакуйте из релиза dkaraush/tinyasr)' }; $TinyModel = $h.FullName }
if ([string]::IsNullOrWhiteSpace($Vad)) { $h = Find-First 'vad.*\.onnx$'; if (-not $h) { throw 'Не найден VAD (silero_vad.onnx) под VoiceRoot' }; $Vad = $h.FullName }
if ([string]::IsNullOrWhiteSpace($WhisperExe)) { $h = Find-First '^whisper-cli\.exe$'; if (-not $h) { throw 'Не найден whisper-cli.exe под VoiceRoot. Prebuilt: https://github.com/ggml-org/whisper.cpp/releases (v1.9.6, asset whisper-bin-win-cpu-x64.zip)' }; $WhisperExe = $h.FullName }
if ([string]::IsNullOrWhiteSpace($WhisperModel)) {
    $cands = @($allFiles | Where-Object { $_.Name -match '^ggml-.*\.bin$' -and $_.Name -notmatch '\.en\.bin$' } | Sort-Object Length -Descending)
    $h = First-Of ($cands | Where-Object { $_.Name -match 'base' })
    if (-not $h) { $h = First-Of $cands }
    if (-not $h) { throw 'Не найден ggml-*.bin под VoiceRoot. Скачайте ggml-base.bin: https://huggingface.co/ggerganov/whisper.cpp/resolve/0b364b566045a405be7225ee1e415a073e04da77/ggml-base.bin (ожидаемый SHA256 60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe)' }
    $WhisperModel = $h.FullName
}
Write-Log ("ttsExe=" + $TtsExe)
Write-Log ("ttsModelDir=" + $TtsModelDir)
Write-Log ("tinyExe=" + $TinyExe + " model=" + $TinyModel + " vad=" + $Vad)
Write-Log ("whisperExe=" + $WhisperExe + " model=" + $WhisperModel)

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

# ---------- синтез сэмплов через sherpa-onnx (argv-doubleenc) ----------
$acp = [System.Text.Encoding]::Default.CodePage
$enc = [System.Text.Encoding]::GetEncoding($acp)
$ttsOnnx = First-Of (Get-ChildItem -LiteralPath $TtsModelDir -Filter *.onnx -ErrorAction SilentlyContinue)
if (-not $ttsOnnx) { throw "В каталоге piper-модели нет *.onnx: $TtsModelDir" }
function Invoke-TtsText([string]$Text, [string]$OutWav) {
    if (Test-Path -LiteralPath $OutWav) { Remove-Item -LiteralPath $OutWav -Force }
    $utf8 = [System.Text.Encoding]::UTF8.GetBytes($Text)
    $encText = $enc.GetString($utf8)
    $argList = @(
        '--vits-model=' + $ttsOnnx.FullName,
        '--vits-tokens=' + (Join-Path $TtsModelDir 'tokens.txt'),
        '--vits-data-dir=' + (Join-Path $TtsModelDir 'espeak-ng-data'),
        '--provider=cpu', '--num-threads=' + $Threads,
        '--output-filename=' + $OutWav,
        $encText
    )
    & $TtsExe @argList | Out-Null
    if ($null -eq $LASTEXITCODE -or $LASTEXITCODE -ne 0) { throw "TTS exit ${LASTEXITCODE}: $OutWav" }
    if (-not (Test-Path -LiteralPath $OutWav)) { throw "TTS не создал файл: $OutWav" }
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
    # RIFF header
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
    Invoke-TtsText $Text $raw
    Convert-WavTo16k $raw $wav
    Remove-Item -LiteralPath $raw -Force
    $script:refs += [ordered]@{ id = $id; lang = $Lang; wav = $wav; reference = $Text }
}
for ($i = 0; $i -lt [Math]::Min($RuCount, $ruPhrases.Count); $i++) { Add-Sample 'ru' $ruPhrases[$i] }
for ($i = 0; $i -lt [Math]::Min($EnCount, $enPhrases.Count); $i++) { Add-Sample 'en' $enPhrases[$i] }
Write-Log ('samples=' + $refs.Count)

# ---------- manifest + benchmark ----------
$manifest = [ordered]@{
    tinyExe = $TinyExe; vad = $Vad; whisperExe = $WhisperExe; whisperModel = $WhisperModel
    whisperMode = 'cpu'; threads = $Threads
    samples = @($refs | ForEach-Object { [ordered]@{ id = $_.id; lang = $_.lang; wav = $_.wav; tinyModel = $TinyModel; reference = $_.reference } })
}
$manifestPath = Join-Path $OutDir 'manifest.json'
[IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 6), $Utf8NoBom)
$cmpPath = Join-Path $OutDir 'comparison.json'
Write-Log ('run benchmark: node ' + (Join-Path $RepoRoot 'tools/voice-probe/benchmark.mjs') + ' ' + $manifestPath)
$benchJs = Join-Path $RepoRoot 'tools\voice-probe\benchmark.mjs'
if (-not (Test-Path -LiteralPath $benchJs)) { throw "Не найден benchmark.mjs: $benchJs (укажите -RepoRoot checkout ветки)" }
node $benchJs $manifestPath | Set-Content -LiteralPath $cmpPath -Encoding utf8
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
    schema = 1; tool = 'drm-voice-scale-test.ps1'; finishedUtc = (Get-Date).ToUniversalTime().ToString('o')
    host = [ordered]@{ consoleCodePage = (& chcp | Out-String); ansiCodePage = $acp; psVersion = $PSVersionTable.PSVersion.ToString(); threads = $Threads }
    engines = [ordered]@{ tinyasr = [ordered]@{ exe = $TinyExe; model = $TinyModel; vad = $Vad }; whisper = [ordered]@{ exe = $WhisperExe; model = $WhisperModel } }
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
