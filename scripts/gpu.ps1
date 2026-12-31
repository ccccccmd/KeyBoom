param([int]$ProcessId)
$ErrorActionPreference='Stop'
if (-not $ProcessId) {
    $candidates = Get-Process -Name keyboom,keyboom-desktop -ErrorAction SilentlyContinue
    $processId = $candidates | Sort-Object StartTime | Select-Object -First 1 -ExpandProperty Id
    if(-not $ProcessId){throw 'Launch KeyBoom first or pass -ProcessId.'}
}
$process=Get-Process -Id $ProcessId
$desktop=Get-Process -Name dwm | Where-Object SessionId -eq $process.SessionId | Select-Object -First 1
$cat=[System.Diagnostics.PerformanceCounterCategory]::new('GPU Engine')
do {
    $engine=$cat.GetInstanceNames() | Where-Object { $_ -like "pid_${ProcessId}_*_engtype_3D" } | Select-Object -First 1
    if (-not $engine) {Start-Sleep -Seconds 1}
} while (-not $engine -and -not $process.HasExited)
if(-not $engine){throw 'No 3D engine'}
$mem=$engine -replace '_eng_\d+_engtype_3D$',''
$dwm=$engine -replace '^pid_\d+_',("pid_"+$desktop.Id+"_")
$procs=[Diagnostics.PerformanceCounterCategory]::new('Process')
$instance=$procs.GetInstanceNames() | Where-Object {
    if ($_ -eq $process.ProcessName -or $_ -like "$($process.ProcessName)#*") {
        $idCounter=[Diagnostics.PerformanceCounter]::new('Process','ID Process',$_)
        try { $idCounter.RawValue -eq $ProcessId } finally { $idCounter.Dispose() }
    }
} | Select-Object -First 1
if(-not $instance){throw 'Process counter instance not found'}
$pc=@(
  [Diagnostics.PerformanceCounter]::new("GPU Engine","Utilization Percentage",$engine)
  [Diagnostics.PerformanceCounter]::new("GPU Engine","Utilization Percentage",$dwm)
  [Diagnostics.PerformanceCounter]::new("GPU Process Memory","Shared Usage",$mem)
  [Diagnostics.PerformanceCounter]::new("GPU Process Memory","Dedicated Usage",$mem)
  [Diagnostics.PerformanceCounter]::new("Process","Working Set - Private",$instance)
  [Diagnostics.PerformanceCounter]::new("Process","ID Process",$instance)
)
$out=Join-Path $PSScriptRoot "..\measurements\gpu-$ProcessId.csv"
'stamp_ms,app_3d,dwm_3d,shared_bytes,dedicated_bytes,private_bytes' | Set-Content -LiteralPath $out -Encoding ascii
$pc | ForEach-Object { [void]$_.NextValue() }
try { while(-not $process.HasExited) {
   Start-Sleep -Milliseconds 1000
   if ($process.HasExited){break}
   $line=@([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
   try { foreach($counter in $pc){$line+=$counter.NextValue()} }
   catch {
       if($process.HasExited -or $engine -notin $cat.GetInstanceNames()){break}
       throw
   }
   if ($line[-1] -ne $ProcessId){break}
   ($line[0..5] -join ',') | Add-Content -LiteralPath $out -Encoding ascii
}} finally { $pc | ForEach-Object { $_.Dispose() } }
