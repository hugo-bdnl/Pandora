# Budget de performance et protocole go/no-go

_Version : 2026-10-11 ; § 2.5 ajouté le 2026-11-15 (application native, ADR-0010 : coût de l'interface U2 et U3,
sous-budget `stars` D79 / D81, mesures 1080p de R3). Les §§ 2.1 à 2.4, 4 et 5 décrivent encore la cible web d'origine ;
pour le natif, § 2.5 fait foi. Index : [README.md](README.md). Exigences : ENF-01 à ENF-05, ENF-20 ; critères P1 à P5 de
[perimetre.md](../00-cadrage/perimetre.md) ; ADR-0001 (condition), ADR-0002, ADR-0003._

Toutes les valeurs ci-dessous sont des **budgets d'allocation** : la somme tient dans l'exigence avec une
réserve. Chaque ligne a une méthode de mesure ; un budget dépassé bloque l'intégration de la fonctionnalité qui
le dépasse (R02, R16). Les budgets seront révisés après le prototype, mesures à l'appui.

## 1. Machines et scènes de référence

| Élément | Valeur |
|---|---|
| **Machine de mesure (décision owner, 2026-10-11)** | PC de l'owner : AMD Ryzen 5 5500, AMD Radeon RX 6700 (pilote 32.0.21045.5002), 16 Go RAM, écran 1920×1080 (relevé `Win32_*` CIM le 2026-10-11) ; `devicePixelRatio` = 1, plein écran, mode performances |
| Cible GPU de l'exigence (ENF-01) | GTX 1660 ou RTX 3050 : non disponible ; mesure sur la cible souhaitable plus tard, non bloquante |
| CPU | Ryzen 5 5500 = milieu de gamme : budgets physique et thread principal appliqués **tels quels** |
| Marge GPU | La RX 6700 est plus rapide que la cible : tous les seuils de **temps GPU** sont divisés par **F = 1,65** (§ 1.1) |
| Machine iGPU | Le Ryzen 5 5500 n'a pas d'iGPU (**NON VÉRIFIÉ** sur fiche AMD) : P5 reste informatif, mesuré si une machine iGPU (Intel Iris Xe ou portable de l'owner, Q2) est disponible |
| Navigateur | Chrome stable courant (ENF-18), build de production servi localement par un serveur statique |
| Scène R1 (ENF-01) | 14 corps de EF-02 + 10⁴ masses-tests + atmosphère terrestre + anneaux + HDR / bloom |
| Scène prototype (P1–P5) | 300 corps massifs + 10⁴ masses-tests + atmosphère (détail § 6.1) |
| Vitesse du temps de mesure | 1 an simulé / s (borne haute de EF-06) |

### 1.1 Facteur de marge GPU (RX 6700 → GTX 1660 / RTX 3050)

| GPU | PassMark G3D Mark (relevé le 2026-10-11) | Rapport RX 6700 / GPU |
|---|---|---|
| Radeon RX 6700 | 18 866 | 1,00 |
| GeForce GTX 1660 SUPER | 12 655 | 1,49 |
| GeForce RTX 3050 8 Go | 12 459 | 1,51 |
| GeForce GTX 1660 | 11 609 | 1,63 |

Source : https://www.videocardbenchmark.net/gpu_list.php. On retient **F = 1,65** (pire cible, arrondi au-dessus).
Le transfert de ce rapport à notre charge WebGL 2 (passes plein écran, log depth, ANGLE sur D3D11) est
**NON VÉRIFIÉ** : G3D Mark est un banc synthétique DirectX ; les écarts en jeu entre ces cartes sont du même
ordre selon des comparatifs tiers non contrôlés. Conséquence : un passage sur RX 6700 avec temps GPU ≤ seuil
cible / F est une **présomption** de passage sur la cible ; la mesure sur une GTX 1660 ou RTX 3050 reste
souhaitable avant la mise en ligne R1.

## 2. Budget de frame (60 fps, 16,67 ms)

Le thread principal (CPU) et le GPU travaillent en pipeline : le temps de frame ≈ max(CPU principal, GPU). La
physique tourne sur d'autres cœurs (Workers) : son budget est un **débit**, pas une part des 16,67 ms.

### 2.1 Thread principal (CPU)

| Poste | Module | Budget médian | Mesure |
|---|---|---|---|
| Réception des frames + interpolation (Hermite corps massifs, linéaire masses-tests) | `bridge` | 0,5 ms | `PerfProbe` : `performance.now()` autour de la section |
| Navigation, vol animé, picking | `navigation` | 0,3 ms | idem |
| Relatif caméra (soustraction float64) + écriture des buffers d'instances float32 | `render.update` | 1,0 ms | idem |
| Soumission du rendu Three.js (CPU) | `render.render` | 4,0 ms | idem |
| UI (DOM limité à 10 Hz, coût amorti par frame) ; natif : egui, `Ui::frame` + tessellation, mesures au § 2.5 | `ui` | 1,5 ms | idem |
| Réserve (GC, navigateur, compositeur) | — | 2,7 ms | différence |
| **Total thread principal** | | **≤ 10,0 ms** | somme des sections |

### 2.2 GPU (1080p, GTX 1660 / RTX 3050)

| Poste | Budget médian | Mesure |
|---|---|---|
| Corps opaques (planètes, Soleil), log depth (perte de l'early-Z, ADR-0003) | 2,5 ms | Requêtes de temps GPU par passe (`EXT_disjoint_timer_query_webgl2`, si exposée : disponibilité sur la machine de référence **NON VÉRIFIÉE**), sinon trace Performance de Chrome DevTools |
| Atmosphère (diffusion, Terre) | 2,0 ms | idem |
| Anneaux de Saturne | 0,5 ms | idem |
| Masses-tests instanciées (10⁴) | 1,0 ms | idem |
| Fond étoilé ; natif : passe `stars`, **0,6 ms sur la RX 6700** (D79, soit ≈ 1,0 ms cible) vérifiés au harnais (D81), § 2.5 | 0,5 ms | idem |
| Marqueurs, orbites | 0,5 ms | idem |
| HDR + bloom + tone mapping | 2,5 ms | idem |
| Réserve | 4,5 ms | différence |
| **Total GPU** | **≤ 14,0 ms** | somme des passes |

Ces budgets sont ceux de la **cible** (GTX 1660 / RTX 3050). Sur la machine de mesure (RX 6700), chaque ligne
est divisée par F = 1,65 (§ 1.1) : total GPU **≤ 8,5 ms**, par exemple atmosphère ≤ 1,2 ms, HDR + bloom
≤ 1,5 ms. Disponibilité de `EXT_disjoint_timer_query_webgl2` sous Chrome / ANGLE avec pilote AMD :
**NON VÉRIFIÉ** (à tester en premier ; repli : trace Performance de DevTools, piste GPU).

### 2.3 Transfert et physique

| Poste | Budget | Mesure |
|---|---|---|
| Latence d'une frame Worker → thread principal (`postMessage` + `ArrayBuffer` transféré) | p99 ≤ 2 ms | Horodatage `performance.timeOrigin + performance.now()` à l'envoi (Worker) et à la réception (principal) |
| Gestionnaire `onmessage` des frames sur le thread principal | max ≤ 2 ms (inclus dans `bridge`) | `PerfProbe` |
| Débit physique, Worker de simulation | ≥ 1,0 an simulé / s avec taux d'occupation ≤ 80 % d'un cœur | Statistiques du Worker : temps simulé avancé / temps réel ; temps actif / temps réel |
| Workers de masses-tests | taux d'occupation ≤ 80 % chacun | idem |
| Avance du Worker sur le temps présenté (`lead`) | 2 frames de temps simulé | Configuration ; nombre de bornages de l'horloge = 0 pendant la mesure |
| Avance des masses-tests validées (ADR-0009) | t_V − t_present entre H et 2H (≈ 0,18 à 0,35 an pour H ≈ 64 j) ; jamais < leadFrames·Δ | Statistique `validatedLeadSimS` du Worker |
| Latence d'un événement immédiat (re-propagation ≤ 2 blocs) `[proposition architecte]` | ≤ 0,5 s à 1 an/s | Mesure au lot « événements » de R1 (hors prototype) |

### 2.4 Résultat attendu (frame complète)

| Indicateur | Seuil | Source |
|---|---|---|
| Temps de frame médian (≡ fps médian ≥ 60) | ≤ 16,67 ms | ENF-01, P1 |
| 99ᵉ centile du temps de frame | ≤ 25 ms | ENF-01 |
| Tâche longue sur le thread principal imputable à la physique | aucune > 50 ms | ENF-20, P3 |
| iGPU : temps de frame médian (≡ fps médian ≥ 30) | ≤ 33,3 ms | ENF-02, P5 (informatif au prototype) |

### 2.5 Application native (ADR-0010) : sous-budgets et mesures en vigueur (2026-11-15)

Machine de mesure du § 1 (RX 6700, 1920 × 1080, 165 Hz, présentation `fifo`), profil `release`. Le temps de frame du
produit est borné par la synchronisation verticale (6,0 ms) : les critères d'ENF-01 restent ceux du § 2.4 (fps médian
≥ 60, p99 ≤ 25 ms).

**Interface (`ui`, CPU).** Budget de 1,5 ms par image ; critère par cas : médiane ≤ 1,0 ms et p99 ≤ 1,5 ms (plan U2
§ 6.1). Mesure : `Ui::frame` + tessellation, 2 000 images par cas après 200 de chauffe, 1920 × 1080, sans fenêtre ni GPU
(`ui/tests/u2f_cost.rs`, `u3g_cost.rs`, `#[ignore]`, lancés avec `--run-ignored ignored-only`).

| Cas | Médiane | p99 | Verdict | Source |
|---|---|---|---|---|
| U2 : panneau du corps sélectionné | 0,53 ms | 1,01 ms | tenu | `measurements/u2/README.md` |
| U2 : recherche | 0,50 ms | 0,70 ms | tenu | idem |
| U2 : crédits ouverts | 1,28 ms | 2,05 ms | hors critère, ≤ 3 ms consigné (fenêtre modale ponctuelle) | idem |
| U3 : panneau Événements + formulaire de tir visé (`create_aim`) | 0,42 ms | 0,69 ms | tenu | `measurements/u3/ui-cost.md` |
| U3 : journal de 10⁴ événements dont 9 000 de Roche (`journal_10k`) | 0,19 ms | 0,35 ms | tenu | idem |
| U3 : fenêtre de rapport, 40 lignes (`report_40`) | 0,45 ms | 0,77 ms | tenu | idem |
| U3 : 64 notices avec rapports (`notices_64`) | 0,76 ms | 0,98 ms | tenu | idem |
| U3 : `EventsCache::refreshed`, 10⁴ événements dont 10³ ignorés (`app`, hors `ui`) | 0,097 ms | 0,130 ms | tenu (≤ 0,5 ms, indicatif) | `measurements/u3/README.md` |

Les mesures U3 sont **non officielles** : machine non au repos (`PANDORA_MACHINE` absente). À refaire au repos pour
une valeur officielle ; la marge (p99 ≤ 0,98 ms pour 1,5 ms) rend un changement de verdict improbable.

**Latence d'un événement immédiat** (§ 2.3, CA-45) depuis l'interface, à 1 an/s, jeu complet de masses-tests, 20 essais,
pause et reprise de D76 comprises : médiane 0,328 s (masse-test) et 0,297 s (corps massif), pour ≤ 0,5 s : **tenu**
(`measurements/u3/README.md`).

**Passe `stars` (GPU).**

| Poste | Sous-budget (RX 6700) | Règle de vérification | Mesure | Verdict |
|---|---|---|---|---|
| Passe `stars`, 482 408 étoiles (catalogue complet, D79) | **0,6 ms** médiane (D79, au lieu de 0,30 ms = 0,5 ms / F ; la réserve GPU cible baisse d'autant, ≈ 0,5 ms) | **D81** : vérifiée **au harnais**, GPU à fréquence pleine : `render/tests/r3_real_sky_cost.rs` (`r3_real_sky_pass_cost`, vrai catalogue, 1080p, images soumises sans pause ni présentation), assertion médiane ≤ 0,6 ms en profil `release` ; test `#[ignore]`, lancé à la main à chaque changement de la passe | pôle galactique nord 0,41 / 0,59 ms ; centre galactique 0,42 / 0,59 ms ; anticentre 0,41 / 0,52 ms (médiane / p99) | **tenu** |
| Même passe dans le produit | aucun (D81) | Dans le produit, le GPU peu chargé baisse sa fréquence : `gpu_stars_ms` de `frames.csv` vaut ≈ 1,0 ms (0,99 à 1,08 ms) et **n'est pas un critère** ; seul ENF-01 s'applique | voir ci-dessous | — |
| Cible HDR `Rgba32Float` (ADR-0026, amendement A-5 du plan R3) | non fixé | Surcoût de bande passante à mesurer avant / après sur la même scène | **NON MESURÉ séparément**. Indications 1080p, scène statique : tonemap 1,78 ms, atmosphère 0,81 ms, total GPU 3,90 ms (p99 4,40) | à mesurer |

Levier disponible si un budget casse : coupe du catalogue par préfixe (`app::sky::brightest_prefix`, V ≤ 9, repli
pré-autorisé Q2 du plan R3), puis tri spatial par tuiles (hors E1.1, à justifier par la mesure).

**ENF-01 en 1080p** (lot R3, reprise du 2026-11-15, machine au repos, `PANDORA_MEASURE_SIZE` posée, résolution
vérifiée dans `run.json`, `measurements/r3/README.md` § « Reprise en 1920 × 1080 ») :

| Scène | Images | Médiane (fps) | p99 | `gpu_stars_ms` (produit) | Verdict |
|---|---|---|---|---|---|
| Manœuvre 60 s (1 an/s, 400 km, 10⁵ au, retour, rotations, recherche « Saturne ») | 11 914 | 6,02 ms (166,0) | 11,06 ms | 0,99 ms | tenu |
| Statique, vue de départ | 9 035 | 6,04 ms (165,4) | 8,80 ms | 1,00 ms | tenu |
| Plan galactique (visée à ≈ 6° du centre) | 9 395 | 6,04 ms (165,5) | 8,67 ms | 1,08 ms | tenu |
| Statique, panneau Événements ouvert (Journal, ENF-01 d'U3), 45 s utiles | 7 413 | 6,01 ms (166,4) | 9,20 ms | 1,0 ms | tenu |

Manœuvre : horloge bridée sur 21 % des images à 1 an/s avec le jeu complet (CA-80, connu). Temps GPU total de la scène
statique : 3,90 ms (+8 % contre 1536 × 864).

**ENF-04 en 1080p** (même session, `measurements/r3/1080p/memory/`) : pic de RAM (Private Bytes, harnais, 60 s)
1 553 / 1 597 Mo (deux passages) ; pic d'engagement privé 1 858 Mo (3 lancements) ; pic de VRAM 1 250 Mo (+68 Mo contre
1536 × 864, cibles `Rgba32Float`) ; tampon d'instances des étoiles 17,4 Mo (482 408 × 36 o, calcul). Critère 4 Go :
**tenu**. Le budget VRAM du § 4 (< 1,5 Go, ère web) est tenu avec 250 Mo de marge.

**ENF-03, démarrage** : `sky::install` (lecture, SHA-256, décodage, téléversement) ≈ 160 ms, au-dessus de l'estimation
non mesurée du plan R3 (100 ms) ; premier affichage 1,43 s (médiane de 5, harnais `startup`) pour ≤ 5 s (CA-81) :
**tenu**. Au-delà de 300 ms pour `sky::install`, prévoir un fil de chargement (plan R3 § 3.2).

**Démarrage, E2.1** (2026-12-24) : 5,09 s à la répétition de la campagne finale. Données et monde (≈ 3,5 s) puis ciel (≈ 0,25 s)
sont désormais préparés sur deux fils pendant la création de la fenêtre et du renderer (`shell::Preload`) : ≈ 3,7 s sur 4 lancements
à chaud. Dans `phase.log`, `source` et `sky` ne comptent plus que l'attente restante.

**Fil de rendu, E2.1** (2026-12-24, répétitions, CPU actif médian de 3 passes) : variante serrée 2,060 → 1,721 ms, référence
1,889 → 1,515 ms, seuil 2,0. Projection des masses-tests sans conversion `i128` (0,43 → 0,21 ms, identique au bit près), positions lues
sans copie, et `CommandEncoder::finish` de la scène sur le fil `scene-finish` pendant l'attente de la swapchain (≈ 0,19 ms sorties du
fil de rendu, pas supprimées). Depuis, `cpu_submit_ms` ne compte plus ce `finish`, seulement l'attente éventuelle de son résultat.

## 3. Coût physique : estimation d'ordre de grandeur (à confirmer par le prototype)

Données de l'astrophysicist ([validation.md § Mesures de coût](../physics/validation.md#mesures-de-coût-pour-enf-05)) :
~286 pas IAS15 par an simulé (REBOUND, 14 corps, ε = 10⁻⁹, pas imposé par la Lune), 8 évaluations de force
par itération, ~2 itérations par pas, soit ≈ 16 évaluations par pas et ≈ 4 600 par an. Hypothèse
**NON VÉRIFIÉE** (micro-banc) : du JavaScript scalaire calcule 1 à 3 × 10⁸ interactions de paire par seconde
et par cœur.

| Charge, à 1 an simulé / s | Interactions par évaluation | Interactions / s | Verdict probable |
|---|---|---|---|
| R1 : 14 corps massifs, IAS15 | 91 | ≈ 4 × 10⁵ | Large marge |
| Banc : 300 corps massifs, IAS15 | 44 850 | ≈ 2 × 10⁸ | **À la limite** d'un cœur : c'est ce que P2 tranche |
| 10⁴ masses-tests **dans** IAS15 avec les 14 corps R1 (ADR-0008 option A) | 1,4 × 10⁵ | ≈ 6 × 10⁸, hors rencontres proches | 2 à 6 cœurs sur un seul fil : improbable |
| idem avec 300 corps | 3 × 10⁶ | ≈ 1,4 × 10¹⁰ | Hors de portée, même en natif |
| 10⁴ masses-tests à part, ~1 évaluation par jour, 14 perturbateurs (options B/C) | 1,4 × 10⁵ | ≈ 5 × 10⁷ | Marge |
| idem avec 300 perturbateurs | 3 × 10⁶ | ≈ 1 × 10⁹ | k Workers de masses-tests |

### 3.1 Mesures du 2026-10-12 (physics-dev, commit aee03e9) et découplage

| Configuration | Débit mesuré | Cause |
|---|---|---|
| `r1`, massif seul | 14,9 an/s | — |
| `bench`, massif seul | 0,445 an/s | 300 corps : P2 de `bench` est plafonné par le massif, indépendamment des masses-tests |
| `r1`, mode B (sous-pas alignés sur les pas massifs, ADR-0008) | 0,10 an/s | 99 % du temps dans les masses-tests : sous-pas de ~1,6 j au lieu de 30 à 55 j |
| `r1`, mode C k = 5 | 0,43 an/s | idem, passage à l'échelle jusqu'à 6 cœurs physiques |

Réponse : [ADR-0009](../adr/0009-masses-tests-pas-decouples-blocs.md) (pas découplés par blocs dyadiques) ; gain attendu
× 20 à 30 sur les sous-pas, **NON VÉRIFIÉ** avant re-mesure. Optimisation arrêtée dès que CA-23 passe sur `r1` (D21).

Conséquences d'architecture : (1) stratégie des masses-tests tranchée par les mesures D1–D5 d'ADR-0008
(attendu : propagation à part, k Workers si besoin ; schéma fixé par l'astrophysicist) ; (2) le prototype
commence par un micro-banc du noyau de force pour calibrer ces hypothèses avant de construire le reste.

## 4. Mémoire et VRAM

| Poste | Budget | Mesure |
|---|---|---|
| **VRAM totale (ENF-04, P4)** | **< 1,5 Go** de pic sur 60 s (pas de facteur : la VRAM consommée ne dépend pas de la vitesse du GPU) | Machine AMD, donc pas de `nvidia-smi` : compteur Windows `\GPU Process Memory(pid_<pid du processus GPU de Chrome>*)\Dedicated Usage` échantillonné toutes les 500 ms (`Get-Counter -Continuous -SampleInterval 1`, ou `typeperf -si 1`) ; pic moins la valeur mesurée avec Chrome sur `about:blank` ; contre-vérification : Gestionnaire des tâches, « Mémoire GPU dédiée ». Nom exact du compteur sur ce pilote : **NON VÉRIFIÉ** (vérifier avec `Get-Counter -ListSet "GPU Process Memory"`) |
| dont textures (KTX2 compressées, niveaux par distance, une seule texture 8K résidente : le corps visé) | ≤ 900 Mo | Comptabilité interne de `TextureStreamer` (octets par niveau chargé), exportée par `PerfProbe` |
| dont cibles de rendu (HDR 1080p, profondeur, chaîne de bloom) | ≤ 150 Mo | Comptabilité interne (format × résolution) |
| dont géométries et buffers d'instances | ≤ 100 Mo | `renderer.info` + comptabilité interne |
| dont réserve (pilote, navigateur) | ≥ 350 Mo | différence |
| Tas JS, thread principal | ≤ 300 Mo | Playwright + CDP `Performance.getMetrics` (`JSHeapUsedSize`) |
| Tas JS, Worker de simulation (snapshots compris) | ≤ 300 Mo | DevTools, cible Worker ; Gestionnaire des tâches de Chrome |
| dont snapshots (EF-08, EF-15) | ≤ 100 Mo | `SnapshotStore` publie son occupation en octets |
| Tas JS, chaque Worker de masses-tests | ≤ 50 Mo | idem |
| dont copie de l'anneau de polynômes (ADR-0009, ~2 blocs) | ≤ 1 Mo (`r1`) ; ≤ 10 Mo (`bench`) | Statistiques `ringEntries`, `ringBytes` |
| dont enregistrements de sortie dense des blocs non retirés (visuel) | ≤ 10 Mo, bornés par masse-test | Comptabilité interne du shard |
| Anneau + états de reprise, Worker de simulation | ≤ 2 Mo (`r1`) ; ≤ 40 Mo (`bench`) | idem |

### 4.1 Politique de snapshots (EF-08 « intervalle à fixer par solution-architect », EF-15)

**Contenu obligatoire** (contrainte de l'astrophysicist, [modele-dynamique.md § Snapshots](../physics/modele-dynamique.md#snapshots-et-reprise)) :
un snapshot est pris en un **point de synchronisation validé** (borne de bloc ou instant d'événement, ADR-0009 règle 7 ;
le massif y est représenté par son état de reprise au début du pas qui contient cet instant) et contient l'**état interne complet de l'intégrateur**
(`t` et son résidu compensé, positions, vitesses et leurs résidus, `dt` du prochain pas, coefficients `b`,
`e` — et `br`, `er` s'ils sont utilisés —, compteur de pas, indicateur « premier pas »), l'état du
propagateur de masses-tests à ce même instant (y compris son état interne s'il en a un, ADR-0008), la file
des événements planifiés, le journal jusqu'à `t`, les compteurs d'identifiants (`bodyId`, séquence
d'événements). Sans `b`, `e`, `dt` et résidus, la reprise suit une autre suite de pas et EF-08 / EF-15
échouent. Test qa : restaurer S puis intégrer N pas = intégrer N pas sans restauration, bit à bit.

**Principe** : seul le snapshot T0 (ou celui du dernier saut de date, EF-07) est indispensable : tout autre
état se reconstruit par « snapshot antérieur + journal » (ADR-0005). Les autres snapshots sont un **cache**
qui borne le temps de ré-intégration ; les évincer ne casse ni l'annulation ni le retour arrière, il les
ralentit. Choisir *quand* prendre un snapshot selon l'horloge réelle ne nuit pas au déterminisme : la prise
ne coupe aucun pas et ne modifie pas l'état.

**Taille** (scène R1, ADR-0008 options B/C) : 10⁴ masses-tests × (position, vitesse, résidus compensés, GM,
rayon = 14 float64 = 112 o) ≈ 1,1 Mo + 14 corps × ~100 float64 ≈ 11 Ko + journal et file ≈ quelques Ko
→ **≈ 1,2 Mo**. Option A : ≈ 4,5 à 7,8 Mo (politique à réduire d'un facteur 4 à 6).

| Classe | Déclencheur | Places | Mémoire (≈ 1,2 Mo / place) | Éviction |
|---|---|---|---|---|
| Ancre | T0 ou dernier saut de date | 1 | 1,2 Mo | Jamais (remplacée au saut suivant) |
| Événement | Avant chaque événement appliqué (utilisateur ou impact), lié à `eventId` | 10 derniers | 12 Mo | Le plus ancien ; l'annulation d'un événement plus ancien repart du snapshot antérieur le plus proche |
| Récent | Premier point de synchronisation validé après chaque **1 s de temps de calcul d'intégration** cumulé (pas « 1 s réelle » : en pause ou à faible vitesse, aucun snapshot inutile) | 40 | 48 Mo | Le plus ancien passe en « Historique » s'il est à ≥ 10 s de calcul du dernier historique, sinon il est supprimé |
| Historique | Promotion depuis « Récent » | 30 | 36 Mo | Une fois plein : un sur deux supprimé dans la moitié la plus ancienne (densité décroissante avec l'âge) |
| **Total** | | **81** | **≈ 97 Mo ≤ 100 Mo** | Plafond dur 100 Mo : si dépassé (scène plus grosse), on réduit d'abord « Historique », puis « Récent » |

**Coût garanti du retour arrière (EF-08) et de l'annulation (EF-15)**, par construction (le temps de
ré-intégration est au plus le temps de calcul entre deux snapshots) : ≤ 1 s sur les ~40 dernières secondes
de calcul ; ≤ 10 s sur les ~5 minutes suivantes (barre de progression au-delà de 0,5 s, [sequences.md](sequences.md)) ;
au-delà, doublement par niveau d'éclaircissement, au pire repartir de l'ancre. `SnapshotStore` publie
octets, nombre par classe et durée de chaque ré-intégration (`PerfProbe`). Chiffres révisés après mesure.

## 5. Chargement (ENF-03 : < 5 s, 4G 20 Mbit/s, cache vide)

| Étape | Budget | Mesure |
|---|---|---|
| DNS + TLS + HTML | 0,4 s | Navigation Timing (`responseEnd`) |
| Téléchargement de la charge initiale ≤ 5,0 Mo compressés à 2,5 Mo/s | 2,0 s | Resource Timing (somme des transferts initiaux) |
| Analyse et exécution du JS | 0,4 s | trace Performance |
| Démarrage du Worker + validation des données + snapshot T0 (parallèle aux textures) | 0,3 s | `performance.measure` dans le Worker |
| Transcodage et envoi des textures initiales | 0,4 s | `performance.measure` |
| Compilation des shaders + première frame | 0,8 s | `performance.measure` |
| Réserve | 0,7 s | — |
| **Total** | **< 5,0 s** | `performance.mark('pandora:interactive')` relatif au début de navigation, médiane de 5 essais |

Charge initiale (compressée, brotli ou gzip) : JS ≤ 0,8 Mo ; données ≤ 0,4 Mo (`bodies.json` + éphémérides
de l'année de T0) ; textures basse résolution ≤ 3,5 Mo ; HTML, CSS, polices ≤ 0,3 Mo. Tout le reste (textures
haute résolution, autres années, scénarios) est chargé après la première frame interactive.

**Éphémérides par année (point P5, tranché le 2026-10-11)** : 101 fichiers `ephemeris/<année>.json`
(1976 à 2076). Une année = 365 ou 366 jours × 14 corps × 6 float64 ≈ 245 Ko en binaire (validation.md) ;
en JSON (17 chiffres significatifs par nombre, ADR-0004) ≈ 0,75 Mo brut et ≈ 0,3 Mo compressé
(estimation **NON VÉRIFIÉE**, à mesurer sur le premier fichier produit). Impact : ≈ 0,12 s de transfert à
2,5 Mo/s et < 20 ms d'analyse (estimation) au démarrage, en parallèle des textures ; tient dans le poste
« données ≤ 0,4 Mo » avec `bodies.json`. Si la mesure dépasse 0,35 Mo, on prend la marge sur les
textures basse résolution. Saut de date (EF-07) vers une autre année : un fichier, ≈ 0,15 s sur 4G, avec
indicateur de chargement. Préchargement au repos limité aux années T0 − 1 et T0 + 1 (pas les 100 autres :
≈ 30 Mo inutiles sur 4G). Grille complète ≈ 25 Mo binaire, ≈ 75 Mo JSON brut dans le dépôt, ≈ 30 Mo
compressés servis ; chaque fichier reste très en dessous de la limite de 25 Mio de Cloudflare Pages (ADR-0007).

Méthode : Playwright, nouveau contexte par essai (cache vide), CDP `Network.emulateNetworkConditions` à
20 Mbit/s descendant et 50 ms de latence (latence = `[proposition architecte]`, Q5 ne la fixe pas), build de
production. Mesure répétée sur l'hébergeur réel avant mise en ligne.

## 6. Protocole go/no-go du prototype (ADR-0001)

### 6.1 Scène

| Élément | Contenu |
|---|---|
| Corps réels | Les 14 corps de EF-02, vecteurs Horizons à une T0 fixe consignée (export unique au format ADR-0004) |
| Corps massifs synthétiques | 286 corps sur orbites de ceinture principale (a de 2,1 à 3,3 UA, e ≤ 0,2, i ≤ 15°), masses de 10¹⁷ à 10²⁰ kg, générés par `tools/perf-scene` avec graine fixe ; marqués « synthétiques », non utilisés hors banc. Ils ne raccourcissent pas le pas imposé par la Lune : la charge reste représentative de R1 |
| Masses-tests | 10⁴ : 8 000 en ceinture principale, 2 000 en ceinture de Kuiper (30 à 50 UA), même graine ; rendu instancié |
| Physique | IAS15 pour les corps massifs (tolérance par défaut de `docs/physics/`) ; masses-tests perturbées par **tous** les corps massifs (cas le plus lourd), selon les options A, B, C d'ADR-0008 |
| Rendu | Three.js WebGL 2, relatif caméra, log depth, atmosphère Terre, textures de la liste R1, HDR + bloom (inclus pour que la mesure soit représentative de EF-13) |
| Parcours caméra scripté | 3 × 20 s : (a) vue d'ensemble jusqu'à l'orbite de Jupiter, masses-tests visibles ; (b) Terre en gros plan, atmosphère sur environ un tiers de la hauteur d'écran ; (c) suivi de Saturne, ceinture en arrière-plan |
| Vitesse du temps | 1 an / s pendant toute la mesure, après 10 s de chauffe exclues |

### 6.2 Exécution

1. Consigner la configuration : GPU, CPU, RAM, pilote, OS, version de Chrome, nombre de cœurs logiques
   (machine de mesure : § 1 ; toute différence avec le relevé du 2026-10-11 est signalée).
2. Lancer d'abord le micro-banc du noyau de force (interactions / s, Node et Worker) et le consigner.
3. Pour chaque option d'ADR-0008 — A (masses-tests dans l'IAS15 global), B (à part, même Worker, k = 0),
   C (k = max(1, cœurs logiques − 3), soit 9 sur le Ryzen 5 5500 à 12 fils) — faire 3 runs de 70 s
   (10 s de chauffe + 60 s de mesure), sur la scène R1 puis sur la scène banc ; consigner aussi D3–D5
   d'ADR-0008.
4. Mesure de fps non plafonnée : Chrome lancé avec `--disable-gpu-vsync --disable-frame-rate-limit`
   (effet sur Chrome courant **NON VÉRIFIÉ** ; si inopérant, le temps de frame est calculé comme
   max(somme des sections CPU, temps GPU mesuré)). Un run complémentaire à 60 Hz plafonné vérifie
   ≤ 1 % de frames manquées.
5. Rejouer le run (b) avec log depth désactivé pour chiffrer son coût (information pour ADR-0003).
6. Mesurer aussi la scène R1 (14 corps) avec le même protocole, pour information.
7. Résultat retenu par critère : **le pire des 3 runs** de l'option retenue par ADR-0008.

### 6.3 Seuils

| # | Critère | Seuil de passage | Mesure | Bloquant pour le go |
|---|---|---|---|---|
| P1 | Fluidité, 1080p | temps de frame médian ≤ 16,67 ms sur 60 s **et** temps GPU médian ≤ 16,67 / F = 10,1 ms sur RX 6700 (présomption de passage sur GTX 1660 / RTX 3050, § 1.1) | `PerfProbe` (rAF) + temps GPU (§ 2.2), export JSON | Oui |
| P1+ | Régularité | p99 ≤ 25 ms | idem | Non au prototype, oui en R1 (ENF-01) |
| P2 | Débit physique simultané à P1 | temps simulé présenté / temps réel ≥ 1,0 an / s sur 60 s, 0 bornage d'horloge | Statistiques Worker + `bridge` | Oui |
| P3 | Thread principal libre | aucune tâche longue > 50 ms ; gestionnaire de frame max ≤ 2 ms | `PerformanceObserver` type `longtask` + `PerfProbe` | Non (correctif obligatoire avant R1) |
| P4 | VRAM | pic < 1,5 Go | Compteur Windows `GPU Process Memory` (§ 4) | Non (correctif obligatoire avant R1) |
| P5 | iGPU | temps de frame médian consigné (cible ≤ 33,3 ms) | même protocole | Non (informatif) |
| M1 | Transfert | latence de frame p99 ≤ 2 ms | horodatages (§ 2.3) | Non (déclenche l'option `SharedArrayBuffer` si dépassé) |
| M2 | Coût du log depth | Δ temps GPU consigné | run (b) avec / sans | Non |

### 6.4 Décision et replis

| Résultat | Décision proposée à l'owner |
|---|---|
| P1 et P2 passent | **Go** web TypeScript. P3 / P4 en échec deviennent des tâches correctives avant R1. |
| P1 passe, P2 passe sur la scène R1 (14 corps + 10⁴ masses-tests) mais échoue sur la scène banc (300 corps) | **Go partiel (décision owner, 2026-10-11)** : R1 démarre en TypeScript ; le portage de la physique en WASM (repli 1 d'ADR-0001, derrière `Integrator` / `TestParticlePropagator`) est **obligatoire avant R1.1** et planifié comme tâche R1.1 bloquante. |
| P2 échoue, y compris sur la scène R1 | Repli 1 d'ADR-0001 : noyau de force puis `Integrator` / `TestParticlePropagator` en C++ ou Rust → WASM, derrière les mêmes interfaces ; rendu conservé ; re-mesure P1–P2. |
| P1 échoue | Analyse CPU / GPU par `PerfProbe`. GPU saturé par un effet : arbitrage réalisme / performance présenté à l'owner. CPU principal saturé : optimisation ciblée et re-mesure. Toujours en échec : repli 2 d'ADR-0001, réexamen du natif par un nouvel ADR. |
| WASM insuffisant après repli 1 | Repli 2 d'ADR-0001 : réexamen du natif par un nouvel ADR. |

Livrables : rapport de validation par qa-engineer dans `docs/specs/` (tableau P1–P5, M1–M2, configuration
machine, JSON bruts et captures archivés).

## 7. Questions ouvertes

| # | Question | Recommandation |
|---|---|---|
| Q-A | ~~CPU de référence non défini~~ | **Tranché (owner, 2026-10-11)** : PC de l'owner (§ 1) ; à reporter dans `exigences.md` par le product-owner |
| Q-B | ~~P2 échoue sur 300 corps mais passe sur la scène R1~~ | **Tranché (owner, 2026-10-11)** : go partiel, WASM obligatoire avant R1.1 (§ 6.4) |
| Q-D | Facteur GPU F = 1,65 tiré d'un banc synthétique | Mesure sur une GTX 1660 ou RTX 3050 avant mise en ligne R1, si une machine est accessible |
| Q-C | Latence réseau de mesure du chargement | 50 ms de RTT ; à confirmer par le product-owner (complète Q5) |

## Surfaces générées (E2.1, lot 4)
384 Mio au plus en service, plus les remplaçantes en cours de calcul ou de copie (dépassement passager). Chaque planète visible a au moins la première finesse, puis les plus
grandes à l'écran montent aussi haut que le reste du budget le permet (`crates/app/src/surfaces.rs`, `plan_faces`).

Copie vers la carte graphique : 2 Mio par image au plus, par bandes de lignes. Mesuré (passe `planets`, 2 048 avec relief, 1080p, RX 6700,
3 séries) : +0,14 ms en médiane pendant 144 images (+1,73 ms pendant 12 images avant l'étalement), +0,27 à +0,35 ms sur une image isolée.
La réserve de 0,15 ms tient en médiane, pas au maximum.
