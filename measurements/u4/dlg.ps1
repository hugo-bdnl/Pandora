# U4c : pilotage d'une boite de fichier native ouverte par le produit (drive.ps1 redonne le focus a la fenetre
# principale a chaque appel, ce qui envoie les frappes au produit et non a la boite).
# Usage : dlg.ps1 -Title "Save the game" -Keys "u4c-demo{ENTER}" [-Shot chemin.png]
param([string]$Title, [string]$Keys = "", [string]$Shot = "", [int]$WaitMs = 800)
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class D { [StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Rt,B; }
public delegate bool EnumProc(IntPtr h, IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
public static IntPtr Find(uint pid, string title) { IntPtr found = IntPtr.Zero;
  EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
    var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256); if (sb.ToString().StartsWith(title)) { found = h; return false; } return true; }, IntPtr.Zero);
  return found; }
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[void][D]::SetProcessDPIAware()
$pp = Get-Process -Name pandora | Select-Object -First 1
$h = [D]::Find([uint32]$pp.Id, $Title)
if ($h -eq [IntPtr]::Zero) { "boite introuvable : $Title"; exit 1 }
[void][D]::SetForegroundWindow($h); Start-Sleep -Milliseconds 500
if ($Keys -ne "") { [System.Windows.Forms.SendKeys]::SendWait($Keys); Start-Sleep -Milliseconds $WaitMs }
if ($Shot -ne "") {
  $p = Get-Process -Name pandora | Select-Object -First 1; $p.Refresh()
  $r = New-Object D+R; [void][D]::GetWindowRect($p.MainWindowHandle, [ref]$r)
  $w = $r.Rt - $r.L; $hh = $r.B - $r.T
  $bmp = New-Object System.Drawing.Bitmap $w, $hh; $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size); $bmp.Save($Shot); "shot $Shot ${w}x${hh}"
}
"ok"
