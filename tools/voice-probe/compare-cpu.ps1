# CI-only test assets. No product model download, shared cache or GPU runtime.
param(
    [Parameter(Mandatory=$true)][string]$TinyExe,
    [Parameter(Mandatory=$true)][string]$WorkDir
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$pin = 'c2e03f26442ab2e4b9e14c3919a85eede2f86d84'
$whisper = '96ec4d9823e9d0211944172da35f9f29134af990'
$samplePin = 'f86a51a04e5c9e6b82dc9f22c01ada4cb8c40c5f'
$hfPin = '0b364b566045a405be7225ee1e415a073e04da77'
$baseHash = '60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe'
$expectedExe = '85B4AF39431B216687434AF82150EEA7AB63BA19E7D901BA05A4700373A4E157'
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $TinyExe).Hash -ne $expectedExe) { throw 'Prior tinyasr artifact SHA256 mismatch' }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
$WorkDir = (Resolve-Path -LiteralPath $WorkDir).Path
$TinyExe = (Resolve-Path -LiteralPath $TinyExe).Path
function Assert-Native([string]$Step) {
    if ($LASTEXITCODE -ne 0) { throw "$Step failed: exit $LASTEXITCODE" }
}
function Get-PinnedFile([string]$Url,[string]$Name,[string]$Blob) {
    $out = Join-Path $WorkDir $Name
    Invoke-WebRequest -Uri $Url -OutFile $out -UseBasicParsing -TimeoutSec 120
    $actual = & git hash-object --no-filters -- $out
    Assert-Native 'Git blob hash'
    if ($actual -ne $Blob) { throw "Git blob mismatch: $Name" }
    return $out
}
function Expand-Gzip([string]$InFile,[string]$Name) {
    $out = Join-Path $WorkDir $Name
    $src = [IO.File]::OpenRead($InFile)
    try {
        $gzip = [IO.Compression.GZipStream]::new($src,[IO.Compression.CompressionMode]::Decompress)
        try {
            $dst = [IO.File]::Create($out)
            try { $gzip.CopyTo($dst) } finally { $dst.Dispose() }
        } finally { $gzip.Dispose() }
    } finally { $src.Dispose() }
    return $out
}
# Fetch only exact whisper.cpp source; compile into new runner-temp directory.
$src = Join-Path $WorkDir 'whisper-src'
$build = Join-Path $WorkDir 'whisper-build'
git init $src
Assert-Native 'git init'
git -C $src remote add origin https://github.com/ggml-org/whisper.cpp.git
Assert-Native 'git remote'
git -C $src fetch --depth 1 origin $whisper
Assert-Native 'git fetch'
git -C $src checkout --detach FETCH_HEAD
Assert-Native 'git checkout'
if ((git -C $src rev-parse HEAD) -ne $whisper) { throw 'Whisper source pin mismatch' }
cmake -S $src -B $build -G 'Visual Studio 17 2022' -A x64 -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_VULKAN=OFF -DGGML_CUDA=OFF -DGGML_OPENMP=OFF -DWHISPER_BUILD_EXAMPLES=ON -DWHISPER_BUILD_TESTS=OFF -DWHISPER_SDL2=OFF
Assert-Native 'Whisper CPU configure'
cmake --build $build --config Release --target whisper-cli --parallel 2
Assert-Native 'Whisper CPU compile'
$whisperExe = Join-Path $build 'bin/Release/whisper-cli.exe'
if (!(Test-Path -LiteralPath $whisperExe -PathType Leaf)) { throw 'Whisper executable missing' }
# Public test-only weights. Git blob or SHA-256 verified before use.
$enru = Expand-Gzip (Get-PinnedFile "https://raw.githubusercontent.com/dkaraush/tinyasr/$pin/models/en-ru-uk.tzf.gz" 'en-ru-uk.tzf.gz' 'b3c9fc7d8f0270eaeae847dfb85d43e81450308f') 'en-ru-uk.tzf'
$de = Expand-Gzip (Get-PinnedFile "https://raw.githubusercontent.com/dkaraush/tinyasr/$pin/models/fr-de.tzf.gz" 'fr-de.tzf.gz' '12ade73014b8d33d2b7b12fa23b8e8fd5e9180e0') 'fr-de.tzf'
$vad = Expand-Gzip (Get-PinnedFile "https://raw.githubusercontent.com/dkaraush/tinyasr/$pin/models/silero_vad.onnx.gz" 'vad.onnx.gz' 'a7c248644718ed29544de783889463a292995045') 'vad.onnx'
$base = Join-Path $WorkDir 'ggml-base.bin'
Invoke-WebRequest -Uri "https://huggingface.co/ggerganov/whisper.cpp/resolve/$hfPin/ggml-base.bin" -OutFile $base -UseBasicParsing -TimeoutSec 180
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $base).Hash -ne $baseHash) { throw 'Whisper model SHA256 mismatch' }
$enWav = Get-PinnedFile "https://raw.githubusercontent.com/ggml-org/whisper.cpp/$whisper/samples/jfk.wav" 'en.wav' '3184d372cd2f8b804d3a540c70ec50d927b335d2'
$ruWav = Get-PinnedFile "https://raw.githubusercontent.com/wudale/whisper-asr-server/$samplePin/samples/ru.wav" 'ru.wav' 'fbd554f6bbfd015510eb1275fd707d7475008e6a'
$deWav = Get-PinnedFile "https://raw.githubusercontent.com/wudale/whisper-asr-server/$samplePin/samples/de.wav" 'de.wav' '13addc2cd885b8eb70b86e951807f15720651f6d'
$manifest = @{
    tinyExe=$TinyExe; vad=$vad; whisperExe=$whisperExe; whisperModel=$base
    whisperMode='cpu'; threads=2
    samples=@(
        @{id='en-jfk';lang='en';wav=$enWav;tinyModel=$enru;reference='And so my fellow Americans ask not what your country can do for you ask what you can do for your country'}
        @{id='ru-example';lang='ru';wav=$ruWav;tinyModel=$enru;referencePrefix='Здравствуйте это тест системы распознавания речи'}
        @{id='de-example';lang='de';wav=$deWav;tinyModel=$de;referencePrefix='Hallo dies ist ein Test des Spracherkennungssystems'}
    )
}
$manifestPath = Join-Path $WorkDir 'manifest.json'
$manifest | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 $manifestPath
$report = Join-Path $WorkDir 'comparison.json'
node "$PSScriptRoot/benchmark.mjs" $manifestPath | Set-Content -Encoding utf8 $report
Assert-Native 'ASR comparison'
$result = Get-Content -Raw -Encoding utf8 $report | ConvertFrom-Json
if ($result.rows.Count -ne 3) { throw 'Missing comparison rows' }
foreach ($row in $result.rows) {
    if ($row.tinyasr.hypothesisWords -eq 0 -or $row.whisper.hypothesisWords -eq 0 -or $null -eq $row.tinyasr.compute) { throw "No speech or compute metrics: $($row.id)" }
}
# Print only aggregate scores and fingerprints, never raw transcript text.
Get-Content -Raw -Encoding utf8 $report | Out-Host
Get-FileHash -Algorithm SHA256 -LiteralPath $whisperExe | Out-Host
Copy-Item -LiteralPath $whisperExe -Destination (Join-Path $WorkDir 'whisper-cli.exe')
Write-Host 'Both CPU engines returned speech for three public fixtures; prefix metrics are not full WER or physical acceptance.'
