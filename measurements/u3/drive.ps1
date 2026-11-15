# U3g : pilotage d'ecran du produit (controle visuel, plan U3 § 6.3). Meme technique que measurements/u2/run_u2.ps1 et
# measurements/r3/run_r3.ps1 (SetCursorPos, mouse_event, SendKeys, CopyFromScreen), mais en pas a pas : le produit
# reste lance entre deux appels.
# Usage : drive.ps1 -Action start [-Exe ...] | stop | do -Do "click:x:y;wait:500;type:texte;keys:{ENTER};shot:chemin.png;move:x:y;wheel:n"
# Les coordonnees sont relatives au coin haut-gauche de la fenetre du produit.
param([string]$Action, [string]$Do = "", [string]$Exe = "D:\Projects\Pandora\target\release\pandora.exe", [string]$Root = "D:\Projects\Pandora", [string]$Metrics = "")
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Rt,B; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(int f, int x, int y, int d, int e);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[void][W]::SetProcessDPIAware()
function Click($x,$y){ [void][W]::SetCursorPos([int]$x,[int]$y); Start-Sleep -Milliseconds 150; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 60; [W]::mouse_event(4,0,0,0,0); Start-Sleep -Milliseconds 400 }
if ($Action -eq "start") {
  $argv = @("--root",$Root); if ($Metrics -ne "") { $argv += @("--metrics",$Metrics) }
  $p = Start-Process -FilePath $Exe -ArgumentList $argv -PassThru
  Start-Sleep -Seconds 9; $p.Refresh(); "pid=$($p.Id) title=$($p.MainWindowTitle)"; exit 0
}
$p = Get-Process -Name pandora -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { "pas de processus pandora"; exit 1 }
$p.Refresh(); $h = $p.MainWindowHandle
if ($Action -eq "stop") { [void]$p.CloseMainWindow(); if ($p.WaitForExit(20000)) { "exit=$($p.ExitCode)" } else { "no clean exit" }; exit 0 }
[void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 300
$r = New-Object W+R; [void][W]::GetWindowRect($h,[ref]$r); $L=$r.L; $T=$r.T
foreach ($step in $Do.Split(";")) {
  if ($step -eq "") { continue }
  $a = $step.Split(":", 2); $arg = if ($a.Count -gt 1) { $a[1] } else { "" }
  switch ($a[0]) {
    "click" { $xy = $arg.Split(":"); Click ($L+[int]$xy[0]) ($T+[int]$xy[1]) }
    "move"  { $xy = $arg.Split(":"); [void][W]::SetCursorPos($L+[int]$xy[0], $T+[int]$xy[1]); Start-Sleep -Milliseconds 300 }
    "wheel" { $n=[int]$arg; for($i=0;$i -lt [math]::Abs($n);$i++){ [W]::mouse_event(0x800,0,0,[math]::Sign($n)*120,0); Start-Sleep -Milliseconds 100 } }
    "type"  { [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "keys"  { [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "wait"  { Start-Sleep -Milliseconds ([int]$arg) }
    "shot"  { [void][W]::GetWindowRect($h,[ref]$r); $w=$r.Rt-$r.L; $hh=$r.B-$r.T; $bmp=New-Object System.Drawing.Bitmap $w,$hh; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L,$r.T,0,0,$bmp.Size); $bmp.Save($arg); "shot $arg ${w}x${hh}" }
  }
}
