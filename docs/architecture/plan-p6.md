# Plan du lot P6 : apparition, contacts, impacts et conséquences

_solution-architect, 2026-11-11, état du code `31a2a47` ; révisé le 2026-11-11 après D62, D63 et les réponses A1 à A5
de l'astrophysicist. Exécutant : physics-dev (tous les sous-lots, deux agents au plus). Décision d'architecture
nouvelle : [ADR-0023](../adr/0023-contacts-evenements-simulation-natif.md) (Accepté, D63). Le reste vient d'ADR
acceptés (0005, 0009, 0011 à 0014, 0021, 0022) ou des décisions mineures du § 3.3._

**Statut : à exécuter, aucune décision en attente.** Q1 tranchée (D62, absorption sans transfert), ADR-0023 accepté
(D63), charge de 4,75 j acceptée, A1 à A5 répondues dans `docs/physics/` (§ 3.2). Révision du 2026-11-11 : les
changements qui touchent P6b, déjà en cours, sont repérés « **(rév. A1)** ».

## 1. Périmètre

**Dans P6**

| Élément | Référence | Sous-lot |
|---|---|---|
| Lois d'impact, fonctions pures : énergie, cratère, régime, débris, limite de Roche, rapport | EF-26 à EF-29b ; `TOL-22`, `TOL-25`, `TOL-26`, `TOL-32` à `TOL-34` | P6a |
| Détection continue : massif–massif dans le pas massif (avec limiteur de rencontre), masse-test–massif dans le sous-pas, **primaire compris**, départ en recouvrement ; la « surface = erreur » devient un contact | EF-24 ; masses-tests-pas-decouples.md § 8 règle 5 et § 8.1 ; ADR-0009 règle 5 | P6b |
| Résolution du contact dans la région (règle 5 native), arrêt de la production au contact massif, ajout d'un corps massif | ADR-0023 points 2 et 3 ; EF-21, EF-25 | P6c1 |
| Monde : survenues → événement `impact` d'origine `Simulation`, fusion parfaite, rapport ; recouvrement après un événement = impact à `t_e` (levée d'O-2) ; retrait au retour arrière ; refus à l'import | EF-24, EF-25, D54, ADR-0021 règle 8, ADR-0023 point 4 | P6c2 |
| `spawn-body` : quatre types, seuil 10¹⁶ kg, trajectoire barycentrique, relative ou visée | EF-21 à EF-23, CA-43 | P6d1, P6d2 |
| Avertissement de Roche en survol (paires massives et masses-tests de masse et rayon connus) ; mention dans le rapport d'impact | EF-29b, validation.md § Collisions | P6e1, P6e2 (rapport : P6a) |
| Mesures CA-45 et CA-23 (volet P6), journal de démo EF-30 rejoué deux fois, sous-commande `events` | CA-45, CA-23, ADR-0014 § Preuves P6, ADR-0021 preuve 16, ADR-0022 preuve 11 | P6f |
| Reports de `SUIVIS.md` : T14 de bout en bout, `plan.removed` dédoublonné, T1 affirmé à 32 j, T11 à 1/2/4/7 fragments ; masse < 1 kg refusée dès `submit` | SUIVIS (revues P5b, P5d) | P6c2, P6d1 |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Formulaires d'apparition et de visée, préréglages par type `[proposition PO]`, panneau du rapport, libellés FR/EN | U3 | `ui`, `i18n` appartiennent à ui-dev ; P6 livre les clés (§ 10) |
| `UiCommand::SubmitNow` et latence mesurée depuis l'interface | U3 | CA-45 est mesuré en P6 depuis `HostCommand` (§ 6.1) ; U3 refait la mesure par l'UI |
| Fichier `data/scenarios/demo-meteor-moon.pandora.json`, vidéo EF-30 | P8, U4, D1 | Format de scénario en P8 ; P6 livre le journal de démo et la preuve de rejeu |
| Exclusion des événements de simulation à l'export | P8 | `to_scenario` est en P8 (ADR-0021 règle 8) |
| Effet visuel d'impact ; sphère sans texture d'un corps créé ; seconde étoile éclairante | render-dev | `FrameState` inchangé |
| Banc long avec impacts ; REBOUND après fusion | Q4 | Spec, lot Q4 |
| Débris simulés, atmosphère, rotation, formes non sphériques, promotion d'une masse-test en massif (D55) | après E1.1 | impacts.md ; D55 |
| Détection en régions analytique et figée | — | Limites de modele-dynamique.md (« non modélisé ») |

## 2. Conflits et trous

| # | Constat | Résolution |
|---|---|---|
| C1 | Spec § 4 : impacts « réécrits d'après la référence TS ». La branche `feat/perf-prototype` n'a **aucun** code d'impact (`particle-shard.ts` : « intra-step contact test, contact localisation, impacts… not in scope » ; seul `docs/physics/impacts.md` existe) | Écrit d'après `docs/physics/` et les cas chiffrés de l'astrophysicist (cas A, B, C, C' ; Collins Table 6 ; L&S Table 1). Aucun test TS à porter |
| C2 | Catégorie `spawned` (squelette P7) : un seul rôle dynamique par catégorie (ADR-0011 point 2), alors qu'EF-21 veut une masse-test sous 10¹⁶ kg et un massif au-dessus | `spawned` est retirée. Un corps créé prend une catégorie existante : météore ou astéroïde < 10¹⁶ kg → `test_mass` ; astéroïde ou météore ≥ 10¹⁶ kg → `asteroid` ; `planet` ; `star`. Le type saisi reste dans la charge (`kind`) et le nom. Aucun changement du trait `Category` |
| C3 | `sequences.md` § 4 : impact « annulable », alerte de Roche avant le contact | Corrigés par D54, ADR-0021 règle 8 et impacts.md (Roche fusionnée au rapport). Réécriture décrite au § 9 |
| C4 | ADR-0022 point 1 : `SetProperty` d'une masse-test = « magasin seul » ; la détection a besoin du rayon et de la masse de la masse-test dans le propagateur | Copie `(rayon, GM)` par particule dans le propagateur, écrite par le monde depuis le magasin. Classe toujours `MasseTest`, aucune trajectoire changée (seule la détection lit ces valeurs) : conforme au « sert aux contacts » de l'ADR |
| C5 | ADR-0022 point 1 : « un impact masse-test–massif reste `Massif` » ; une absorption sans masse connue ne modifie pas le massif | La classe se calcule sur les `Change` (principe de l'ADR) : absorption = `RemoveObject` d'une masse-test → `MasseTest`. La résolution (coupe de la règle 5) a lieu quand même |
| C6 | ADR-0022 point 6 : point de synchronisation = borne de bloc ou événement `Massif` | ADR-0023 point 3 ajoute l'instant de contact résolu et l'instant d'un contact massif détecté en avance |
| C7 | ADR-0009 règle 5 : la production massive continue à travers un contact « provisoire » | Deux points massifs qui se traversent donnent une singularité au choc frontal : production arrêtée au pas du contact, masses-tests synchronisées à `t_c` (ADR-0023 point 3) |
| C8 | `massive_warnings` : « étoile » = primaire ; une seconde étoile créée (EF-21) serait marquée « corps non stellaire > 0,179 M☉ » (condition 5) | Le monde ne passe pas les corps ajoutés dans `changed` ; `spawn-body` émet lui-même les avertissements EF-19 (il connaît la catégorie). Conditions 2, 3, 6 inchangées |
| C9 | impacts.md : cible = corps le plus massif ; une masse-test peut dépasser un corps massif (D55 : jusqu'à 10³³ kg, sans gravité) | Deux rôles (A3, impacts.md § Rôles et masse d'impact). **Survivant** (identité, catégorie, règle de rayon, `Payload.target`) : primaire, puis massif devant masse-test, puis μ, puis plus petit `ObjectId`. **Cible des lois** (cratère, régime, débris, `g_t`, densité de surface, mentions de surface) : plus grande masse d'impact, à égalité le survivant. Mention `impact-survivor-lighter` si les deux diffèrent |
| C10 | Tests qui exigent le refus O-2 : `p5a_boundaries` (c2), `p5b_world` (t14, o2), `p5c_world` (rayon qui grossit), `p5d_fidelity_refusals` (vers N-corps) ; `check_no_overlap`, `check_touched_no_overlap`, `check_region_overlap`, `WorldError::EventOverlap` | Réécrits en P6c2 : impact à `t_e`, plus de refus ; les trois contrôles et la variante d'erreur sont retirés |
| C11 | `Report` n'a pas de champ pour un régime catégoriel ; `Unit` n'a ni joule, ni m³, ni J/kg, ni kg m² s⁻¹, ni radian | Variantes d'unité ajoutées (`model`, `#[non_exhaustive]`) ; régime porté par une clé `impact-regime-*` dans `warnings` (`Report` inchangé) |
| C12 | `particle.rs` signale déjà une masse-test dans le primaire, mais au début des sous-pas seulement : une traversée du Soleil entre deux débuts de sous-pas n'est pas vue (§ 8.1 règle 5) | Le primaire entre toujours dans le test intra-sous-pas (P6b) |
| C13 | Taille : `testmass/propagator.rs` 1 254 lignes, `world.rs` 852, `region/nbody.rs` 841 (règle : 800 au plus) | Étape 0 de P6b, P6c1, P6c2 : découpe sans changement de comportement, avant tout ajout |
| C14 | `masses-tests-donnees.md` § 2.2 : masse d'une masse-test par GM, sinon diamètre et densité, sinon estimation (O-3 non sourcé) ; dans l'échantillon seul Eros a un GM | Masse d'impact = `gm` s'il est > 0, sinon `G × mass`, sinon inconnue → absorption (D62). Condition d'A5 : `modify-body` garde `mass` et `gm` couplés sur une masse-test (P6d1) |
| C15 | Hôte : l'horloge n'est ramenée au premier instant lisible que si `report.applied` n'est pas vide ; un contact « disparu » coupe et vide l'anneau sans événement | Condition élargie à `earliest_readable > date voulue` (P6c2) |
| C16 | Tir visé (modele-dynamique.md) : « `ê ⟂ û` unitaire » sans choix ; plage de `t_i − t_s` non fixée (« à fixer en spec ») | Fixés par A4 (modele-dynamique.md § Domaine du tir visé) : azimut saisi, repli Gram–Schmidt, `t_i − t_s` ≤ 1 année julienne, vitesse ≥ libération mutuelle, vérification en marche avant (§ P6d1) |
| C17 | `EventContext` ne porte pas de quoi intégrer ; la visée a besoin du champ massif | `StateLookup::aimed_state` (méthode par défaut, aucun implémenteur existant cassé), ADR-0023 point 5 |
| C18 | Spec : P6 = 4 j | Plan : ≈ 4,75 j (détection et résolution plus lourdes que prévu, découpes de fichiers), accepté (Q2) |
| C19 | A4 : visée vérifiée en marche avant ; un échec n'est connu qu'à `apply` (la validation ne lit pas le monde) | `AimFailed` à `apply` → événement `Skipped` avec motif (ADR-0021 règle 6), comme une masse < 1 kg aujourd'hui. Pas de refus à `submit` ; U3 affiche la notice. Aucun changement d'ADR |
| C20 | A2 R-2 (b) : un événement qui change GM ou rayon de `P` crée des entrées pour toutes ses masses-tests proches | Balayage O(N) des particules à propriétés connues à `t_e` dans `apply_massive` et `set_contact_props` (P6e2) ; coût négligeable devant la reconstruction `rebuild_for_field` déjà faite |

## 3. Décisions

### 3.1 Owner (tranché le 2026-11-11)

- **Q1, masse-test sans masse connue qui percute un corps : option A, absorption sans transfert (D62).** Le projectile
  disparaît au contact (`RemoveObject` seul, classe `MasseTest`), le corps touché est inchangé ; rapport avec vitesse,
  angle et `impact-mass-unknown`, lois « sans objet ». Dès qu'une masse est connue (O-3 sourcé, masse saisie), la fusion
  s'applique.
- **ADR-0023 : accepté, option A sur les cinq sujets (D63).**
- **Q2, charge ≈ 4,75 j : acceptée** par l'orchestrateur (qualité avant délai).

### 3.2 Astrophysicist (réponses du 2026-11-11, dans `docs/physics/`)

| # | Verdict | Ce qui change pour le plan | Source |
|---|---|---|---|
| A1 | Confirmé | Critère, 10⁻⁶ s et 8 itérations inchangés ; marge de 1 m justifiée par 8 ulp à `|r|` = 10¹⁵ m (`TOL-54`, pas `TOL-37`) ; **la bissection s'arrête aussi si `mid == lo` ou `mid == hi`** (P6b) ; `ContactResolution::iterations` affiché par le test c2 | modele-dynamique.md § Confirmation d'un contact après la coupe ; `TOL-54` |
| A2 | Confirmé avec modification | R-1 éligibilité (rayons et GM > 0, masse-test toujours `S`, `μ_S ≤ 0,1 μ_P`, masse-test plus lourde que 0,1 μ_P sans limite) ; R-2 entrée : franchissement avant, ou événement qui crée `P`/`S` ou change état, **GM ou rayon** de l'un d'eux ; `rebuild_for_field` n'est pas une entrée sauf si le corps modifié est `P` ; R-3 contact prévu ⇔ `r·v < 0` **et** `q ≤ R_P + R_S`, `q` sous `μ_rel = μ_P + μ_S,dyn` (`μ_S,dyn` = 0 pour une masse-test) ; R-4 réarmement à `d > a_fluide` | impacts.md § Règle sans état (R-1 à R-4) |
| A3 | Confirmé avec modification | Préséance du plan = **survivant** ; **cible des lois** = plus grande masse d'impact (à égalité le survivant) ; mention `impact-survivor-lighter` (C9) | impacts.md § Rôles et masse d'impact |
| A4 | Confirmé avec modification | `v_imp ≥ √(2 (μ_T + μ_p,dyn)/(R_T + R_p))` (`μ_p,dyn` = 0 pour une masse-test) ; repli `ê₁ = unit(x̂ − (x̂·û) û)` ; `n̂` normé, départ à `(1 + 10⁻³)(R_T + R_p) n̂` ; **vérification en marche avant** dans le bac à sable, échec → `AimFailed` ; projectile massif : `TOL-24` garanti si `μ_p ≤ 10⁻⁴ μ_T`, sinon tir accepté avec `spawn-aim-massive-projectile-approximate` ; domaine de `TOL-24` : Lune à `v_imp ≥ 1,5 v_lib` (pas un refus) | modele-dynamique.md § Domaine du tir visé et tenue de `TOL-24` ; `TOL-24` |
| A5 | Confirmé avec modification | Règle `gm` > 0, sinon `G × mass`, sinon inconnue ; **condition** : sur une masse-test, `modify-body` qui écrit `mass` écrit aussi `gm = G m` (et inversement) ; `mass` et `gm` ensemble refusés ; invariant `|gm − G mass| ≤ 4 ε gm` (P6d1, `modify.rs`) | impacts.md § Masse d'impact ; masses-tests-donnees.md § 2.2 |

Les 22 cas de validation.md § Lot P6 sont rattachés aux tests au § 7.

### 3.3 Décisions mineures prises

`spawned` retirée (C2) ; préséance du survivant et cible des lois (C9, A3) ; régime dans `warnings` et unités ajoutées (C11) ;
limiteur massif sous un drapeau de `Ias15Config` (désactivé par défaut : CLI et bench inchangés, activé par le monde) ;
détection seulement en sens avant (la propagation arrière de la visée ne s'arrête jamais) ; un seul impact appliqué par
résolution, les autres contacts du même instant sont redétectés ; les cas physiques limites d'une fusion (masse inconnue,
résultat hors des bornes de la catégorie) retombent sur l'absorption dans `impact::apply` ; un impact ignoré deux fois sur
la même paire au même instant est fatal (ADR-0023 point 4) ; avertissements EF-19 d'un corps créé émis par `spawn-body`
(C8) ; `seq` de simulation en bande haute (ADR-0023 point 4) ; mesure de CA-45 depuis l'hôte (§ 6.1).

## 4. Sous-lots

| # | Contenu | Fichiers principaux (propriétaire : physics-dev) | Dépend de | Parallèle avec | Est. (j) |
|---|---|---|---|---|---|
| P6a | Lois d'impact, rapport, Roche (formule), unités, `pandora-sim impact` | `content/src/impact/*`, `sim/src/tidal.rs`, `sim/src/lib.rs` (1 ligne), `model/src/quantity.rs`, `sim-cli/src/impact_cmd.rs` | — | P6b | 0,5 |
| P6b | Détection dans `sim` | `sim/src/{collision,ias15,constants}.rs`, `sim/src/testmass/*` | — | P6a | 1 |
| P6c1 | Région : survenues, résolution, ajout massif | `world/src/region/*`, `world/src/lib.rs`, 1 ligne de `world.rs` et de `world_fidelity.rs` | P6b | P6d1 | 0,75 |
| P6c2 | Monde : impacts, événements de simulation, levée d'O-2 | `world/src/{world_advance,world_contacts,world,world_events,world_massive,world_fidelity,time_travel,error,lib,host}.rs`, `content/src/events/impact.rs`, `content/src/builtin.rs`, tests `world` existants | P6a, P6c1, P6d1 (d16) | P6e1 | 0,75 |
| P6d1 | Apparition : contenu, requête de visée, bac à sable | `content/src/events/{spawn,modify,mod}.rs`, `content/src/categories/{spawned,mod}.rs`, `content/src/builtin.rs`, `events/src/{aim,registry,error,lib}.rs`, `sim/src/{aim,error,lib}.rs` | P6b | P6c1 | 0,5 |
| P6d2 | Apparition : branchement monde, tirs EF-23 et EF-24 | `world/src/{world_aim,world_events,lib}.rs` | P6c2, P6d1 | P6e2 | 0,25 |
| P6e1 | Roche : détection des entrées | `sim/src/{tidal,collision}.rs`, `sim/src/testmass/{contact,particle,propagator*}.rs` | P6b, P6a | P6c2 | 0,25 |
| P6e2 | Roche : survenues, événement `tidal-warning` | `world/src/region/{nbody,nbody_contacts}.rs`, `world/src/{world_contacts,world_advance}.rs`, `content/src/events/{tidal_warning,mod}.rs`, `content/src/builtin.rs` | P6c2, P6e1 | P6d2 | 0,25 |
| P6f | CA-45, CA-23 (P6), démo EF-30, ENF-08 | `sim-cli/src/events_cmd.rs`, tests et fixtures, `measurements/p6/` | tous | — | 0,5 |

Règles communes : tests écrits d'abord et vus en échec ; `det_math` pour toute puissance (`pow`, racine cubique par
`det_math::pow(x, 1/3)` ou fonction dédiée de `det_math` si elle existe), jamais `powi` / `powf` ; aucune horloge hors de
`host.rs` et `host/` ; fonctions < 50 lignes, fichiers < 800 lignes ; chaque constante physique nommée, avec unité dans
le nom et source en commentaire (impacts.md, modele-dynamique.md, constantes.md) ; aucune valeur attendue d'un test
existant n'est modifiée sauf mention explicite ci-dessous.

### P6a. Lois d'impact (contenu pur)

**Fichiers.** `content/src/impact/{mod,energy,crater,regime,roche}.rs` (remplis) ; nouveaux `impact/geometry.rs`,
`impact/targets.rs`, `impact/report.rs` ; `sim/src/tidal.rs` (nouveau) et `pub mod tidal;` dans `sim/src/lib.rs` ;
`model/src/quantity.rs` ; `sim-cli/src/impact_cmd.rs` ; test `content/tests/p6a_impact_laws.rs`.

**API.**

```rust
// pandora_model::Unit (#[non_exhaustive]) : + J, M3, JPerKg, KgM2PerS, Rad.

// pandora_sim::tidal : seule source de la formule (la détection P6e1 et le rapport P6a l'appellent).
pub const ROCHE_FLUID_COEFFICIENT: f64 = 2.456;          // Murray & Dermott 1999 via Hesselbrock & Minton 2019 (impacts.md)
pub const ROCHE_SECONDARY_MASS_RATIO_MAX: f64 = 0.1;     // règle R1 d'impacts.md
/// a_fluide = 2,456 R_S (μ_P / μ_S)^(1/3) (équivalent à 2,456 R_P (ρ_P/ρ_S)^(1/3)), m. 0 si μ_S ou R_S <= 0.
pub fn fluid_roche_limit_m(r_secondary_m: f64, mu_primary_m3_per_s2: f64, mu_secondary_m3_per_s2: f64) -> f64;
pub fn roche_applies(mu_primary_m3_per_s2: f64, mu_secondary_m3_per_s2: f64) -> bool;
/// Périastre osculateur de l'état relatif (r, v) sous mu (testmass::encounter::osculating_shell), m.
pub fn osculating_periapsis_m(mu_m3_per_s2: f64, r_rel_m: [f64; 3], v_rel_m_per_s: [f64; 3]) -> f64;
/// Masse d'impact (A5, impacts.md § Masse d'impact) : gm si > 0, sinon G × mass si > 0, sinon None (inconnue, D62).
/// Ici parce que `world` (propriétés de contact) et `content` (lois, fusion) en ont besoin et que `world` ne dépend
/// pas de `content`. Sert aussi de μ_S pour Roche (R-1).
pub fn impact_mass_m3_per_s2(gm_m3_per_s2: f64, mass_kg: f64) -> Option<f64>;

// pandora_content::impact::geometry
pub struct ImpactGeometry { pub relative_velocity_m_per_s: [f64; 3], pub speed_m_per_s: f64, pub normal: [f64; 3],
    pub angle_from_horizontal_rad: f64 /* θ_C */, pub impact_parameter: f64 /* b = cos θ_C */ }
pub fn impact_geometry(target: &StateVector, projectile: &StateVector) -> Option<ImpactGeometry>; // None : positions confondues

// energy (EF-26)
pub const TNT_J_PER_KG: f64 = 4.184e6;                   // 1 t TNT = 4,184 × 10⁹ J (NIST SP 811, constantes.md)
pub fn reduced_mass_kg(m_t_kg: f64, m_p_kg: f64) -> f64;
pub fn dissipated_energy_j(m_t_kg: f64, m_p_kg: f64, speed_m_per_s: f64) -> f64;            // ½ μ_red V_i²
pub fn tnt_equivalent_kg(energy_j: f64) -> f64;
pub fn mutual_potential_energy_j(mu_t: f64, mu_p: f64, r_t_m: f64, r_p_m: f64) -> f64;      // G m_t m_p / (R_t + R_p)
pub fn transferred_angular_momentum(m_t_kg: f64, m_p_kg: f64, r_rel_m: [f64; 3], v_rel_m_per_s: [f64; 3]) -> [f64; 3];

// crater (EF-27, Collins et al. 2005)
pub struct CraterInput { pub projectile_density_kg_m3: f64, pub target_density_kg_m3: f64, pub projectile_diameter_m: f64,
    pub speed_m_per_s: f64, pub surface_gravity_m_per_s2: f64, pub angle_from_horizontal_rad: f64 }
pub enum CraterKind { Simple, Complex }
pub struct Crater { pub transient_diameter_m: f64, pub transient_depth_m: f64, pub transient_volume_m3: f64,
    pub transition_diameter_m: f64, pub final_diameter_m: f64, pub kind: CraterKind }
pub fn transition_diameter_m(surface_gravity_m_per_s2: f64) -> f64;                         // 3,2 km × 9,82 / g
pub fn crater(input: &CraterInput) -> Crater;
pub enum CraterNotApplicable { NoSolidSurface, GiantImpact, Regime, LargerThanTarget, UnknownMass }

// regime (EF-28, Leinhardt & Stewart 2012, annexe 8.1)
pub struct Material { pub c_star: f64, pub mu_bar: f64 }
pub fn material_for_target_radius(r_t_m: f64) -> Material;                                  // ≥ 1000 km : (1,9 ; 0,36), sinon (5 ; 0,37)
pub fn interacting_fraction(r_t_m: f64, r_p_m: f64, impact_parameter: f64) -> f64;           // α, éq. 7 et 11
pub fn largest_remnant_fraction(q_r_j_per_kg: f64, q_star_prime_j_per_kg: f64) -> f64;       // éq. 5 et 44
pub struct RegimeInput { pub m_t_kg: f64, pub m_p_kg: f64, pub r_t_m: f64, pub r_p_m: f64,
    pub target_mean_density_kg_m3: f64, pub speed_m_per_s: f64, pub impact_parameter: f64,
    pub material: Material, pub gaseous_target: bool }
pub enum Regime { PerfectMerge, PartialAccretion, Cratering, HitAndRun, Erosion, SuperCatastrophic, GaseousOutOfDomain }
pub struct RegimeResult { pub regime: Regime, pub specific_energy_j_per_kg: f64, pub disruption_energy_j_per_kg: f64,
    pub merge_speed_m_per_s: f64, pub erosion_speed_m_per_s: f64, pub supercatastrophic_speed_m_per_s: f64,
    pub alpha: f64, pub b_crit: f64, pub largest_remnant_fraction: f64, pub second_remnant_fraction: Option<f64>,
    pub out_of_calibration: bool /* γ < 2 × 10⁻⁵ */ }
pub fn regime(input: &RegimeInput) -> RegimeResult;

// roche : délègue à pandora_sim::tidal (aucune seconde formule).
pub fn fluid_roche_limit_m(r_secondary_m: f64, mu_primary: f64, mu_secondary: f64) -> f64;

// targets : tables par identifiant Horizons de data/bodies (10 Soleil, 199, 299, 399, 301, 4, 5, 6, 7, 8, 9, "1;", "2;", "4;")
pub fn mean_density_kg_m3(gm_m3_per_s2: f64, radius_m: f64) -> f64;
pub fn surface_density_kg_m3(object: &Object) -> Option<f64>;   // Terre 2750, Pluton 1853 (impacts.md), sinon densité moyenne
pub fn has_solid_surface(object: &Object) -> bool;              // faux : catégorie star, 5, 6, 7, 8
pub fn atmosphere_not_modelled(object: &Object) -> bool;        // 299, 399, 4
pub fn icy_target(object: &Object) -> bool;                     // 9, "1;"

// report
/// Entrées par rôle de SURVIE (A3) : `survivor` = Payload.target, `absorbed` = Payload.projectile.
/// Masse d'impact : μ du corps massif ; masse-test : `impact_mass_m3_per_s2` (A5), None = inconnue (D62).
pub struct ImpactInputs<'a> { pub survivor: &'a Object, pub absorbed: &'a Object, pub survivor_state: StateVector,
    pub absorbed_state: StateVector, pub mu_survivor_m3_per_s2: Option<f64>, pub mu_absorbed_m3_per_s2: Option<f64>,
    pub r_survivor_m: f64, pub r_absorbed_m: f64, pub third_body_energy_j: f64, pub event: EventId }
/// Ordonne d'abord les corps pour les lois : `t` = plus grande masse d'impact, à égalité le survivant ; ajoute
/// `impact-survivor-lighter` si `t` n'est pas le survivant. Masse inconnue : vitesse, angle, `impact-mass-unknown`.
pub fn impact_report(inputs: &ImpactInputs<'_>) -> Report;      // clés : § 10
/// Masse d'impact d'un objet : lit `gm` et `mass` du magasin et délègue à `pandora_sim::tidal::impact_mass_m3_per_s2`.
pub fn impact_mass_m3_per_s2(object: &Object) -> Option<f64>;
```

Règles du rapport : `title` `event-report-impact` ; `items` avec unité et provenance (énergie, potentiel mutuel, δ₃,
ΔL : `Derived { model }` ; cratère, régime, débris : `Estimated { model }`, ADR-0012) ; `warnings` contient toujours
`impact-regime-<régime>` et `impact-regime-estimated-not-simulated`, plus les mentions d'impacts.md (atmosphère, cible
glacée, rasant `θ_C < 15°`, hors calibration L&S, cratère sans objet et son motif, débris `impact-estimate`, Roche
`impact-tidal-disruption-not-simulated` si `roche_applies` et `a_fluide > R_t + R_p`, masse inconnue,
`impact-survivor-lighter`). Les mentions de surface (atmosphère, glace, sans surface solide), `g_t`, la densité de
surface et le matériau `c*` se lisent sur la cible des lois `t`, pas sur le survivant (impacts.md § Rôles). Pour une
masse-test cible des lois, densité de surface = densité moyenne ; rayon inconnu → cratère sans objet.

**Tests d'abord** (`p6a_impact_laws.rs` et tests unitaires) :

| # | Test | Critère |
|---|---|---|
| a1 | `½ μ_red V²` recalculé en somme compensée ; facteur TNT | `TOL-22` (EF-26) |
| a2 | Collins Table 6 : projectiles 1,75 km et 18 km, θ 45°, 20 km/s, g 9,81, ρ 2750 / 2700 → 23,7 km et 186 km, type complexe | `TOL-25` (EF-27) |
| a3 | Cas A, B, C, C' d'impacts.md : toutes les grandeurs listées, régime identique | `TOL-26` (EF-27 à EF-29) |
| a4 | L&S Table 1 : colonne α (10 lignes) ; loi universelle ; `Q'*_RD` modèle avec c* = 5,5, μ̄ = 0,365 | `TOL-32`, `TOL-33`, `TOL-34` (EF-28) |
| a5 | Cratère sans objet : cible gazeuse, γ > 10⁻³, régime autre que fusion ou accrétion partielle, `D_fr > R_t` ; mentions rasant, atmosphère (Terre, Vénus, Mars), cible glacée, hors calibration | Exact (EF-27, EF-28) |
| a6 | `a_fluide` (forme en GM) : Lune/Terre 18 485,28 km, Terre/Soleil 1 084 495,7 km, masse-test R = 1 km, ρ 3000 (`μ_S` = 838,717 m³ s⁻²) / Terre 19 166,19 km ; `roche_applies` à 0,1 exactement ; `osculating_periapsis_m` sous `μ_P` contre `μ_P + μ_S` pour un même état : chacun égal à sa conique | Précision affichée ; 10⁻¹² relatif (validation.md § Lot P6, A2 cas 5 et 6 ; EF-29b) |
| a7 | Rapport : clés, unités, provenance « estimé » de tout cratère, régime, débris ; débris avec `impact-estimate` ; masse inconnue → seulement vitesse, angle et `impact-mass-unknown` | Exact (EF-29, EF-44 ; validation.md A5 cas 1, partie rapport) |
| a8 | `pandora-sim impact --json` rend les grandeurs de `impact_report` (cas A) | Égalité de valeur |
| a9 | Rôles (A3) : masse-test de 10²⁴ kg, R = 500 km sur la Lune → lois avec `t` = masse-test, `impact-survivor-lighter` ; étoile créée de 2 M☉ sur le Soleil → lois avec `t` = étoile créée, régime `gaseous-out-of-domain` ; échange survivant / autre dans les entrées → `Q_diss`, potentiel mutuel, ΔL bit à bit égaux | Mentions exactes ; bits égaux (validation.md A3 cas 1, 2, 4) |

**Fin.** `cargo nextest run -p pandora-content -p pandora-sim -p pandora-model -p pandora-sim-cli --locked` ; clippy des
crates déterministes avec `-F clippy::disallowed_methods` ; `cargo fmt --check`.

### P6b. Détection dans `sim`

**Étape 0 (sans changement de comportement).** `testmass/propagator.rs` découpé en `propagator.rs` (types, configuration,
avance, propagation), `propagator_events.rs` (ajout, remplacement, retrait, journal d'événements du bloc, rejeu) et
`propagator_snapshot.rs` (snapshot, restauration, `rewind_to`). Critère : toute la suite `sim` et `world` passe sans
toucher un hachage ni une valeur attendue.

**Fichiers.** `sim/src/collision.rs` ; `sim/src/ias15.rs` ; `sim/src/constants.rs` (constantes de contact) ;
`sim/src/testmass/{contact.rs (nouveau), particle.rs, propagator.rs, propagator_events.rs, propagator_snapshot.rs,
mod.rs}` ; test `sim/tests/p6b_contacts.rs`.

**API.**

```rust
// constants.rs (modele-dynamique.md § Détection de collision continue)
pub const CONTACT_SAMPLES: usize = 16;
pub const CONTACT_TIME_TOLERANCE_S: f64 = 1.0e-6;
pub const CONTACT_DISTANCE_RELATIVE_TOLERANCE: f64 = 1.0e-9;
pub const CONTACT_CONFIRM_SLACK_M: f64 = 1.0;            // 8 ulp à |r| = 1e15 m (A1, TOL-54) (rév. A1 : commentaire)
pub const MAX_CONTACT_ITERATIONS: u32 = 8;               // A1, modele-dynamique.md § Confirmation
pub const MASSIVE_ENCOUNTER_DT_MIN_S: f64 = 1.0e-3;      // dt_min de l'étape 1
pub const MASSIVE_ENCOUNTER_FRACTION: f64 = 0.5;         // « la moitié de l'espace restant »

// collision.rs
pub struct Contact { pub t_tdb_s: f64, pub a: usize, pub b: usize }   // inchangé ; paire massive : indices massifs, a < b
/// Premier instant ABSOLU t de [t0, t1] où distance_m(t) <= radius_m : 16 échantillons, section dorée autour du
/// minimum, bissection en temps absolu jusqu'à |Δt| <= 1e-6 s ou |f| <= 1e-9 radius, OU jusqu'à ce que l'intervalle ne
/// se coupe plus (t_mid == t_lo || t_mid == t_hi) ; t0 si déjà en recouvrement. Rend le côté « contact » (f <= 0).
/// (rév. A1 : argument en temps absolu au lieu de h ∈ [0, 1] et règle d'arrêt ajoutée, modele-dynamique.md
/// § Confirmation, « Domaine en temps » : un ulp de t dépasse 1e-6 s au-delà de 2³³ s.)
pub fn first_inward_crossing(distance_m: &dyn Fn(f64) -> f64, radius_m: f64, t0_tdb_s: f64, t1_tdb_s: f64) -> Option<f64>;
/// Contact massif–massif le plus précoce dans le pas (candidats : approche et b_lin < 2 R_cap au début du pas, ou
/// distance minimale aux extrémités < 2 (R_i + R_j)). Signature du contrat complétée par les GM (R_cap).
pub fn earliest_contact(step: &StepPolynomial, gm_m3_per_s2: &[f64], radii_m: &[f64]) -> Option<Contact>;
/// Étape 1 : plus petite borne max(0,5 (|d| − R_i − R_j)/|v|, 1 ms) sur les paires en approche avec b_lin < 2 R_cap ;
/// infini s'il n'y en a pas.
pub fn massive_encounter_limit_s(position_m: &[f64], velocity_m_per_s: &[f64], gm_m3_per_s2: &[f64], radii_m: &[f64]) -> f64;
pub fn overlapping_pairs(bodies: &[BodyState]) -> Vec<(usize, usize)>;

// ias15.rs : Ias15Config { eps, threads, encounter_limiter: bool } ; Default : false ; config() le rend.
// step_toward : si encounter_limiter, dt = min(dt, massive_encounter_limit_s(..)) avant les essais (dt_next inchangé).

// testmass
pub struct TestMassProps { pub radius_m: f64, pub gm_m3_per_s2: f64 }                // 0 = inconnu ; Default
pub struct TestMassContact { pub t_tdb_s: f64, pub body: usize, pub particle: usize }
impl TestMassSet { pub fn from_states_with_props(positions: &[[f64; 3]], velocities: &[[f64; 3]], props: &[TestMassProps]) -> Result<Self, SimError>; }
impl TestMassPropagator {
    pub fn add_particle_with(&mut self, t_tdb_s: f64, x: [f64; 3], v: [f64; 3], props: TestMassProps) -> Result<usize, SimError>; // add_particle = props nulles
    pub fn set_particle_props(&mut self, i: usize, props: TestMassProps) -> Result<(), SimError>; // journalisé dans le bloc (rejeu)
    pub fn particle_props(&self, i: usize) -> TestMassProps;
    pub fn contacts(&self) -> Vec<TestMassContact>;                                  // particules figées, ordre des indices
    pub fn span_start_snapshot(&self, t_tdb_s: f64) -> Result<TestMassSnapshot, SimError>; // début du span qui contient t ou finit en t
}
```

**Comportement.**
1. Après chaque sous-pas accepté **en sens avant**, test intra-sous-pas contre les candidats : le primaire (toujours) ;
   les corps dont les coquilles se recouvrent (limiteur existant) ; sans primaire, tout corps de GM > 0. Filtre :
   approche et `b_lin < 2 R_cap` au début du sous-pas, ou distance minimale aux extrémités `< 2 (R_j + R_p)`. Distance
   évaluée sur la sortie dense du sous-pas (`eval_record` sur l'enregistrement calculé même si l'enregistrement n'est
   pas gardé) et sur le polynôme massif qui contient chaque instant.
2. Contact au plus tôt (instant, puis plus petit indice de corps) : la particule est **figée** à `t_c` (état au contact,
   `ParticleState::contact = Some(ParticleContact { t_rel_s, body })`), ne fait plus de pas ; `sample_particle` borne
   l'instant à `t_c`. Les autres particules continuent. Le drapeau est dans `ParticleState`, donc dans le snapshot.
3. Départ en recouvrement (`d ≤ R_j + R_p` au début d'un sous-pas, dont la limite nulle de l'actuelle « surface =
   erreur », primaire compris) : contact à cet instant, plus d'erreur.
4. `rebuild_for_field` garde les propriétés et efface les drapeaux (particules neuves).
5. Aucune trajectoire sans contact ne change : la détection ne fait que lire.

**Tests d'abord** (`p6b_contacts.rs`) :

| # | Test | Critère |
|---|---|---|
| b1 | Masse-test à 20 km/s vers un corps de type Lune, `b` de 0 à 0,99 ; `t_c` contre la solution à deux corps | Détecté ; `|f| ≤ 10⁻⁹ R` ou `|Δt| ≤ 10⁻⁶ s` (EF-24) |
| b2 | Chute radiale dans le primaire et traversée rasante du Soleil en un sous-pas de 32 j | Contact détecté (EF-24 inclut le primaire, C12) |
| b3 | Masse-test créée dans un corps (et à sa surface) | Contact à `t_e`, aucune erreur (règle 5 levée) |
| b4 | Même contact avec 1, 2, 3, 6 fragments et cadences de validation différentes | `TestMassContact` égaux bit à bit (D5, ADR-0009 règle 9) |
| b5 | Région sans primaire : contact avec un corps restant | Détecté |
| b6 | Paire massive frontale et rasante dans un pas massif (`earliest_contact`) | Détecté, précision de b1 ; `overlapping_pairs` exact |
| b7 | Limiteur massif : pas réduit à l'approche ; `max(…, 1 ms)` | Valeur exacte sur cas synthétique |
| b8 | Non-régression : scène `bench` avec `encounter_limiter = false` (hachage `fbee5e40…`), scène R1 14 corps avec `true` sur 10 ans | Hachages et nombres de pas inchangés |
| b9 | Tous les tests `p3_*` et `sim` existants | Inchangés |
| b10 | Propriétés et drapeau survivent à `snapshot_at`, `restore`, rejeu d'événements du bloc | Bit à bit |
| b12 | **(rév. A1)** `first_inward_crossing` sur une distance synthétique à `t` ≈ 9 × 10⁹ s (ulp de `t` = 1,9 × 10⁻⁶ s) | Se termine (`t_mid == t_lo` ou `t_mid == t_hi`), côté contact (validation.md A1 cas 3) |
| b11 | Indicatif, `#[ignore]`, release : 10⁴ masses-tests, 1 an, 1 et 6 fils, avant et après | Sous-pas/an et ns/évaluation à ±5 % ; `measurements/p6/p6b-throughput.md` |

**Fin.** `cargo nextest run -p pandora-sim -p pandora-world --locked` (world : non-régression), clippy, fmt.

### P6c1. Région : survenues, résolution, ajout massif

**Étape 0.** `NBodySnapshot` et son `impl` sortent de `region/nbody.rs` vers `region/nbody_snapshot.rs` (sous-module
`#[path]` comme `nbody_massive.rs`) ; aucun changement de comportement.

**Fichiers.** `world/src/region/{mod.rs, nbody.rs, nbody_snapshot.rs, nbody_contacts.rs (nouveau), nbody_massive.rs}` ;
`world/src/lib.rs` (exports) ; `world/src/world.rs` et `world/src/world_fidelity.rs` : une ligne chacun
(`Ias15Config { encounter_limiter: true, .. }` dans `solar_nbody_region` et `nbody_region`) ; test
`world/tests/p6c_region.rs`.

**API.**

```rust
// region/mod.rs
pub enum Occurrence {
    /// Contact candidat, indices LOCAUX ; masse-test–massif : a = corps massif, b = masse-test.
    Contact(Contact),
    /// Entrée sous la limite de Roche sans contact prévu (EF-29b), indices locaux (P6e2).
    TidalEntry { t_tdb_s: f64, primary: usize, secondary: usize },
}
pub struct ContactResolution {
    /// Instant atteint par la région (<= t_c demandé) : contact confirmé, ou t_c si le contact a disparu.
    pub t_tdb_s: f64,
    /// Contacts confirmés à cet instant, indices locaux ; vide si disparu.
    pub contacts: Vec<Contact>,
    pub iterations: u32,
}
pub enum MassiveEdit { /* existants */ Add { body: BodyState } }   // en fin d'état massif ; le primaire ne change jamais
pub struct MassiveApplied { /* existants */ pub added_locals: Vec<usize> }
pub(crate) fn contact_props_of(object: &Object) -> TestMassProps;  // radius ; masse d'impact A5
                                                                   // (sim::tidal::impact_mass_m3_per_s2), inconnue → 0

pub trait RegionPropagator {
    /* existants inchangés */
    /// Valide jusqu'à couvrir t SANS changer l'instant de la région ; survenues d'instant dans [instant, t], triées
    /// (instant, indices). Défaut : aucune (analytique, figé : pas de détection).
    fn occurrences_until(&mut self, t_tdb_s: f64) -> Result<Vec<Occurrence>, WorldError> { Ok(Vec::new()) }
    /// Règle 5 (ADR-0023 point 2). Défaut : refus.
    fn resolve_contact(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError>;
    /// Propriétés de contact d'une masse-test (copie du magasin). Défaut : sans effet.
    fn set_contact_props(&mut self, local: usize, props: TestMassProps) -> Result<(), WorldError> { Ok(()) }
}
```

**Comportement de `NBodyRegion`.**
1. `produce_step` appelle `earliest_contact` sur chaque pas produit (au moins deux corps massifs). Contact trouvé :
   `massive_contact = Some(..)`, plus aucun pas produit au-delà. Tout `hard_sync`, `restore` ou `apply_massive` efface
   `massive_contact` (la production le redétecte).
2. `advance_inner(t)` : si `massive_contact` est en attente à `t_cm` dans le bloc à valider, les masses-tests sont
   synchronisées à `t_cm` par `propagate_exact_to(t_cm)` (détection active, enregistrements gardés) au lieu de valider
   le bloc entier. Une demande `t > t_cm` est une erreur de contrat (le monde résout d'abord).
3. `occurrences_until(t)` : `advance_inner(min(t, t_cm))`, puis le contact massif s'il est ≤ `t` et les
   `TestMassContact` d'instant dans [instant de la région, `t`], traduits en indices locaux. Un contact d'instant
   antérieur à l'instant de la région est ignoré.
4. `resolve_contact(t)` (dans `nbody_contacts.rs`) : `saved = snapshot()` ; boucle : coupe à `t` (massif repris du pas
   qui contient `t` et coupé ; masses-tests depuis `span_start_snapshot(t)`, propagées jusqu'à `t` avec détection ;
   même code que `hard_sync` par une fonction privée paramétrée par le snapshot de départ) ; contact antérieur de plus de
   `CONTACT_TIME_TOLERANCE_S` (masse-test ou `earliest_contact` sur les pas coupés) → `restore(saved)`, `t` = ce contact,
   recommencer ; sinon confirmer les paires à distance exacte ≤ `(R_i + R_j)(1 + 10⁻⁹) + CONTACT_CONFIRM_SLACK_M`.
   À `MAX_CONTACT_ITERATIONS`, confirmer avec le même critère ce qui est en contact à `t`. Instant de la région = `t`.
   Valeurs confirmées par A1 (modele-dynamique.md § Confirmation, `TOL-54`).
5. `apply_massive` : `Add` ajouté après les retraits, `Local::Massive` en fin de `locals`, `dt_max` par la règle D61,
   gabarit et champ mis à jour ; un corps qui recouvre un autre corps n'est plus refusé (la production suivante le
   détecte à `h = 0`).
6. `apply(AddObject)` d'une masse-test : `add_particle_with(.., contact_props_of(object))`.

**Tests d'abord** (`p6c_region.rs`, région seule, appels directs) :

| # | Test | Critère |
|---|---|---|
| c1 | Masse-test sur la Lune (`b` = 0 ; 0,5 ; 0,9) et chute dans le Soleil : `occurrences_until` ne change pas `time_tdb_s` ; `resolve_contact` rend l'instant et la paire, états exacts à `t_c` | Confirmé en une itération ; `|d_coupe − d_dense|` ≤ `TOL-54` ; `|t − t_contact| ≤ 10⁻⁶ s` (EF-24 ; validation.md A1 cas 1) |
| c2 | Deux masses-tests, la seconde touche plus tôt sur les polynômes coupés (cas construit) | Reprise et contact le plus précoce retenu (règle 5) ; `iterations` affiché dans la sortie du test |
| c10 | Paire massive (GM 0,1 GM_Terre sur la Terre) ; puis même scène translatée de 6 000 au | Confirmée en une itération, `TOL-54` (écart ≈ 0,125 m < 1 m) (validation.md A1 cas 1 et 2) |
| c3 | Contact massif–massif : production arrêtée, masses-tests synchronisées à `t_cm`, `state(t)` lisible pour `t < t_cm` | Pas de pas massif après le contact ; lecture sans erreur |
| c4 | Contact masse-test antérieur au contact massif du même bloc | Masse-test résolue d'abord (règle 5) |
| c5 | Même scénario avec tranches de 1 j, 32 j, 1 an et 1, 2, 3, 6 fragments | Instant et paire bit à bit, `region_hash` égal (D5, ENF-08) |
| c6 | `MassiveEdit::Add` : seconde étoile à un indice > 0, primaire inchangé, 1PN sur le seul primaire, `dt_max` D61, `check_field_consistency` | Exact (EF-21, modele-dynamique.md règle 3 du primaire) |
| c7 | `Add` en recouvrement : survenue de contact à `t_e` | Exact |
| c8 | `restore` d'un snapshot pris avec un contact en attente, puis même avance | Même survenue, bit à bit |
| c9 | Tous les tests `world` existants (sauf ceux de C10, réécrits en P6c2) | Inchangés, hachages compris |

**Fin.** `cargo nextest run -p pandora-world --locked`, clippy, fmt.

### P6c2. Monde : impacts et événements de simulation

**Étape 0.** `advance_to` et `advance_regions` sortent de `world.rs` vers `world_advance.rs` (sans changement), pour
ramener `world.rs` sous 800 lignes.

**Fichiers.** `world/src/world_advance.rs`, `world/src/world_contacts.rs` (nouveau), `world/src/world.rs` (champ
`next_simulation_seq`), `world_events.rs` (retrait de `check_no_overlap`, `set_contact_props` après `SetProperty` d'une
masse-test, aiguillage inchangé), `world_massive.rs` (`AddObject` massif → `MassiveEdit::Add`, `plan.removed`
dédoublonné, retrait de `check_touched_no_overlap`, corps ajoutés hors de `changed`), `world_fidelity.rs` (retrait de
`check_region_overlap`), `time_travel.rs` (retrait des événements de simulation), `error.rs`, `lib.rs`, `host.rs`
(condition de saut d'horloge, C15) ; `content/src/events/impact.rs`, `content/src/builtin.rs` (+1 ligne) ; tests
existants réécrits (C10) ; `p5b_world.rs` (T14 de bout en bout), `p5b_physics.rs` (T1 affirmé à 32 j, T11 à 1, 2, 4, 7
fragments) ; nouveaux `world/tests/p6c_impacts.rs`, `content/tests/p6c_impact_event.rs`.

**API.**

```rust
// world_contacts.rs
pub const SIMULATION_SEQ_BASE: u64 = 1 << 63;            // ADR-0023 point 4 : l'utilisateur passe d'abord à époque égale
impl World {
    /// Rôle de SURVIE (C9, A3, impacts.md § Rôles) : (survivant = Payload.target, absorbé = Payload.projectile).
    /// Primaire, puis massif face à masse-test, puis μ le plus grand, puis plus petit ObjectId. La cible des LOIS est
    /// choisie par `impact_report` (P6a), pas ici.
    pub(crate) fn impact_roles(&self, a: ObjectId, b: ObjectId) -> Result<(ObjectId, ObjectId), WorldError>;
    /// Insère l'enveloppe `impact` (origine Simulation, époque t_c, seq de simulation) ; elle est appliquée au tour suivant.
    pub(crate) fn record_impact(&mut self, rank: usize, contact: Contact, report: &mut AdvanceReport) -> Result<EventId, WorldError>;
    /// Retire les événements Simulation de clé > curseur (rewind_to, rebuild_from_snapshot ; jamais restore_snapshot seul).
    pub(crate) fn prune_simulation_events(&mut self);
}
// error.rs : - EventOverlap (et "world-event-overlap") ; + ImpactFailed { event: EventId } ("world-impact-failed", fatal) ;
//            + SimulationEventImported(EventId) ("world-simulation-event-imported", refus de with_event_log).
// AdvanceReport.contacts : EventId des impacts insérés (champ existant).

// content/src/events/impact.rs
pub const KIND: &str = "impact"; pub const SCHEMA_VERSION: u32 = 1;
#[serde(deny_unknown_fields)] pub struct Payload { pub target: u64, pub projectile: u64 }
// validate : forme. apply (pur) : fusion d'impacts.md § Fusion parfaite, identité et règle de rayon du SURVIVANT
// (`target`) → SetProperty gm (μ = μ_t + μ_p, masses d'impact A5), radius (survivant non stellaire : cbrt(R_t³ + R_p³) ;
// étoile : mass_laws::derived_changes), L et T d'une étoile, SetState du survivant, RemoveObject de l'absorbé ; un
// SetProperty ou SetState n'est émis que si ses bits changent ; masse d'impact inconnue (D62) ou résultat hors des
// bornes de la catégorie du survivant → RemoveObject seul (absorption sans transfert) ; rapport impact_report (ordre
// des lois par masse, δ₃ calculé sur les corps massifs de la région lus dans ctx). created_object_ids : vide ;
// migrate : identité.
```

**Boucle du monde** (`world_advance.rs`, ADR-0023 point 1) :

```text
advance_to(t):
  boucle :
    e = next_due(&self.log, self.applied, t)                  // relu à chaque tour : des impacts s'insèrent
    horizon = e.époque ou t ; inclus = (e absent)
    match advance_regions(horizon, inclus) :
      Atteint      → e présent : apply_event(e) ; sinon rendre le rapport
      Contact(c)   → record_impact(c)                         // appliqué au tour suivant (époque t_c ≤ horizon)
      Roche(liste) → record_tidal(liste)                      // P6e2
advance_regions(h, inclus):
  boucle :
    survenues de chaque région (occurrences_until(h)), strictement avant h si !inclus ; plus précoce (rang, clé ObjectId)
    aucune → toutes les régions advance_to(h) ; time = h ; Atteint
    contact → r = resolve_contact(t1) dans sa région ; autres régions advance_to(r.t) ; time = r.t
              r.contacts vide → reboucler ; sinon Contact(premier par clé (t, id massif ou plus petit id massif, autre id))
    Roche seule → toutes les régions advance_to(t1) ; time = t1 ; Roche(entrées à t1)
```

Un impact `Skipped` dont la même paire est redétectée au même instant → `ImpactFailed` (l'hôte passe en `Fatal`). Le
snapshot « événement » et la classe suivent le chemin existant (`process_event`, `process_massive`).

**Tests d'abord** :

| # | Test | Critère |
|---|---|---|
| d1 | Météore masse-test (masse connue) sur la Lune : événement `impact`, origine Simulation, époque = `t_c`, rapport complet | EF-24, EF-26 à EF-29 |
| d2 | Fusion masse-test → Lune, corps (Mars-GM) → Terre (cas B), comète → Soleil : masse, quantité de mouvement, barycentre | `TOL-21` normalisé par `M_total` et `Σ|m_i v_i|` (EF-25) |
| d3 | Fusion massif–massif : bilan `|E_après − E_avant + Q_diss − G m_t m_p/(R_t + R_p)| / Q_diss` | `TOL-23` |
| d4 | Fusion avec le primaire : primaire à l'indice 0, identité, 1PN gardé ; rayon par la relation stellaire | Exact (modele-dynamique.md règle 3) |
| d5 | Masse-test qui entre dans le Soleil : impact signalé, cratère « sans surface solide », régime « hors domaine gazeux » | Exact (EF-24, primaire) |
| d6 | Masse inconnue (D62) : `RemoveObject` seul, classe `MasseTest`, massif bit à bit, `impact-mass-unknown` ; masse d'impact Eros `gm` = 446 300, `gm` = 0 et `mass` = 10¹² kg → `G × 10¹²`, ni l'un ni l'autre → absorption | Exact (validation.md A5 cas 1) |
| d16 | Masse-test de 10²⁴ kg, R = 500 km sur la Lune : survivant = Lune (identité, catégorie), `μ` = somme, `impact-survivor-lighter` ; étoile créée de 2 M☉ sur le Soleil : survivant = Soleil (indice 0, identité, 1PN), régime hors domaine gazeux ; deux massifs de même μ : survivant = plus petit `ObjectId` | `TOL-21` ; exact (validation.md A3 cas 1 à 3) |
| d7 | Recouvrement créé par un événement (C10 : `modify-body` état ou rayon, `AddObject`, `set-fidelity` vers N-corps) : impact à `t_e` après l'événement de l'utilisateur | Clés `(t_e, seq)` dans l'ordre ; plus aucun `world-event-overlap` |
| d8 | Fusion qui recouvre un troisième corps : second impact au même `t_c` | Exact (impacts.md) |
| d9 | `Rewind` avant l'impact puis ré-avance (trois allers-retours) : un seul impact au journal, même époque, charge et rapport ; hachage égal | ADR-0021 preuves 1 et 16 |
| d10 | `Cancel` de l'impact → `EventNotCancellable` ; `Cancel` du `spawn` (P6d2) ou du `modify-body` cause → impact disparu, hachage = référence sans la cause | D54, ADR-0021 preuve 16 |
| d11 | Événement utilisateur saisi à l'époque exacte d'un impact déjà passé : appliqué avant l'impact, impact redétecté | ADR-0021 règle 8 |
| d12 | `with_event_log` avec une enveloppe Simulation → refus | ADR-0021 règle 8 |
| d13 | 1, 2, 3, 6 fils ; tranches de 1 j et de 1 an : même hachage, même journal (hors `EventId` de simulation) | ENF-08, D5 |
| d14 | T14 de bout en bout (masse 0, −1, NaN, 2 × 10³³ kg, dernier massif) : `Skipped`, `state_hash` inchangé ; `RemoveObject` en double dédoublonné | SUIVIS |
| d15 | Hôte : contact disparu (coupe sans événement) → horloge ramenée au premier instant lisible, image valide | C15 |

**Fin.** `cargo nextest run -p pandora-world -p pandora-content --locked`, clippy, fmt.

### P6d1. Apparition : contenu, requête de visée, bac à sable

**Fichiers.** `content/src/events/{spawn,modify,mod}.rs`, `content/src/categories/{spawned.rs (supprimé), mod.rs}`,
`content/src/builtin.rs` (+1 ligne `SpawnBody`, test du nombre de types), `content/src/lib.rs` (en-tête) ;
`events/src/{aim.rs (nouveau), registry.rs, error.rs, lib.rs}` ; `sim/src/aim.rs` (nouveau) et `pub mod aim;` dans
`sim/src/lib.rs`, `sim/src/error.rs` (`AimFailed`) ; tests `content/tests/p6d_spawn_payload.rs`, `sim/tests/p6d_aim.rs`.

**API.**

```rust
// pandora_events::aim
pub struct AimQuery { pub target: ObjectId, pub impact_epoch_tdb_s: f64, pub impact_speed_m_per_s: f64,
    pub arrival_direction: [f64; 3], pub impact_parameter: f64, pub azimuth_rad: f64, pub projectile_radius_m: f64,
    /// μ_p,dyn (A4) : 0 pour une masse-test, G m pour un projectile massif ; sert à la vitesse de libération mutuelle.
    pub projectile_gm_m3_per_s2: f64 }
// trait StateLookup : + méthode par défaut
fn aimed_state(&self, query: &AimQuery) -> Result<StateVector, EventError> { let _ = query; Err(EventError::AimUnavailable) }
// EventError : + AimUnavailable ("event-aim-unavailable"), AimFailed(String) ("event-aim-failed", motif en clair :
// autre corps touché d'abord, contact hors tolérance, aucun contact, vitesse sous la libération mutuelle)

// pandora_sim::aim (modele-dynamique.md § Tir visé et § Domaine du tir visé, A4)
pub const AIM_CLEARANCE: f64 = 1.0e-3;                   // départ à (1 + 1e-3)(R_T + R_p) n̂
pub const AIM_IMPACT_PARAMETER_MAX: f64 = 0.9;
pub const AIM_SPAN_MAX_S: f64 = JULIAN_YEAR_S;           // A4 : 0 < t_i − t_s <= 1 année julienne
pub const AIM_TIME_TOLERANCE_S: f64 = 10.0;              // TOL-24 ; vérification en marche avant
pub const AIM_FALLBACK_CROSS_MIN: f64 = 1.0e-3;          // |ẑ × û| sous ce seuil → repli Gram–Schmidt sur x̂
pub const AIM_MASSIVE_PROJECTILE_RATIO_MAX: f64 = 1.0e-4; // μ_p/μ_T au-delà : TOL-24 non garanti (avertissement)
pub struct AimRequest { pub target: usize, pub t_impact_tdb_s: f64, pub impact_speed_m_per_s: f64,
    pub arrival_direction: [f64; 3], pub impact_parameter: f64, pub azimuth_rad: f64, pub projectile_radius_m: f64,
    pub projectile_gm_m3_per_s2: f64 }
pub enum AimFailure { BelowMutualEscapeSpeed, OtherBodyFirst { body: usize }, OutOfTolerance { dt_s: f64 }, NoContact }
// SimError : + AimFailed(AimFailure) (sim/src/error.rs)
/// Bac à sable pur : (1) refus si v_imp < √(2 (μ_T + μ_p)/(R_T + R_p)) ; (2) massif depuis `start` (à t_s) par pas
/// naturels (Ias15, limiteur actif) jusqu'à couvrir t_i + AIM_TIME_TOLERANCE_S, polynômes dans un TestMassPropagator
/// de grille t_i ; (3) projectile placé à r_T + (1 + AIM_CLEARANCE)(R_T + R_p) n̂, n̂ = −√(1 − b²) û + b ê,
/// ê = cos φ ê₁ + sin φ ê₂, ê₁ = unit(ẑ × û) ou unit(x̂ − (x̂·û) û), ê₂ = û × ê₁, v_p = v_T + v_imp û ;
/// (4) propagate_back_to(t_s) ; (5) VÉRIFICATION : nouvelle particule à l'état obtenu, propagée en avant sur les mêmes
/// polynômes avec détection (P6b), acceptée si le premier contact est la cible et |t_c − t_i| <= AIM_TIME_TOLERANCE_S,
/// sinon AimFailed. Projectile massif traité comme masse-test (A4).
pub fn aimed_initial_state(start: &State, forces: ForceModel, primary: Option<usize>, params: &StepParams,
    req: &AimRequest) -> Result<([f64; 3], [f64; 3]), SimError>;

// pandora_content::events::spawn
pub const KIND: &str = "spawn-body"; pub const SCHEMA_VERSION: u32 = 1;
pub const MASSIVE_THRESHOLD_KG: f64 = 1.0e16;            // modele-dynamique.md § Seuil masse-test / corps massif (EF-21)
#[serde(rename_all = "kebab-case")] pub enum SpawnKind { Meteor, Asteroid, Planet, Star }
#[serde(tag = "frame", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Trajectory {
    Barycentric { state: StateVector },
    Relative { reference: u64, state: StateVector },     // translation : état du corps à t_e + état saisi (TOL-29)
    Aimed { target: u64, impact_epoch_tdb_s: f64, impact_speed_m_per_s: f64, arrival_direction: [f64; 3],
            impact_parameter: f64, azimuth_rad: f64 },
}
#[serde(deny_unknown_fields)]
pub struct Payload { pub object: u64, pub kind: SpawnKind, pub name: String, pub region: u32,
    pub mass_kg: f64, pub radius_m: f64, pub trajectory: Trajectory }
```

Règles. `assign_object_ids` porte `object` ; `validate` : forme, bornes de `bounds.rs` (masse, rayon, état), nom non vide
de 64 caractères au plus, `object ≥ first_runtime_object_id`, visée (A4 : `b`, vitesse finie > 0 et < 0,1 c, direction
non nulle, `0 < t_i − t_e ≤ AIM_SPAN_MAX_S` vérifié à `apply`). `apply` : catégorie (C2), grandeurs `mass`, `radius`,
`gm = G m` (provenance `Created`), étoile : L et T par `stellar::star_values` ; état selon `Trajectory` (relative : même
région que la référence, sinon refus ; visée : `ctx.states.aimed_state` avec `projectile_gm_m3_per_s2` = 0 sous
10¹⁶ kg, `G m` au-dessus ; échec → `AimFailed`, l'événement est `Skipped` avec son motif, C19) ; projectile massif avec
`μ_p > 10⁻⁴ μ_T` : avertissement `spawn-aim-massive-projectile-approximate` ; un seul `Change::AddObject` ; rapport
`event-report-spawn` avec les avertissements EF-19 d'une étoile hors 0,179 à 31 M☉ et « corps non stellaire
> 0,179 M☉ » (C8).

`modify.rs` : (1) `validate` refuse une masse < 1 kg si la cible est un corps massif dans `ctx.objects` (suivi « masse
< 1 kg à `submit` ») ; (2) **condition d'A5** : sur une masse-test, `mass` écrit aussi `gm = G m` et `gm` écrit aussi
`mass = gm / G`, dans le même événement ; `mass` et `gm` ensemble refusés (`InvalidPayload`), comme pour un corps massif.
Classe inchangée (`MasseTest`, magasin et propriétés de contact seulement).

**Tests d'abord** :

| # | Test | Critère |
|---|---|---|
| e1 | Chaque type ; météore et astéroïde à 10¹⁶ − 1 ulp → `test_mass`, à 10¹⁶ → `asteroid` ; planète et étoile toujours massives | Exact (EF-21) |
| e2 | Charges refusées : champ inconnu, masse ≤ 0, > 10³³, rayon hors bornes, état non fini, `b` > 0,9, direction nulle, id < premier id d'exécution | `InvalidPayload` ou `OutOfBounds` |
| e3 | Barycentrique : `AddObject` porte exactement l'état saisi ; relative : `|Δr| ≤ 10⁻⁹ |r_rel| + 10⁻¹⁵ |r_corps|` | Bits ; `TOL-29` (EF-22) |
| e4 | `sim::aim`, Soleil–Terre–Lune : Lune à 1,5 ; 2 ; 8,4 `v_lib`, Terre à 1,0001 ; 2 ; 5 `v_lib`, `b` ∈ {0 ; 0,5 ; 0,9}, durées 10 j, 100 j, 1 an ; marche avant depuis l'état rendu | Contact sur la cible ; `|t_c − t_i − Δt₀|` ≤ 0,01 s ; `TOL-24` (EF-23 ; validation.md A4 cas 1) |
| e5 | `aimed_initial_state` pur : deux appels, mêmes bits ; aucune détection en arrière | Bits |
| e6 | `builtin` compte 5 types (avec `impact` si P6c2 est passé, sinon 4) ; `spawned` absente | Exact (CA-40) |
| e7 | `modify-body` masse 0,5 kg sur un massif refusée dès `validate` | `OutOfBounds` |
| e8 | Lune, `û` = unit(r_Lune − r_Terre) à `t_i`, 20 km/s, `b` = 0, 10 j : la rétropropagation traverse la Terre | `AimFailed(OtherBodyFirst)` (validation.md A4 cas 2) |
| e9 | `û = ẑ` exactement et `û` = unit(10⁻⁴, 0, 1) | `|ê| = 1`, `|ê·û|` ≤ 4 ε, `|n̂| = 1` à 4 ε (validation.md A4 cas 3) |
| e10 | `v_imp` = 0,999 `v_lib` (masse-test) ; projectile `μ_p` = 10⁻² μ_T à 1,0001 × √(2 μ_T/(R_T + R_p)) → refus ; même projectile à 2 `v_lib` → accepté avec `spawn-aim-massive-projectile-approximate` | Exact (validation.md A4 cas 4 et 5) |
| e11 | `modify-body` `mass` = 10²⁰ kg sur la masse-test Eros → `gm` réécrit ; `gm` seul → `mass` réécrit ; `mass` et `gm` ensemble → refus | `|gm − G m|` ≤ 4 ε gm ; `InvalidPayload` (validation.md A5 cas 2 et 3) |

**Fin.** `cargo nextest run -p pandora-content -p pandora-events -p pandora-sim --locked`, clippy, fmt.

### P6d2. Apparition : branchement monde et tirs

**Fichiers.** `world/src/world_aim.rs` (nouveau), `world/src/world_events.rs` (`WorldStates::aimed_state` délègue),
`world/src/lib.rs` ; test `world/tests/p6d_spawn.rs`.

```rust
impl World {
    /// Bac à sable de la région N-corps de la cible à t_e (états massifs lus à t_e, GM et rayons du magasin, primaire,
    /// 1PN de field_report, dt_max par test_mass_dt_max_s). Région non N-corps ou cible inconnue : erreur.
    pub(crate) fn aimed_state(&self, query: &AimQuery, t_e_tdb_s: f64) -> Result<StateVector, WorldError>;
}
```

**Tests d'abord** :

| # | Test | Critère |
|---|---|---|
| f1 | EF-23 : 20 tirs (Lune, Terre, Mars, Jupiter ; 5 chacune), générateur à graine consignée, création 10 j avant, vitesses dans le domaine de `TOL-24` (Lune ≥ 1,5 `v_lib`) ; un tirage `AimFailed` est consigné et remplacé par le suivant du générateur | 100 % d'impacts sur la cible ; `TOL-24` (CA-43) |
| f2 | EF-24 : 100 tirs météore R = 10 m, ρ 3000, 20 km/s vers la Lune, `b` uniforme sur [0 ; 0,9], direction uniforme, création 10 j avant ; deux exécutions : avance libre et tranches d'un an ; même règle de remplacement d'un `AimFailed` | 100 % détectés ; `t_c` égaux bit à bit (CA-44) |
| f3 | Apparition massive (planète, seconde étoile, astéroïde 10¹⁷ kg) par le monde : classe `Massif`, `check_field_consistency`, avertissements EF-19 de l'étoile | Exact (EF-21) |
| f4 | `Cancel` d'un `spawn-body` visé après l'impact : impact retiré, hachage = référence sans le tir | EF-15, D54 |
| f5 | `Rewind` avant l'apparition puis ré-avance : même état, même impact (bac à sable recalculé à l'identique) | Hachage égal |

**Fin.** `cargo nextest run -p pandora-world --locked`, clippy, fmt.

### P6e1. Roche : détection des entrées (sim)

**Fichiers.** `sim/src/tidal.rs` (prédiction d'entrée), `sim/src/collision.rs` (entrées des paires massives),
`sim/src/testmass/{contact,particle,propagator,propagator_events,propagator_snapshot}.rs` ; test `sim/tests/p6e_tidal.rs`.

```rust
pub struct TidalEntry { pub t_tdb_s: f64, pub primary: usize, pub secondary: usize }   // indices de l'appelant
/// R-1 : paire éligible (rayons > 0, GM > 0, μ_S <= 0,1 μ_P).
pub fn roche_pair_eligible(mu_p: f64, mu_s: f64, r_p_m: f64, r_s_m: f64) -> bool;
/// R-3 : contact prévu ⇔ r·v < 0 ET q <= R_P + R_S, q sous mu_rel (μ_P + μ_S pour une paire massive, μ_P seul face
/// à une masse-test : l'appelant passe mu_rel).
pub fn contact_predicted(mu_rel_m3_per_s2: f64, r_rel_m: [f64; 3], v_rel_m_per_s: [f64; 3], radius_sum_m: f64) -> bool;
/// Entrées des paires massives dans le pas (R-1 ; P = μ le plus grand) sans contact prévu (R-3, μ_rel = μ_P + μ_S).
pub fn tidal_entries(step: &StepPolynomial, gm_m3_per_s2: &[f64], radii_m: &[f64]) -> Vec<TidalEntry>;
/// Entrée « à l'instant » (R-2 b) d'une paire massive après un événement, sans franchissement.
pub fn tidal_entry_at(t_tdb_s: f64, bodies: &[BodyState], radii_m: &[f64], changed: &[usize]) -> Vec<TidalEntry>;
impl TestMassPropagator {
    pub fn tidal_entries(&self) -> Vec<TidalEntry>;    // primary = corps, secondary = particule ; masse-test toujours S
    /// R-2 b côté masses-tests : arme l'examen « à l'instant » des particules (toutes, ou celles dont P ∈ bodies).
    pub fn arm_tidal_check(&mut self, t_tdb_s: f64, particles: Option<&[usize]>, bodies: Option<&[usize]>) -> Result<(), SimError>;
}
```

Règle (impacts.md § Règle sans état, R-1 à R-4) : entrée (a) = passage de `d > a_fluide` à `d ≤ a_fluide` dans un
sous-pas avant (même routine `first_inward_crossing`) ; entrée (b) = à `t_e` d'un événement qui crée `P` ou `S` ou
change l'état, le **GM ou le rayon** de l'un d'eux, si la paire est sous `a_fluide` recalculée. Côté masse-test : posé
par `add_particle_with`, `set_particle_state`, `set_particle_props` (particule seule) et par `arm_tidal_check` appelé
par la région quand `P` est le corps massif modifié (C20) ; jamais par `rebuild_for_field` seul. `μ_S` d'une masse-test =
masse d'impact (A5) ; sans rayon ou sans masse, pas de limite ; masse-test plus lourde que 0,1 μ_P : pas de limite. Entrée
produite seulement si aucun contact n'est prévu (R-3, `μ_rel = μ_P` face à une masse-test). Réarmement à `d > a_fluide`
(R-4). Entrées gardées par particule dans le bloc courant, dans le snapshot.

**Tests d'abord** (cas de validation.md § Collisions et § Lot P6, A2) :

| # | Test | Critère |
|---|---|---|
| g1 | Survol à 0,9 et 1,1 × `a_fluide` (masse-test R = 1 km, ρ 3000, Terre) | Une entrée ; aucune (EF-29b) |
| g2 | Masse-test créée à 0,9 `a_fluide` en s'éloignant (`r·v > 0`), périastre passé sous la surface | Une entrée à `t_e` (A2 cas 1) |
| g3 | Masse-test créée à 0,9 `a_fluide` en approche, périastre sous la surface | Aucune entrée (A2 cas 2 ; mention au rapport : P6e2) |
| g4 | Masse-test sans rayon à 0,9 `a_fluide`, orbite sans contact ; `set_particle_props` (1 km, masse connue) à `t_e` | Aucune entrée avant `t_e`, une à `t_e` (A2 cas 3) |
| g5 | Masse-test de `μ_S` = 0,2 μ_Terre, R = 1 km, survol à 0,5 `a_fluide` | Aucune entrée (A2 cas 4) |
| g6 | `contact_predicted` sous `μ_P` contre `μ_P + μ_S` pour un même état | Valeurs de `q` différentes, chacune égale à sa conique, 10⁻¹² relatif (A2 cas 5) |
| g7 | Paire massive en survol ; sortie puis retour | Une entrée par passage (R-4) |
| g8 | 1, 2, 3, 6 fragments ; trajectoires sans contact | Entrées bit à bit ; hachages inchangés (lecture seule) |

**Fin.** `cargo nextest run -p pandora-sim --locked`, clippy, fmt.

### P6e2. Roche : survenues et événement `tidal-warning`

**Fichiers.** `world/src/region/{nbody,nbody_contacts}.rs` (survenues `TidalEntry`, entrée au départ pour `Add` et
`SetState` massifs), `world/src/{world_contacts,world_advance}.rs` (`record_tidal`), `content/src/events/{tidal_warning.rs
(nouveau), mod.rs}`, `content/src/builtin.rs` (+1 ligne) ; test `world/tests/p6e_roche.rs`.

`tidal-warning`, schéma 1, charge `{ "primary": u64, "secondary": u64 }`, origine Simulation, aucun `Change` (classe
`Aucune`), rapport `event-report-tidal` avec `impact-tidal-disruption-not-simulated`, distance et `a_fluide`.

Entrées « à l'instant » (R-2 b, C20) : après `apply_massive` (`Add`, `SetState`, `SetGm`, `SetRadius`), la région
appelle `tidal_entry_at` pour les corps changés et `arm_tidal_check(t_e, None, Some(changés))` pour les masses-tests
dont `P` est un corps changé ; après `set_contact_props` ou `apply` d'une masse-test, examen de cette particule seule.
Les survenues de ces entrées ont l'instant `t_e` et passent après l'événement qui les cause (clé de simulation, ADR-0023
point 4).

**Tests d'abord** :

| # | Test | Critère |
|---|---|---|
| h1 | EF-29b de bout en bout : survol à 0,9 `a_fluide` → un `tidal-warning` ; à 1,1 → aucun | Exact (validation.md § Collisions) |
| h2 | Franchissement puis impact (masse-test en approche, A2 cas 2) → aucun avertissement, rapport d'impact avec `impact-tidal-disruption-not-simulated` | Exact |
| h3 | Créée en s'éloignant sous `a_fluide` (A2 cas 1) ; propriétés posées par `modify-body` à `t_e` (A2 cas 3) | Un avertissement à `t_e` |
| h4 | `modify-body` GM de la Terre × 9 000 : la Lune passe sous `a_fluide` | Un avertissement à `t_e` (R-2 b) |
| h5 | Sortie puis retour → deux avertissements ; retour arrière avant l'entrée → avertissement retiré puis redétecté, même époque et charge | Exact (ADR-0021 règle 8) |
| h6 | 1 et 6 fils, tranches 1 j et 1 an | Mêmes avertissements, même hachage |

**Fin.** `cargo nextest run -p pandora-world -p pandora-content --locked`, clippy, fmt.

### P6f. Preuves de bout en bout et mesures

**Fichiers.** `sim-cli/src/events_cmd.rs` ; fixtures `sim-cli/tests/fixtures/ca23-p6-script.json` et
`world/tests/fixtures/demo-meteor-moon.json` ; tests `world/tests/p6f_ca45_latency.rs` (`#[ignore]`),
`world/tests/p6f_determinism.rs`, `sim-cli/tests/p6f_events_cli.rs` ; `measurements/p6/`.

`pandora-sim events --data <racine> --t0 <TDB s> --script <json> --years <f64> --threads <n> --testmasses full|sample`
rend en JSON `state_hash`, `t_end_tdb_s`, compteurs (appliqués, ignorés, impacts, avertissements de Roche) et le journal
(id, seq, époque, type, origine). Script : liste croissante `{ "offset_days", "kind", "payload" }` ; la commande avance
le monde à chaque époque puis saisit (ajout seul). Aucune horloge dans ce fichier (chronométrage externe).

**Tests d'abord** : démo EF-30 (météore R = 10 m, ρ 3000, visé sur la Lune à 20 km/s, `b` = 0,7071) jouée deux fois →
même hachage, un impact dont le rapport égale `impact_report` évalué sur la vitesse et l'angle mesurés (ADR-0014 § Preuves
P6) ; ENF-08 : 10 ans avec chaque type d'événement, `Rewind` et `Cancel`, deux exécutions → même hachage ; la CLI rend
deux fois la même sortie. Mesures : § 6.

## 5. Parallélisme et ordre

| Vague | Agent A | Agent B | Barrière |
|---|---|---|---|
| 1 | P6a | P6b | Suite complète, revue |
| 2 | P6c1 | P6d1 | Suite complète |
| 3 | P6c2 | P6e1 | Suite complète, revue |
| 4 | P6d2 | P6e2 | Suite complète |
| 5 | P6f | — | Suite complète, mesures, revue finale |

Fichiers partagés entre vagues seulement : `sim/src/lib.rs` (P6a puis P6d1), `content/src/builtin.rs` (P6d1, P6c2,
P6e2), `world/src/lib.rs` (P6c1, P6c2, P6d2), `world_contacts.rs` et `world_advance.rs` (P6c2 puis P6e2),
`testmass/*` (P6b puis P6e1), `region/nbody*.rs` (P6c1 puis P6e2). Dans une vague, les deux agents n'ont aucun fichier
commun. Les vagues 1 et 3 compilent un crate que l'autre agent modifie (`sim`) : **une arborescence de travail
(`git worktree`) par agent**, fusion à la barrière (fichiers disjoints, fusion sans conflit). Strictement séquentiel :
P6b → P6c1 → P6c2 → P6d2 ; P6a → P6c2 ; tout → P6f.

## 6. Protocoles de mesure

### 6.1 CA-45 : latence d'un événement immédiat

- Test `p6f_ca45_latency.rs`, `#[ignore]`, `cargo nextest run -p pandora-world --release --locked --run-ignored
  ignored-only -E 'test(ca45)'`, machine de référence au repos, rien d'autre en cours.
- Scène de référence : 14 corps et jeu **complet** de 10⁴ masses-tests (`TestMassSet::Full`) ; absent → échec explicite,
  jamais de repli sur l'échantillon. `WorldConfig::threads` = 6 ; `host::spawn` ; `SetWarp(31 557 600)` (1 an/s) ;
  3 s de chauffe.
- 20 essais `MasseTest` : `SubmitNow` d'un `spawn-body` météore 10⁷ kg à 3 au du Soleil, loin de tout corps. 20 essais
  `Massif` : `SubmitNow` alternant `spawn-body` d'un astéroïde 10¹⁷ kg à 3 au et `remove-body` de ce même corps (nombre
  de corps massifs stable). Classes alternées, 1,5 s entre deux essais.
- Présentation simulée à 60 Hz (16 667 µs), cadence du produit (D26) : `present_tdb_s()` puis `latest_into`. Révisé
  le 2026-11-12 (orchestrateur, mesure P6f) : la cadence de 1 ms prévue d'abord n'est pas mesurable, une image coûte
  ~4,6 ms sous le verrou du monde et la présentation affame le simulateur (`measurements/p6/ca45-lecture.md`). Latence = heure murale (`Instant`, autorisé dans un
  test) entre l'envoi de la commande et la première image exacte (`latest_into` vrai) d'instant ≥ `t_e`, la notice
  `EventApplied` de l'événement étant reçue (`t_e` lu au journal pour cet id).
- Sorties (sans variable d'environnement ; la variante à 1 ms, `PANDORA_CA45_TICK_US=1000`, écrit des fichiers `-1ms`) : `measurements/p6/ca45-latency.csv` (essai, classe, `t_e`, latence, avance du monde, saut d'horloge, fils,
  commit) et `measurements/p6/ca45-summary.md` (médiane, maximum par classe, machine, commit, arbre propre). Critère :
  **médiane ≤ 0,5 s pour chaque classe**. Écart connu : l'interface (U3) ajoute au plus une image ; U3 refait la mesure.

### 6.2 CA-23, volet P6

- Build `cargo build --release --locked -p pandora-sim-cli` ; script `ca23-p6-script.json` sur 10 ans, T0 = 2026-01-01
  00:00 TDB, jeu complet : au moins un `modify-body` (massif et masse-test), un `remove-body`, un `set-fidelity` (région
  solaire vers figé puis retour en N-corps), un `spawn-body` de chaque trajectoire, un tir visé qui produit un `impact`,
  un survol sous `a_fluide` qui produit un `tidal-warning`.
- Quatre exécutions, même binaire, processus distincts : deux à 6 fils, une à 1 fil, une à 3 fils. Critère :
  `state_hash` identique, mêmes compteurs ; journaux égaux hors `EventId` et `seq` de simulation.
- Sorties : `measurements/p6/ca23-p6-runs.txt` (sorties JSON brutes) et `measurements/p6/ca23-p6-summary.md`
  (commande, commit, machine, hachage, verdict). Chronométrage externe facultatif.

### 6.3 Indicatives

`measurements/p6/p6b-throughput.md` (b11) ; durée d'une résolution de contact et d'un impact `Massif` sur la scène de
référence (médiane de 10, `#[ignore]`), entrée du suivi « coût des impacts ».

## 7. Couverture

| Exigence | Sous-lot | Tests |
|---|---|---|
| EF-21 | P6d1, P6c1, P6d2 | e1, e2, c6, f3 |
| EF-22 | P6d1 | e3 (`TOL-29`) |
| EF-23 | P6d1, P6d2 | e4, e5, e8 à e10, f1 (`TOL-24`) |
| EF-24 | P6b, P6c1, P6c2, P6d2 | b1 à b5, b12, c1 à c5, c10 (`TOL-54`), d1, d5, f2 |
| EF-25 | P6c2, P6d1 | d2, d4, d6, d8, d16 (`TOL-21`), d3 (`TOL-23`), e11 |
| EF-26 | P6a, P6c2 | a1 (`TOL-22`), a9, d1 |
| EF-27 | P6a | a2 (`TOL-25`), a3, a5, a9 |
| EF-28 | P6a | a3 (`TOL-26`), a4 (`TOL-32` à `TOL-34`), a5, a9 |
| EF-29 | P6a | a3, a7 |
| EF-29b | P6a, P6e1, P6e2 | a6, g1 à g8, h1 à h6 |
| CA-43 | P6d1, P6d2 | e1 à e5, e8 à e10, f1 |
| CA-44 | P6a, P6b, P6c2, P6d2, P6e2 | a1 à a9, d1 à d8, d16, f2, h1 à h6 |
| CA-45 | P6f | § 6.1 |
| CA-23 (P6) | P6f | § 6.2, `p6f_determinism.rs` |

**Cas de validation.md § Lot P6 (22)** :

| Cas | Test | Cas | Test |
|---|---|---|---|
| A1-1 Lune, Soleil, paire massive | c1, c10 | A3-1 masse-test 10²⁴ kg sur la Lune | a9, d16 |
| A1-2 paire translatée de 6 000 au | c10 | A3-2 étoile 2 M☉ sur le Soleil | a9, d16 |
| A1-3 bissection à 9 × 10⁹ s | b12 | A3-3 deux massifs de même μ | d16 |
| A2-1 créée en s'éloignant | g2, h3 | A3-4 échange des rôles, bits égaux | a9 |
| A2-2 créée en approche, impact | g3, h2 | A4-1 domaine Lune / Terre | e4 |
| A2-3 propriétés posées à `t_e` | g4, h3 | A4-2 rétropropagation à travers la Terre | e8 |
| A2-4 `μ_S` = 0,2 μ_P non éligible | g5 | A4-3 repli de `ê₁` | e9 |
| A2-5 `q` sous `μ_P` contre `μ_P + μ_S` | g6, a6 | A4-4 sous `v_lib` mutuelle | e10 |
| A2-6 valeurs de `a_fluide` | a6 | A4-5 projectile massif à 2 `v_lib` | e10 |
| A5-1 masse d'impact Eros, `G × m`, inconnue | d6, a7 | A5-2 `modify-body` `mass` sur Eros | e11 |
| A5-3 `mass` et `gm` ensemble | e11 | EF-14 état à `t_e` exact (rappel) | tests P5 existants |

## 8. Risques et points de revue

| Risque | Parade, point de revue |
|---|---|
| Détection qui change une trajectoire sans contact (lecture qui écrit, enregistrement forcé) | b8, b9, c9 : hachages existants inchangés ; revue de `contact.rs` |
| Limiteur massif déclenché dans une scène nominale | b8 ; calcul : Terre–Lune `2 R_cap` ≈ 1,6 × 10⁵ km contre `b_lin` ≈ 3,8 × 10⁵ km |
| Boucle infinie (contact au départ jamais consommé, impact ignoré) | Garde `ImpactFailed` ; `MAX_CONTACT_ITERATIONS` ; d14 |
| Cadence qui change les bits (balayage jusqu'à `t` variable) | c5, d13, f2 (`t_c` bit à bit) |
| Impact qui coupe 10⁴ masses-tests (écart `TOL-50`, ≈ 57 ms à 6 fils, indicatif) | § 6.3 ; accepté avec ADR-0023 (D63), suivi « coût des impacts » |
| Tests existants dont un scénario franchit désormais un contact (Lune × 1000 avec rayon à densité constante, Soleil × 10) | Revue de chaque test qui intègre au-delà du péricentre ; attendu modifié seulement avec justification |
| `EventId` de simulation non reproductible pris pour un défaut | Tests sur époque, type, charge, rapport (d9) |
| Bac à sable de visée lent à chaque rejeu (marche arrière, puis vérification en marche avant, A4) | `AIM_SPAN_MAX_S` ; mesurer dans f5 |
| Visée qui réussit dans le bac à sable et rate dans le monde (écart chaotique `TOL-50`, coupes du massif entre `t_s` et `t_i`) | f1, f2 sur la scène réelle ; hors domaine de `TOL-24` le monde décide (modele-dynamique.md § Domaine) |
| Paire mal classée par la prédiction de Roche à deux corps (`|q − (R_P + R_S)|` sous ~10⁻³ relatif) | Accepté en R1 (impacts.md § Règle sans état) ; les deux messages peuvent apparaître |
| `sim` modifié pendant qu'un autre agent compile `world` | Worktrees (§ 5) |
| Seconde étoile : aucune lumière ni 1PN (limite R1) | Documenté ; rendu hors lot |

## 9. Documents à aligner après le lot

- **`contrat-api-e1.1.md`** (solution-architect, à la livraison) : `sim` (`Contact` et indices, `earliest_contact` avec
  GM, `first_inward_crossing`, `massive_encounter_limit_s`, `overlapping_pairs`, `tidal`, `aim`, `Ias15Config::
  encounter_limiter`, `TestMassProps`, `TestMassContact`, nouvelles méthodes du propagateur) ; `events` (`AimQuery`,
  `StateLookup::aimed_state`, variantes d'`EventError`) ; `content` (sans `Spawned` ; `SpawnBody`, `Impact`,
  `TidalWarning` et leurs charges ; fonctions d'`impact`) ; `model` (`Unit`) ; `world` (`Occurrence`,
  `ContactResolution`, méthodes du trait, `MassiveEdit::Add`, `MassiveApplied::added_locals`, `SIMULATION_SEQ_BASE`,
  `WorldError` sans `EventOverlap`, `with_event_log` refuse Simulation, sens d'`AdvanceReport::contacts`) ;
  `sim-cli` (`events`, `impact`).
- **`sequences.md` § 4** réécrit pour le natif : région (survenues, résolution), monde (événement `impact` Simulation,
  rapport, notices `EventApplied` et `Report`), Roche à l'entrée prédite ; « annulable » remplacé par « non annulable, on
  annule la cause (D54) » ; § 2.2 : production massive arrêtée au contact.
- **`workspace-e1.1.md`** : fichiers ajoutés (`impact/{geometry,targets,report}.rs`, `events/tidal_warning.rs`,
  `testmass/{contact,propagator_events,propagator_snapshot}.rs`, `sim/{tidal,aim}.rs`, `events/aim.rs`,
  `region/{nbody_snapshot,nbody_contacts}.rs`, `world_{advance,contacts,aim}.rs`), `spawned.rs` retiré, propriétaires P6.
- **`docs/physics/`** (astrophysicist) : A1 à A5 déjà écrites (2026-11-11). Restent : masses-tests-pas-decouples.md
  § 8 règle 5 (surface → contact) ; evenements-corps-massifs.md § 5.2 (O-2 levé) ; modele-dynamique.md, tableau des
  événements : « Modifier le rayon / position » disent déjà « impact à `t_e` » (cohérent).
- **`STATUS.md`, `SUIVIS.md`** (orchestrateur) : reports clos, suivi « coût des impacts », clés i18n pour U3.

## 10. Clés i18n à enregistrer en U3

Titres : `event-report-impact`, `event-report-spawn`, `event-report-tidal`. Grandeurs : `impact-speed`, `impact-angle`,
`impact-energy`, `impact-energy-tnt`, `impact-mutual-potential`, `impact-third-body-energy`, `impact-angular-momentum`,
`crater-transient-diameter`, `crater-transient-depth`, `crater-transient-volume`, `crater-final-diameter`,
`crater-excavated-mass`, `regime-specific-energy`, `regime-disruption-energy`, `regime-merge-speed`,
`debris-unbound-mass`, `debris-second-remnant-mass`, `roche-fluid-limit`. Mentions : `impact-regime-perfect-merge`,
`-partial-accretion`, `-cratering`, `-hit-and-run`, `-erosion`, `-super-catastrophic`, `-gaseous-out-of-domain`,
`impact-regime-estimated-not-simulated`, `impact-atmosphere-not-modelled`, `impact-icy-target-extrapolation`,
`impact-grazing-unreliable`, `impact-out-of-ls-calibration`, `impact-crater-not-applicable-{no-solid-surface,giant,regime,
larger-than-target,unknown-mass,unknown-radius}`, `impact-regime-not-applicable-unknown-radius` (revue P6a),
`impact-estimate`, `impact-tidal-disruption-not-simulated`, `impact-mass-unknown`,
`impact-survivor-lighter` (A3), `spawn-aim-massive-projectile-approximate` (A4).
Erreurs : `event-aim-unavailable`, `event-aim-failed` (avec motifs : autre corps touché d'abord, contact hors tolérance,
aucun contact, vitesse sous la libération mutuelle), `world-impact-failed`, `world-simulation-event-imported` ; retrait
de `world-event-overlap`.
