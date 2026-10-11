# Périmètre et feuille de route — Pandora

_Version : 2026-10-11. IDs d'exigences : [exigences.md](exigences.md). Décisions : [decisions-owner.md](decisions-owner.md)._

## Dans le périmètre (R1)

| Domaine | Contenu R1 | Exigences |
|---|---|---|
| Plateforme | Web, Three.js, TypeScript strict, site statique public, code privé | ENF-16 |
| Données | Vecteurs d'état JPL Horizons pré-calculés au build, embarqués, hors ligne | EF-01, ENF-13 |
| Corps massifs | Soleil, 8 planètes, Pluton, Cérès, Vesta, Pallas, Lune (Mars, planètes géantes et Pluton au barycentre de leur système ; Charon en R1.1) | EF-02 |
| Petits corps | Astéroïdes et comètes en masses-tests | EF-03 |
| Physique | N-corps Newton + correction 1PN (Soleil), IAS15, Web Worker, collision continue, déterminisme | ENF-05 à ENF-08, ENF-10, EF-24 |
| Temps | Pause, 1 s/s à ≥ 1 an/s, saut à une date, retour arrière | EF-05 à EF-08 |
| Rendu | Textures réelles, rendu relatif caméra, log depth, marqueurs, échelle réelle / agrandie | EF-09 à EF-13 (navigation libre et vol vers un objet : EF-09b, EF-10b) |
| Événements | Les 4 types, dans l'ordre ci-dessous, sur un système extensible | EF-14 à EF-30, ENF-09 |
| Sauvegarde | Export / import JSON de scénario | EF-31, EF-32 |
| UI | EN (défaut) + FR, écran crédits CC BY 4.0 | EF-33, EF-34 |

### Ordre de livraison des événements R1

| Ordre | Événement | Pourquoi cet ordre | Exigences |
|---|---|---|---|
| 1 | Modifier les paramètres d'un corps (masse, y compris étoiles ; rayon ; position ; vitesse ; à un instant précis) | Pose l'ordonnanceur d'événements, les snapshots et l'annulation | EF-14 à EF-19 |
| 2 | Supprimer un corps | Le plus simple ; valide la gestion dynamique de la liste des corps | EF-20 |
| 3 | Faire apparaître un corps (météore, astéroïde, planète, étoile ; trajectoire libre ou visée) | Réutilise 1 et 2 ; prérequis des impacts | EF-21 à EF-23 |
| 4 | Impacts et conséquences (fusion, énergie, cratère, régime, débris indicatifs) | Dépend de 3 et de la détection continue | EF-24 à EF-30 |

### Liste fermée des paramètres modifiables en R1

Masse, rayon, position, vitesse — pour tout corps, Soleil compris (EF-16). Toute autre demande de paramètre est versée au backlog et planifiée dans une release ultérieure, jamais ajoutée en cours de R1.

## Hors périmètre R1

| Élément | Statut |
|---|---|
| Forces de marée, pression de radiation, forces non gravitationnelles (comètes) | Hors R1 ; à réévaluer |
| Modèle de rupture par marée (limite de Roche) | R2 ; en R1, simple avertissement quand la limite est franchie, intégré au rapport d'impact si un impact suit (Q7, EF-29b) |
| Entrée atmosphérique des impacteurs (freinage, fragmentation) | Hors R1 ; mention « atmosphère non modélisée » dans le rapport d'impact (EF-27) |
| Fragmentation physique simulée des débris (au-delà de l'estimation indicative) | Hors R1 |
| Modèle stellaire évolutif, vent stellaire | R2 |
| Autres paramètres modifiables (rotation, composition, albédo…) | Backlog, non planifié |
| Application native, moteur C++ | Hors périmètre sauf échec du prototype (voir plus bas) ; Tauri envisageable plus tard |
| Embarquer REBOUND (GPL) | Exclu : oracle de validation hors ligne uniquement |
| Comptes utilisateurs, serveur, base de données | Exclu (site statique, 0 €) |
| Mobile / tablette | Non ciblé en R1 (aucune exigence de perf définie) |

## Feuille de route

| Release | Objectif | Contenu | Jalon de sortie |
|---|---|---|---|
| **R0 — Prototype go/no-go** | Lever le risque performance avant tout développement produit | Voir ci-dessous | Décision go / no-go présentée à l'owner |
| **R1** | Le vrai système solaire, modifiable, avec impacts | Tout le « Dans le périmètre » ci-dessus | Critères S1–S4 de [vision.md](vision.md) atteints ; toutes les exigences R1 vérifiées avec preuve |
| **R1.1** | Systèmes de lunes | Galiléennes, Titan, Triton, Charon… + J2 planétaire | EF-04 vérifiée ; ENF-01 et ENF-05 toujours tenues |
| **R2** | Physique stellaire poussée + interstellaire | Modèle stellaire évolutif (évolution, vent stellaire, température d'équilibre des planètes) ; ʻOumuamua, Borisov, objets inventés | EF-35 à EF-39 |
| **R3+** | Au-delà du système solaire | Étoiles proches, exoplanètes | EF-40, EF-41 |
| Plus tard | — | Lien partageable, Tauri, kernel DE440s pour dates arbitraires | Non planifié |

Pas de deadline ; qualité avant délai ; une release n'est close qu'avec preuves (tests, mesures, captures).

## Première tâche de développement : prototype de performance go/no-go

Condition posée par l'owner à l'adoption du web (2026-10-11).

**Scène du prototype** : ≈ 300 corps massifs + 10⁴ particules (masses-tests, rendu instancié) + atmosphère (diffusion) sur un corps, physique IAS15 dans un Web Worker, rendu Three.js relatif caméra avec log depth.

| # | Critère de passage | Seuil | Mesure |
|---|---|---|---|
| P1 | Fluidité GPU milieu de gamme (GTX 1660 ou RTX 3050), 1080p | fps médian ≥ 60 sur 60 s | Compteur de frames instrumenté, capture archivée |
| P2 | Débit physique | ≥ 1 an simulé / s réelle, simultanément à P1 | Horloge du Worker |
| P3 | Thread principal libre | `[proposition PO]` aucune tâche longue > 50 ms imputable à la physique | Profilage navigateur |
| P4 | VRAM | `[proposition PO]` < 1,5 Go (budget ENF-04) | Outil GPU du navigateur / pilote |
| P5 | iGPU (informatif) | `[proposition PO]` fps médian mesuré et consigné ; non bloquant pour le go | Même protocole |

**Décision** : P1 et P2 passent → **go** web TypeScript. Sinon, repli dans cet ordre, soumis à l'owner :

1. Physique portée en C++ ou Rust compilé en WASM (rendu Three.js conservé) ; re-mesure P1–P2.
2. Si encore insuffisant : réexamen d'une application native.

Le choix entre les replis est une décision owner (escalade par l'orchestrateur).

## Points tranchés après l'entretien (orchestrateur, 2026-10-11)

Points mineurs décidés par l'orchestrateur sur recommandation du PO (rôle défini dans `CLAUDE.md`).

| # | Question | Décision |
|---|---|---|
| Q1 | Plage de dates T0 | Grille de dates pré-calculées, pas journalier, sur une plage d'environ un siècle autour d'aujourd'hui ; plage exacte fixée par l'astrophysicist selon la validité Horizons / DE440. Kernel DE440s si des dates arbitraires deviennent nécessaires. **Fixé** : 1976-01-01 à 2076-12-31 TDB, un fichier par année chargé à la demande (EF-01). |
| Q2 | iGPU de référence (ENF-02) | Intel Iris Xe par défaut ; remplacé par l'iGPU d'un portable de l'owner s'il en fournit un, pour mesurer réellement. |
| Q3 | Effets visuels obligatoires en R1 | Décision owner D15 : textures, atmosphère Terre, anneaux, HDR + bloom en R1 ; ombres / éclipses en R1.1. |
| Q4 | Rayon par défaut après changement de masse | Densité constante ; rayon constant reste sélectionnable. Pour une étoile : relation stellaire par défaut (EF-18). |
| Q5 | Réseau de mesure du chargement < 5 s | 4G / 20 Mbit/s, cache vide. |
| Q6 | Navigateurs et portée du déterminisme | Chrome + Edge en R1 ; déterminisme garanti sur même machine et même navigateur. Firefox et inter-navigateurs réévalués plus tard. |
| Q7 | Rupture par marée lors d'impacts | Avertissement simple en R1 quand la limite de Roche est franchie ; modèle de rupture en R2. |
