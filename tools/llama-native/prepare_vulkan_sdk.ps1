# Pinned official SDK on disposable hosted CI only. No driver installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ARCH -ne 'X64') { throw 'CI x64 only' }
$version = '1.4.363.1'
$expected = 'c02932bd9a968b22d404536108adaacac908c081cd6b0113f5bfefc523dd0a6a'
$archive = Join-Path $env:RUNNER_TEMP "drm-sdk-download/vulkansdk-windows-X64-$version.exe"
$root = Join-Path $env:RUNNER_TEMP "drm-vulkan-sdk-$version"
New-Item -ItemType Directory -Force -Path (Split-Path $archive) | Out-Null
if (Test-Path $archive) {
    if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
        Remove-Item -LiteralPath $archive -Force
    }
}
if (-not (Test-Path $archive)) {
    $url = "https://sdk.lunarg.com/sdk/download/$version/windows/vulkansdk-windows-X64-$version.exe"
    Invoke-WebRequest -Uri $url -OutFile $archive -TimeoutSec 300
}
if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
    throw 'SDK SHA-256 mismatch; refusing execution'
}
Write-Host "SDK installer SHA256: $expected"
if (Test-Path $root) { throw 'SDK destination already exists' }
$p = Start-Process -FilePath $archive -ArgumentList @('--root', ('"' + $root + '"'), '--accept-licenses', '--default-answer', '--confirm-command', 'install', 'copy_only=1') -PassThru
if (-not $p.WaitForExit(300000)) {
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    throw 'SDK extraction deadline exceeded'
}
if ($p.ExitCode -ne 0) { throw "SDK copy-only failed: $($p.ExitCode)" }
foreach ($relative in @('Include/vulkan/vulkan.h', 'Lib/vulkan-1.lib', 'Bin/glslc.exe')) {
    if (-not (Test-Path (Join-Path $root $relative) -PathType Leaf)) { throw "Missing SDK component: $relative" }
}
"VULKAN_SDK=$root" >> $env:GITHUB_ENV
(Join-Path $root 'Bin') >> $env:GITHUB_PATH
& (Join-Path $root 'Bin/glslc.exe') --version
if ($LASTEXITCODE -ne 0) { throw 'glslc failed' }
