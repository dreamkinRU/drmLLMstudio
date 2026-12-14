#requires -Version 5.1
<#
.SYNOPSIS
  Build drmLLMstudio local GGUF worker and a Windows NSIS diagnostic installer.
.DESCRIPTION
  Mirrors .github/workflows/desktop-candidate.yml. Does not publish a release,
  merge branches, relax security gates, or claim graphical/GPU acceptance.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\tools\engineering\build-windows-installer.ps1
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\tools\engineering\build-windows-installer.ps1 -CpuOnly
#>
[CmdletBinding()]
param(
  [switch]$CpuOnly,
  [switch]$SkipTests,
  [string]$NativeTargetDir = '',
  [string]$VulkanSdkDir = '',
  [string]$LlvmBinDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$scriptPath = $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path (Split-Path -Parent $scriptPath) '..\..')).Path
$desktop = Join-Path $repo 'apps\desktop'
$tauri = Join-Path $desktop 'src-tauri'
$native = Join-Path $repo 'tools\llama-native'
$manifest = Join-Path $repo '.github\ci\environment.json'
$pin = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json

function Fail([string]$reason, [string]$hint) {
  throw ($reason + [Environment]::NewLine + $hint)
}
function Require-Command([string]$name, [string]$hint) {
  if (-not (Get-Command $name -ErrorAction SilentlyContinue)) {
    Fail "Missing required executable: $name" $hint
  }
}
function Invoke-Checked([string]$description, [scriptblock]$command) {
  Write-Host "== $description ==" -ForegroundColor Cyan
  & $command
  if ($LASTEXITCODE -ne 0) {
    throw "$description failed: exit code $LASTEXITCODE"
  }
}

if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitOperatingSystem) {
  Fail 'This build requires 64-bit Windows 10/11.' 'Use a Windows x64 development machine.'
}
Require-Command 'git.exe' 'Install Git for Windows and open a new PowerShell terminal.'
Require-Command 'node.exe' ('Install Node.js ' + $pin.node + ' (the version pinned in .github/ci/environment.json).')
Require-Command 'npm.cmd' 'Install npm with Node.js.'
Require-Command 'python.exe' 'Install Python 3 and add it to PATH.'
Require-Command 'rustup.exe' 'Install rustup for the x86_64-pc-windows-msvc toolchain.'
Require-Command 'cargo.exe' 'Install Rust via rustup.'
Require-Command 'cmake.exe' 'Install CMake and add it to PATH.'
Require-Command 'ninja.exe' 'Install Ninja and add it to PATH.'
Require-Command 'cl.exe' 'Open x64 Native Tools Command Prompt for Visual Studio or run VsDevCmd.bat before PowerShell; install MSVC C++ and Windows SDK.'

$actualNode = (& node.exe --version).Trim().TrimStart('v')
if ($LASTEXITCODE -ne 0 -or $actualNode -ne [string]$pin.node) {
  Fail "Node.js version $actualNode is installed, expected $($pin.node)." 'Select the pinned Node.js version before continuing.'
}
$rustVersion = [string]$pin.rust.native.version
Invoke-Checked 'Verify pinned Rust toolchain' { & rustc.exe "+$rustVersion" --version }

if ([string]::IsNullOrWhiteSpace($LlvmBinDir)) {
  if ($env:LIBCLANG_PATH) { $LlvmBinDir = $env:LIBCLANG_PATH }
  else { $LlvmBinDir = 'C:\Program Files\LLVM\bin' }
}
$libclang = Join-Path $LlvmBinDir 'libclang.dll'
if (-not (Test-Path -LiteralPath $libclang -PathType Leaf)) {
  Fail "Missing $libclang" 'Install LLVM for Windows and pass -LlvmBinDir with its bin directory.'
}
$env:LIBCLANG_PATH = (Resolve-Path -LiteralPath $LlvmBinDir).Path

$features = 'local-worker'
if (-not $CpuOnly) {
  if ([string]::IsNullOrWhiteSpace($VulkanSdkDir)) {
    if ($env:VULKAN_SDK) { $VulkanSdkDir = $env:VULKAN_SDK }
    else { $VulkanSdkDir = 'C:\VulkanSDK\1.4.363.1' }
  }
  $compiler = Join-Path $VulkanSdkDir 'Bin\glslc.exe'
  if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
    Fail "Missing Vulkan shader compiler: $compiler" 'Install Vulkan SDK 1.4.363.1 or pass -VulkanSdkDir. Use -CpuOnly for a CPU build.'
  }
  $env:VULKAN_SDK = (Resolve-Path -LiteralPath $VulkanSdkDir).Path
  $env:PATH = (Join-Path $env:VULKAN_SDK 'Bin') + ';' + $env:PATH
  $features = 'local-worker,vulkan'
}

if ([string]::IsNullOrWhiteSpace($NativeTargetDir)) {
  # Keep the CMake/MSVC path short to avoid compiler PDB path-length errors.
  $NativeTargetDir = Join-Path $env:USERPROFILE 'drm-vk-target'
}
New-Item -ItemType Directory -Force -Path $NativeTargetDir | Out-Null
$previousCargoTarget = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')
$env:CARGO_TARGET_DIR = (Resolve-Path -LiteralPath $NativeTargetDir).Path
$env:LLAMA_BUILD_SHARED_LIBS = '0'
$env:GGML_CCACHE = 'OFF'
$env:GGML_NATIVE = 'OFF'
$env:CMAKE_GENERATOR = 'Ninja'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '1'

$revision = (& git.exe -C $repo rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Cannot determine Git revision; clone the repository first.' }
$dirty = @(& git.exe -C $repo status --porcelain)
if ($LASTEXITCODE -ne 0) { throw 'Cannot determine Git worktree status.' }
Write-Host "Building $revision (features: $features; target: $env:CARGO_TARGET_DIR)" -ForegroundColor Cyan
if ($dirty.Count -gt 0) {
  Write-Warning 'Working tree is dirty: this build cannot be identified only by commit SHA.'
}

Push-Location $repo
try {
  Invoke-Checked 'Build actual local GGUF worker' {
    & cargo.exe "+$rustVersion" build --manifest-path (Join-Path $native 'Cargo.toml') --release --locked --features $features --bin drm-stdio-local-worker
  }
  $worker = Join-Path $env:CARGO_TARGET_DIR 'release\drm-stdio-local-worker.exe'
  if (-not (Test-Path -LiteralPath $worker -PathType Leaf)) { throw "Native worker not found: $worker" }
  $binaryDir = Join-Path $tauri 'binaries'
  New-Item -ItemType Directory -Force -Path $binaryDir | Out-Null
  Copy-Item -LiteralPath $worker -Destination (Join-Path $binaryDir 'drm-stdio-local-worker-x86_64-pc-windows-msvc.exe') -Force
  # The native CMake target uses a short directory; restore Cargo's normal
  # target before Tauri so its NSIS output lands in src-tauri/target.
  if ($null -eq $previousCargoTarget) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue }
  else { $env:CARGO_TARGET_DIR = $previousCargoTarget }

  Push-Location $desktop
  try {
    Invoke-Checked 'Install locked frontend packages' { & npm.cmd ci --prefer-offline }
    Invoke-Checked 'Build frontend' { & npm.cmd run build }
    Invoke-Checked 'Prepare Windows icon' { & python.exe scripts/make_icon.py }
  }
  finally { Pop-Location }

  if (-not $SkipTests) {
    Invoke-Checked 'Test Tauri native components' {
      & cargo.exe "+$rustVersion" test --manifest-path (Join-Path $tauri 'Cargo.toml') --release --locked
    }
  }

  Push-Location $desktop
  try {
    Invoke-Checked 'Package NSIS installer' {
      & npm.cmd exec --yes '--package=@tauri-apps/cli@2.8.4' -- tauri build --bundles nsis
    }
  }
  finally { Pop-Location }

  $installerDir = Join-Path $tauri 'target\release\bundle\nsis'
  $installers = @(Get-ChildItem -LiteralPath $installerDir -Filter '*.exe' -File -ErrorAction Stop)
  if ($installers.Count -ne 1) { throw "Expected one NSIS setup; found $($installers.Count)." }
  $setup = $installers[0]
  $digest = (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
  Write-Host "NSIS installer: $($setup.FullName)" -ForegroundColor Green
  Write-Host "SHA256: $digest"
  Write-Host "Commit: $revision"
  Write-Warning 'Build complete. Windows graphical Send/Stop/SQLite and RX 7800 XT Vulkan offload are NOT YET PRODUCT-ACCEPTED.'
}
finally {
  if ($null -eq $previousCargoTarget) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue }
  else { $env:CARGO_TARGET_DIR = $previousCargoTarget }
  Pop-Location
}
