# CI-only supplemental production-launcher transport acceptance.
# Intentionally not wired into existing workflows until independently reviewed.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'CI-only acceptance' }
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Disposable GitHub-hosted runner required' }
if ($env:DRM_R1_DISPOSABLE_ACL_PROBE -ne 'approved') { throw 'Explicit disposable ACL probe approval required' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $repo
python tools/sandbox-compat/prepare_production_stdio_fixture.py
if ($LASTEXITCODE -ne 0) { throw 'Upstream source injection failed' }

cargo +1.100.1 build --release --locked --offline --manifest-path tools/llama-native/Cargo.toml --features reference-fixture --bin drm-stdio-fixture-worker
if ($LASTEXITCODE -ne 0) { throw 'Test worker build failed' }
cargo +1.100.1 build --release --locked --offline --manifest-path tools/sandbox-compat/Cargo.toml -p sandboxrs-windows --features drm-native-fixture --bin drm-production-stdio-acceptance
if ($LASTEXITCODE -ne 0) { throw 'Production acceptance host build failed' }

$record = (python tools/sandbox-compat/stage_production_stdio.py | ConvertFrom-Json)
if ($LASTEXITCODE -ne 0 -or -not $record.stage) { throw 'Test staging failed' }
$env:DRM_STDIO_STAGE = $record.stage
$env:DRM_STDIO_WORKER_SHA256 = $record.worker_sha256
# Independent OS readback of *known* staging objects. This does not prove
# inheritance coverage or recovery of objects created after the snapshot.
$aclObjects = @('ro', 'rw', 'ro\drm-llama-worker.exe', 'ro\model.gguf')
$aclBefore = @{}
foreach ($object in $aclObjects) {
    $path = Join-Path $record.stage $object
    $aclBefore[$object] = (Get-Acl -LiteralPath $path -ErrorAction Stop).Sddl
}
$hostExe = Join-Path $repo 'tools/sandbox-compat/target/release/drm-production-stdio-acceptance.exe'
$exited = $false
try {
    $proc = Start-Process -FilePath $hostExe -PassThru -NoNewWindow
    $exited = $proc.WaitForExit(60000)
    if (-not $exited) { throw 'Production host did not exit; Job-wide teardown unknown; quarantine stage' }
    if ($proc.ExitCode -ne 0) { throw "Production acceptance failed with code $($proc.ExitCode); quarantine stage" }
    foreach ($object in $aclObjects) {
        $path = Join-Path $record.stage $object
        $after = (Get-Acl -LiteralPath $path -ErrorAction Stop).Sddl
        if ($after -cne $aclBefore[$object]) {
            throw "Independent ACL readback mismatch for $object; quarantine stage"
        }
    }
    Write-Output "production_stdio.acl_known_target_readback=pass"
    # Scope exit does not prove ACL restoration. Retain the stage even on success.
    Write-Warning "Transport passed; ACL restoration NOT VERIFIED. Retained stage: $($record.stage)"
    Write-Output "production_stdio.acl_rollback=not_run"
} catch {
    # Never delete a stage after an unresolved process scope / failed ACL cleanup.
    Write-Warning "Quarantined stage: $($record.stage). Windows hosted runner must be discarded."
    throw
}
