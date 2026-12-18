[CmdletBinding()]
param(
  [ValidateSet("CPU","Vulkan")]
  [string]$Backend = "CPU"
)
$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "../..")).Path
$desktop = Join-Path $repo "apps/desktop"
$tauri = Join-Path $desktop "src-tauri"
$target = Join-Path $tauri "target"
$triple = "x86_64-pc-windows-msvc"
$workerName = "drm-stdio-local-worker-$triple.exe"
$workerDir = Join-Path $tauri "binaries"
$workerOut = Join-Path $workerDir $workerName

$dist = Join-Path $desktop "dist-local"

function Require-Command([string]$Name) {
  if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
    throw "Required command '$Name' not found. Install the Windows C++/Rust/Node build prerequisites first."
  }
}
foreach ($cmd in @("git","node","npm","python","rustup","cargo","cmake","ninja")) { Require-Command $cmd }
if (-not (Test-Path (Join-Path $repo ".git"))) { throw "Run from a Git checkout: $repo" }
if (-not (rustup toolchain list | Select-String -Quiet "1.100.1-x86_64-pc-windows-msvc")) {
  throw "Rust toolchain 1.100.1-x86_64-pc-windows-msvc is required. Install with: rustup toolchain install 1.100.1 --profile minimal"
}
if ($Backend -eq "Vulkan") {
  if (-not $env:VULKAN_SDK) { throw "Set VULKAN_SDK to the installed Vulkan SDK directory before building Vulkan." }
  if (-not (Test-Path (Join-Path $env:VULKAN_SDK "Bin/glslc.exe"))) { throw "VULKAN_SDK does not contain Bin/glslc.exe: $env:VULKAN_SDK" }
  if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin" }
  if (-not (Test-Path (Join-Path $env:LIBCLANG_PATH "libclang.dll"))) { throw "libclang.dll not found under LIBCLANG_PATH: $env:LIBCLANG_PATH" }
  $env:CMAKE_GENERATOR = "Ninja"
  $env:CMAKE_BUILD_PARALLEL_LEVEL = "1"
} else {
  $env:CMAKE_BUILD_PARALLEL_LEVEL = "4"
}
$env:CARGO_TARGET_DIR = $target
$env:GGML_CCACHE = "OFF"
$env:GGML_NATIVE = "OFF"
$env:LLAMA_BUILD_SHARED_LIBS = "0"

Write-Host "== drmLLMstudio local build ==" -ForegroundColor Cyan
Write-Host "Backend: $Backend"
Write-Host "Repository: $repo"
Write-Host "Commit: $(& git -C $repo rev-parse HEAD)"
Write-Host "Building native GGUF worker..."
Push-Location $repo
try {
  $features = if ($Backend -eq "Vulkan") { "local-worker,vulkan" } else { "local-worker" }
  cargo +1.100.1 build --manifest-path tools/llama-native/Cargo.toml --release --locked --features $features --bin drm-stdio-local-worker
  if ($LASTEXITCODE -ne 0) { throw "Native worker build failed: $LASTEXITCODE" }
  New-Item -ItemType Directory -Force $workerDir | Out-Null
  $builtWorker = Join-Path $target "release/drm-stdio-local-worker.exe"
  if (-not (Test-Path $builtWorker)) { throw "Native worker output missing: $builtWorker" }
  Copy-Item -Force $builtWorker $workerOut

  Write-Host "Installing locked frontend dependencies..."
  Push-Location $desktop
  try {
    npm ci
    if ($LASTEXITCODE -ne 0) { throw "npm ci failed: $LASTEXITCODE" }
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend build failed: $LASTEXITCODE" }
    python scripts/make_icon.py
    if ($LASTEXITCODE -ne 0) { throw "Icon generation failed: $LASTEXITCODE" }
    Write-Host "Building Portable executable..."
    Push-Location src-tauri
    try {
      cargo +1.100.1 build --release --locked
      if ($LASTEXITCODE -ne 0) { throw "Portable desktop build failed: $LASTEXITCODE" }
    } finally { Pop-Location }
  } finally { Pop-Location }

  $portable = Join-Path $dist "drmLLMstudio-Portable.zip"
  New-Item -ItemType Directory -Force $dist | Out-Null
  $folder = Join-Path $dist (".portable-stage-" + [guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory $folder | Out-Null
  try {
    Copy-Item (Join-Path $target "release/drmLLMstudio.exe") $folder
    Copy-Item $workerOut (Join-Path $folder "drm-stdio-local-worker.exe")
    Copy-Item (Join-Path $desktop "README.md") $folder
    @("drmLLMstudio.exe","drm-stdio-local-worker.exe") | ForEach-Object {
      $sha = (Get-FileHash (Join-Path $folder $_) -Algorithm SHA256).Hash.ToLowerInvariant()
      "$sha  $_"
    } | Set-Content -Encoding ascii (Join-Path $folder "SHA256SUMS.txt")
    Compress-Archive -Path (Join-Path $folder "*") -DestinationPath $portable -Force
  } finally { Remove-Item -LiteralPath $folder -Recurse -Force }
  $hash = (Get-FileHash $portable -Algorithm SHA256).Hash.ToLowerInvariant()
  "$hash  drmLLMstudio-Portable.zip" | Set-Content -Encoding ascii (Join-Path $dist "drmLLMstudio-Portable.zip.sha256")
  Write-Host ""
  Write-Host "BUILD COMPLETE" -ForegroundColor Green
  Write-Host "Portable ZIP: $portable"
  Write-Host "SHA256:       $hash"
  Write-Host "Backend:      $Backend (GPU execution still requires hardware acceptance)"
} finally { Pop-Location }
