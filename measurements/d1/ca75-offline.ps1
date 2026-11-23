# CA-75 (ENF-13) volet D1 : Pandora fonctionne réseau coupé.
# Usage : couper le réseau, puis lancer ce script dans PowerShell depuis la racine du dépôt :
#   powershell -ExecutionPolicy Bypass -File measurements\d1\ca75-offline.ps1
# Le script lance le dossier portable, relève les connexions du processus toutes les 0,5 s pendant 60 s,
# puis attend que l'owner ferme Pandora. Sorties dans measurements\d1\ca75-<horodatage>\.
param(
    [string]$Portable = "D:\Projects\Pandora-portable\Pandora-0.0.0-q3",
    [int]$Seconds = 60
)
$ErrorActionPreference = "Stop"
$stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
$out = Join-Path $PSScriptRoot "ca75-$stamp"
New-Item -ItemType Directory -Path $out | Out-Null

$up = @(Get-NetAdapter -Physical | Where-Object Status -eq "Up" | Select-Object -ExpandProperty Name)
"adaptateurs actifs au départ : $($up -join ', ')" | Tee-Object -FilePath "$out\reseau.txt"
if ($up.Count -gt 0) { Write-Warning "Un adaptateur réseau est encore actif : le test n'est pas « réseau coupé »." }

$exe = Join-Path $Portable "pandora.exe"
if (-not (Test-Path $exe)) { throw "pandora.exe introuvable : $exe" }
$p = Start-Process -FilePath $exe -WorkingDirectory $Portable -PassThru `
     -RedirectStandardOutput "$out\stdout.txt" -RedirectStandardError "$out\stderr.txt"
$null = $p.Handle   # sans ce cache, ExitCode reste vide après WaitForExit (Start-Process -PassThru)
$inv = [System.Globalization.CultureInfo]::InvariantCulture
"PID $($p.Id), relevé des connexions pendant $Seconds s : utilise Pandora normalement (recherche, vitesse du temps)."

$rows = New-Object System.Collections.Generic.List[string]
$rows.Add("t_s,tcp,udp")
$t0 = Get-Date
while (((Get-Date) - $t0).TotalSeconds -lt $Seconds -and -not $p.HasExited) {
    $tcp = @(Get-NetTCPConnection -OwningProcess $p.Id -ErrorAction SilentlyContinue).Count
    $udp = @(Get-NetUDPEndpoint -OwningProcess $p.Id -ErrorAction SilentlyContinue).Count
    $rows.Add([string]::Format($inv, "{0:F1},{1},{2}", ((Get-Date) - $t0).TotalSeconds, $tcp, $udp))   # point décimal : la virgule est le séparateur
    Start-Sleep -Milliseconds 500
}
$rows | Set-Content "$out\connexions.csv"
"Relevé terminé. Ferme Pandora quand tu as fini de l'utiliser."
$p.WaitForExit()

$conn = ($rows | Select-Object -Skip 1 | ForEach-Object { $c = $_.Split(','); [int]$c[1] + [int]$c[2] } | Measure-Object -Sum).Sum
$so = Get-Content "$out\stdout.txt" -Raw
$se = Get-Content "$out\stderr.txt" -Raw
$res = [ordered]@{
    releves = $rows.Count - 1; connexions_vues = $conn; code_sortie = $p.ExitCode
    first_frame = [bool]($so -match "PANDORA_FIRST_FRAME"); done = [bool]($so -match "PANDORA_DONE")
    stderr_vide = [string]::IsNullOrWhiteSpace($se); adaptateurs_actifs = $up.Count
}
$res | ConvertTo-Json | Tee-Object -FilePath "$out\resultat.json"
$ok = $conn -eq 0 -and $p.ExitCode -eq 0 -and $res.first_frame -and $res.stderr_vide -and $up.Count -eq 0
if ($ok) { "CA-75 réseau coupé : PASS (dossier $out). Tu peux rebrancher le réseau." }
else     { "CA-75 réseau coupé : à examiner (voir $out\resultat.json). Tu peux rebrancher le réseau." }
