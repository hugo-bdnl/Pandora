# Lot U2f : mesures de l'interface (plan U2 § 6)

Date : 2026-11-14. Machine de référence (Ryzen 5 5500, RX 6700, Windows 11, écran 1920 × 1080). Profil `release`,
commit `94eea9a`, jeu de données par défaut. Lancés par l'orchestrateur ; gestes simulés par `run_u2.ps1` (souris et
clavier Windows, même chemin d'entrée que la main de l'owner).

## § 6.1 Coût de l'interface par image

Voir `ui-cost.md` / `ui-cost.csv` (2 000 images par cas, `Ui::frame` + `tessellate`) : panneau 0,53 / 1,01 ms
(médiane / p99), recherche 0,50 / 0,70 ms : **tenu** (≤ 1,0 / 1,5 ms). Crédits ouverts 1,28 / 2,05 ms : hors critère de
base, ≤ 3 ms, consigné (non bloquant).

## § 6.2 ENF-01 avec l'interface

| Run | Images | Médiane | p99 | Max | Verdict (≥ 60 fps, p99 ≤ 25 ms) |
|---|---|---|---|---|---|
| U1 `static` (sans interface, référence) | 7 166 | 5,97 ms (168 fps) | 8,34 ms | 12,41 ms | — |
| U2 `static` (45 s, FR, Terre sélectionnée, panneau ouvert) | 8 729 | 5,89 ms (170 fps) | 9,24 ms | 13,35 ms | **tenu** |
| U2 `manoeuvre` (60 s, 1 an/s par le cran, zoom 400 km → 10⁵ au → retour, rotation, recherche « Saturne » et vol) | 10 427 | 5,84 ms (171 fps) | 11,62 ms | 16,08 ms | **tenu** |

Manœuvre : altitude min 4,000 × 10⁵ m (butée D39), max 1,494 × 10¹⁶ m (10⁵ au) ; 1,6 × 10⁹ s simulées ; horloge
bridée sur 1 407 images (13 %) à 1 an/s avec le jeu complet (CA-80, connu). Coût de l'interface sur le p99 : ≈ +0,9 ms.
Le second glisser de rotation du script a échoué (argument PowerShell) : une rotation sur deux jouée.

Captures : `manoeuvre-1-400km.png`, `manoeuvre-2-1e5au.png`, `manoeuvre-3-saturne.png` (Saturne : masse du système
5,685 × 10²⁶ kg, rayon 58 232 km, 9,77 au, mode suivi après le vol).

## § 6.2 point 3 : `consumed` (partiel)

Vu : clics sur FR, sur le cran 1 an/s et dans le champ de recherche ne sélectionnent aucun corps (la Terre reste
sélectionnée) ; frappe « Saturne » dans la recherche ne déplace pas la caméra ; molette dans la scène zoome. Non joué :
glisser et molette sur un panneau, glisser commencé dans la scène continué sur un panneau.

## Défauts de rendu vus (hors U2, transmis à `render-dev`)

- À 10⁵ au, aucune étoile n'est visible (`manoeuvre-2-1e5au.png`).
- À 400 km au-dessus de la face nocturne, les marqueurs de corps situés derrière la Terre sont dessinés par-dessus.
