# Durées d'import et d'export d'un scénario (indicatives, plan U4 § 6.4)

- Commit : `dfd325f`. Profil `release`. **Mesure non officielle** (poste de dev, `PANDORA_MACHINE` non posée). Hôte réel,
  jeu complet de masses-tests, de l'ordre à la notice finale. Source : `sources/import_times.rs.txt` (test temporaire de
  `crates/app/tests`, retiré).
- Commande : `CENTURY=<fichier> cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(zz_import_times)' --no-capture`.
- Fichier « 100 ans » : `pandora-sim scenario export --script crates/world/tests/fixtures/demo-meteor-moon.json --t0 -757166400
  --present-days 36000 --testmasses full --threads 4 --neutral-build` (de 1976-01-03 à 2074-06 environ ; l'éphéméride couvre
  1976 à 2075, 100 ans pleins ne tiennent pas). Génération par la CLI : 35,5 s (4 fils). Un événement.
- Fichier de démo P8f : `data/scenarios/demo-meteor-moon.pandora.json` (2026-01-01, `present = t0`).

| Fichier | Essai | `Import` -> `Imported` | Notices `Progress` | Courbe (fraction @ temps) |
|---|---|---|---|---|
| démo P8f | 1 / 2 / 3 | 0,274 / 0,281 / 0,274 s | 14 | 50 % @ 0,1 s, 90 % @ 0,1 s, 100 % @ 0,3 s |
| 100 ans | 1 / 2 / 3 | 19,73 / 19,81 / 19,70 s | 1134 | 10 % @ 0,0 s, 25 % @ 0,2-0,3 s, 50 % @ 6,7 s, 75 % @ 13,2 s, 90 % @ 17,1 s, 100 % @ 19,7 s |

- La reprise d'un fichier de 100 ans (ligne SUIVIS « Revue P8 », ordre de grandeur estimé 30 s) est mesurée : environ 19,7 s,
  avec un `Progress` tous les 17 ms environ (1134 notices) : l'interface reçoit des nouvelles à plus de 50 Hz pendant l'attente.
  Après les 25 premiers % (0,3 s), la courbe est à peu près linéaire (environ 4 %/s).
- Export (`Export` -> `Exported`, monde importé) : démo 9 / 2 / 2 ms (2 283 o) ; 100 ans 5 / 2 / 2 ms (2 148 o).
