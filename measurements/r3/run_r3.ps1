# R3e : copie de measurements/u2/run_u2.ps1, avec (1) le second glisser de rotation corrige (argument entier, pas texte),
# (2) --root pour lancer une copie de l'exe hors du depot, (3) le mode "plane" : scene statique tournee vers le plan galactique.
# Modes : manoeuvre | static | plane. Les coordonnees supposent la fenetre par defaut (1616 x 939 avec bordures).
param([string]$Exe, [string]$Metrics, [string]$Mode, [string]$ShotDir, [string]$Root = "D:\Projects\Pandora", [string]$PresentMode = "")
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
function Click($x,$y){ [void][W]::SetCursorPos($x,$y); Start-Sleep -Milliseconds 150; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 60; [W]::mouse_event(4,0,0,0,0); Start-Sleep -Milliseconds 400 }
function Wheel($n,$ms){ for($i=0;$i -lt [math]::Abs($n);$i++){ [W]::mouse_event(0x800,0,0,[math]::Sign($n)*120,0); Start-Sleep -Milliseconds $ms } }
function Drag($x0,$y0,$dx,$steps){ [void][W]::SetCursorPos($x0,$y0); [W]::mouse_event(2,0,0,0,0); for($i=1;$i -le $steps;$i++){ [void][W]::SetCursorPos($x0+[int]($dx*$i/$steps),$y0); Start-Sleep -Milliseconds 16 }; [W]::mouse_event(4,0,0,0,0) }
function Shot($r,$path){ $w=$r.Rt-$r.L; $hh=$r.B-$r.T; $bmp=New-Object System.Drawing.Bitmap $w,$hh; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L,$r.T,0,0,$bmp.Size); $bmp.Save($path) }
$argv = @("--root",$Root,"--metrics",$Metrics); if ($PresentMode -ne "") { $argv += @("--present-mode",$PresentMode) }
$p = Start-Process -FilePath $Exe -ArgumentList $argv -PassThru
Start-Sleep -Seconds 8
$p.Refresh(); $h=$p.MainWindowHandle; [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 500
$r = New-Object W+R; [void][W]::GetWindowRect($h,[ref]$r); $L=$r.L; $T=$r.T; $cx=$L+[int](($r.Rt-$r.L)/2); $cy=$T+[int](($r.B-$r.T)/2)+15
Click ($r.Rt-95) ($T+55)          # FR
Click $cx $cy                      # Terre
[void][W]::SetCursorPos($cx+300,$cy-200)
$t0 = Get-Date
if ($Mode -eq "static") { Start-Sleep -Seconds 45; Shot $r "$ShotDir\static.png" }
elseif ($Mode -eq "plane") {
  # Vue de depart : latitude galactique +34 deg. Une rotation de +138 deg autour du nord de l'ecliptique (pi rad par hauteur
  # d'ecran, orbit.rs::apply_drag) amene la visee a ~6 deg du centre galactique, latitude galactique ~ 0 (plan de la Galaxie).
  $hc = ($r.B-$r.T) - 39
  Drag ($cx+300) ($cy-200) ([int](-0.767*$hc)) 60
  [void][W]::SetCursorPos($cx+300,$cy-200)
  Start-Sleep -Seconds 45; Shot $r "$ShotDir\plane.png"
}
else {
  Click ($L+583) ($T+849)          # 1 an/s
  [void][W]::SetCursorPos($cx+300,$cy-200)
  Wheel 10 120                     # vers 400 km
  Shot $r "$ShotDir\m1-near.png"
  Wheel -100 150                   # vers 1e5 au
  Shot $r "$ShotDir\m2-far.png"
  Wheel 100 150                    # retour
  Drag ($cx+300) ($cy-200) 500 60  # rotation
  Drag ($cx+300) ($cy-200) ([int]-500) 60
  Click ($L+160) ($T+55); [System.Windows.Forms.SendKeys]::SendWait("Saturne"); Start-Sleep -Milliseconds 400; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
  Start-Sleep -Seconds 7
  Shot $r "$ShotDir\m3-saturne.png"
  $rest = 60 - ((Get-Date) - $t0).TotalSeconds; if ($rest -gt 0) { Start-Sleep -Seconds ([int]$rest) }
}
"elapsed $(((Get-Date)-$t0).TotalSeconds) s"
[void]$p.CloseMainWindow(); if ($p.WaitForExit(20000)) { "exit=$($p.ExitCode)" } else { "no clean exit" }
