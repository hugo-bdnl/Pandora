# Séquences

> **§ 1 à 5 : web, caducs (D22, D36, ADR-0010), conservés pour l'histoire. § 6 : moteur natif, en vigueur.**

_Version : 2026-10-11 (révision lot L1 de la spec 001) ; § 6 ajouté le 2026-11-15 (moteur natif, lot U3). Index : [README.md](README.md). Composants : [c4-composants.md](c4-composants.md)._

Noms de messages = ceux de `src/contracts/` (voir [c4-composants.md](c4-composants.md)). Les modèles physiques
appelés (intégrateur, critère de contact, fusion, cratère, régime) sont définis dans [`docs/physics/`](../physics/).

## 1. Démarrage à T0

Objectif : première frame interactive < 5 s (ENF-03), état initial bit-identique au JSON (EF-01).

```mermaid
sequenceDiagram
    autonumber
    actor U as Utilisateur
    participant App as app
    participant UI as ui + i18n
    participant R as render
    participant C as bridge.SimClient
    participant W as sim-worker
    participant Core as sim-core
    participant H as Hébergement statique

    U->>H: GET index.html + bundle
    H-->>App: bundle JS
    App->>UI: mount, locale par défaut EN
    App->>R: init WebGL 2, log depth, compilation des shaders
    App->>C: start(T0 par défaut ou T0 du scénario)
    C->>W: new Worker puis message init(T0, réglages)
    par Données
        W->>H: GET data/bodies.json + data/ephemeris/année de T0
        H-->>W: JSON
        W->>Core: EphemerisLoader.parse - validation par schéma
        alt JSON invalide ou T0 hors plage
            Core-->>W: erreur typée
            W-->>C: error(code)
            C-->>UI: message traduit, pas d'état chargé
        else valide
            Core->>Core: état initial à T0, bit-identique au JSON
            Core->>Core: snapshot T0, jamais évincé
            W-->>C: ready(liste des corps, T0, disposition StateFrame)
            W-->>C: frame(T0, tampon transférable)
        end
    and Textures
        R->>H: GET textures KTX2 basse résolution
        H-->>R: textures
    end
    C-->>App: prêt
    App->>App: PresentationClock ancré sur T0, en pause ou warp par défaut
    App->>R: première frame rendue
    App->>App: performance.mark première frame interactive
    R->>H: textures haute résolution à la demande, selon la distance
    W->>H: années T0 - 1 et T0 + 1 au repos, préchargement
```

## 2. Boucle de frame

Le Worker reste en avance sur le temps présenté d'une marge `lead` (2 frames de temps simulé) ; il échantillonne
la **sortie dense** de l'intégrateur aux instants demandés, sans couper de pas : le résultat physique ne
dépend pas du nombre de fps (ENF-08). Le thread principal interpole entre les deux frames qui encadrent
l'instant présenté, soustrait la position caméra en float64, puis envoie du float32 au GPU (ADR-0003).

```mermaid
sequenceDiagram
    autonumber
    participant RAF as requestAnimationFrame
    participant App as app.FrameLoop
    participant Clk as PresentationClock
    participant C as bridge
    participant N as navigation
    participant R as render
    participant UI as ui
    participant W as sim-worker
    participant Core as sim-core
    participant P as Workers masses-tests

    loop Côté Worker, en continu
        W->>Core: advanceTo(demande + lead)
        Core->>Core: pas IAS15 adaptatifs, coupés seulement par les événements
        Core->>P: trajectoire des corps massifs sur l'intervalle
        P-->>Core: positions des masses-tests aux instants d'échantillonnage
        Core-->>W: StateFrame aux instants d'échantillonnage, via sortie dense
        W-->>C: frame(tTdbS, layoutVersion, ArrayBuffer transféré)
        W-->>C: stats chaque seconde - pas par s, occupation
    end

    RAF->>App: tick(maintenant)
    App->>Clk: tPresent = ancre + warp x temps réel écoulé
    Clk->>C: borne à la dernière frame reçue si le Worker est en retard
    C->>W: demand(tPresent, warp)
    C->>C: StateBuffer : frames qui encadrent tPresent
    C->>C: Interpolator : Hermite pour les corps massifs, linéaire pour les masses-tests
    C->>W: release(tampons consommés)
    App->>N: update(échantillon float64, entrées utilisateur, vol en cours)
    N-->>App: pose caméra = ancrage + décalage float64
    App->>R: update(échantillon, pose)
    R->>R: position - caméra en float64 puis float32 dans les buffers d'instances
    R->>R: render : scène, atmosphère, particules, HDR + bloom
    App->>UI: rafraîchissement limité à 10 Hz : date, inspecteur, avertissements
```

Règles :

- Si le Worker est en retard, le temps présenté ralentit au lieu de sauter ou de bloquer ; le retard est
  compté (mesure de P2 dans [budget-performance.md](budget-performance.md)).
- Un changement de liste de corps (apparition, suppression, fusion) incrémente `layoutVersion` et
  précède la première frame concernée d'un message `layout` ; le rendu reconstruit ses correspondances.
- En pause, le Worker n'avance plus, aucune nouvelle frame : l'état ne change pas (EF-05).

### 2.1 Grille d'échantillonnage des frames

Les frames sont espacées en **temps simulé**, `Δ = warpSimSPerRealS / frameRateHz` (s TDB), et le Worker en
produit `leadFrames` d'avance sur le temps présenté. Règle exacte (`sim-worker`) :

1. **Grille fixe, indépendante de l'arrivée des `demand`** : `t_k = tGrilleTdbS + k·Δ`, k entier ≥ 0.
   `tGrilleTdbS` = T0 au démarrage, puis l'instant de la dernière frame émise à chaque changement de
   `warpSimSPerRealS` (message `setClock` ou `demand` portant un warp différent). Les frames déjà émises restent
   valides ; l'`Interpolator` accepte un espacement non uniforme.
2. **Cible de production** : émettre toutes les `t_k ≤ tPresentTdbS + leadFrames·Δ`, `tPresentTdbS` étant la
   plus récente demande reçue ; ne rien produire au-delà (pas de calcul spéculatif).
3. **Échantillonnage sans coupure** : l'intégrateur avance par pas adaptatifs jusqu'à ce que la fin du dernier
   pas accepté atteigne `t_k`, puis `denseOutput(t_k)` ; plusieurs `t_k` peuvent tomber dans un même pas. Seuls
   les événements coupent un pas (EF-14, ENF-08). Les masses-tests sont échantillonnées aux mêmes `t_k`, dans un
   bloc **validé** (ADR-0009 : une frame ne part que si `t_k ≤ t_V`) ; le calcul des masses-tests précède le
   présent d'un à deux blocs (§ 2.2), la règle 2 ne vaut que pour les frames.
4. **Pause ou `warpSimSPerRealS = 0`** : aucune production (Δ nul interdit). Warp négatif : refusé au prototype.
5. **Validation à la réception** de `init` : `frameRateHz` fini > 0, `leadFrames` entier ≥ 1 (au moins une frame
   postérieure à `tPresent` est nécessaire à l'interpolation) ; sinon `error(options-invalid)`.
6. Pool de tampons : au moins `leadFrames + 2` tampons (deux frames encadrantes + l'avance).

Cohérence : conforme au principe « l'horloge de rendu ne coupe jamais un pas » et au budget `lead` = 2 frames
([budget-performance.md § 2.3](budget-performance.md#23-transfert-et-physique)) ; le bornage de l'horloge
(§ 2, règles) reste le filet si le Worker prend du retard. Limite connue : à 1 an/s, Δ ≈ 5,26·10⁵ s (≈ 6,1 j),
soit ≈ 0,43 rad d'orbite de Mercure entre deux frames ; l'erreur d'interpolation (Hermite pour les corps
massifs, linéaire pour les masses-tests) est **purement visuelle**, la physique n'en dépend pas. Ordre de
grandeur à mesurer au prototype (**NON VÉRIFIÉ**) ; si visible, plafonner Δ en R1 (Worker produisant des frames
plus serrées que la cadence d'affichage) sans changer le protocole.

### 2.2 Blocs de masses-tests, mode C (ADR-0009)

Règles et vocabulaire (anneau, bloc, ancre, génération, t_M, t_V) : [ADR-0009](../adr/0009-masses-tests-pas-decouples-blocs.md).
Mode B : même déroulé dans le Worker de simulation, un seul shard, appels directs au lieu de messages.

```mermaid
sequenceDiagram
    autonumber
    participant W as sim-worker
    participant I as Ias15Integrator
    participant S as Shards 1..k
    participant C as bridge

    loop Tant que t_M < fin du bloc le plus lointain demandé
        W->>I: step (jamais coupé par un bloc ou une frame)
        I-->>W: polynôme P_j
        W->>S: ring-push(génération, j, P_j)
    end
    W->>S: block-run(génération, m, début, fin) dès que t_M ≥ fin
    S->>S: table des nœuds par niveau, pas dyadiques, contacts du bloc
    S-->>W: block-report(génération, m, contacts, stats)
    alt k rapports, aucun contact
        W->>W: t_V = fin du bloc m
        W->>S: block-validated(m) - libère état de début et polynômes ≤ t_V
    else contact le plus précoce (t_c, bodyId massif, bodyId masse-test)
        W->>I: reprise de l'état du bloc, ré-intégration, stepTo(t_c)
        W->>S: rollback(génération + 1, m, t_c) puis ring-push du nouveau polynôme
        Note over W,S: re-propagation sur [début, t_c], re-détection jusqu'à stabilité, impact appliqué en t_c, ancre = t_c
    end
    loop Frames t_k ≤ min(t_V, t_present + leadFrames·Δ)
        W->>S: shard-sample(t_k)
        S-->>W: shard-samples (sortie dense des sous-pas du bloc validé)
        W-->>C: frame(t_k) - massifs par sortie dense de l'anneau
    end
    W->>S: block-retire(m) après la dernière frame du bloc m
```

Les réponses d'une génération périmée sont ignorées ; aucune décision ne dépend de l'ordre d'arrivée des rapports.

## 3. Événement utilisateur puis annulation

Exemple : modifier la masse d'un corps (EF-16, EF-17). **Événement immédiat** (`HostCommand::SubmitNow`, ADR-0022
point 5, lot P5d) : en marche, `t_e` = instant courant du monde, au plus `MAX_LEAD_S` (32 j) après la date affichée,
ajout au journal seul, aucune invalidation ; en pause, `t_e` = date présentée, par `rebuild` (ADR-0021 point 5) si le
monde est en avance sur l'image figée. Un événement planifié (`Submit`) d'époque antérieure à la date présentée est
refusé (`world-event-before-present`). Dans tous les cas, l'instant exact est inscrit au journal, ce qui rend le rejeu
déterministe (ADR-0005, ENF-08).

**Saut d'horloge après un événement `Massif` ou un changement de niveau** (ADR-0022 « Effets ») : la synchronisation
dure vide l'anneau, et une région née d'un `set-fidelity` n'est lisible qu'à partir de `t_e` ; si la date présentée
est alors antérieure au premier instant lisible du monde (`World::earliest_readable_tdb_s`), l'hôte y ramène
l'horloge : saut ≤ 32 j, au plus `MAX_LEAD_S`. La classe `MasseTest` n'a pas ce saut.

Le paragraphe suivant et le diagramme décrivent le prototype web (ADR-0009 règle 6 d'origine) ; dans le moteur natif,
la règle 6 ne vaut que pour la classe `Massif` (ADR-0022), `apply_event` s'exécute dans le fil de simulation entre
deux propagations, et un rejeu (`Cancel`, `submit` rétroactif) fige l'horloge à la date présentée, émet `Progress` et
teste l'arrêt entre deux tranches (ADR-0021 point 10).
Avec les masses-tests en avance (ADR-0009, règle 6), « intègre jusqu'à tE » signifie : invalider la fenêtre
calculée au-delà de tE (génération + 1), reprendre le massif à l'état de reprise du bloc contenant tE, restaurer
les masses-tests au début de ce bloc et les re-propager jusqu'à tE exactement ; l'horloge reste bornée en tE
pendant ce calcul (≤ 2 blocs, budget ≤ 0,5 s à 1 an/s). Les frames déjà envoyées restent valides.

```mermaid
sequenceDiagram
    autonumber
    actor U as Utilisateur
    participant UI as ui.BodyInspector
    participant C as bridge.SimClient
    participant W as sim-worker
    participant Core as sim-core.Simulation
    participant Reg as events.EventRegistry
    participant S as SnapshotStore
    participant Log as EventLog

    U->>UI: saisit masse et règle de rayon
    UI->>UI: validation de saisie - nombre, unité, masse supérieure à 0
    alt saisie invalide
        UI-->>U: message traduit, aucun événement
    else saisie valide
        UI->>C: submit(modify-body, immédiat ou tTdbS planifié)
        C->>W: submitEvent(DTO)
        W->>Reg: validation par schéma du type
        alt refusé par le schéma ou instant passé
            W-->>C: error(code)
            C-->>UI: message traduit
        else accepté
            W->>Core: apply(événement, tE)
            Core->>Core: intègre jusqu'à tE exactement - pas coupé
            Core->>S: snapshot avant événement, lié à eventId
            Core->>Reg: apply du type : état vers nouvel état, sans mutation
            Core->>Log: ajout de eventId, tE, séquence
            W-->>C: eventApplied(eventId, tE, avertissements éventuels)
            C-->>UI: événement listé, annulable
        end
    end

    U->>UI: Annuler eventId
    UI->>C: undo(eventId)
    C->>W: undo(eventId)
    W->>Core: restore(snapshot avant eventId)
    Core->>S: lecture du snapshot
    Core->>Log: retrait de eventId
    Core->>Core: replayTo(t courant) avec les événements restants
    Note over Core: Etat bit-identique à celui obtenu sans l'événement, au même instant (EF-15)
    W-->>C: layout si la liste de corps change, puis nouvelles frames
    C->>C: purge des frames postérieures à tE
    W-->>C: eventApplied(undo de eventId)
    C-->>UI: événement retiré
```

Le retour arrière dans le temps (EF-08) suit le même chemin : snapshot le plus proche avant la date visée,
puis ré-intégration déterministe jusqu'à cette date. Si la ré-intégration dure plus de 0,5 s, l'UI affiche une
progression ; le rendu continue sur la dernière frame valide.
Tout snapshot contient l'état interne complet de l'intégrateur (`b`, `e`, `dt`, résidus compensés) : c'est ce
qui rend la ré-intégration bit-identique ([modele-dynamique.md § Snapshots](../physics/modele-dynamique.md#snapshots-et-reprise)).
Classes, fréquence et plafond mémoire : [budget-performance.md § 4.1](budget-performance.md).

## 4. Détection d'impact

La détection est continue sur chaque intervalle d'intégration (EF-24) ; le contact produit un événement
`impact` au même format que les événements utilisateur (ADR-0005), donc journalisé, annulable et rejouable.

```mermaid
sequenceDiagram
    autonumber
    participant Core as sim-core.Simulation
    participant I as Integrator
    participant CD as CollisionDetector
    participant Reg as EventRegistry
    participant IM as models.ImpactModel
    participant RM as models.RocheMonitor
    participant S as SnapshotStore
    participant W as sim-worker
    participant C as bridge
    participant UI as ui.ImpactReportPanel
    participant R as render

    Core->>I: step sur l'intervalle t0 à t1
    I-->>Core: sortie dense sur l'intervalle
    Core->>RM: vérification des limites de Roche
    opt limite franchie
        RM-->>Core: avertissement rupture par marée non simulée
        Core-->>W: warning(roche, corps)
    end
    Core->>CD: detect(intervalle, trajectoires, rayons)
    alt aucun contact
        CD-->>Core: rien
    else contact à tc compris entre t0 et t1
        CD-->>Core: contact(a, b, tc)
        Core->>I: reprise du pas depuis t0, arrêt exact à tc
        Core->>S: snapshot avant impact
        Core->>Reg: événement impact(a, b, tc), origine simulation
        Reg->>IM: fusion, énergie, cratère, régime, débris estimés
        IM-->>Reg: nouvel état + rapport chiffré avec unités
        Reg-->>Core: nouvel état, liste de corps modifiée
        Core-->>W: layout puis frames
        W-->>C: impactReport(eventId, énergie J et TNT, cratère, régime, débris estimation)
        C-->>UI: affichage du bilan
        C-->>R: effet visuel au point d'impact, piloté par le rapport
    end
```

Critère de contact, fusion et lois d'échelle : `docs/physics/` (EF-25 à EF-29). Les masses-tests qui
touchent un corps massif suivent le même chemin, avec un modèle d'impact de masse-test défini par
l'astrophysicist. Leur contact est détecté dans le sous-pas de la masse-test, rapporté par bloc, et résolu après
les k rapports du bloc (contact le plus précoce, rejet et re-propagation : ADR-0009 règle 5, § 2.2) ; un contact
massif–massif détecté en avance reste provisoire jusqu'à la validation de son bloc.

## 5. Recherche puis vol animé

Le vol (EF-10b) est une trajectoire de caméra **définie relativement aux corps en mouvement** : la position
caméra est recalculée à chaque frame à partir de la position interpolée du départ et de la cible, pour que la
cible reste atteinte même si elle se déplace pendant le vol (temps non mis en pause). Le profil est une
seule courbe continue en trois phases (dézoom, traversée, zoom), à accélération continue ; la durée est une
fonction logarithmique de la distance, bornée à [2 s, 6 s].

```mermaid
sequenceDiagram
    autonumber
    actor U as Utilisateur
    participant SB as ui.SearchBox
    participant T as i18n
    participant F as navigation.FlyToController
    participant O as navigation.OrbitController
    participant Rig as navigation.CameraRig
    participant C as bridge
    participant R as render

    U->>SB: tape « saturne »
    SB->>T: normalizeForSearch et noms FR + EN
    T-->>SB: suggestions Saturne
    U->>SB: valide
    SB->>F: flyTo(saturn)
    F->>C: positions et rayons du départ et de la cible
    F->>F: plan : distance de dézoom englobant départ et cible, durée bornée 2 à 6 s
    F->>F: points de passage contournant les corps sur le trajet
    F->>O: suspendre
    F-->>SB: started
    loop Chaque frame jusqu'à la fin
        F->>C: positions interpolées courantes du départ et de la cible
        F->>F: s(tau) continue, pose = mélange des ancrages + altitude logarithmique
        F->>Rig: pose float64
        Rig->>R: pose caméra
        alt entrée souris, clavier ou tactile
            U->>O: geste utilisateur
            O->>F: cancel()
            F->>O: reprise depuis la pose courante
            F-->>SB: interrupted
        end
    end
    F->>Rig: ancrage = Saturne, cible à environ un tiers de la hauteur d'écran
    F->>O: reprise en suivi de la cible (EF-09)
    F-->>SB: finished
```

Testabilité : le planificateur de vol est une fonction pure (départ, cible, trajectoires échantillonnées →
fonction pose(τ)) testée en Node : bornes de durée, continuité du profil de vitesse échantillonné, distance
aux corps toujours supérieure à leur rayon (EF-09b, EF-10b).

## 6. Événement depuis l'interface jusqu'au rapport (moteur natif, lot U3, 2026-11-15)

Code livré à `4fd26e8` ; types et règles : [contrat-api-e1.1.md](contrat-api-e1.1.md) révision 6 (A-20 à A-26). Exemple :
tir visé sur la Lune avec la case « Mettre en pause à l'impact » cochée (Q4), temps en marche à l'ouverture (D76).

```mermaid
sequenceDiagram
    actor U as Utilisateur
    participant UI as ui (Ui::frame, event_form, notices, impact_report)
    participant D as app::dispatch
    participant H as world::host (fil de simulation)
    participant EC as app::product_events::EventsCache
    U->>UI: ouvre « Créer un corps »
    UI->>D: Pause(true) (D76, le formulaire note qu'il a mis la pause)
    D->>H: HostCommand::Pause(true)
    U->>UI: saisit, « Créer », quand = maintenant
    alt temps relancé par l'utilisateur pendant la saisie
        UI-->>U: refus local ui-form-pause-for-state + bouton « Mettre en pause » (aucune commande)
    else temps en pause
        UI->>D: SubmitNow { kind: "spawn-body", payload } puis Pause(false)
        D->>H: HostCommand::SubmitNow (t_e = date présentée, rejeu si le monde est en avance)
        H-->>UI: EventApplied(id) → HostNoticeView { event: Some(id) } (Info, fermée après 8 s)
        H->>EC: vue publiée (EventsView) ; EC relit HostHandle::events() aussitôt (notice d'événement) ou toutes les 250 ms
    end
    Note over H: le monde avance jusqu'à 32 j devant la date affichée
    H-->>UI: Report(id_impact, rapport) dès que le monde atteint l'impact
    UI->>UI: rapport retenu tant que la date affichée < époque de l'impact
    UI->>D: Pause(true) quand la date affichée atteint l'impact (case Q4)
    UI-->>U: fenêtre « Rapport d'impact » ouverte seule ; journal : ligne à la date affichée, numéro = rang
    U->>UI: « Annuler » sur la ligne User (D54)
    UI->>D: Cancel(id)
    D->>H: HostCommand::Cancel(id) (rejeu, Progress, ADR-0021 point 10)
```

Un événement daté passe par `Submit { epoch_tdb_s }` ; `dispatch` refuse localement une époque antérieure à la date
présentée (`ui-event-date-past`). Position et vitesse ne se modifient que « maintenant » (`ui-form-state-now-only`).
Mesures : CA-45 depuis l'interface 0,33 s (masse-test) et 0,30 s (massif) en médiane, pause et reprise comprises
(`measurements/u3/README.md`).
