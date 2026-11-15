# Pic d'engagement prive (PeakPagedMemorySize64) et d'ensemble de travail, 3 lancements de 12 s, zone client 1080p.
$env:PANDORA_MEASURE_SIZE = "1"
foreach ($i in 1..3) {
  $p = Start-Process -FilePath "D:\Projects\Pandora\target\release\pandora.exe" -ArgumentList @("--root","D:\Projects\Pandora") -PassThru
  Start-Sleep -Seconds 12; $p.Refresh()
  "run${i}: PeakPrivateCommit $([math]::Round($p.PeakPagedMemorySize64/1MB)) MB, PeakWorkingSet $([math]::Round($p.PeakWorkingSet64/1MB)) MB, now WorkingSet $([math]::Round($p.WorkingSet64/1MB)) MB"
  Stop-Process -Id $p.Id -Force; Start-Sleep -Seconds 2
}
