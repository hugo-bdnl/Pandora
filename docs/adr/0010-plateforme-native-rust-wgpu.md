# ADR-0010 : Plateforme du moteur natif — Rust + wgpu, accès Vulkan direct par `as_hal` au besoin

- Statut : Accepté (2026-10-20, décision owner D36). Remplace ADR-0001, ADR-0007, et en partie ADR-0002, ADR-0003,
  ADR-0006 ; relit ADR-0008 et ADR-0009 en fils natifs (§ « Effet sur les ADR existants »).
- Décideurs : owner (Hugo), solution-architect, qa-engineer (rapport Q4), orchestrateur

## Contexte
D22 abandonne le web ; D23 impose un moteur maison natif et une comparaison Rust + wgpu contre C++ / Vulkan avant
l'ADR ; D28 la fait trancher par un prototype de départage (spec 002), même périmètre, mêmes critères, sur la machine de
référence (D18 : Ryzen 5 5500, RX 6700). Contraintes : 60 fps en qualité par défaut (D26), qualité non négociable
puis consommation minimale (D30b), déterminisme même binaire / même machine (ENF-08, EF-31), bibliothèques C/C++
autorisées dans des crates d'enveloppe isolés si Rust est retenu (D33). Cette décision lance l'étape E1.1.

Sources : [étude de plateforme](../architecture/etude-plateforme-native.md) (§ 2.5 grille, § 4 recommandation),
[spec 002](../specs/002-prototype-departage-natif.md) (§ 2.4 règles D1 à D7, § 9 grille),
[rapport Q4](../../proto/results/q4-rapport-final.md) (chiffres ci-dessous, sauf mention),
[campagne Q3](../../proto/results/campaign-2026-10-20/q3.md), recettes Q2 `proto/results/acceptance-{rs,cpp}/q2.md`,
[décisions owner](../00-cadrage/decisions-owner.md) (D22 à D36).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **Rust + wgpu** (+ trappe `as_hal` / ash) | Étude 85/100. Prototype : tous les CA éliminatoires mesurés PASS ; physique bit-identique à cpp (`bench` 10 ans, 1/2/3/6 fils) ; accélération 6 fils 3,91 ; `r1` mono-fil 120,0 an/s (1,17 × cpp) ; build propre 31,9 s, tests 24,9 s ; démarrage 0,67 s ; 14 lignes `unsafe`, un seul fichier ; FMA implicite absente, `libm` portable | Prototype : GPU médian `path` 0,97 ms (cpp 0,16) ; soumission `drawcalls` 3,42 ms (cpp 1,39) ; build incrémental 31,2 s (cpp 4,4 ; cible 15) ; RAM / VRAM 751 / 614 Mo (cpp 479 / 329) ; 197 crates ; binaire 15 Mo ; une majeure wgpu cassante par trimestre (C9 3/5) ; ray tracing expérimental, pas de sparse (C2 3/5) | Étude § 2.2, § 2.5 ; Q4 § 2, § 3 |
| Rust + ash (Vulkan brut) | Étude 84/100 ; tout Vulkan 1.4 (C2 5/5) | Tout le rendu en `unsafe` ; ash sans publication depuis 2024-04 (0.38.0) ; **non prototypé** | Étude § 2.2, § 2.5 |
| C++ 20 + Vulkan-Hpp / VMA | Étude 76/100. Prototype : PASS partout (après 2 corrections en recette) ; GPU et soumission plus rapides ; incrémental 4,4 s ; mémoire plus basse ; `bench` 6 fils 2,21 an/s (1,20 × rs) | Accélération 3,57 (3,36 sur binaires propres, marge mince) ; build propre 66,1 s, tests 70,5 s ; déterminisme par discipline (`/fp:precise`, `det_math` maison) ; pas de TSan sous MSVC | Étude § 2.4, § 2.5 ; Q4 § 2, § 5 point 4 |

Grille § 9 recalculée : **rs 80 / cpp 84, écart 4 < 5 : égalité** ; la règle § 9.3 applique la recommandation de
l'étude (Rust : moins de code non sûr, déterminisme plus simple). Le verdict est **indicatif** : CA-40 a échoué (relevé
agents incomplet), donc la note C1 (20 %) n'est pas probante au sens strict (Q4 § 4.2). L'écart de performance vient
surtout de la passe planètes de rs (choix du lot G3), pas de la plateforme : sur le calcul pur, les deux sont à moins
de 20 % l'une de l'autre ; sans les termes GPU et soumission, rs 82 / cpp 84 (Q4 § 1 point 2, § 5 point 1).

## Décision
**Le moteur est écrit en Rust, rendu par wgpu sur Vulkan ; ce que wgpu n'expose pas passe par `as_hal` (ash), sans
changer de langage.** Point de départ = pile de la variante rs (spec 002 § 3.2) : Rust épinglé par
`rust-toolchain.toml` (1.99.0), wgpu 30.0.x, winit, egui, glam, rayon, `libm`, WGSL validé par naga dans un test,
`cargo nextest`, clippy, rustfmt, `cargo deny`. Versions épinglées, montée de wgpu une fois par étape, pas en continu
(étude § 4.2). Tout changement de bibliothèque majeure passe par le catalogue de réutilisation (D30) et un ADR.

Règles d'architecture reprises du prototype (vérifiées par ses CA) :

1. **Cœur sans GPU.** Physique, générateur procédural et CLI dans des crates sans dépendance graphique, testables en
   ligne de commande ; la physique tourne sur son fil, publie les polynômes des pas acceptés et n'est jamais coupée par
   l'horloge de présentation (spec 002 F9, F10). SI, float64, TDB, ICRF barycentrique : ADR-0003 inchangé sur ce point.
2. **Coordonnées hiérarchiques.** Position universelle = cellule `i64³` de côté 2⁴⁰ m + décalage `f64³`
   (|décalage| ≤ 2³⁹ m par axe) ; rendu relatif caméra : soustraction entière puis f64 sur CPU, envoi en f32
   (spec 002 F3 ; CA-22 : 10 km à 10²⁶ m ; CA-23 : 0 px de tremblement).
3. **Profondeur.** Reverse-Z, plan lointain infini, D32 flottant, plan proche ≤ 0,05 m (spec 002 F4 ; CA-24 : 0 pixel
   de z-fighting). Remplace le log depth d'ADR-0003.
4. **Déterminisme.** Règles D1 à D7 de la spec 002 § 2.4, obligatoires dans tout code de simulation et de procédural :
   pas de FMA implicite ni de *fast-math*, FMA explicite interdite ; cible x86-64 de base ; transcendantes uniquement
   via `libm` (`clippy.toml` `disallowed-methods`) ; parallélisme par corps cible, somme en ordre d'indice ; aucune
   dépendance à l'horloge, à l'ordonnancement, à l'ordre d'une table de hachage ; FTZ / DAZ à 0 vérifiés au démarrage
   du fil ; hachage SHA-256 de l'état (D7). Preuve : hachage identique pour 1, 2, 3, 6 fils (CA-14) et à 100 ans (CA-15).
5. **`unsafe` confiné.** `#![forbid(unsafe_code)]` dans tous les crates, sauf : le module de trappe Vulkan du crate de
   rendu (un seul fichier, comme `hal_trap.rs`) et les crates d'enveloppe FFI autorisés par D33. Toute extension de
   cette liste passe par la revue.
6. **Trappe `as_hal`.** Seul chemin vers Vulkan brut ; isolée dans le module ci-dessus ; si un besoin dépasse la
   trappe, repli Rust + ash **pour le seul crate de rendu** (étude § 4.1 point 3).
7. **Un crate, un propriétaire par tâche.** Découpage repris du prototype (`sim`, `procgen`, `sim-cli`, `coords`,
   `render` avec un sous-dossier par passe, `app`) ; L0 de chaque étape crée modules et API vides pour qu'aucun fichier
   ne soit partagé entre lots parallèles (spec 002 § 3.1).

## Conséquences
**À traiter dès E1.1, avant toute autre fonctionnalité de rendu** (D36) :

| # | Point mesuré | Sortie exigée |
|---|---|---|
| E1 | Passe planètes rs 0,61 à 0,77 ms **à toutes les altitudes**, 0,62 ms à 10¹⁵ m (cpp 0,014) ; CPU par frame `path` 1,65 ms (cpp 0,31) | Rendu découpé par corps (scissor ou équivalent) ; passe planètes ≤ 0,05 ms médiane par décade au-delà de 10⁷ m d'altitude `[proposition architecte]`, à cpp 0,011 à 0,026 ms ; CPU par frame mesuré et attribué (Tracy) entre notre code et wgpu |
| E2 | Build incrémental 31,2 s, proche du build propre (31,9 s), cause non analysée (Q4 § 5 point 5) | Médiane ≤ 15 s sur le protocole CA-41 (modification d'une ligne de l'intégrateur) ; leviers : découpage en crates, éditeur de liens, profil de dev |
| E3 | Arrêt par le chien de garde : 1 sur 16 exécutions `drawcalls` release, sans stderr ni code (Q4 § 5 point 6) | Cause identifiée et corrigée ; puis 0 arrêt sur ≥ 50 exécutions consécutives avec journaux conservés (si le taux était 1/16, la probabilité de 0 sur 50 serait ≈ 4 %) |
| E4 | `drawcalls` plafonné à 165 fps (fréquence de l'écran) malgré `immediate`, `cpu_frame_ms` 5,97 ms ; même binaire à ≈ 590 fps sur `path` (Q4 § 5 point 2) | Mode de présentation réellement obtenu journalisé ; fps de `drawcalls` non bornés par l'écran en `immediate`, ou cause documentée ; soumission (3,42 ms) remesurée après E1 |

- **Plus facile** : déterminisme et parallélisme vérifiés par le compilateur et `clippy` plutôt que par discipline ;
  un seul outil de build, test, lint et licences ; harnais et tests du prototype réutilisables comme référence.
- **Plus difficile** : ruptures d'API wgpu ; fonctions GPU avancées (ray tracing stable, ressources sparse pour les
  surfaces, étapes 3-4) hors de wgpu, donc par la trappe ; plus de dépendances (197 crates : `cargo deny` dans la
  commande unique de test) ; mémoire supérieure à cpp, dans le budget ENF-04 (≤ 4 Go).
- **Risques résiduels et suivi** :
  - **CA-29 limité** : le dispatch Vulkan brut a tourné sur un device wgpu **privé** (file exclusive), pas dans la frame
    de l'application sur sa file de rendu ; `meshShader` et `sparseBinding` sont à true sur la RX 6700, donc vrai et
    faux non discriminés (Q4 § 5 point 7). Suivi : avant le premier usage produit de la trappe, test d'enregistrement de
    commandes brutes dans la frame de rendu et contrôle négatif sur une fonctionnalité absente ; échec = repli ash du
    crate de rendu.
  - **CA-40 incomplet** : la note agents (20 %) repose sur un relevé à trous ; deux défauts majeurs rs de plus
    suffisaient à faire basculer vers « C++ gagne » (Q4 § 3.1). La décision s'appuie sur la règle d'égalité et sur
    l'étude, pas sur une victoire mesurée. Suivi : défauts et builds en échec relevés par lot en E1.1 ; un enlisement
    des agents en Rust (signal de l'étude § 4.2) rouvre la question par un nouvel ADR.
  - **Règle d'équité 3** : écart confirmé, l'orchestrateur a corrigé du code cpp (commit `41985d9`, 3 lignes), biais
    léger en faveur de cpp, consigné dans `agent-metrics.csv` ; il ne joue pas contre l'option retenue.
  - **Une seule machine** (AMD RX 6700, pilote propriétaire) : aucun chiffre NVIDIA ou Intel ; l'attribution de l'écart
    GPU à G3 est très probable mais **NON VÉRIFIÉ** par une expérience contrôlée (E1 la confirmera ou non).

## Effet sur les ADR existants
| ADR | Effet | Conservé |
|---|---|---|
| 0001 Web + Three.js | Remplacé (D22, D36) | — |
| 0002 TypeScript en Web Worker | Remplacé en partie : Rust, fil natif | Cœur sans GPU, interface d'intégrateur, REBOUND oracle hors ligne jamais embarqué |
| 0003 Précision et repères | Remplacé en partie : log depth → règle 3 ; soustraction f64 seule → règle 2 | SI, float64, TDB, ICRF barycentrique, unités dans les noms, UTC ↔ TDB à l'UI, échelle réelle par défaut |
| 0004 Horizons au build | Inchangé | Tout |
| 0005 Événements | Inchangé | Tout (le « Worker » se lit « fil de simulation ») |
| 0006 Outillage web | Remplacé en partie par la pile ci-dessus | i18n FR/EN (anglais par défaut), écran de crédits, tests visuels sur la machine de référence |
| 0007 `ArrayBuffer` + Cloudflare Pages | Remplacé : pas de navigateur, pas d'hébergement | — |
| 0008, 0009 Masses-tests | Inchangés sur le fond ; Worker et shards se lisent fils natifs, messages se lisent canaux en processus ; go partiel D19 caduc | Options, invariants de déterminisme, blocs dyadiques |
