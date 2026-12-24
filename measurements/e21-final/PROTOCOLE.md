# Campagne finale d'E2.1 (lot 6 : CA-192, CA-193, CA-194) : protocole

Auteur : qa-engineer. Statut : **outils prêts, jamais joués dans le produit ; répétition obligatoire avant la campagne**.
Sources : spec 005 § 5 et § 7, D151, D163, D171. Les conditions, refus, codes de sortie, veille et archivage sont ceux de
`measurements/4c/PROTOCOLE.md` (§ 1, § 6) ; ce document ne dit que les différences. **Une campagne, un commit, pas une de plus.**

## 1. Commandes

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/e21f/run_final.py --rehearsal --allow-dirty     # répétition, sans valeur de preuve
python tools/e21f/run_final.py                               # campagne officielle, arbre propre et commité
```

`--list` donne les étapes et les durées sans rien lancer. Sorties : `measurements/e21-final/official/` (`summary.md`).
Dossier portable propre à la campagne : `D:\Projects\Pandora-portable\Pandora-0.0.0-e21f`.

## 2. Conditions

- PC au repos, aucun agent ni `cargo` actif, jeux, navigateurs, IDE et Radeon Software fermés
  (`& "C:\Program Files\AMD\CNext\CNext\cncmd.exe" exit`). CPU <= 10 % au départ et après 5 min de repos.
- Un moniteur 1920 x 1080 à 165 Hz, échelle 100 %, session ouverte et déverrouillée, sur secteur.
- Mode d'alimentation : **le même qu'en campagne n° 3** (« Utilisation normale »), pour que la comparaison tienne.
- Ni souris ni clavier de `probe` à la fin de `memoire` (environ 26 min). La fenêtre du produit reste devant.

## 3. Ordre, durée, seuils

| # | Étape | Contenu | Seuil | Durée |
|---|---|---|---|---|
| 1 | `build`, `portable` | bancs en release, produit du commit mesuré | | 18 min |
| | repos | | CPU <= 10 % | 5 min |
| 2 | `probe` | commit embarqué, écran, 26 corps, 12 lunes, textures | | 0,5 min |
| 3 | `demarrage` | 5 lancements, puis 3 avec `--metrics` (découpage par phase) | médiane <= 5 s | 5 min |
| 4 | `accueil` | capture de la barre du haut (coordonnées pour la démo) | aucun | 0,3 min |
| 5 | `e21-reference` | 3 passes, `--e21-scene reference`, cran 1 an/s | >= 60 i/s, p99 <= 25 ms, >= 1 an/s ; fil de rendu <= 2,0 ms | 5,5 min |
| 6 | `e21-tight` | 3 passes, `--e21-scene tight` | >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s ; fil de rendu <= 2,0 ms ; 0 recul et arrêt <= 50 ms (CA-202) | 5,5 min |
| 7 | `memoire` | 2 passes par scène, `typeperf` | RAM et VRAM <= 4 Go | 9 min |
| 8 | `ca127-shadows` | trois bancs de coût des ombres | <= 2,6 ms (D117) | 8 min |
| 9 | `sources` | banc `e21_final_lights_cost` | 0,3 ms consigné | 1 min |
| 10 | `ca194-debit` | banc `ca194_throughput` : serrée et lune, sans rendu | facteur <= 2 ; aucun avertissement sur la référence | 4 min |
| 11 | `ca193-delai` | banc `ca193_latency` : 20 essais par classe | médiane <= 0,5 s | 5 min |

**Total estimé : 70 min** (de 1 h à 1 h 30 selon la compilation). Répétition : environ 30 min.

## 4. Comparaison avec la campagne n° 3 (`56056d4`)

La scène n'est pas la même (26 corps alors ; 36 ou 37 ici) : les écarts se lisent, ils ne se jugent pas.

| Mesure | N° 3 |
|---|---|
| Fps médian, scène de référence E1.2 | 166,3 |
| Temps GPU médian | 3,395 ms |
| CPU actif du fil de rendu | 1,848 ms (seuil 2,0 : **0,15 ms de marge**) |
| Ombres, pire scène | 2,336 ms (seuil 2,6) |
| Démarrage, médiane de 5 | 4,97 s (seuil 5 : **0,03 s de marge**) |

Banc d'entrée n° 2 (`32fc241`, mêmes scènes E2.1) : 170,6 i/s et 1,000 an/s ; serrée 0,369 an/s ; 1,50 et 0,40 an/s sans rendu.

## 5. Limites

1. `e21-reference` et `e21-tight` posent les astres par `spawn-body` (trajectoires bit-identiques à `create-body`, CA-175), sans
   composition : **pas de surface générée** ni de teinte de planète créée dans ces images. La caméra ne visite pas le système créé :
   les surfaces du lot 4 et l'aperçu d'orbite ne sont pas dans les images mesurées.
2. `ca193-delai` mesure sur l'hôte réel, sans interface ni GPU : ajouter quelques images (environ 20 ms à 165 Hz), non mesurées.
3. `ca194-debit` mesure sans rendu, comme « le débit maximal du monde » du critère.
4. Démarrage à chaud uniquement. Le découpage par phase dit où le temps va, sans seuil.

## 6. Après

Lire `official/summary.md` et `official/raw/demarrage`, écrire `official/LECTURE.md`, compléter
`docs/specs/005-e2.1-createur.validation.md`. Une campagne non recevable est déplacée vers `official-n<k>-<commit>/`, jamais effacée.
