# CI-only public fixtures; no model download is part of the application.
param(
    [Parameter(Mandatory=$true)][string]$Exe,
    [Parameter(Mandatory=$true)][string]$FixtureDir
)
$ErrorActionPreference = 'Stop'
$pin = 'c2e03f26442ab2e4b9e14c3919a85eede2f86d84'
$whisper = '96ec4d9823e9d0211944172da35f9f29134af990'
New-Item -ItemType Directory -Force -Path $FixtureDir | Out-Null
function Get-PinnedFile([string]$Url, [string]$Name, [string]$Blob) {
    $out = Join-Path $FixtureDir $Name
    Invoke-WebRequest -Uri $Url -OutFile $out -UseBasicParsing
    $actual = & git hash-object --no-filters -- $out
    if ($LASTEXITCODE -ne 0 -or $actual -ne $Blob) { throw "Git blob mismatch: $Name" }
    Get-FileHash -Algorithm SHA256 -LiteralPath $out | Out-Host
    return $out
}
function Expand-Gzip([string]$InFile, [string]$OutFile) {
    $src = [IO.File]::OpenRead($InFile)
    try {
        $gzip = [IO.Compression.GZipStream]::new($src, [IO.Compression.CompressionMode]::Decompress)
        try {
            $dst = [IO.File]::Create($OutFile)
            try { $gzip.CopyTo($dst) } finally { $dst.Dispose() }
        } finally { $gzip.Dispose() }
    } finally { $src.Dispose() }
}
$modelGz = Get-PinnedFile "https://raw.githubusercontent.com/dkaraush/tinyasr/$pin/models/en-ru-uk.tzf.gz" 'model.tzf.gz' 'b3c9fc7d8f0270eaeae847dfb85d43e81450308f'
$vadGz = Get-PinnedFile "https://raw.githubusercontent.com/dkaraush/tinyasr/$pin/models/silero_vad.onnx.gz" 'vad.onnx.gz' 'a7c248644718ed29544de783889463a292995045'
$wav = Get-PinnedFile "https://raw.githubusercontent.com/ggml-org/whisper.cpp/$whisper/samples/jfk.wav" 'jfk.wav' '3184d372cd2f8b804d3a540c70ec50d927b335d2'
$model = Join-Path $FixtureDir 'model.tzf'
$vad = Join-Path $FixtureDir 'vad.onnx'
Expand-Gzip $modelGz $model
Expand-Gzip $vadGz $vad
Get-FileHash -Algorithm SHA256 -LiteralPath $model,$vad,$wav,$Exe | Out-Host
# The fixture is a public US presidential speech. Match key words, not
# punctuation: this is an inference smoke, not a WER or Russian acceptance.
$text = & $Exe $model $vad en $wav 2
if ($LASTEXITCODE -ne 0) { throw 'tinyasr process failed' }
$joined = $text -join ' '
Write-Host "Public fixture transcript: $joined"
if ($joined -notmatch '\bask\b' -or $joined -notmatch '\bcountry\b') {
    throw 'Speech smoke failed: expected key words absent'
}
Write-Host 'Real tinyasr CPU speech smoke PASS (English fixture only)'
# Verify real streaming through the Node supervisor with only RU and EN.
$samplePin = 'f86a51a04e5c9e6b82dc9f22c01ada4cb8c40c5f'
$ruWav = Get-PinnedFile "https://raw.githubusercontent.com/wudale/whisper-asr-server/$samplePin/samples/ru.wav" 'ru.wav' 'fbd554f6bbfd015510eb1275fd707d7475008e6a'
node "$PSScriptRoot/stream-smoke.mjs" $Exe $model $vad $wav $ruWav
if ($LASTEXITCODE -ne 0) { throw 'Real streaming smoke failed' }
