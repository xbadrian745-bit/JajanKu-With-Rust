param([switch]$Release)

$ErrorActionPreference = 'Stop'
$LocalTrunk = Join-Path $PSScriptRoot 'target/build-tools/trunk/trunk.exe'
$Trunk = if (Test-Path -LiteralPath $LocalTrunk) { $LocalTrunk } else { 'trunk' }
Push-Location (Join-Path $PSScriptRoot 'crates/web')
try {
    if ($Release) { & $Trunk build --release } else { & $Trunk build }
    if ($LASTEXITCODE -ne 0) { throw 'Build frontend gagal.' }
} finally {
    Pop-Location
}
