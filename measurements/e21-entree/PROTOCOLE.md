# Banc d'entrée d'E2.1 (CA-169) : protocole

Auteur : qa-engineer. Statut : **campagne n° 2 recevable, seuils tenus** (`official-n2-32fc241/LECTURE.md` ; n° 1 non recevable, `official-n1-06e3590/`). Sources : spec 005 § 5 et CA-169 ; D151, ENF-27.
Le protocole de `measurements/4c/PROTOCOLE.md` (et, à travers lui, `measurements/q3/PROTOCOLE.md`) s'applique tel quel pour les conditions,
les refus, les codes de sortie, la veille, la reprise et l'archivage ; ce document ne dit que les différences.

## 1. La commande

Depuis la racine, dans PowerShell, sur un arbre propre et commité, **sans agent actif, PC au repos** :

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/e21/run_e21.py
```

- Sortie : `measurements/e21-entree/official/` (`summary.md` : un verdict par seuil et par scène).
- `--list` : étapes et durées estimées (environ 39 min, compilation comprise ; davantage à froid).
- Dossier portable reconstruit par la campagne : `D:\Projects\Pandora-portable\Pandora-0.0.0-e21` (celui de 4c n'est pas touché).
- Refus au départ, en plus de ceux de Q3 : tout fichier non suivi sous `crates/`, `data/`, `assets/`, `tools/` (il entrerait dans le
  binaire sans `-dirty`).
- Avant : fermer Radeon Software (`& "C:\Program Files\AMD\CNext\CNext\cncmd.exe" exit`), jeux, navigateurs, IDE, sessions `cargo` et agents.
- **Ne toucher ni souris ni clavier** pendant `probe`, `e21-reference` et `e21-tight` (environ 12 min, après la compilation et le repos de
  5 min). Pendant `e21-cost`, la souris est libre mais le PC doit rester inutilisé. Aucune autre application ne doit recouvrir la fenêtre.

## 2. Ce qui est mesuré

| Étape | Contenu |
|---|---|
| `build` | binaire du banc de coût (release) |
| `portable` | produit du commit mesuré |
| `probe` | commit embarqué, écran, 26 corps dont 12 lunes et leurs textures |
| `e21-reference` | 3 passes, `pandora.exe --e21-scene reference` : 36 corps massifs, 10^4 masses-tests |
| `e21-tight` | 3 passes, `--e21-scene tight` : 37 corps massifs, 10^4 masses-tests |
| `e21-cost` | `crates/app/tests/e21_step_cost.rs`, sans rendu |

**Scène.** Monde du produit E1.2 (26 corps, 12 lunes en sous-systèmes, 10^4 masses-tests, ombres actives, réglages par défaut, plein jeu),
départ au **1980-01-01**, plus les astres du § 5 posés par `spawn-body` avant le départ de l'hôte (`crates/app/src/e21_scene.rs`, qui
documente orbites, masses, rayons et leurs sources). Gestes de la scène de référence de 4c **sans saut de date** (un saut reconstruirait
le monde sans les astres) : cran 1 an/s, zoom de 400 km à 10^5 au et retour, deux rotations, recherche « Saturne ».

**Seuils**, à chaque passe, sur les mêmes images d'un même processus :

| Grandeur | Référence | Serrée |
|---|---|---|
| Images par seconde, médiane | >= 60 | >= 60 |
| Temps d'image, 99e centile | <= 25 ms | <= 25 ms |
| Débit (pente du temps simulé affiché) | >= 1 an/s (0,999 : marge d'arrondi de CA-80) | >= 0,1 an/s |

Fenêtre : au moins 60 s, à partir de 10 s après la prise du cran.

**Trajet de caméra** (contrôle de validité de chaque passe) : altitude >= 1e16 m, puis <= 5e5 m, puis, sur la dernière
seconde, entre 1e8 m et 10 rayons de Saturne (6,03e8 m ; arrivée relevée à 2,48e8 m en 4c). Sinon la passe est **INVALIDE**.

**Fluidité de la date affichée** (`169-FLUIDITE`, hors D151, jamais un FAIL sur ses valeurs) : par passe, changements de date par
seconde, arrêt le plus long, reculs et le plus grand, part d'images `sim_stale`. ALERT (« À TRANCHER ») au moindre recul ou au-delà de
1 % d'images périmées (convention du harnais, la spec ne fixe rien).

**Validité.** Cran 1 an/s non actif : passe **INVALIDE**, campagne arrêtée (déplacer le dossier avant de rejouer). Monde en retard avec le
cran actif : **FAIL** réel du débit. Sont aussi des FAIL : `e21Scene` de `run.json` différent de 36 / 37 massifs et 10 000 masses-tests
chargés et publiés ; un événement au journal en plus des poses (collision, dissolution) ; ombres coupées ; build ou résolution inattendus.

**Coût d'un pas** (consigné, sans seuil ; aucune formule du débit estimé n'est encore écrite dans `docs/`) :

- `E21COST-BLOCK` : bloc massif global seul (14, 24, 25 corps) : pas par an simulé et µs par pas. Ce µs par pas est celui du **noyau
  seul** : il ne calibre pas le débit estimé ;
- `E21COST-WORLD` : monde du produit sans rendu, avec et sans les 10^4 masses-tests (26, 36, 37 massifs) : secondes de calcul par an
  simulé, soit le débit maximal sans plafond de vitesse. 3 tours alternés de 3 ans, médiane, minimum, maximum.
- **Coût marginal** par pas supplémentaire dans le monde : (serrée - référence) en s/an sur l'écart de pas/an du bloc isolé, avec et
  sans masses-tests. Il suppose le même nombre de pas dans le monde que dans le bloc (non relevé) et comprend le 37e corps.

## 3. Limites de la mesure

1. **Les étoiles créées n'éclairent pas** et ne portent pas d'ombre (lot 2) : le coût des sources multiples n'est pas dans ces images.
2. **La caméra ne visite pas le système créé** : A est à 1 000 au du Soleil, le trajet reste celui d'E1.2 (Terre, zoom, Saturne). Les astres
   créés ne coûtent à l'image que leurs points, marqueurs et libellés.
3. Pas de surfaces générées (lot 4), pas d'interface du créateur, pas de latence d'effet (campagne finale, CA-193).
4. Orbites posées une à une, chacune autour du seul corps central : B apporte sa quantité de mouvement à A après coup, le couple A-B n'est
   donc pas en orbite circulaire exacte autour du Soleil (c'est aussi ce que fera le créateur, creation-astres.md § 4 « Dérive d'ensemble »).
5. Le bloc isolé du coût ignore les termes d'aplatissement ; le banc contrôle que les astres posés y sont à moins de 100 km de ceux du monde
   après 0,1 an. Le nombre de pas propre aux sous-systèmes de lunes n'est pas relevé (inchangé par les créations).

## 4. Répétition

```powershell
python tools/e21/run_e21.py --rehearsal --allow-dirty
```

1 passe courte par scène, chauffe et fenêtre raccourcies (fin allongée à 8 s pour que le vol vers Saturne se termine), sorties sous `measurements/e21-entree/rehearsal/<horodatage>/`, sans valeur de
preuve. Sur un arbre modifié, le commit embarqué porte `-dirty` : le contrôle D5 y est FAIL, c'est attendu.

## 5. Après la campagne

Lire `official/summary.md`, présenter tout écart à l'owner avec les mesures **avant le lot 1** (CA-169), archiver `official/` par un commit ;
l'orchestrateur écrit le rapport de validation.
