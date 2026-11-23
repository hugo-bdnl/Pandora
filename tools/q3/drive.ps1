# Pilotage du produit pour la campagne Q3 (adapté de measurements/r3/drive1080.ps1, lot R3e).
# Usage : drive.ps1 -ProcId PID -Do "click:x:y;wait:ms;shot:chemin;move:x:y;wheel:n[:ms];drag:x:y:dx:steps;type:t;keys:k" [-Close]
# Place la fenetre du processus PID au premier plan, zone client 1920 x 1080 en (0, 0), puis joue les gestes ; les
# coordonnees sont relatives a la zone client. -Close : ferme la fenetre a la fin (CloseMainWindow), attend la sortie.
# Garde (code 6, AUCUN geste) avant chaque geste : le processus n'a pas quitte, sa fenetre est au premier plan, sa zone client
# fait 1920 x 1080, et le point vise (curseur pour molette/clavier) appartient a une fenetre du processus.
# Code de sortie : 0 ok, 3 fenetre introuvable, 4 le produit ne s'est pas ferme dans les 30 s, 5 geste inconnu, 6 garde.
param([Parameter(Mandatory = $true)][int]$ProcId, [string]$Do = "", [switch]$Close)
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
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, int flags, int extra); }
"@
[void][W]::SetProcessDPIAware()
$script:dragging = $false
# Refus : relache le bouton gauche si un glisser est en cours, puis sort (code 6) sans autre geste.
function Refuse($why) { if ($script:dragging) { [W]::mouse_event(4, 0, 0, 0, 0); $script:dragging = $false }; Write-Output "garde : $why"; exit 6 }
# Garde avant un geste. $mode : "point" (point ecran $sx,$sy), "cursor" (position courante du curseur), "none" (processus seulement).
function Guard($mode, $sx, $sy) {
  if ($p.HasExited) { Refuse "processus termine" }
  if ($mode -eq "none") { return }
  if ([W]::GetForegroundWindow().ToInt64() -ne $h.ToInt64()) { Refuse "fenetre du produit non au premier plan (premier plan 0x$([W]::GetForegroundWindow().ToString('X')), produit 0x$($h.ToString('X')))" }
  $cr = New-Object W+R; [void][W]::GetClientRect($h, [ref]$cr)
  if ($cr.Rt -ne 1920 -or $cr.B -ne 1080) { Refuse "zone client $($cr.Rt)x$($cr.B) au lieu de 1920x1080" }
  $pt = New-Object W+P
  if ($mode -eq "cursor") { [void][W]::GetCursorPos([ref]$pt) } else { $pt.X = [int]$sx; $pt.Y = [int]$sy }
  $w = [W]::WindowFromPoint($pt); $owner = [uint32]0
  [void][W]::GetWindowThreadProcessId($w, [ref]$owner)
  if ($owner -ne $ProcId) { Refuse "le point ($($pt.X),$($pt.Y)) n'appartient pas au produit (pid $owner)" }
}
function Click($x, $y) { Guard "point" $x $y; [void][W]::SetCursorPos([int]$x, [int]$y); Start-Sleep -Milliseconds 150; Guard "point" $x $y; [W]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [W]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 400 }
function Drag($x0, $y0, $dx, $steps) { Guard "point" $x0 $y0; [void][W]::SetCursorPos([int]$x0, [int]$y0); Guard "point" $x0 $y0; $script:dragging = $true; [W]::mouse_event(2, 0, 0, 0, 0); for ($i = 1; $i -le $steps; $i++) { $x = $x0 + [int]($dx * $i / $steps); Guard "point" $x $y0; [void][W]::SetCursorPos([int]$x, [int]$y0); Start-Sleep -Milliseconds 16 }; [W]::mouse_event(4, 0, 0, 0, 0); $script:dragging = $false }

$p = Get-Process -Id $ProcId -ErrorAction SilentlyContinue
if (-not $p) { Write-Output "processus $ProcId introuvable"; exit 3 }
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 100 -and $h -eq [IntPtr]::Zero; $i++) { $p.Refresh(); $h = $p.MainWindowHandle; if ($h -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 100 } }
if ($h -eq [IntPtr]::Zero) { Write-Output "fenetre introuvable"; exit 3 }
$r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r)
$pt = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$pt)
[void][W]::SetWindowPos($h, [IntPtr]::new(-1), ($r.L - $pt.X), ($r.T - $pt.Y), 0, 0, 0x0001)   # topmost, zone client en (0, 0)
# Premier plan : Windows refuse parfois SetForegroundWindow a un processus sans entree recente ; une frappe d'Alt (sans effet
# sur le produit) leve ce verrou. Jusqu'a 5 essais ; ensuite la garde du premier geste refuse (code 6) si ce n'est pas obtenu.
Guard "none"
for ($i = 0; $i -lt 5; $i++) {
  Guard "none"
  [W]::keybd_event(0x12, 0, 0, 0); [W]::keybd_event(0x12, 0, 2, 0)
  [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 400
  if ([W]::GetForegroundWindow().ToInt64() -eq $h.ToInt64()) { break }
}
$c = New-Object W+R; [void][W]::GetClientRect($h, [ref]$c)
$pt = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$pt)
Write-Output "pid=$ProcId client=$($c.Rt)x$($c.B) origin=$($pt.X),$($pt.Y)"
$L = $pt.X; $T = $pt.Y
foreach ($step in $Do.Split(";")) {
  if ($step -eq "") { continue }
  $a = $step.Split(":", 2); $arg = if ($a.Count -gt 1) { $a[1] } else { "" }
  switch ($a[0]) {
    "click" { $xy = $arg.Split(":"); Click ($L + [int]$xy[0]) ($T + [int]$xy[1]) }
    "move"  { $xy = $arg.Split(":"); Guard "point" ($L + [int]$xy[0]) ($T + [int]$xy[1]); [void][W]::SetCursorPos($L + [int]$xy[0], $T + [int]$xy[1]); Start-Sleep -Milliseconds 300 }
    "wheel" { $v = $arg.Split(":"); $n = [int]$v[0]; $ms = if ($v.Count -gt 1) { [int]$v[1] } else { 120 }; for ($i = 0; $i -lt [math]::Abs($n); $i++) { Guard "cursor"; [W]::mouse_event(0x800, 0, 0, [math]::Sign($n) * 120, 0); Start-Sleep -Milliseconds $ms } }
    "drag"  { $v = $arg.Split(":"); Drag ($L + [int]$v[0]) ($T + [int]$v[1]) ([int]$v[2]) ([int]$v[3]) }
    "type"  { Guard "cursor"; [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "keys"  { Guard "cursor"; [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 300 }
    "wait"  { $left = [int]$arg; while ($left -gt 0) { Guard "none"; $d = [math]::Min(500, $left); Start-Sleep -Milliseconds $d; $left -= $d } }
    "shot"  { Guard "cursor"; $bmp = New-Object System.Drawing.Bitmap 1920, 1080; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($L, $T, 0, 0, $bmp.Size); $bmp.Save($arg); $g.Dispose(); $bmp.Dispose(); Write-Output "shot $arg" }
    default { Write-Output "geste inconnu : $($a[0])"; exit 5 }
  }
}
if ($Close) {
  Guard "none"
  [void]$p.CloseMainWindow()
  if ($p.WaitForExit(30000)) { Write-Output "exit=$($p.ExitCode)" } else { Write-Output "no clean exit"; exit 4 }
}
exit 0
