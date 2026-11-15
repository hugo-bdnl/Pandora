# CA-23 : accélération 6 fils / 1 fil, bench 10 ans (ENF-08)

Verdict : **PASS** (3,71 >= 3), hachages D7 identiques pour 1, 2, 3, 6 fils.

## Protocole
- Commit : 271fbb7 (arbre propre au début de la mesure), profil release, `--locked`.
- Machine au repos, rien d'autre en parallèle. CPU : AMD Ryzen 5 5500, 6 coeurs physiques / 12 logiques (SMT), Windows 11.
- Build : `cargo build --release --locked --workspace`.
- Commande chronométrée (un processus par mesure, chronométrage externe en bash `date +%s.%N`, comprend démarrage du processus et chargement de la scène, quelques dizaines de ms) :
  `target/release/pandora-sim.exe bench --scene crates/sim/tests/fixtures/scenes/bench-massive.json --years 10 --threads N`
  (scène `bench`, 300 corps, noyau per-target, eps 1e-9, 1PN on, 2869 pas acceptés).
- Ordre : 1 mesure d'échauffement (1 fil, ordre 1, round 0, exclue des médianes), puis 5 rounds alternant l'ordre 1/6 (impairs : 1 puis 6 ; pairs : 6 puis 1), puis 2 mesures pour 2 fils et 2 pour 3 fils.
- Durées brutes : `measurements/ca23/raw_durations.csv`.

## Durées (s)
| Round | 1 fil | 6 fils | 1/6 |
|---|---|---|---|
| 1 | 22,217 | 5,997 | 3,70 |
| 2 | 22,218 | 5,822 | 3,82 |
| 3 | 22,398 | 6,129 | 3,65 |
| 4 | 22,333 | 5,985 | 3,73 |
| 5 | 22,229 | 5,687 | 3,91 |
| médiane | 22,229 | 5,985 | |

Échauffement (round 0, 1 fil) : 22,254 s. 2 fils : 12,287 ; 12,267 (médiane 12,277). 3 fils : 8,937 ; 8,760 (médiane 8,849).

## Résultats
| Fils | Médiane (s) | Accélération vs 1 fil |
|---|---|---|
| 1 | 22,229 | 1,00 |
| 2 | 12,277 (n=2) | 1,81 |
| 3 | 8,849 (n=2) | 2,51 |
| 6 | 5,985 | 3,71 |

Accélération 6/1 = médiane(1) / médiane(6) = 22,229 / 5,985 = **3,714**. Étendue des rapports par round : 3,65 à 3,91.

## Hachages D7
Identiques sur les 15 exécutions (1, 2, 3, 6 fils) : `fbee5e40c0ba0c514e1382747748cc144411675a3c7e42ff96c0f11af08bd577`, 2869 pas partout.

## Test ignoré
`cargo nextest run -p pandora-sim --release --locked --run-ignored only ca23_speedup --no-capture` : PASS (48,6 s).
Temps dans le processus : 1 fil 22,264 s ; 2 fils 12,167 s (1,83) ; 3 fils 8,663 s (2,57) ; 6 fils 5,477 s (4,07). Le test compare les hachages des 4 configurations (égaux).

## Interprétation
- Le résultat est cohérent entre les deux méthodes (3,71 externe, 4,07 interne sur une seule passe). L'écart vient du démarrage/chargement inclus dans le chronométrage externe et de la variabilité (une seule passe pour le test).
- Passer de 2,4-3,1 (lot P1, machine chargée) à 3,7 au repos confirme que l'ancienne valeur était dégradée par la charge.
- Marge sur le seuil : environ 24 % ; faible du fait de 6 coeurs physiques seulement (le SMT n'est pas exploité avec 6 fils) et d'une part séquentielle (Amdahl : 3,71 sur 6 fils correspond à une part séquentielle d'environ 12 %). Sur une machine avec moins de 6 coeurs physiques ou chargée, le critère peut échouer : il reste dépendant de la machine.
