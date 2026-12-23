param(
    [Parameter(Mandatory=$true)][string]$Runtime,
    [Parameter(Mandatory=$true)][string]$Desktop,
    [Parameter(Mandatory=$true)][string]$Readme,
    [Parameter(Mandatory=$true)][string]$Output
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../../apps/desktop/src-tauri/src/portable_update.ps1')
if (Test-Path -LiteralPath $Output) { throw 'Output must not exist' }
$expected = @{
'drm-stdio-local-worker.exe'='5A83DCAEDCEBEF8C0F70E6415F00FEB8A80C4FB990ACB34538AE90EE6995294F'
'ggml-base.dll'='3818DD4A9B0229EEF7E8DC92B9F6F707C5DB1CB7BB0666F54A6D425410F84E27'
'ggml-cpu.dll'='A71694EE67C8C9021044DE54E2B1FB2F69BB0F2BAA8D4D986D3C0DA46F867BB6'
'ggml-vulkan.dll'='575950610A47FE19E47B14F7B8995B98E0B71D0D33E0F2C8A5C099463BD362F2'
'ggml.dll'='53703853183E37E420344EB5CDBDABDCA972D4784DE5E73DB57E9937FE5F3001'
'llama-common.dll'='128DD251B0E46E7C232AFA1981399491CDA4147D8499F135DB083D846C254C6B'
'llama.dll'='C910F8CFE43C9220E3F2E331AFBFDA45230910816B450EE33D10DB296FAF245D'
'drm-shaders.pack'='AD546C907B040D29A87D4D3C6B0F59BEE32DD4BAC4D17F3FD1936F645A20D003'
}
foreach ($name in $expected.Keys) { Assert-Hash (Join-Path $Runtime $name) $expected[$name] }
Assert-RegularFile $Desktop
Assert-RegularFile $Readme
New-Item -ItemType Directory -Path $Output | Out-Null
try {
    foreach ($name in $expected.Keys) { Copy-Item -LiteralPath (Join-Path $Runtime $name) -Destination (Join-Path $Output $name) }
    Copy-Item -LiteralPath $Desktop -Destination (Join-Path $Output 'drmLLMstudio.exe')
    Copy-Item -LiteralPath $Readme -Destination (Join-Path $Output 'README.md')
    ($script:PortableNames[0..2] + $script:RuntimeNames) | Sort-Object | ForEach-Object {
        "$((Get-FileHash -LiteralPath (Join-Path $Output $_) -Algorithm SHA256).Hash.ToLowerInvariant())  $_"
    } | Set-Content -Encoding ascii (Join-Path $Output 'SHA256SUMS.txt')
    Assert-PortableFiles $Output
    $null = Read-PortableManifest (Join-Path $Output 'SHA256SUMS.txt') -RequireReadme
    foreach ($name in $expected.Keys) { Assert-Hash (Join-Path $Output $name) $expected[$name] }
    Write-Host 'PASS pinned runtime packaging and manifest integrity'
} catch {
    Remove-Item -LiteralPath $Output -Recurse -Force
    throw
}
