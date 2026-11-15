# R3 en 1080p : pilotage pas a pas, zone client 1920 x 1080 placee en (0,0) ; coordonnees relatives a la zone client.
# Usage : drive1080.ps1 -Action start [-Metrics DIR [-PresentMode m]] | stop | do -Do "click:x:y;wait:ms;shot:chemin;move:x:y;wheel:n[:ms];drag:x:y:dx:steps;type:t;keys:k"
param([string]$Action, [string]$Do = "", [string]$Exe = "D:\Projects\Pandora\target\release\pandora.exe", [string]$Root = "D:\Projects\Pandora", [string]$Metrics = "", [string]$PresentMode = "")
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Rt,B; }
[StructLayout(LayoutKind.Sequential)] public struct P { public int X,Y; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(int f, int x, int y, int d, int e);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[void][W]::SetProcessDPIAware()
function Click($x,$y){ [void][W]::SetCursorPos([int]$x,[int]$y); Start-Sleep -Milliseconds 150; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 60; [W]::mouse_event(4,0,0,0,0); Start-Sleep -Milliseconds 400 }
function Drag($x0,$y0,$dx,$steps){ [void][W]::SetCursorPos([int]$x0,[int]$y0); [W]::mouse_event(2,0,0,0,0); for($i=1;$i -le $steps;$i++){ [void][W]::SetCursorPos([int]($x0+[int]($dx*$i/$steps)),[int]$y0); Start-Sleep -Milliseconds 16 }; [W]::mouse_event(4,0,0,0,0) }
if ($Action -eq "start") {
  $env:PANDORA_MEASURE_SIZE = "1"
  $argv = @("--root",$Root); if ($Metrics -ne "") { $argv += @("--metrics",$Metrics) }; if ($PresentMode -ne "") { $argv += @("--present-mode",$PresentMode) }
  $p = Start-Process -FilePath $Exe -ArgumentList $argv -PassThru
  Start-Sleep -Seconds 8; $p.Refresh(); $h = $p.MainWindowHandle
  $r = New-Object W+R; [void][W]::GetWindowRect($h,[ref]$r); $pt = New-Object W+P; [void][W]::ClientToScreen($h,[ref]$pt)
  [void][W]::SetWindowPos($h,[IntPtr]::new(-1),($r.L-$pt.X),($r.T-$pt.Y),0,0,0x0001)   # topmost, zone client en (0,0)
  [void][W]::SetForegroundWindow($h); Start-Sleep -Seconds 1
  $c = New-Object W+R; [void][W]::GetClientRect($h,[ref]$c); $pt = New-Object W+P; [void][W]::ClientToScreen($h,[ref]$pt)
  "pid=$($p.Id) client=$($c.Rt)x$($c.B) origin=$($pt.X),$($pt.Y)"; exit 0
}
$p = Get-Process -Name pandora -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { "pas de processus pandora"; exit 1 }
$p.Refresh(); $h = $p.MainWindowHandle
if ($Action -eq "stop") { [void]$p.CloseMainWindow(); if ($p.WaitForExit(20000)) { "exit=$($p.ExitCode)" } else { "no clean exit" }; exit 0 }
[void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 300
$pt = New-Object W+P; [void][W]::ClientToScreen($h,[ref]$pt); $L=$pt.X; $T=$pt.Y
foreach ($step in $Do.Split(";")) {
  if ($step -eq "") { continue }
  $a = $step.Split(":", 2); $arg = if ($a.Count -gt 1) { $a[1] } else { "" }
  switch ($a[0]) {
    "click" { $xy = $arg.Split(":"); Click ($L+[int]$xy[0]) ($T+[int]$xy[1]) }
    "move"  { $xy = $arg.Split(":"); [void][W]::SetCursorPos($L+[int]$xy[0], $T+[int]$xy[1]); Start-Sleep -Milliseconds 300 }
    "wheel" { $v = $arg.Split(":"); $n=[int]$v[0]; $ms = if ($v.Count -gt 1) { [int]$v[1] } else { 120 }; for($i=0;$i -lt [math]::Abs($n);$i++){ [W]::mouse_event(0x800,0,0,[math]::Sign($n)*120,0); Start-Sleep -Milliseconds $ms } }
    "drag"  { $v = $arg.Split(":"); Drag ($L+[int]$v[0]) ($T+[int]$v[1]) ([int]$v[2]) ([int]$v[3]) }
    "type"  { [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "keys"  { [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "wait"  { Start-Sleep -Milliseconds ([int]$arg) }
    "shot"  { $bmp=New-Object System.Drawing.Bitmap 1920,1080; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($L,$T,0,0,$bmp.Size); $bmp.Save($arg); "shot $arg" }
  }
}
