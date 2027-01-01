# Measure only a synthetic, hidden run. The application excludes real input
# sources and does not register the normal global shortcuts in this mode.
[CmdletBinding()]
param([switch]$Quick)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    . .\scripts\env.ps1
    cargo build --locked --release --bin keyboom-desktop --features diagnostics --target-dir target/diagnostics
    if ($LASTEXITCODE) { throw 'Diagnostic build failed' }
    $exe = (Resolve-Path -LiteralPath 'target/diagnostics/release/keyboom-desktop.exe').Path
    $arg = if ($Quick) { '--idle-quick' } else { '--idle-bench' }
    New-Item -ItemType Directory -Force measurements | Out-Null
    $app = Start-Process -FilePath $exe -WindowStyle Hidden -ArgumentList $arg -PassThru
    Write-Output "KeyBoom $arg  PID $($app.Id)  SHA256 $((Get-FileHash -LiteralPath $exe).Hash)"
    if (!$Quick) {
        try { & "$PSScriptRoot/gpu.ps1" -ProcessId $app.Id }
        catch { Write-Warning "GPU counters unavailable. $($_.Exception.Message)" }
    }
    $app.WaitForExit()
    $csv = "measurements/idle-wake-$($app.Id).csv"
    if (Test-Path -LiteralPath $csv) {
        & "$PSScriptRoot/idle-report.ps1" -WakeFile $csv | Format-List
    }
    if ($app.ExitCode) { throw "Benchmark failed with exit code $($app.ExitCode)" }
} finally { Pop-Location }
