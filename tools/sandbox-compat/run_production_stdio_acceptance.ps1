# CI-only supplemental production-launcher transport acceptance.
# Intentionally not wired into existing workflows until independently reviewed.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'CI-only acceptance' }
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Disposable GitHub-hosted runner required' }
if ($env:DRM_R1_DISPOSABLE_ACL_PROBE -ne 'approved') { throw 'Explicit disposable ACL probe approval required' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $repo
# Source injection is a one-shot operation performed by the workflow BEFORE
# this script. Re-injecting must remain forbidden (hash-locked provenance).
$copyPairs = @(
    @('native_file_identity.rs', 'drm_native_file_identity.rs'),
    @('native_acl_transaction.rs', 'drm_native_acl_transaction.rs'),
    @('production_stdio_acceptance.rs', 'drm_production_stdio_acceptance.rs'),
    @('production_stdio_acceptance_bin.rs', '..\..\bin\drm-production-stdio-acceptance.rs')
)
foreach ($pair in $copyPairs) {
    $reviewed = Join-Path $repo ('tools/sandbox-compat/' + $pair[0])
    $target = Join-Path $repo ('tools/sandbox-compat/upstream/src/backend/appcontainer/' + $pair[1])
    if (-not (Test-Path -LiteralPath $reviewed -PathType Leaf) -or
        -not (Test-Path -LiteralPath $target -PathType Leaf)) {
        throw 'Pre-injected native candidate missing; do not retry injector'
    }
    if ((Get-FileHash -LiteralPath $reviewed -Algorithm SHA256).Hash -cne
        (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash) {
        throw 'Pre-injected native source differs from reviewed source'
    }
}
$launcher = Get-Content -LiteralPath (Join-Path $repo 'tools/sandbox-compat/upstream/src/backend/appcontainer/drm_production_launcher.rs') -Raw
foreach ($marker in @('PinnedLaunchFiles::verify', 'NativeAclTransaction::capture', '_acl_snapshot.restore_or_abort()', '_acl_snapshot.verify_profile_grants(&_acl_sid)')) {
    if (-not $launcher.Contains($marker)) { throw 'Production launcher native source was not prepared' }
}

cargo +1.100.1 build --locked --offline --manifest-path tools/llama-native/Cargo.toml --features reference-fixture --bin drm-stdio-fixture-worker
if ($LASTEXITCODE -ne 0) { throw 'Test worker build failed' }
cargo +1.100.1 build --locked --offline --manifest-path tools/sandbox-compat/Cargo.toml -p sandboxrs-windows --features drm-native-fixture --bin drm-production-stdio-acceptance
if ($LASTEXITCODE -ne 0) { throw 'Production acceptance host build failed' }

# Independent, separate disposable inheritance experiment; never normalize
# the actual acceptance stage or change its baseline to obtain a PASS.
$probe = Join-Path $env:RUNNER_TEMP ("drm-acl-inheritance-probe-" + $env:GITHUB_RUN_ID + "-" + $env:GITHUB_RUN_ATTEMPT)
if (Test-Path -LiteralPath $probe) { throw 'ACL probe path already exists' }
New-Item -ItemType Directory -Path $probe -ErrorAction Stop | Out-Null
$child = Join-Path $probe 'child'
New-Item -ItemType Directory -Path $child -ErrorAction Stop | Out-Null
$leaf = Join-Path $child 'leaf.txt'
[System.IO.File]::WriteAllText($leaf, 'disposable inheritance probe')
foreach ($path in @($probe, $child, $leaf)) {
    $original = Get-Acl -LiteralPath $path
    $before = $original.Sddl
    Set-Acl -LiteralPath $path -AclObject $original
    $after = (Get-Acl -LiteralPath $path).Sddl
    $bf = ([System.Security.AccessControl.RawSecurityDescriptor]::new($before)).ControlFlags
    $af = ([System.Security.AccessControl.RawSecurityDescriptor]::new($after)).ControlFlags
    Write-Output "r1.acl.noop_probe path=$path before=$bf after=$af exact_equal=$($before -ceq $after)"
}
# Retain the independent probe on the disposable runner, even on mismatch.

$record = (python tools/sandbox-compat/stage_production_stdio.py | ConvertFrom-Json)
if ($LASTEXITCODE -ne 0 -or -not $record.stage) { throw 'Test staging failed' }
$env:DRM_STDIO_STAGE = $record.stage
$env:DRM_STDIO_WORKER_SHA256 = $record.worker_sha256
# Independent OS readback includes the pre-existing RW descendants and stage
# root in addition to the known RO paths.
$aclObjects = @($record.stage)
$aclObjects += @(Get-ChildItem -LiteralPath $record.stage -Force -Recurse -ErrorAction Stop |
    ForEach-Object { $_.FullName } | Sort-Object -CaseSensitive)
$aclBefore = @{}
foreach ($path in $aclObjects) {
    $aclBefore[$path] = (Get-Acl -LiteralPath $path -ErrorAction Stop).Sddl
}
$hostExe = Join-Path $repo 'tools/sandbox-compat/target/debug/drm-production-stdio-acceptance.exe'
$exited = $false
try {
    foreach ($scenario in @('hardlink', 'external-hardlink', 'inventory', 'partial-grant', 'worker-digest', 'model-digest', 'precancel', 'build', 'success')) {
        $env:DRM_STDIO_SCENARIO = $scenario
        Write-Output "production_stdio.acl_scenario=$scenario"
        $proc = Start-Process -FilePath $hostExe -PassThru -NoNewWindow
        $exited = $proc.WaitForExit(60000)
        if (-not $exited) { throw 'Production host did not exit; Job-wide teardown unknown; quarantine stage' }
        if ($proc.ExitCode -ne 0) { throw "Production acceptance failed with code $($proc.ExitCode); quarantine stage" }
        $currentObjects = @($record.stage)
        $currentObjects += @(Get-ChildItem -LiteralPath $record.stage -Force -Recurse -ErrorAction Stop |
            ForEach-Object { $_.FullName } | Sort-Object -CaseSensitive)
        if (($aclObjects -join "`n") -cne ($currentObjects -join "`n")) {
            throw 'Independent ACL inventory changed; quarantine stage'
        }
        foreach ($path in $aclObjects) {
            $after = (Get-Acl -LiteralPath $path -ErrorAction Stop).Sddl
            if ($after -cne $aclBefore[$path]) {
                $beforeFlags = ([System.Security.AccessControl.RawSecurityDescriptor]::new($aclBefore[$path])).ControlFlags
                $afterFlags = ([System.Security.AccessControl.RawSecurityDescriptor]::new($after)).ControlFlags
                Write-Output "ACL control mismatch diagnostic: $path before=$beforeFlags after=$afterFlags"
                throw "Independent ACL readback mismatch for $path; quarantine stage"
            }
        }
        Write-Output "production_stdio.acl_scenario_readback=$scenario pass"
    }
    # Separate exclusive stage using the existing staging helper under a fresh
    # runner-temp child. Never reuse the nine-scenario stage.
    $isolated = Join-Path $env:RUNNER_TEMP ("drm-post-grant-" + $env:GITHUB_RUN_ID + "-" + $env:GITHUB_RUN_ATTEMPT)
    if (Test-Path -LiteralPath $isolated) { throw 'Post-grant stage parent exists' }
    New-Item -ItemType Directory -Path $isolated -ErrorAction Stop | Out-Null
    $savedTemp = $env:RUNNER_TEMP
    try {
        $env:RUNNER_TEMP = $isolated
        $fault = (python tools/sandbox-compat/stage_production_stdio.py | ConvertFrom-Json)
        if ($LASTEXITCODE -ne 0 -or -not $fault.stage) { throw 'Post-grant staging failed' }
    } finally { $env:RUNNER_TEMP = $savedTemp }
    $env:DRM_STDIO_STAGE = $fault.stage
    $env:DRM_STDIO_WORKER_SHA256 = $fault.worker_sha256
    $env:DRM_STDIO_SCENARIO = 'post-grant-rw'
    $faultBefore = @{}
    foreach ($item in @(Get-Item -LiteralPath $fault.stage) + @(Get-ChildItem -LiteralPath $fault.stage -Force -Recurse)) {
        $faultBefore[$item.FullName] = (Get-Acl -LiteralPath $item.FullName).Sddl
    }
    $stderr = Join-Path $isolated 'stderr.txt'
    $stdout = Join-Path $isolated 'stdout.txt'
    try {
        $proc = Start-Process -FilePath $hostExe -PassThru -NoNewWindow -RedirectStandardError $stderr -RedirectStandardOutput $stdout
        if (-not $proc.WaitForExit(60000)) {
            try { $proc.Kill(); if (-not $proc.WaitForExit(10000)) { throw 'Host exit unconfirmed' } }
            catch { throw 'Host termination unconfirmed; discard hosted runner; no cleanup' }
            throw 'Post-grant host timed out and was terminated; no acceptance'
        }
        $log = Get-Content -LiteralPath $stderr -Raw
        # Explicit fixture fatal exit; production abort remains unchanged.
        if ($proc.ExitCode -ne 73 -or $log -notmatch 'r1\.acl\.fixture_fatal_exit=73' -or $log -notmatch 'r1\.acl\.post_grant_rw_created=1 package_allow=(true|false)' -or
            $log -notmatch 'R1 native ACL transaction must quarantine stage:.*RW inventory changed after ACL snapshot') {
            throw 'Expected abort and inventory quarantine evidence missing'
        }
        $residual = Join-Path $fault.stage 'rw/post-grant-rw.marker'
        if (-not (Test-Path -LiteralPath $residual -PathType Leaf)) { throw 'Residual marker missing' }
        $residualAcl = Get-Acl -LiteralPath $residual
        $sidMatch = [regex]::Matches($log, 'r1\.acl\.fixture_package_hex=([0-9a-f]{80})')
        if ($sidMatch.Count -ne 1) { throw 'Missing unique fixture package identity' }
        $sidBytes = [Convert]::FromHexString($sidMatch[0].Groups[1].Value)
        $expectedSid = [System.Security.Principal.SecurityIdentifier]::new($sidBytes, 0)
        $raw = [System.Security.AccessControl.RawSecurityDescriptor]::new($residualAcl.Sddl)
        if ($null -eq $raw.DiscretionaryAcl) { throw 'Residual DACL absent' }
        $exact = @($raw.DiscretionaryAcl | Where-Object {
            $_.AceType -eq [System.Security.AccessControl.AceType]::AccessAllowed -and
            $_.SecurityIdentifier.Equals($expectedSid) -and $_.AccessMask -ne 0 -and
            -not ($_.AceFlags -band [System.Security.AccessControl.AceFlags]::InheritOnly)
        }).Count -gt 0
        $observed = [regex]::Matches($log, 'post_grant_rw_created=1 package_allow=(true|false)')
        if ($observed.Count -ne 1 -or $exact -ne ($observed[0].Groups[1].Value -eq 'true')) {
            throw 'Independent residual package ACE differs from pre-exit observation'
        }
        Write-Output "production_stdio.post_grant_residual_exact_package_allow=$exact"
        foreach ($path in $faultBefore.Keys) {
            $after = (Get-Acl -LiteralPath $path).Sddl
            if ($after -cne $faultBefore[$path]) { throw 'Known-target ACL mismatch; retain stage' }
        }
        Write-Output 'production_stdio.post_grant_fatal_denial_observed=pass'
    } finally {
        Write-Warning "Retained isolated stage (not access-isolated): $($fault.stage)"
        $env:DRM_STDIO_STAGE = $record.stage
        $env:DRM_STDIO_WORKER_SHA256 = $record.worker_sha256
    }
    [System.Environment]::SetEnvironmentVariable('DRM_STDIO_SCENARIO', $null, 'Process')
    Write-Output "production_stdio.acl_known_target_readback=pass"
    Write-Output "production_stdio.acl_recursive_inventory_readback=pass"
    # Scope exit does not prove ACL restoration. Retain the stage even on success.
    Write-Warning "Transport passed; ACL restoration NOT VERIFIED. Retained stage: $($record.stage)"
    Write-Output "production_stdio.acl_rollback=not_run"
} catch {
    # Never delete a stage after an unresolved process scope / failed ACL cleanup.
    Write-Warning "Quarantined stage: $($record.stage). Windows hosted runner must be discarded."
    throw
}
