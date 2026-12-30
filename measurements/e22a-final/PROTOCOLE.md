# Campagne finale d'E2.2a (lot A6 : CA-254) : protocole

Auteur : qa-engineer. Statut : **outils écrits, jamais joués dans le produit ; répétition obligatoire avant la campagne**.
Sources : spec 006 § 5, § 7 (CA-254), § 8 (KA4) ; ENF-27 (`exigences.md`, D151) ; D163. Les conditions, refus, codes de sortie, veille
et archivage sont ceux de `measurements/4c/PROTOCOLE.md` (§ 1, § 6) et `measurements/e21-final/PROTOCOLE.md` ; ce document ne dit
que les différences. **Une campagne, un commit, pas une de plus.** Aucune mesure n'est lancée sans l'accord de l'owner.

## 1. Commandes

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/e22f/run_final.py --list                        # étapes et durées, rien n'est lancé
python tools/e22f/run_final.py --rehearsal --allow-dirty     # répétition, sans valeur de preuve
python tools/e22f/run_final.py                               # campagne officielle, arbre propre et commité
```

Sorties : `measurements/e22a-final/official/` (`summary.md`). Dossier portable propre à la campagne :
`D:\Projects\Pandora-portable\Pandora-0.0.0-e22f`. Requis : `data/testmasses/full/`.

## 2. Conditions demandées à l'owner

- PC au repos environ **1 h 10** : ni agent ni `cargo` actif, jeux, navigateurs, IDE et Radeon Software fermés
  (`& "C:\Program Files\AMD\CNext\CNext\cncmd.exe" exit`). CPU <= 10 % au départ et après 5 min de repos.
- Un moniteur 1920 x 1080 à 165 Hz, échelle 100 %, session ouverte et déverrouillée, sur secteur, mode « Utilisation normale ».
- Ni souris ni clavier pendant les passes avec fenêtre (`probe` à la fin de `e22-avance`, environ 30 min) : la fenêtre reste devant,
  un geste refusé par le pilote annule la passe.
- La répétition ouvre aussi la fenêtre : environ 30 min de plus, à prévoir avant.

## 3. Scènes, ordre, durées, seuils

| # | Étape | Contenu | Seuil | Durée estimée |
|---|---|---|---|---|
| 1 | `build`, `portable` | bancs en release, produit du commit mesuré | | 18 min |
| | repos | | CPU <= 10 % | 5 min |
| 2 | `probe`, `accueil` | commit embarqué, écran, contenu ; capture de la barre du temps | | 1 min |
| 3 | `e21-reference` | 3 passes, `--e21-scene reference` (36 corps massifs, 10^4 astéroïdes), cran 1 an/s | médiane >= 60 i/s, p99 <= 25 ms, >= 1 an/s ; fil de rendu <= 2,0 ms | 5,5 min |
| 4 | `e21-tight` | 3 passes, `--e21-scene tight` (37 corps) | médiane >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s ; fil de rendu <= 2,0 ms ; 0 recul et arrêt <= 50 ms | 5,5 min |
| 5 | `e22-avance` | 3 passes, produit seul : « Avancer… », « + 10 000 ans », « Avancer », attente 260 s | pendant l'avance : médiane >= 60 i/s ; images > 25 ms attribuées à la main (aucune due à la physique) ; date demandée atteinte | 16 min |
| 6 | `ca193-delai` | banc `ca193_latency` d'E2.1, scène de référence, 20 essais par classe | ENF-27 (2) : médiane <= 0,5 s | 2 à 5 min |
| 7 | `e22-restes` | banc `ca254_throughput_around_a_remnant`, sans rendu : témoin, étoile A détruite, reste, reste + planète à 0,05 au | consigné, sans seuil | 3 à 7 min |

**Total estimé : environ 1 h 05** (`--list` : 63 min). Repère d'E2.1 (`e21-final/official`) : 44,7 min avec compilation partielle, chaque
scène 5,1 min ; s'ajoutent ici l'avance (16 min) et les restes. Compilation à froid : plus longue.

## 4. Lecture de l'avance

La date affichée est figée pendant une avance, puis saute à la date demandée. La fenêtre mesurée est la suite d'images à date constante
avant le saut (`tools/e22f/checks.py`) : elle comprend les 4 s du formulaire ouvert, pour environ 180 s d'avance. Une image > 25 ms
donne « À TRANCHER », jamais PASS : l'attribuer à la main (même passe, images hors avance ; au besoin profil) avant de conclure.
Sans saut de date, la passe est en échec (geste raté ou avance non terminée).

## 5. Avant la campagne officielle

1. **Coordonnées des gestes** (`tools/e22f/steps.py`) : relevées sur les captures du produit du lot A1.5 et recoupées sans
   fenêtre (mise en page `pandora-ui` à 1920 x 1080). La barre du temps a une ligne de plus qu'en E2.1 : le cran « 1 an/s » est passé
   de (690, 1034) à (690, 965). Les gestes d'E2.1 rejoués tels quels cliqueraient près d'« Avancer… » ; `e22f` corrige ce point sans
   toucher `tools/q3`. **`tools/e21f` et les campagnes plus anciennes restent sur l'ancienne position.**
2. La répétition doit confirmer : `raw/e22-avance/pass-1/formulaire.png` montre le formulaire ouvert avec « + 10 000 ans » choisi, et les
   passes des scènes ont leur cran actif (une passe au cran non actif est INVALIDE et arrête l'étape).
3. La répétition joue une avance de 10 000 ans entière.

## 6. Écart de spec, tranché

§ 5 demande le débit « après l'explosion de l'étoile A de la scène de référence, puis avec une planète à 0,05 au de son reste ». A fait
1 M☉ : forcée, elle est **détruite sans reste** (EVA § 1, CA-241). Le banc mesure les deux lectures : `destroyed` (A telle quelle), puis
`remnant` et `remnant-close` avec A portée à 15 M☉ avant l'explosion. Le § 5 est amendé ainsi (2026-12-30).

## 7. Limites

1. Les débits des restes sont mesurés sans rendu, comme `ca194` d'E2.1.
2. Mémoire, démarrage et ombres ne sont pas rejoués (hors CA-254) ; la mémoire de l'application après une avance n'est pas mesurée.
3. L'avance mesurée part du monde du produit (26 corps), caméra immobile.
4. Rupture et supernova ne sont pas affichées pendant une passe mesurée.

## 8. Après

Lire `official/summary.md`, écrire `official/LECTURE.md`, compléter `docs/specs/006-e2.2a-evenements-avance.validation.md`. Une campagne
non recevable est déplacée vers `official-n<k>-<commit>/`, jamais effacée.
