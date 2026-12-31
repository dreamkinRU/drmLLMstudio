# Fetch source only, not the multi-gigabyte model tree.
$ErrorActionPreference = 'Stop'
$pin = 'c2e03f26442ab2e4b9e14c3919a85eede2f86d84'
$dir = Join-Path $PSScriptRoot 'upstream'
function Git-Checked {
    & git @args
    if ($LASTEXITCODE -ne 0) { throw "Git failed: $LASTEXITCODE" }
}
if (-not (Test-Path -LiteralPath $dir)) {
    New-Item -ItemType Directory -Path $dir | Out-Null
    Git-Checked -C $dir init
    Git-Checked -C $dir remote add origin https://github.com/dkaraush/tinyasr.git
    Git-Checked -C $dir config remote.origin.promisor true
    Git-Checked -C $dir config remote.origin.partialclonefilter blob:none
    Git-Checked -C $dir sparse-checkout init --cone
    Git-Checked -C $dir sparse-checkout set src include
    Git-Checked -C $dir fetch --depth 1 --filter=blob:none origin $pin
    Git-Checked -C $dir checkout --detach FETCH_HEAD
}
$head = Git-Checked -C $dir rev-parse HEAD
if ($head -ne $pin) { throw "Unexpected tinyasr revision: $head" }
$dirty = Git-Checked -C $dir status --porcelain --untracked-files=all
if ($dirty) { throw 'tinyasr source is modified; refusing to build' }
if (Test-Path (Join-Path $dir 'models')) { throw 'Unexpected model checkout' }
if (-not (Test-Path (Join-Path $dir 'Cargo.toml'))) { throw 'Missing upstream manifest' }
Write-Host "tinyasr source verified: $head"
