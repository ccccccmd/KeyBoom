# Summarize an idle-wake-<pid>.csv next to its optional gpu-<pid>.csv.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$WakeFile)
$ErrorActionPreference = 'Stop'

function Get-IdleQuantile([double[]]$Values, [int]$Percent) {
    if (!$Values.Count) { return $null }
    $sorted = $Values | Sort-Object
    return @($sorted)[[Math]::Ceiling($Values.Count * $Percent / 100) - 1]
}

$file = Get-Item -LiteralPath $WakeFile
if ($file.Name -notmatch '^idle-wake-(\d+)\.csv$') { throw 'Expected idle-wake-<pid>.csv' }
$gpuPath = Join-Path $file.DirectoryName "gpu-$($Matches[1]).csv"
$gpu = @(if (Test-Path -LiteralPath $gpuPath) { Import-Csv -LiteralPath $gpuPath })
foreach ($set in (Import-Csv -LiteralPath $file.FullName | Group-Object policy)) {
    $rows = $set.Group
    $first = $rows[0]
    $long = [long]$first.wait_ms -ge 60000
    $hits = @($rows | Where-Object { $_.submitted -eq '1' -and $_.submit_us -ne '' })
    $cycles = @($hits | Where-Object { [long]$_.wait_ms -lt 60000 })
    $init = @($rows | Where-Object { [int]$_.init_us -gt 0 })
    # Use the final 30 seconds of the long hold, after any one-shot release.
    # Counter samples must lie inside the interval. Missing GPU data stays blank.
    $samples = @()
    if ($long) {
        $samples = @($gpu | Where-Object {
            [long]$_.stamp_ms -ge ([long]$first.wake_ms - 30000) -and [long]$_.stamp_ms -lt [long]$first.wake_ms
        })
    }
    [pscustomobject]@{
        Policy = $set.Name
        Submitted = "$($hits.Count)/$($rows.Count)"
        Stale = ($rows | Measure-Object -Property stale -Sum).Sum
        LongIdlePrivateMiB = if ($long) { $first.private_idle_mib }
        LongIdleCommitMiB = if ($long) { $first.commit_idle_mib }
        LongIdlePresents = if ($long) { $first.idle_presents }
        LongIdleCpuMs = if ($long) { $first.idle_cpu_ms }
        LongIdleGpuSamples = $samples.Count
        LongIdleSharedMiB = if ($samples.Count) {
            [Math]::Round((Get-IdleQuantile $samples.shared_bytes 50) / 1MB, 3)
        }
        LongWakeSubmitUs = if ($long) { $first.submit_us }
        LongWakeReturnUs = if ($long) { $first.returned_us }
        AcceleratedHits = $cycles.Count
        AcceleratedSubmitP50Us = Get-IdleQuantile $cycles.submit_us 50
        AcceleratedSubmitP95Us = Get-IdleQuantile $cycles.submit_us 95
        AcceleratedSubmitMaxUs = Get-IdleQuantile $cycles.submit_us 100
        AcceleratedReturnP95Us = Get-IdleQuantile $cycles.returned_us 95
        AcceleratedReturnMaxUs = Get-IdleQuantile $cycles.returned_us 100
        DeviceInitP50Us = Get-IdleQuantile $init.init_us 50
    }
}
