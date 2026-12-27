# ADR-0033 : Temps au-delà de 2076 : date en deux parties, avance longue et bond (E2.2a, E2.2b)

- Statut : Accepté (2026-12-24 ; D183, D184 ; points techniques : orchestrateur)
- Décideurs : owner (Hugo), solution-architect ; mesures : astrophysicist ; à relire : astrophysicist, physics-dev, qa-engineer, ui-dev
- Portée : lot A1 (EF-63, EF-64, ENF-29), puis lot B2 (EF-67, EF-68, EF-70). Aucun ADR remplacé. Précise ADR-0015 (snapshots),
  ADR-0021 (règles 1, 5 et 8), ADR-0027 (points 2 et 7) et ADR-0029 (§ 2 et § 5). ADR-0018 reste entier : aucune nouvelle date de départ.

## Contexte
D178 demande une avance jusqu'à ~10 000 ans et des bonds de milliards d'années. Une erreur de représentation se paierait dans les
sauvegardes (R48). Lu dans le code à `842b348` :

| Constat | Où |
|---|---|
| L'instant est partout un `f64` en secondes TDB depuis J2000 ; l'intégrateur y ajoute un résidu (`t_hi`, `t_lo`) | `crates/sim/src/ias15.rs:520`, `ias15_core.rs:272` |
| Une seule plage sert à deux choses : dates de départ et limite de la simulation | `crates/world/src/time.rs:80`, `:82` |
| Les pas ne sont pas coupés par la cible d'une avance : l'état ne dépend pas du découpage | `crates/world/src/host.rs:34` |
| Le global (Soleil, planètes, Lune) ne lit ni les autres lunes ni les astéroïdes du catalogue | ADR-0029 § 2 ; EF-03 |
| Le rendu lit une vue immuable, sans le verrou du monde | `host.rs:10` |
| Une partie est un état complet, relu sans rejeu | `crates/world/src/world_save.rs:308` |
| Le journal est trié par `(date, seq)` ; un retour arrière garde les événements de l'utilisateur (D53) | ADR-0021 règles 1 et 2 |

Pas d'un `f64` en secondes (calculé) : 0,48 µs en 2076 ; **61 µs en 12 077** ; 0,24 ms à 50 000 ans ; 4 s à 10⁹ ans.

Coût, noyau seul, sans masses-tests ([LECTURE.md](../../measurements/e22-entree/LECTURE.md), 2026-12-24) :

| Corps suivis | Par millénaire | 10 000 ans |
|---|---|---|
| Global | 8 s | **86 s**, mesuré |
| Global et 12 lunes, 1 fil / 5 fils | 362 s / 202 s, mesuré sur 100 ans | ~1 h / ~34 min, extrapolé |

Dans le monde du produit, scène E1.2 : 0,331 s par an avec les lunes, 0,492 s avec aussi 10⁴ astéroïdes
(`measurements/e21-entree/official-n1-06e3590/steps/e21-cost/measure.md:5`), soit 55 et 82 min pour 10 000 ans (calcul).

## Options considérées
**Point 1, représentation de la date**

| Option | Pour | Contre |
|---|---|---|
| A. Un seul `f64` en secondes, borne relevée | Rien à écrire | 4 s de pas à 10⁹ ans : lunes et contacts impossibles après un bond ; polynômes d'orientation hors de sens |
| **B. Date locale `f64` inchangée, plus un décalage entier en années, ajouté par les bonds seulement** | Aucun calcul d'E2.1 modifié ; 61 µs au pire en E2.2a ; ordre du journal, snapshots et retours arrière inchangés ; décalage exact | Après un bond, la date affichée n'est plus la date locale |
| C. Entier 128 bits, ou deux `f64`, partout | Exact à toute date | Touche `sim`, `events`, `world`, `scenario`, `render` et les octets des sauvegardes ; risque direct pour ENF-29 (4) |
| D. Comme B, mais la date locale repart de zéro à chaque bond | Précision toujours maximale | La date recule : clés du journal, snapshots et retours arrière à refaire avec un numéro d'ère |

**Point 3, corps suivis pendant une avance**

| Option | Pour | Contre |
|---|---|---|
| A. Tout suivre | Aucun code de physique | 82 min pour 10 000 ans |
| B. Suivre les lunes jusqu'à une durée fixe plus longue (1 000 ans) | Lunes calculées plus longtemps | 3 à 6 min d'attente, pour une précision non mesurée après 100 ans |
| **C. Tout suivre jusqu'à 100 ans ; au-delà, lunes gardées en orbite et astéroïdes non suivis ; case « Suivre aussi les lunes », attente annoncée** | ~1 min 30 pour 10 000 ans ; planètes et Lune aux mêmes bits qu'avec A ; l'utilisateur garde le choix | Lunes et astéroïdes approchés à l'arrivée ; une suspension à écrire |

Exécution sur une copie du monde, dans un autre fil : écartée. Deux mondes en mémoire et des commandes à fusionner, sans besoin exprimé.

**Point 4, bond.** Enchaîner dix calculs arrondit dix fois : les bits diffèrent d'un seul bond.

| Option | Pour | Contre |
|---|---|---|
| A. Marcher sur une grille fine, nœud par nœud | Pas d'état en plus | À 1 an près sur 10¹⁰ ans : 10¹⁰ pas, contre 2 s permises (EF-67 (5)) |
| B. Durées limitées à une grille grossière (1 Ma) | Simple | « Juste avant l'explosion » tomberait jusqu'à 1 Ma trop tôt, hors de portée de l'avance |
| **C. Garder l'état d'avant le premier bond d'une suite, et toujours recalculer depuis lui** | Dix bonds = un bond, par construction ; durée à l'année près | Cet état est à enregistrer |

## Décision

### 1. Date : locale + décalage
`date = date locale (f64, s TDB depuis J2000) + décalage (u64, années juliennes)`.

- La **date locale** est le temps d'aujourd'hui : intégrateur, journal, snapshots, rotation, étoiles. Un bond ne la change pas.
- Le **décalage** vaut 0 jusqu'au premier bond, qui l'augmente. E2.2a ne l'écrit nulle part.
- L'âge d'une étoile se déduit de l'âge de référence, du décalage et de la date locale ; il n'est jamais accumulé.
- **Bit-identité avec E2.1** : aucun type, aucune formule ni aucun ordre d'opérations de `sim` ne change. Seules des bornes changent.

### 2. Bornes
Deux plages remplacent `RANGE_*` :

| Constante | Valeur | S'applique à |
|---|---|---|
| Départ (`T0_MIN_TDB_S`, `T0_MAX_TDB_S`, inchangées) | 1976-01-01 à 2076-12-31 | Date de départ (EF-01), « Aller à une date » (EF-07), origine d'une partie ou d'un scénario, `WARP_MAX_S_PER_S` |
| `SIM_MAX_TDB_S` (nouvelle, `world::time`) | `T0_MAX_TDB_S` + 10 000 années juliennes = 318 005 870 400 s, soit 12 077-03-16 | Horloge, avance, événements planifiés, retour arrière, date présentée d'une partie ou d'un scénario |

- Toute partie peut avancer de 10 000 ans depuis n'importe quel départ. Au-delà : refus avec message ; en E2.2b, bond proposé.
- `World::submit` refuse une époque au-delà de `SIM_MAX_TDB_S`. Aujourd'hui il ne teste que « fini » (`world_events.rs:251`), alors que le
  chargement refuse la même date (`world_save.rs:443`) : la partie enregistrée serait illisible.
- E2.2b : après un bond, la borne devient « date locale du bond + 10 000 ans », sans dépasser J2000 + 50 000 ans.

### 3. Avance longue
**Où.** Sur le fil de simulation, dans le monde vivant : `HostCommand::AdvanceTo` et `StopAdvance`, nouveau fichier `host/advance.rs`.
Horloge figée, vue publiée inchangée : caméra, panneaux et fiches restent utilisables. Entre deux tranches (calcul visé ≤ 50 ms), l'hôte
lit les commandes : arrêt et fermeture acceptés, les autres refusées avec « avance en cours ». À la fin : vue, horloge, puis rapport.

**Progression.** `HostNotice::Progress` et temps restant, tirés du débit mesuré. L'estimation d'avant validation vient d'un **essai à
blanc** : une copie détachée des corps à suivre avance ≤ 100 ms, hors verrou. Elle ne prévoit ni passage proche ni système dissous.

**Jusqu'à 100 ans : tout est suivi.** L'avance n'écrit rien au journal ; l'état est celui de la vitesse normale, au bit près.

**Au-delà de 100 ans : suspension.** Événement de l'utilisateur `long-advance` v1, charge utile `{ until_tdb_s, follow_moons }`, primitive
`Change::Suspend { region, until_tdb_s, follow_moons }`.

| Corps | Pendant l'avance | À l'arrivée | Annoncé |
|---|---|---|---|
| Soleil, planètes, Pluton, Lune, Cérès, Pallas, Vesta | Intégrés comme aujourd'hui | Calculés | « suivi », avec les paliers de LECTURE.md ; Lune « position non prédite » après 3 000 ans |
| Corps créés ou modifiés, météores, systèmes isolés | Intégrés comme aujourd'hui | Calculés | « suivi » |
| 12 lunes des autres planètes, par défaut | Figées par rapport à leur planète | Même configuration qu'au départ : orbites et résonances gardées | « orbite gardée, place non calculée » |
| Les mêmes, case cochée | Intégrées comme aujourd'hui | Calculées | « suivi, précision non mesurée après 100 ans » |
| Astéroïdes du catalogue liés au Soleil | Retirés du calcul | Placés par leur ellipse de départ (`sim::kepler`) | « non suivi » ; rencontres et impacts ignorés |

- Un système de lunes dont un membre a été modifié n'est pas suspendu. Un astéroïde non lié reste intégré.
- Un corps massif qui entre dans un système suspendu le réveille, puis la dissolution d'ADR-0029 s'applique. Le débit chute alors :
  0,16 an/s mesuré après dissolution de Jupiter (`measurements/b0/runs/official/b0-6-dissolve.md:13`). D'où l'arrêt possible.
- Une masse-test suivie (météore, astéroïde modifié) qui approche à moins de 1,25 fois le rayon de la règle P-B réveille aussi le système :
  l'impact sur la planète ou sur une lune a lieu comme si tout était suivi. Au-delà, la force est la même, figé ou non. Il se refige à la fin du
  premier bloc de 32 j où aucune n'est passée à moins de 1,1 fois ce rayon (1 000 ans avec un corps qui croise Jupiter : 23 s, contre 206 s sans
  cette règle). Réveillé par un corps massif, il reste éveillé. Un fichier dont une avance longue finit après l'instant du monde est refusé.
- **Événement planifié dans la période** : la région se réveille juste avant, l'événement s'applique à son instant sur un monde complet
  (EF-14), puis la suspension reprend. Un météore ainsi créé est suivi.
- **Le global n'est jamais coupé** par une suspension ou un réveil : ses bits sont ceux d'une avance où tout est suivi.
- Un corps suspendu ne retient aucun polynôme. Sinon l'anneau garderait toute l'avance, soit plusieurs Go (**estimation**).
- **Arrêt** : `until_tdb_s` devient la date atteinte et les corps se réveillent. Sans rejeu : rien avant l'arrêt ne dépend de `until`.

**Mémoire.** Politique d'ADR-0015 inchangée : un snapshot par seconde de calcul (40 places), un toutes les 10 s (30 places), plafond de
512 Mio (`snapshots.rs:41`). Le nombre de places ne dépend pas de la durée simulée.

**Retour arrière.**
- Vers la date de départ ou avant : le snapshot pris avant l'événement rend l'état au bit près. S'il a été évincé, rejeu depuis l'ancre.
- **À l'intérieur d'une avance de plus de 100 ans : refusé**, avec deux propositions : revenir au départ, ou refaire une avance plus courte.
  Un état suspendu n'est donc jamais affiché ni enregistré.
- **Exception à D53.** `long-advance` et le bond sont des déplacements dans le temps. Un retour avant eux les retire du journal ; sinon,
  le temps relancé referait 10 000 ans sans le demander. Les refaire rend les mêmes bits. Les autres événements restent programmés.

### 4. Bond (lot B2)
Événement de l'utilisateur `time-leap` v1, appliqué comme une synchronisation dure à la date locale courante. Charge utile :
`{ years, seed, model, model_version }`, `years` entier ≥ 10 000 (en dessous, c'est l'avance). Un bond de 0 an ne crée pas d'événement.
Il rend des primitives existantes (`SetProperty`, `SetState`, `RemoveObject`) et une nouvelle : `Change::AddYears { years }`.

- **Un ou dix, mêmes bits.** `état = F(origine, décalage total de la suite, graine, version)`. L'**origine** est l'état d'avant le premier
  bond d'une suite. La suite est rompue dès que du temps local s'écoule ou qu'un autre événement s'applique : le bond suivant prend alors
  une nouvelle origine. L'interface met le temps en pause après un bond, ce qui permet d'en enchaîner.
- **Tirages sur une grille absolue.** Nœud `k = ⌊décalage / G⌋`, compté depuis un décalage nul ; tirage = fonction pure de (graine, corps,
  `k`, version). `G` et les lois : astrophysicist. Le nombre de bonds n'y entre pas.
- **Arrêt avant un événement** (explosion, étoile qui déborde) : la durée est réduite avant l'envoi ; le journal porte la durée réelle.
- **Événements planifiés** : tous ceux en attente à l'instant du bond passent à `Skipped`, motif `leap-skipped-period` (EF-67 (4)).
- **Annuler** : le monde revient à la date locale du bond, juste avant lui, au bit près. Le bond et les événements saisis après lui
  quittent le journal, et une notice les nomme ; ceux qu'il avait ignorés redeviennent planifiés. `long-advance` s'annule de même.
  Après rechargement d'une partie, un bond passé est de l'historique, non annulable (D82).
- **« Autre futur »** : annuler, puis même durée avec une nouvelle graine. L'étoile ne dépend pas de la graine.
- **Résultat enregistré** : la partie porte l'état complet d'après le bond ; elle est relue, jamais recalculée (EF-68 (4), ENF-29 (3)).
  Un scénario, lui, rejoue : une version livrée de `F` reste disponible, une version inconnue est refusée à l'import.
- **Défilé (EF-70)** : des appels à `F` pour des durées croissantes, sans toucher au monde ; l'état n'est appliqué qu'une fois.

### 5. Sauvegardes
`SAVE_VERSION` et la version du scénario restent à **2**. Aucune section binaire, aucun codec et aucun `schema_version` ne changent.

| Livrable | Ajouts au fichier |
|---|---|
| E2.2a | Aucun champ. Dates jusqu'à `SIM_MAX_TDB_S` ; `long-advance` au journal |
| E2.2b | Champ facultatif `deep_time { years, seed, model, model_version, origin? }`, écrit seulement après un bond ; `time-leap` au journal |

`origin` n'est écrite que si la suite de bonds peut encore être prolongée. Taille avec 10⁴ astéroïdes : 1 à 2 Mo en JSON (**estimation**),
sous les 16 Mo de l'en-tête (`save/mod.rs:34`). Même procédé que `next_region_id` (`save/header.rs`, ADR-0030 point 8).

| Fichier | Lu par | Résultat |
|---|---|---|
| E1.2 ou E2.1 | E2.2a, E2.2b | Lu sans migration ni message, mêmes bits |
| E2.2a, avant 2077 et sans nouvel événement | E2.1 | Lu |
| E2.2a, après 2076 | E2.1 | Refusé, « date hors plage » (`world_save.rs:415`), partie en cours intacte |
| E2.2b, après un bond | E2.1, E2.2a | Refusé, champ inconnu (`save-syntax`), partie en cours intacte |

Message moins clair que « version trop récente ». Monter la version refuserait aussi des parties que l'ancienne application sait lire.
L'import d'un scénario rejoue tout (0,49 s par an vécu à vitesse normale) : `StopAdvance` doit aussi l'interrompre.

### 6. Tout ce qui borne ou convertit une date

| Endroit | Hors 1976-2076 aujourd'hui | Décision |
|---|---|---|
| Horloge : `time.rs:388` ; `host/pacing.rs:292`, `:350`, `:354`, `:365` ; `host.rs:1134` ; `app/product.rs:100` | **Casse** : arrêt et pause en 2076 | `SIM_MAX_TDB_S` |
| Retour arrière : `time_travel.rs:91` | **Casse** : refusé | `SIM_MAX_TDB_S` |
| Partie : `world_save.rs:415`, `:443` ; `region/nbody_load_check.rs:71`, `:109` | **Casse** : refusée | `SIM_MAX_TDB_S` ; l'origine garde la plage de départ |
| Scénario : `scenario/validate.rs:143`, `:144`, `:151` ; `host/scenario.rs:282` ; `sim-cli/scenario_cmd.rs:160` | **Casse** : refusé | `ImportLimits` gagne une borne de départ distincte |
| Outils : `sim-cli/events_cmd.rs:179`, `scenario_cmd.rs:223`, `game_cmd.rs:158` | **Casse** : refus | Départ et fin contrôlés séparément |
| Saisie : `app/dispatch.rs:118`, aussi utilisée par les formulaires (`product_events.rs:228`) | **Casse** : ni planifier ni revenir à une date d'après 2076 | Deux contrôles : saut (départ), événement et retour (simulation) |
| Année de saisie ≤ 9999 : `time.rs:172`, `dispatch.rs:114` | **Casse** de 10 000 à 12 077 | 12 077 |
| Saut : `host.rs:966`, `time_travel.rs:338`, `:374` ; `data/initial.rs:270` ; années lues à `solar_build.rs:135`, `testmass_start.rs:523` | Refusé | **Inchangé** (EF-07) ; le refus propose l'avance |
| Vitesse maximale : `time.rs:87` | Sans effet | Reste liée à la plage de départ : les vitesses admises dans un fichier ne changent pas |
| Calendrier : `time.rs:294` | Juste, grégorien prolongé | Mention « calendrier prolongé » ; après un bond, « présent + … » |
| Secondes intercalaires : `time.rs:131` | 37 s supposées pour toujours | Garder ; heure « estimée » au-delà de la durée fixée dans `docs/physics/` (EF-64 (2)) |
| TDB − TT : `time.rs:8` | Série donnée pour 1600 à 2200 ; terme de l'ordre de la milliseconde | Garder |
| Orientation : `sim/src/iau_pole.rs` | **Faux** pour la Terre : pôle en ligne droite, incliné d'environ 36° sur l'écliptique vers 12 000 (calcul), contre 23° aujourd'hui | « Estimé » ; modèle de précession à demander, voir Risques |
| Étoiles du ciel : `data/stars.rs:138`, `render/stars/mod.rs:310` | Mouvement propre linéaire, vitesse radiale nulle | « Approché » ; après un bond, « ciel actuel, non recalculé » |
| Lunes et astéroïdes sur grille Horizons : `data/initial.rs:92` | Lus au départ et au saut seulement | Rien |
| Contacts : `world_advance.rs:328` | Date arrondie : jusqu'à 1,2 m à 40 km/s, plus que la marge de `TOL-54` | Reprise à l'instant suivant déjà écrite ; **à tester en 12 077** |

Après un bond, la date locale reste petite : ni l'orientation ni le calendrier ne sont évalués à un milliard d'années.

## Impacts et ordre des travaux du lot A1

| # | Tâche | Crates | Propriétaire | Après |
|---|---|---|---|---|
| A1.1 | Deux plages, `submit` borné, `ImportLimits`, outils | `world`, `scenario`, `sim-cli` | physics-dev | Fichiers d'E2.1 figés (A0) |
| A1.2 | Saisie, calendrier, mentions, borne de fin | `app`, `ui`, `i18n` | ui-dev | A1.1 |
| A1.3 | `AdvanceTo`, `StopAdvance`, progression, essai à blanc, tout suivi | `world` (`host/`) | physics-dev | A1.1 |
| A1.4 | Suspension, réveil, `long-advance`, exception au retour arrière | `events`, `content`, `sim`, `world` (`region/`, `time_travel.rs`) | physics-dev | A1.3 |
| A1.5 | Formulaire d'avance, case des lunes, liste des corps, précision (EF-64) | `ui`, `app`, `i18n` | ui-dev | A1.2, A1.4 |
| A1.6 | Recette ENF-29, 1 et 6 fils, mesures | tests | qa-engineer | tous |

`sim` : retirer puis remettre des masses-tests et des sous-systèmes, sans toucher aux formules. `data`, `coords`, `procgen` et `render` ne
changent pas. **Aucune nouvelle dépendance.**

## Vérification

| # | Garantie | Test |
|---|---|---|
| 1 | Système solaire identique à E2.1 | 10 ans depuis T0 : positions et vitesses égales au bit près aux valeurs figées (ENF-29 (4)) |
| 2 | 2076 n'arrête plus rien | Horloge de 2076-12-30 à 2077-01-02, sans pause ni message ; arrêt net à `SIM_MAX_TDB_S` |
| 3 | Départs inchangés | Saut au 2077-01-01 refusé avec proposition d'avance ; partie d'origine hors 1976-2076 refusée |
| 4 | Aucune partie illisible produite | Événement à `SIM_MAX_TDB_S` accepté, enregistré, relu ; l'instant suivant refusé à la saisie |
| 5 | ≤ 100 ans : avance = vitesse normale | Hachages égaux, tranches de 32 j et d'un an, 1 et 6 fils |
| 6 | > 100 ans : planètes exactes | Hachage du global égal, sur 200 ans : tout suivi, lunes seules suivies, lunes gardées |
| 7 | Arrêt sans effet caché | Avance de 1 000 ans arrêtée à `t` = avance demandée jusqu'à `t` : hachages égaux |
| 8 | Lunes gardées en orbite | Position et vitesse par rapport au barycentre du système égales au bit près au départ et à l'arrivée |
| 9 | Événement dans la période | Création planifiée appliquée à son instant ; intrus dans Jupiter : réveil, puis dissolution |
| 10 | Retour arrière | Départ : même hachage ; relancer le temps n'avance pas de 10 000 ans ; date intérieure refusée |
| 11 | Mémoire bornée | Anneau et snapshots relevés pendant 10 000 ans : plafonds tenus |
| 12 | Sauvegarde | Fichiers figés d'E1.2 et d'E2.1 relus ; partie en 12 000 relue puis 1 an : hachage égal à la simulation continue |
| 13 | Ancienne version | Binaire d'E2.1 devant une partie d'E2.2a : refus propre, monde intact (manuel, une fois) |
| 14 | Contacts en date lointaine | Tirs sur la Lune et sur une lune de Jupiter en 12 076 : contact confirmé, aucune erreur |
| 15 | Conversions | Date → TDB → date, à la seconde, de 1976 à 12 077 |
| 16 | Bond (B2) | 1 bond contre 10, avec une sauvegarde au milieu ; 0 an ; annulation ; rejeu ; 1 et 6 fils : mêmes bits |
| 17 | Tirages (B2) | Valeurs identiques quel que soit l'ordre des corps ou le nombre de bonds ; étoile identique entre deux graines |

**À mesurer** : durée de 1 000 et 10 000 ans dans le produit ; estimation contre durée réelle (facteur 2, EF-63 (3)) ; coût d'une suspension
et d'un réveil avec 10⁴ astéroïdes ; délai d'arrêt ; mémoire de l'anneau ; taille de `origin` ; durée d'un bond (≤ 2 s).

## Conséquences
- **Plus facile** : le bond n'impose aucun changement à l'intégrateur ni aux sauvegardes d'E2.2a ; 10 000 ans en quelques minutes.
- **Plus difficile** : toute date affichée après un bond passe par le décalage ; un état suspendu de plus dans `NBodyRegion`.
- **Risques**
  - *Axe de la Terre.* Le même pôle linéaire sert à l'aplatissement, qui agit sur la Lune (effet non isolé, LECTURE.md). Un modèle de
    précession devra rendre les mêmes bits entre 1976 et 2076. Avis de l'astrophysicist avant A1.5 ; sans modèle, saisons et heure « estimées ».
  - *Astéroïdes en résonance* (troyens de Jupiter) : replacés par leur seule ellipse, ils peuvent perdre leur résonance. À évaluer.
  - *Seuil de 100 ans* : c'est la durée où la précision des lunes est connue, et l'attente reste sous la minute (49 s, calcul).
  - *Preuve contre DE441* : Horizons s'arrête au 9999-12-30, et au 2500-12-31 pour Cérès, Pallas et Vesta. À + 10 000 ans, la référence
    vient d'un départ en l'an −24 (LECTURE.md) ; au-delà de + 524 ans, ces trois astéroïdes sont « non vérifiés ».

## Réponses de l'owner
1. Lunes et astéroïdes pendant une avance de plus de 100 ans : option recommandée, avec la case pour les lunes (D183).
2. Retour avant une avance de plus de 100 ans ou un bond : il s'efface, exception à D53 (D184).

## Amendement 1 (2026-12-24, orchestrateur)
Le modèle physique ([evenements-astres.md](../physics/evenements-astres.md) § 5), écrit après cet ADR, l'emporte sur trois points :
1. Précision affichée : paliers de son § 5.1, rapportés au Soleil, et non ceux de LECTURE.md.
2. Astéroïdes replacés après une avance : règle de son § 5.4 ; troyens et Hilda gardent leur résonance avec Jupiter.
3. Pôle de la Terre : modèle de précession après 2076 (§ 5.3), codé au lot A1.1 avant toute référence figée au-delà de cette date. C'est la
   seule formule de `sim` qui change ; les bits d'avant 2077 restent ceux d'E2.1 (`TOL-98` (b)).

## Amendement 2 (2026-12-27, orchestrateur ; lot A1.3 et sa revue)
1. Fin d'une avance : **horloge, vue, puis rapport** (§ 3 écrivait « vue, horloge »). L'ancienne vue sert son dernier instant sans erreur ; l'inverse pouvait afficher une fausse erreur.
2. Essai à blanc : 100 ms de calcul **sans compter la copie** (~40 ms) ; pas d'estimation si le monde est occupé ou si une avance est en cours.
3. Date atteinte et temps restant : `HostHandle::advance_status()`. `HostNotice::Progress` garde sa seule fraction.
