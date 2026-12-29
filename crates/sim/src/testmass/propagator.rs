//! Propagateur de masses-tests (lot P3 ; ADR-0009 ; masses-tests-pas-decouples.md).
//!
//! Le propagateur possède l'anneau des polynômes massifs et l'état de chaque masse-test. Il avance les masses-tests
//! par BLOCS `[t_g + m H, t_g + (m + 1) H)` (`H` = `dt_max`, 32 j) : un bloc n'est lancé que si l'anneau couvre sa fin.
//! Entre deux blocs, toutes les masses-tests sont à un « état commun » (`t_common`). Une masse-test est fonction
//! pure de son état à l'ancre, de l'anneau et du journal : ni du nombre de fragments (`shards`), ni de la taille de
//! l'anneau, ni de la cadence de production (ADR-0009 règle 9).
//!
//! Fragments : les particules sont partagées en `k` plages contiguës propagées en parallèle (pool rayon) ; chacune
//! ne lit que l'anneau (lecture seule) et écrit son propre état. Aucune réduction à ordre variable : les compteurs
//! sont des sommes d'entiers, les erreurs sont rendues dans l'ordre des fragments.
//!
//! Sortie dense : chaque sous-pas est enregistré (usage visuel uniquement, jamais réinjecté dans la physique) ; les
//! enregistrements des derniers blocs (`retained_spans`) sont gardés.
//!
//! Mutation sur place (règle 5) : l'état des particules est mis à jour sur place dans `propagate_particle` (voir
//! `particle.rs`) ; tout ce qui sort du module (`snapshot`, `sample_*`) est une copie.
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::collections::VecDeque;
use std::sync::Arc;

use crate::det_math;
use crate::forces_zonal::ZonalField;
use crate::fp_env;
use crate::integrator::StepParams;
use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

use super::blocks::{Direction, block_end_rel_s};
use super::contact::{TestMassContact, TestMassProps};
use super::encounter::body_shells;
use super::nongrav::NonGravity;
use super::pair_cap::{PairCaps, polynomial_pair_cap_s};
use super::particle::{ParticleState, ShardScratch, ShardStats};
use super::pb::PbConfig;
use super::propagator_events::{ArmedCheck, Event};
use super::propagator_run::{make_context, run_shards};
use super::ring::PolynomialRing;
use super::work_meter::WorkMeter;

/// Tolérance sur les bornes d'échantillonnage, s (même ordre que la précision des temps de nœuds, § 2.2).
pub(super) const SAMPLE_SLACK_S: f64 = 1.0e-6;
/// Facteur de `(7! eps)^(1/7)`.
pub(super) const FACTORIAL_7: f64 = 5040.0;

/// Jeu de masses-tests : l'état de reprise de chaque particule (tableau de structures : chaque particule est
/// intégrée seule, tous ses champs sont lus ensemble).
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassSet {
    pub(super) particles: Vec<ParticleState>,
}

impl TestMassSet {
    /// Jeu vide.
    pub fn empty() -> Self {
        Self {
            particles: Vec::new(),
        }
    }

    /// Particules aux états `(position, vitesse)`, « premier pas ».
    ///
    /// # Errors
    /// Longueurs différentes ou composante non finie.
    pub fn from_states(
        position_m: &[[f64; 3]],
        velocity_m_per_s: &[[f64; 3]],
    ) -> Result<Self, SimError> {
        let props = vec![TestMassProps::default(); position_m.len()];
        Self::from_states_with_props(position_m, velocity_m_per_s, &props)
    }

    /// Comme [`Self::from_states`], avec le rayon et le GM de chaque particule (lus par la détection de contact).
    ///
    /// # Errors
    /// Longueurs différentes, composante non finie, propriétés négatives ou non finies.
    pub fn from_states_with_props(
        position_m: &[[f64; 3]],
        velocity_m_per_s: &[[f64; 3]],
        props: &[TestMassProps],
    ) -> Result<Self, SimError> {
        if position_m.len() != velocity_m_per_s.len() || position_m.len() != props.len() {
            return Err(SimError::Invalid(
                "masses-tests : autant de positions, de vitesses et de propriétés exigées".into(),
            ));
        }
        let mut particles = Vec::with_capacity(position_m.len());
        for (i, (x, v)) in position_m.iter().zip(velocity_m_per_s).enumerate() {
            check_finite_state(i, x, v)?;
            props[i].validate(i)?;
            particles.push(ParticleState::with_props(*x, *v, props[i]));
        }
        Ok(Self { particles })
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// Position de la particule `i`, m (état commun courant).
    pub fn position_m(&self, i: usize) -> [f64; 3] {
        self.particles[i].x
    }

    /// Vitesse de la particule `i`, m/s.
    pub fn velocity_m_per_s(&self, i: usize) -> [f64; 3] {
        self.particles[i].v
    }
}

pub(super) fn check_finite_state(i: usize, x: &[f64; 3], v: &[f64; 3]) -> Result<(), SimError> {
    if x.iter().chain(v).all(|c| c.is_finite()) {
        Ok(())
    } else {
        Err(SimError::Invalid(format!("masse-test {i} : état non fini")))
    }
}

/// Le champ massif vu par les masses-tests : ce qu'un événement sur un corps massif remplace (evenements-corps-massifs.md
/// § 6.2). Une seule source (`S'`), copiée à la même étape que la table du gabarit de l'état massif.
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassField {
    /// GM des corps massifs, m^3/s^2, dans l'ordre de l'état massif (le primaire d'abord s'il existe).
    pub gm_m3_per_s2: Vec<f64>,
    /// Rayons des corps massifs, m.
    pub radius_m: Vec<f64>,
    /// Indice du primaire ; `None` sans étoile (terme 1PN coupé, limiteur de rencontre sur tous les corps).
    pub primary: Option<usize>,
    /// Terme 1PN solaire sur les masses-tests.
    pub solar_1pn: bool,
}

impl TestMassField {
    /// Champ cohérent : longueurs égales, valeurs finies >= 0, primaire dans l'état, 1PN seulement avec un primaire
    /// de GM > 0.
    ///
    /// # Errors
    /// `Invalid`, ou `PrimaryWithoutMass`.
    pub fn validate(&self) -> Result<(), SimError> {
        let bad = |m: &str| Err(SimError::Invalid(format!("TestMassField : {m}")));
        if self.gm_m3_per_s2.len() != self.radius_m.len() {
            return bad("autant de rayons que de GM exigés");
        }
        if self
            .gm_m3_per_s2
            .iter()
            .any(|g| !(g.is_finite() && *g >= 0.0))
            || self.radius_m.iter().any(|r| !(r.is_finite() && *r >= 0.0))
        {
            return bad("GM et rayons finis et >= 0 exigés");
        }
        match self.primary {
            Some(i) if i >= self.gm_m3_per_s2.len() => {
                bad("indice de primaire hors de l'état massif")
            }
            Some(i) if self.solar_1pn && !(self.gm_m3_per_s2[i] > 0.0) => {
                Err(SimError::PrimaryWithoutMass)
            }
            None if self.solar_1pn => bad("1PN solaire sans primaire"),
            _ => Ok(()),
        }
    }
}

/// Cumul du zonal des corps aplatis et de la règle P-B (lot 1d d'E1.2, point 5 de `docs/SUIVIS.md`). `force_with_members` (P-B)
/// porte déjà le J2, J4 de la planète de chaque système, au poids du raccord `w(d)` de `R_PB` (lunes-et-aplatissement.md § 5.2,
/// premier point) ; le champ des corps aplatis y ajoute celui des corps du global (Terre, Mars, Mercure, Vénus, planète d'un
/// système dissous) au poids `w_app`. Les deux ensemble sont corrects tant qu'un même corps (barycentre d'un système P-B, ou
/// membre d'un champ zonal qui le cite) n'est pas dans les deux : sinon son J2 serait compté deux fois.
///
/// # Errors
/// Un indice de barycentre P-B est aussi un corps aplati, ou un membre d'un corps aplati.
fn check_zonal_pb_overlap(
    zonal: Option<&ZonalField>,
    pb: Option<&PbConfig>,
) -> Result<(), SimError> {
    let (Some(zonal), Some(pb)) = (zonal, pb) else {
        return Ok(());
    };
    let in_pb = |i: usize| pb.systems.iter().any(|s| s.barycentre == i);
    let overlap = zonal
        .bodies()
        .iter()
        .any(|b| in_pb(b.index()) || b.members().iter().any(|m| in_pb(*m)));
    if overlap {
        return Err(SimError::Invalid(
            "TestMassConfig : zonal et PbConfig sur le même corps refusés (J2 compté deux fois)"
                .into(),
        ));
    }
    Ok(())
}

/// Configuration du propagateur.
#[derive(Debug, Clone)]
pub struct TestMassConfig {
    /// GM des corps massifs de l'anneau, m^3/s^2, dans l'ordre de l'état massif (le primaire d'abord).
    pub gm_m3_per_s2: Vec<f64>,
    /// Rayons des corps massifs, m (limiteur de rencontre).
    pub radius_m: Vec<f64>,
    /// Indice du primaire (terme 1PN, centre des coquilles) ; `None` sans étoile.
    pub primary: Option<usize>,
    /// Terme 1PN solaire sur les masses-tests (exige un primaire de GM > 0).
    pub solar_1pn: bool,
    /// Paramètres de pas en vigueur (`dt_max_test_mass_s`, `epsilon`, `safety_factor`, seuil et itérations du
    /// correcteur, `level_max`, `limiter_eta`, `grid_origin_tdb_s` = `t_g`).
    pub params: StepParams,
    /// Nombre de fragments (plages contiguës de particules, un fil chacun si > 1). Le résultat n'en dépend pas.
    pub shards: usize,
    /// Plus profond niveau dont la table de nœuds est partagée par les particules d'un fragment.
    pub shared_level_max: u32,
    /// Nombre de blocs dont la sortie dense est gardée.
    pub retained_spans: usize,
    /// Règle P-B (ADR-0029 § 5, prototype B0) : systèmes dont les membres sont vus sous `R_PB`. `None` : E1.1, bit à bit.
    pub pb: Option<PbConfig>,
    /// Corps aplatis (J2 / J4 des masses-tests, D113, lot 1b d'E1.2) ; `None` : E1.1, bit à bit. Indices : ceux des corps
    /// massifs de l'anneau (même état que `gm_m3_per_s2`).
    pub zonal: Option<Arc<ZonalField>>,
    /// Formes aplaties pour les contacts (ellipsoïde de la planète, lot 1f d'E1.2, EF-04 (4)) ; vide : contacts sphériques,
    /// bit à bit. Posées par le monde (`TestMassPropagator::set_body_shapes`), jamais par le champ massif.
    pub shapes: Vec<crate::ellipsoid::BodyShape>,
    /// Points résiduels `delta_B` (`lunes-et-aplatissement.md` § 4.2, règle 4) du bac à sable de visée : jamais encodés, posés par
    /// `aim`. Vide : bit à bit comme avant.
    pub residual_points: Vec<ResidualPoint>,
}

/// Point de GM `delta_B` placé au centroïde courant `Somme mu_i r_i / Somme mu_i` des corps `bodies` (indices de l'anneau, poids : leur
/// GM du champ) : il attire les masses-tests, jamais les corps massifs (les membres d'un système ne ressentent pas `delta_B`). Sert au
/// bac à sable de visée, où le point B n'est pas un corps.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidualPoint {
    pub bodies: Vec<usize>,
    pub gm_m3_per_s2: f64,
}

impl TestMassConfig {
    /// Configuration à un fragment, tables partagées jusqu'au niveau 6 (0,5 j pour 32 j), trois blocs gardés.
    pub fn new(
        gm_m3_per_s2: Vec<f64>,
        radius_m: Vec<f64>,
        primary: Option<usize>,
        solar_1pn: bool,
        params: StepParams,
    ) -> Self {
        Self {
            gm_m3_per_s2,
            radius_m,
            primary,
            solar_1pn,
            params,
            shards: 1,
            shared_level_max: 6,
            retained_spans: 3,
            pb: None,
            zonal: None,
            shapes: Vec::new(),
            residual_points: Vec::new(),
        }
    }

    /// Le champ massif de cette configuration (copie).
    pub fn field(&self) -> TestMassField {
        TestMassField {
            gm_m3_per_s2: self.gm_m3_per_s2.clone(),
            radius_m: self.radius_m.clone(),
            primary: self.primary,
            solar_1pn: self.solar_1pn,
        }
    }

    fn validate(&self) -> Result<(), SimError> {
        let p = &self.params;
        let bad = |m: &str| Err(SimError::Invalid(format!("TestMassConfig : {m}")));
        self.field().validate()?;
        if let Some(pb) = &self.pb {
            pb.validate(self.gm_m3_per_s2.len())?;
        }
        if let Some(zonal) = &self.zonal {
            zonal.validate_for(self.gm_m3_per_s2.len())?;
        }
        check_zonal_pb_overlap(self.zonal.as_deref(), self.pb.as_ref())?;
        if !(p.dt_max_test_mass_s.is_finite() && p.dt_max_test_mass_s > 0.0) {
            return bad("dt_max_test_mass_s fini et > 0 exigé");
        }
        if !(p.epsilon.is_finite() && p.epsilon > 0.0) {
            return bad("epsilon fini et > 0 exigé");
        }
        if !(p.safety_factor > 0.0 && p.safety_factor < 1.0) {
            return bad("facteur de sécurité dans ]0, 1[ exigé");
        }
        if !(p.corrector_threshold.is_finite() && p.corrector_threshold > 0.0)
            || p.corrector_max_iterations == 0
        {
            return bad("seuil et nombre d'itérations du correcteur exigés");
        }
        if p.level_max == 0 || p.level_max > 52 {
            return bad("level_max dans [1, 52] exigé");
        }
        if !(p.limiter_eta.is_finite() && p.limiter_eta > 0.0) {
            return bad("limiter_eta fini et > 0 exigé");
        }
        if !p.grid_origin_tdb_s.is_finite() {
            return bad("origine de grille non finie");
        }
        if self.shards == 0 || self.shared_level_max > 12 || self.retained_spans == 0 {
            return bad("shards >= 1, shared_level_max <= 12, retained_spans >= 1 exigés");
        }
        Ok(())
    }
}

/// Une plage propagée d'un seul tenant (un bloc, ou un tronçon coupé) : sortie dense de chaque particule et état
/// commun de son début.
#[derive(Debug)]
pub(super) struct Span {
    pub(super) start_rel_s: f64,
    /// Par particule : enregistrements de sous-pas (`RECORD_STRIDE` `f64` chacun), dans l'ordre du temps.
    ///
    /// Deux niveaux d'`Arc` : une vue de lecture ([`super::read_view`]) partage le bloc, et un événement sur une
    /// particule ne copie que la liste des `Arc` (O(n) incréments) et les enregistrements de CETTE particule (ADR-0028,
    /// R2 : l'`Arc` d'un seul niveau copiait tout le bloc, 20 ms pour 10^3 particules). Toute mutation passe par les
    /// méthodes `*_records*` de [`Span`], qui appliquent `Arc::make_mut`.
    pub(super) records: Arc<Vec<Arc<Vec<f64>>>>,
    /// État commun au début ; `None` après une réinitialisation des prédicteurs (le snapshot n'y est plus possible).
    pub(super) start_state: Option<Vec<ParticleState>>,
    /// Événements sur des masses-tests survenus depuis la propagation de ce bloc, dans l'ordre.
    pub(super) events: Vec<Event>,
}

impl Span {
    /// Enregistrements de la particule `i`, en écriture (copie sur écriture : liste, puis particule).
    pub(super) fn particle_records_mut(&mut self, i: usize) -> &mut Vec<f64> {
        Arc::make_mut(&mut Arc::make_mut(&mut self.records)[i])
    }

    /// Ajoute une particule sans enregistrement.
    pub(super) fn push_particle_records(&mut self) {
        Arc::make_mut(&mut self.records).push(Arc::new(Vec::new()));
    }

    /// Retire la dernière particule (annulation d'un ajout).
    pub(super) fn pop_particle_records(&mut self) {
        Arc::make_mut(&mut self.records).pop();
    }

    /// Retire les enregistrements de la particule `i` (les suivantes reculent d'un rang).
    pub(super) fn remove_particle_records(&mut self, i: usize) {
        Arc::make_mut(&mut self.records).remove(i);
    }

    /// Rétablit les enregistrements de la particule `i` (annulation d'une modification).
    pub(super) fn restore_particle_records(&mut self, i: usize, rec: Arc<Vec<f64>>) {
        Arc::make_mut(&mut self.records)[i] = rec;
    }
}

/// Anneau, blocs dyadiques, `t_g` (voir le module).
#[derive(Debug)]
pub struct TestMassPropagator {
    pub(super) config: TestMassConfig,
    pub(super) ring: PolynomialRing,
    pub(super) particles: Vec<ParticleState>,
    /// Instant de l'état commun, relatif à `t_g`.
    pub(super) t_common_rel_s: f64,
    pub(super) spans: VecDeque<Span>,
    pub(super) scratch: Vec<ShardScratch>,
    pub(super) pool: Option<Arc<rayon::ThreadPool>>,
    pub(super) prs_factor: f64,
    pub(super) epoch: u64,
    pub(super) stats: ShardStats,
    /// Événements d'un snapshot restauré, rejoués après la prochaine propagation avant.
    pub(super) pending: Vec<Event>,
    /// Plus grand nombre de pas dans l'anneau depuis la création (mesure de la mémoire de production).
    pub(super) peak_ring_len: usize,
    /// Examens « à l'instant » de Roche en attente d'un anneau qui couvre leur instant (lot P6e1, R-2 b).
    pub(super) armed: Vec<ArmedCheck>,
    /// Instant (s TDB) dont le bloc ne doit pas être libéré tant que le balayage avance (voir
    /// [`Self::retain_from`]) ; `None` : seuls les `retained_spans` derniers blocs sont gardés.
    pub(super) retain_from_tdb_s: Option<f64>,
    /// Limite de travail posée par le chargeur d'un fichier ([`Self::set_work_limit`]) ; `None` : aucune (toute
    /// exécution normale, tout retour arrière). Hors hachage et hors snapshot : n'agit que sur la durée d'un rejeu.
    pub(super) work: Option<WorkMeter>,
    /// Essai de mutation (T19 d) : le plafond local des paires est ignoré. Jamais posé par le produit.
    pub(super) pair_caps_disabled: bool,
}

/// Fragments de masses-tests par fil du pool (D102).
///
/// Le jeu réel est ordonné et le coût d'une particule varie d'un facteur 100 : en `fils` plages contiguës de même taille, la
/// première portait 3,1 fois les sous-pas des autres à 6 fils (66 000 contre 21 000 à 28 000 par an) et fixait la durée de la phase.
/// Avec `FRAGMENTS_PER_THREAD` fois plus de plages que de fils, le pool (rayon) vole les plages restantes : la phase suit la
/// moyenne. Le résultat ne dépend pas du nombre de fragments (chaque particule ne lit que l'anneau et son propre état ; les tables de
/// nœuds sont des fonctions pures de l'anneau ; les compteurs sont des sommes d'entiers et des extrema), voir
/// `d102_fragments.rs` et le test de déterminisme à 1, 2, 3 et 6 fils. Mémoire : un `ShardScratch` porte `2 << shared_level_max` tables de nœuds (128 par défaut) ; le pic de mémoire
/// de la scène du produit à 6 fils est consigné dans `measurements/4c/d102/`.
const FRAGMENTS_PER_THREAD: usize = 4;

/// Nombre de fragments (donc de tampons de travail) pour `threads` fils : un seul sans pool.
fn fragment_count(threads: usize) -> usize {
    if threads > 1 {
        threads * FRAGMENTS_PER_THREAD
    } else {
        1
    }
}

impl TestMassPropagator {
    /// Libère les plus anciens blocs au-delà de `retained_spans`, sauf celui qui contient l'instant épinglé
    /// ([`Self::retain_from`]) et ceux qui le suivent.
    fn drop_oldest_spans(&mut self) {
        let pin_rel_s = self
            .retain_from_tdb_s
            .map(|t| t - self.config.params.grid_origin_tdb_s);
        while self.spans.len() > self.config.retained_spans {
            let front_holds_pin = pin_rel_s.is_some_and(|pin| {
                let starts = |k: usize| self.spans.get(k).map(|s| s.start_rel_s);
                starts(0).is_some_and(|a| a <= pin) && starts(1).is_none_or(|b| b > pin)
            });
            if front_holds_pin {
                break;
            }
            self.spans.pop_front();
        }
    }

    /// Propagateur à l'état commun `set` à `t_g` (= `params.grid_origin_tdb_s`), anneau vide.
    ///
    /// # Errors
    /// Configuration invalide, création du pool de fils impossible ou D6 violé sur un de ses fils.
    pub fn new(set: TestMassSet, config: TestMassConfig) -> Result<Self, SimError> {
        config.validate()?;
        let bodies = config.gm_m3_per_s2.len();
        let pool = if config.shards > 1 {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(config.shards)
                .thread_name(|i| format!("pandora-testmass-{i}"))
                .build()
                .map_err(|e| {
                    SimError::Integration(format!("création du pool des masses-tests : {e}"))
                })?;
            pool.broadcast(|_| fp_env::check())
                .into_iter()
                .collect::<Result<Vec<()>, SimError>>()?;
            Some(Arc::new(pool))
        } else {
            None
        };
        let scratch = (0..fragment_count(config.shards))
            .map(|_| ShardScratch::with_pb(bodies, config.shared_level_max, config.pb.as_ref()))
            .collect();
        let ring = match &config.pb {
            Some(pb) => PolynomialRing::with_attached(bodies, &pb.member_counts()),
            None => PolynomialRing::new(bodies),
        };
        let prs_factor = det_math::pow(FACTORIAL_7 * config.params.epsilon, 1.0 / 7.0);
        Ok(Self {
            ring,
            particles: set.particles,
            t_common_rel_s: 0.0,
            spans: VecDeque::new(),
            scratch,
            pool,
            prs_factor,
            epoch: 0,
            stats: ShardStats::default(),
            pending: Vec::new(),
            peak_ring_len: 0,
            armed: Vec::new(),
            retain_from_tdb_s: None,
            work: None,
            pair_caps_disabled: false,
            config,
        })
    }

    /// Configuration courante (`params` à jour : origine de grille, `dt_max`, `epsilon`).
    pub fn config(&self) -> &TestMassConfig {
        &self.config
    }

    /// Nombre de masses-tests.
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// Des événements d'un snapshot restauré attendent leur rejeu (`replay_pending`, après le premier bloc propagé) : l'état
    /// commun n'a pas encore les masses-tests qu'ils ajoutent, mais le rejeu les propage jusqu'à la fin du bloc.
    pub fn has_pending_events(&self) -> bool {
        !self.pending.is_empty()
    }

    /// L'anneau des polynômes massifs (lecture seule : état des corps massifs à tout instant couvert).
    pub fn ring(&self) -> &PolynomialRing {
        &self.ring
    }

    /// Origine `t_g` de la grille, s TDB.
    pub fn grid_origin_tdb_s(&self) -> f64 {
        self.config.params.grid_origin_tdb_s
    }

    /// Instant de l'état commun (temps validé `T_v`), s TDB.
    pub fn validated_time_tdb_s(&self) -> f64 {
        self.config.params.grid_origin_tdb_s + self.t_common_rel_s
    }

    /// Début de la sortie dense gardée, s TDB (le temps validé s'il n'y en a pas).
    pub fn oldest_retained_tdb_s(&self) -> f64 {
        let t_g = self.config.params.grid_origin_tdb_s;
        t_g + self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s)
    }

    /// Nombre de blocs dont la sortie dense est actuellement gardée (lecture seule : borne mesurable de la mémoire
    /// d'un balayage en avance, voir [`Self::retain_from`]).
    pub fn retained_span_count(&self) -> usize {
        self.spans.len()
    }

    /// Plus grand nombre de pas de l'anneau depuis la création : borné par la fenêtre retenue si la production et
    /// l'élagage alternent (la mémoire ne dépend pas de la longueur de l'avance).
    pub fn peak_ring_len(&self) -> usize {
        self.peak_ring_len
    }

    /// Pose (`Some`) ou lève (`None`) la limite de travail des propagations qui suivent, et remet le total à zéro.
    ///
    /// Chaque tentative de sous-pas d'une masse-test, acceptée ou rejetée, coûte `units_per_substep` unités, et chaque
    /// bloc propagé le coûte une fois de plus (un bloc sans particule n'est pas gratuit : une grille de `dt_max` de
    /// 84 s fait des dizaines de milliers de blocs sur la fenêtre d'un rejeu). Une propagation qui dépasse
    /// `limit_units` échoue avec `SimError::Integration` et laisse les particules à l'état commun de départ ;
    /// [`Self::work_exhausted`] dit alors que l'échec vient de la limite. Une propagation qui ne la dépasse pas est
    /// bit à bit celle d'un propagateur sans limite : le compteur ne fait que lire. Le résultat (accepté ou refusé) ne
    /// dépend ni du nombre de fragments ni de l'ordonnancement (voir `work_meter.rs`).
    ///
    /// Le même compteur borne le reste du rejeu d'un fichier, qui n'est pas des sous-pas : les examens armés de Roche
    /// ([`Self::arm_tidal_check`], qui voient chaque particule visée contre tous les corps) et les événements de bloc
    /// rejoués (ajout, état, retrait, propriétés : chacun lit ou déplace des tableaux de la taille du jeu). Un examen
    /// d'UNE particule contre tous les corps coûte `units_per_exam` ; les termes qui croissent avec le fichier
    /// (listes de corps visés, entrées de Roche de la particule, enregistrements denses) sont comptés en plus, voir
    /// `propagator_events.rs`.
    pub fn set_work_limit(
        &mut self,
        limit: Option<u64>,
        units_per_substep: u64,
        units_per_exam: u64,
    ) {
        self.work = limit.map(|l| WorkMeter::new(l, units_per_substep, units_per_exam));
    }

    /// Travail compté depuis le dernier [`Self::set_work_limit`] (0 sans limite posée), en unités.
    pub fn work_spent_units(&self) -> u64 {
        self.work.as_ref().map_or(0, WorkMeter::spent_units)
    }

    /// La limite posée est dépassée (faux sans limite).
    pub fn work_exhausted(&self) -> bool {
        self.work.as_ref().is_some_and(WorkMeter::exhausted)
    }

    /// Compteurs cumulés depuis la création (ou le dernier `restore`, qui les remet à zéro).
    pub fn stats(&self) -> ShardStats {
        self.stats
    }

    /// Fin de la couverture de l'anneau exigée pour valider `t_tdb_s` : la fin du bloc qui le contient, ou le temps
    /// validé s'il le couvre déjà.
    pub fn coverage_needed_tdb_s(&self, t_tdb_s: f64) -> f64 {
        let t_g = self.config.params.grid_origin_tdb_s;
        let rel = t_tdb_s - t_g;
        if rel <= self.t_common_rel_s {
            t_g + self.t_common_rel_s
        } else {
            t_g + block_end_rel_s(rel, self.config.params.dt_max_test_mass_s)
        }
    }

    /// Fin du prochain bloc de la grille après l'état commun, s TDB : ce que `advance_validated_to` valide en une
    /// fois.
    pub fn next_block_end_tdb_s(&self) -> f64 {
        let dt_max = self.config.params.dt_max_test_mass_s;
        self.config.params.grid_origin_tdb_s
            + ((self.t_common_rel_s / dt_max).floor() + 1.0) * dt_max
    }

    /// Copie le polynôme du pas massif accepté `p` à la fin de l'anneau (les coquilles de rencontre en sont
    /// déduites une fois pour toutes les masses-tests).
    ///
    /// # Errors
    /// Polynôme incohérent avec les corps massifs, trou ou recouvrement avec l'anneau.
    pub fn push_polynomial(&mut self, p: &StepPolynomial) -> Result<(), SimError> {
        let shells = body_shells(p, &self.config.gm_m3_per_s2, self.config.primary);
        let cap_s = polynomial_pair_cap_s(p, &self.config.gm_m3_per_s2, self.config.primary);
        self.ring.push_capped(p, shells, cap_s)?;
        self.peak_ring_len = self.peak_ring_len.max(self.ring.len());
        self.epoch += 1;
        Ok(())
    }

    /// Ignore le plafond local des paires (§ 6.4) : **mutation de contrôle** du test T19 (d), qui doit alors dépasser
    /// `TOL-53b`. Le produit ne l'appelle jamais.
    #[doc(hidden)]
    pub fn disable_pair_caps_for_mutation_test(&mut self) {
        self.pair_caps_disabled = true;
    }

    /// Plafonds locaux des paires du tronçon entre `from_rel_s` et `to_rel_s` ; `None` sans étoile compagne.
    pub(super) fn pair_caps(&self, from_rel_s: f64, to_rel_s: f64) -> Option<PairCaps> {
        if self.pair_caps_disabled {
            return None;
        }
        let t_g = self.config.params.grid_origin_tdb_s;
        PairCaps::build(&self.ring, t_g, from_rel_s, to_rel_s)
    }

    /// Copie le polynôme du pas du sous-système `system` à la fin de son anneau annexe (règle P-B, prototype B0).
    ///
    /// # Errors
    /// Sous-système inexistant, trou ou recouvrement avec l'anneau annexe.
    pub fn push_member_polynomial(
        &mut self,
        system: usize,
        p: &StepPolynomial,
    ) -> Result<(), SimError> {
        self.ring.push_attached(system, p)?;
        self.epoch += 1;
        Ok(())
    }

    /// Comme [`Self::push_member_polynomial`], sans copie : l'anneau annexe tient l'entrée de l'anneau du sous-système.
    /// Mêmes bits lus ; les entrées sont immuables.
    ///
    /// # Errors
    /// Celles de [`Self::push_member_polynomial`].
    pub fn push_member_entry(
        &mut self,
        system: usize,
        entry: &std::sync::Arc<super::ring::RingEntry>,
    ) -> Result<(), SimError> {
        self.ring.push_attached_shared(system, entry)?;
        self.epoch += 1;
        Ok(())
    }

    /// Fin de l'anneau annexe du sous-système `system`, s TDB (`None` : vide ou inexistant).
    pub fn member_ring_end_tdb_s(&self, system: usize) -> Option<f64> {
        self.ring
            .attached(system)
            .and_then(PolynomialRing::end_tdb_s)
    }

    /// Garde le bloc qui contient `t_tdb_s` et tous les suivants, au-delà des `retained_spans` derniers (`None` :
    /// retour à la fenêtre glissante). Sert au balayage en avance qui ne déplace pas l'instant de la région : l'état à
    /// cet instant et la reprise de la règle 5 restent possibles. Coût : la sortie dense de tous les blocs entre `t` et
    /// le temps validé est gardée tant que l'instant est épinglé ; l'appelant le lâche dès que son instant avance.
    /// Aucun résultat numérique ne change. Effacé par `reanchor`, `restore`, `rewind_to` et `set_field`.
    pub fn retain_from(&mut self, t_tdb_s: Option<f64>) {
        self.retain_from_tdb_s = t_tdb_s;
    }

    /// Retire de l'anneau ce qui finit avant `t_tdb_s` (le pas qui le contient reste). Ne change aucun résultat.
    pub fn drop_ring_before(&mut self, t_tdb_s: f64) -> usize {
        self.epoch += 1;
        self.ring.drop_attached_before(t_tdb_s);
        self.ring.drop_before(t_tdb_s)
    }

    /// Retire de l'anneau les pas qui commencent à `t0_tdb_s` ou après (le côté massif les reproduit).
    pub fn truncate_ring_from(&mut self, t0_tdb_s: f64) {
        self.epoch += 1;
        self.ring.truncate_from(t0_tdb_s);
    }

    /// Retire de l'anneau du global SEUL les pas qui commencent à `t0_tdb_s` ou après (les anneaux annexes des
    /// sous-systèmes sont repris par [`Self::truncate_member_ring_from`]).
    pub fn truncate_global_ring_from(&mut self, t0_tdb_s: f64) {
        self.epoch += 1;
        self.ring.truncate_global_from(t0_tdb_s);
    }

    /// Retire de l'anneau annexe du système `system` les pas qui commencent à `t0_tdb_s` ou après.
    pub fn truncate_member_ring_from(&mut self, system: usize, t0_tdb_s: f64) {
        self.epoch += 1;
        self.ring.truncate_attached_from(system, t0_tdb_s);
    }

    /// Valide toutes les masses-tests jusqu'à `t_tdb_s` : propage par blocs entiers tant que le temps validé le
    /// précède ; le temps validé final est la fin du bloc qui contient `t_tdb_s` (une frontière est sa propre fin).
    ///
    /// # Errors
    /// L'anneau ne couvre pas la fin d'un bloc, ou échec numérique. NON atomique entre blocs : les blocs déjà validés
    /// avant l'échec restent acquis (l'état commun est la fin du dernier bloc réussi) ; seul le bloc en échec est
    /// restauré à son début (`propagate_span`). Ne pas supposer « tout ou rien » : pour revenir à l'état d'avant
    /// l'appel, restaurer un snapshot.
    pub fn advance_validated_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        if !t_tdb_s.is_finite() {
            return Err(SimError::Invalid("cible non finie".into()));
        }
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let dt_max = self.config.params.dt_max_test_mass_s;
        while self.t_common_rel_s < target {
            let end = ((self.t_common_rel_s / dt_max).floor() + 1.0) * dt_max;
            // Garde contre une boucle sans fin : si `dt_max` est absorbé par l'arrondi devant `t` (ou non fini), la
            // fin de bloc ne dépasse pas l'état commun et rien n'avancerait jamais.
            if !(end > self.t_common_rel_s) {
                return Err(SimError::Invalid(format!(
                    "advance_validated_to : le bloc de dt_max {dt_max} s n'avance pas l'état commun ({} s)",
                    self.t_common_rel_s
                )));
            }
            self.propagate_span(end, Direction::Forward)?;
        }
        Ok(())
    }

    /// Synchronisation dure : coupe tous les sous-pas à `t_tdb_s` exactement (événement, contact). Sans effet si
    /// l'état commun y est déjà. Les prédicteurs ne sont pas réinitialisés ([`Self::reset_predictors`]) et la grille
    /// n'est pas ré-ancrée ([`Self::reanchor`]).
    ///
    /// # Errors
    /// Cible antérieure à l'état commun, anneau ne couvrant pas la cible, échec numérique.
    pub fn propagate_exact_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !target.is_finite() || target < self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "propagate_exact_to : la cible {t_tdb_s} précède l'état commun"
            )));
        }
        if target == self.t_common_rel_s {
            self.run_armed_checks()?;
            return self.replay_pending();
        }
        self.propagate_span(target, Direction::Forward)
    }

    /// Propage toutes les masses-tests EN ARRIÈRE jusqu'à `t_tdb_s` exactement (CA-12, tir visé EF-23) avec des
    /// pas négatifs sur la grille prolongée vers le passé. L'anneau doit couvrir `[t_tdb_s, état commun]`. La
    /// sortie dense gardée est abandonnée (usage visuel seulement).
    ///
    /// # Errors
    /// Cible postérieure à l'état commun, anneau ne couvrant pas la cible, échec numérique.
    pub fn propagate_back_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !target.is_finite() || target > self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "propagate_back_to : la cible {t_tdb_s} suit l'état commun"
            )));
        }
        if target == self.t_common_rel_s {
            return Ok(());
        }
        // Une particule gelée par un contact ne recule pas : son état est celui du contact, faux avant lui. Erreur
        // typée plutôt qu'un état silencieusement incohérent (le plus sûr ; le dégel relèverait de la résolution, P6c1).
        if let Some((i, c)) = self
            .particles
            .iter()
            .enumerate()
            .find_map(|(i, p)| p.contact.filter(|c| c.t_rel_s > target).map(|c| (i, c)))
        {
            return Err(SimError::Invalid(format!(
                "propagate_back_to : la masse-test {i} est gelée en contact à {} s TDB, après la cible {t_tdb_s} s",
                self.config.params.grid_origin_tdb_s + c.t_rel_s
            )));
        }
        self.propagate_span(target, Direction::Backward)
    }

    /// Réinitialise le prédicteur de toutes les masses-tests (b = e = 0, « premier pas ») : la force devient
    /// discontinue (§ 3). L'état est inchangé, ET LE PAS SUGGÉRÉ AUSSI : ce n'est donc PAS le chemin d'un événement
    /// massif, qui exige des particules neuves (EF-20, evenements-corps-massifs.md § 7) : voir
    /// [`Self::rebuild_for_field`].
    pub fn reset_predictors(&mut self) {
        for p in &mut self.particles {
            p.reset_predictor();
        }
        for s in &mut self.spans {
            s.start_state = None;
        }
    }

    /// Ré-ancre la grille : `t_g = new_origin`, qui doit être le temps validé (à 1 ms près). Les sorties denses
    /// des blocs précédents sont abandonnées.
    ///
    /// # Errors
    /// `new_origin_tdb_s` n'est pas le temps validé.
    pub fn reanchor(&mut self, new_origin_tdb_s: f64) -> Result<(), SimError> {
        if !((new_origin_tdb_s - self.validated_time_tdb_s()).abs() <= 1.0e-3) {
            return Err(SimError::Invalid(format!(
                "reanchor : {new_origin_tdb_s} n'est pas le temps validé {}",
                self.validated_time_tdb_s()
            )));
        }
        // Les contacts gardent leur date absolue : leur temps relatif suit l'origine de grille.
        let shift_s = new_origin_tdb_s - self.config.params.grid_origin_tdb_s;
        for c in self.particles.iter_mut().filter_map(|p| p.contact.as_mut()) {
            c.t_rel_s -= shift_s;
        }
        for e in self
            .particles
            .iter_mut()
            .flat_map(|p| p.tidal_entries.iter_mut())
        {
            e.t_rel_s -= shift_s;
        }
        self.config.params.grid_origin_tdb_s = new_origin_tdb_s;
        self.t_common_rel_s = 0.0;
        self.retain_from_tdb_s = None;
        self.spans.clear();
        self.epoch += 1;
        Ok(())
    }

    /// Remplace le champ massif (GM, rayons, primaire, 1PN) : l'anneau est recréé à la bonne taille (vide) et les
    /// tampons redimensionnés. Les masses-tests, `t_g` et les blocs ne changent pas ; l'appelant restaure ou
    /// reconstruit ensuite l'état (`restore`, [`Self::rebuild_for_field`]).
    ///
    /// # Errors
    /// Champ invalide (rien n'est modifié).
    pub fn set_field(&mut self, field: TestMassField) -> Result<(), SimError> {
        self.set_field_inner(field, false)
    }

    fn set_field_inner(
        &mut self,
        field: TestMassField,
        force_scratch: bool,
    ) -> Result<(), SimError> {
        field.validate()?;
        let bodies = field.gm_m3_per_s2.len();
        // Les indices de barycentre de P-B visent les corps massifs : un retrait ou une fusion les décale. Erreur
        // explicite plutôt qu'un barycentre faux ou une lecture hors table (rien n'est modifié).
        if let Some(pb) = &self.config.pb {
            pb.validate(bodies).map_err(|e| {
                SimError::Invalid(format!(
                    "set_field : la règle P-B ne convient plus au champ ({e})"
                ))
            })?;
        }
        if let Some(zonal) = &self.config.zonal {
            zonal.validate_for(bodies).map_err(|e| {
                SimError::Invalid(format!(
                    "set_field : les corps aplatis ne conviennent plus au champ ({e})"
                ))
            })?;
        }
        let resize = force_scratch || bodies != self.ring.bodies();
        self.config.gm_m3_per_s2 = field.gm_m3_per_s2;
        self.config.radius_m = field.radius_m;
        self.config.primary = field.primary;
        self.config.solar_1pn = field.solar_1pn;
        self.ring = match &self.config.pb {
            Some(pb) => PolynomialRing::with_attached(bodies, &pb.member_counts()),
            None => PolynomialRing::new(bodies),
        };
        self.retain_from_tdb_s = None;
        if resize {
            self.scratch = (0..fragment_count(self.config.shards))
                .map(|_| {
                    ShardScratch::with_pb(
                        bodies,
                        self.config.shared_level_max,
                        self.config.pb.as_ref(),
                    )
                })
                .collect();
        }
        self.spans.clear();
        self.pending.clear();
        self.epoch += 1;
        Ok(())
    }

    /// Chemin unique d'un changement du champ massif à `t_e` (evenements-corps-massifs.md § 2, étape 5) : la grille
    /// vient d'être ré-ancrée en `t_e` ([`Self::reanchor`], temps relatif 0), les masses-tests sont recréées à neuf
    /// (`ParticleState::new` : prédicteur, pas suggéré et résidus compensés perdus, EF-20), le champ remplace l'ancien
    /// et `dt_max` est celui de la règle ([`super::dt_max::test_mass_dt_max_s`]). Position et vitesse sont conservées
    /// bit à bit. Mutation sur place des particules : documentée, hors boucle chaude.
    ///
    /// # Errors
    /// Grille non ré-ancrée à l'instant commun, champ ou `dt_max` invalide (rien n'est modifié).
    pub fn rebuild_for_field(
        &mut self,
        field: TestMassField,
        dt_max_s: f64,
    ) -> Result<(), SimError> {
        if self.t_common_rel_s != 0.0 {
            return Err(SimError::Invalid(
                "rebuild_for_field : la grille doit être ré-ancrée à l'instant de l'événement"
                    .into(),
            ));
        }
        if !(dt_max_s.is_finite() && dt_max_s > 0.0) {
            return Err(SimError::Invalid(
                "rebuild_for_field : dt_max invalide".into(),
            ));
        }
        self.set_field(field)?;
        self.config.params.dt_max_test_mass_s = dt_max_s;
        for p in &mut self.particles {
            // Les entrées de Roche déjà survenues restent (rebuild_for_field n'en crée aucune : R-2 b).
            let entries = std::mem::take(&mut p.tidal_entries);
            let ng = p.ng.take();
            *p = ParticleState::with_props(p.x, p.v, p.props);
            p.ng = ng;
            p.tidal_entries = entries;
        }
        Ok(())
    }

    /// État de reprise complet de la masse-test `i` (lecture seule : tests de reprise et de reconstruction).
    ///
    /// # Panics
    /// `i` hors du jeu.
    pub fn particle_state(&self, i: usize) -> &ParticleState {
        &self.particles[i]
    }

    /// Pose les corps aplatis des masses-tests (J2 / J4, D113) : à appeler AVANT `set_field` / `rebuild_for_field` quand un
    /// retrait décale les indices massifs (`ZonalField::after_removal`). Invalide les tables de nœuds.
    ///
    /// # Errors
    /// Un indice hors de l'état massif courant (rien n'est modifié).
    pub fn set_zonal(&mut self, zonal: Option<Arc<ZonalField>>) -> Result<(), SimError> {
        if let Some(z) = &zonal {
            z.validate_for(self.config.gm_m3_per_s2.len())?;
        }
        self.config.zonal = zonal;
        self.epoch += 1;
        Ok(())
    }

    /// Formes aplaties à utiliser pour les contacts (lot 1f, voir [`TestMassConfig::shapes`]) : aucune trajectoire ne change.
    pub fn set_body_shapes(&mut self, shapes: Vec<crate::ellipsoid::BodyShape>) {
        self.config.shapes = shapes;
    }

    /// Formes aplaties en vigueur (voir [`TestMassConfig::shapes`]).
    pub fn body_shapes(&self) -> &[crate::ellipsoid::BodyShape] {
        &self.config.shapes
    }

    /// `set_field` et corps aplatis ensemble : le champ des corps aplatis est validé contre le NOUVEAU champ massif (un
    /// retrait ou un retour arrière change le nombre de corps ; `set_zonal` puis `set_field` séparés se valideraient contre
    /// l'ancien). Rien n'est modifié en cas d'erreur.
    ///
    /// # Errors
    /// Champ invalide ou indice zonal hors du nouveau champ.
    pub fn set_field_with_zonal(
        &mut self,
        field: TestMassField,
        zonal: Option<Arc<ZonalField>>,
    ) -> Result<(), SimError> {
        if let Some(z) = &zonal {
            z.validate_for(field.gm_m3_per_s2.len())?;
        }
        let previous = std::mem::replace(&mut self.config.zonal, zonal);
        if let Err(e) = self.set_field(field) {
            self.config.zonal = previous;
            return Err(e);
        }
        Ok(())
    }

    /// Corps aplatis en vigueur.
    pub fn zonal(&self) -> Option<Arc<ZonalField>> {
        self.config.zonal.clone()
    }

    /// Règle P-B en vigueur (lot 1d d'E1.2).
    pub fn pb(&self) -> Option<&PbConfig> {
        self.config.pb.as_ref()
    }

    /// `set_field`, corps aplatis ET règle P-B ensemble (lot 1d) : les deux sont validés contre le NOUVEAU champ massif (un
    /// retrait décale les indices ; une dissolution retire un système de la règle), sans cumul sur un même corps, et les tampons
    /// des fragments sont recréés pour la nouvelle table des membres. Rien n'est modifié en cas d'erreur.
    ///
    /// # Errors
    /// Champ invalide, indice zonal ou barycentre P-B hors du nouveau champ, J2 d'un même corps compté deux fois.
    pub fn set_field_full(
        &mut self,
        field: TestMassField,
        zonal: Option<Arc<ZonalField>>,
        pb: Option<PbConfig>,
    ) -> Result<(), SimError> {
        check_zonal_pb_overlap(zonal.as_deref(), pb.as_ref())?;
        let previous_zonal = std::mem::replace(&mut self.config.zonal, zonal);
        let previous_pb = std::mem::replace(&mut self.config.pb, pb);
        if let Err(e) = self.set_field_inner(field, true) {
            self.config.zonal = previous_zonal;
            self.config.pb = previous_pb;
            return Err(e);
        }
        Ok(())
    }

    /// Remplace la règle P-B à champ massif inchangé en GARDANT l'anneau global : des systèmes cessent ou recommencent
    /// d'être intégrés (suspension, ADR-0033 § 3) sans coupe du global. Les anneaux annexes repartent vides. Aucun bloc ne
    /// doit être gardé : l'appelant a synchronisé puis ré-ancré les masses-tests.
    ///
    /// # Errors
    /// Bloc encore gardé, règle P-B hors du champ ou cumulée avec le zonal (rien n'est modifié).
    pub fn set_pb_keeping_ring(&mut self, pb: Option<PbConfig>) -> Result<(), SimError> {
        if !self.spans.is_empty() {
            return Err(SimError::Invalid(
                "set_pb_keeping_ring : masses-tests non ré-ancrées".into(),
            ));
        }
        let bodies = self.config.gm_m3_per_s2.len();
        check_zonal_pb_overlap(self.config.zonal.as_deref(), pb.as_ref())?;
        if let Some(pb) = &pb {
            pb.validate(bodies)?;
        }
        self.ring
            .reattach(&pb.as_ref().map_or_else(Vec::new, PbConfig::member_counts));
        self.config.pb = pb;
        self.scratch = (0..fragment_count(self.config.shards))
            .map(|_| {
                ShardScratch::with_pb(
                    bodies,
                    self.config.shared_level_max,
                    self.config.pb.as_ref(),
                )
            })
            .collect();
        self.epoch += 1;
        Ok(())
    }

    /// [`Self::rebuild_for_field`] avec les corps aplatis et la règle P-B (voir [`Self::set_field_full`]).
    ///
    /// # Errors
    /// Celles de [`Self::rebuild_for_field`] et de [`Self::set_field_full`].
    pub fn rebuild_for_field_full(
        &mut self,
        field: TestMassField,
        zonal: Option<Arc<ZonalField>>,
        pb: Option<PbConfig>,
        dt_max_s: f64,
    ) -> Result<(), SimError> {
        if self.t_common_rel_s != 0.0 {
            return Err(SimError::Invalid(
                "rebuild_for_field_full : la grille doit être ré-ancrée à l'instant de l'événement"
                    .into(),
            ));
        }
        if !(dt_max_s.is_finite() && dt_max_s > 0.0) {
            return Err(SimError::Invalid(
                "rebuild_for_field_full : dt_max invalide".into(),
            ));
        }
        self.set_field_full(field, zonal, pb)?;
        self.config.params.dt_max_test_mass_s = dt_max_s;
        for p in &mut self.particles {
            let entries = std::mem::take(&mut p.tidal_entries);
            let ng = p.ng.take();
            *p = ParticleState::with_props(p.x, p.v, p.props);
            p.ng = ng;
            p.tidal_entries = entries;
        }
        Ok(())
    }

    /// Vrai si les tables de GM / rayons / primaire / 1PN sont celles de `field`.
    pub fn has_field(&self, field: &TestMassField) -> bool {
        self.config.field() == *field
    }

    /// Force non gravitationnelle de la masse-test `i`.
    pub fn particle_non_gravity(&self, i: usize) -> Option<NonGravity> {
        self.particles.get(i).and_then(|p| p.ng.as_deref().copied())
    }

    /// Pose la force de la masse-test `i`. Force discontinue : seulement quand aucun bloc n'est gardé (construction, ou
    /// après [`Self::reanchor`]), et le prédicteur repart à neuf.
    ///
    /// # Errors
    /// Bloc encore gardé, indice inconnu ou force invalide (rien n'est modifié).
    pub fn set_particle_non_gravity(
        &mut self,
        i: usize,
        ng: Option<NonGravity>,
    ) -> Result<(), SimError> {
        if !self.spans.is_empty() || ng.is_some_and(|f| !f.is_valid()) {
            return Err(SimError::Invalid(
                "force non gravitationnelle : bloc gardé ou valeur refusée".into(),
            ));
        }
        let p = self
            .particles
            .get_mut(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        p.ng = ng.map(Box::new);
        p.reset_predictor();
        Ok(())
    }

    /// Propriétés de contact (rayon, GM) de la masse-test `i`.
    ///
    /// # Panics
    /// `i` hors du jeu.
    pub fn particle_props(&self, i: usize) -> TestMassProps {
        self.particles[i].props
    }

    /// Particules gelées en contact, dans l'ordre des indices : instant (s TDB), corps massif touché, particule.
    /// Une particule en contact ne fait plus de pas ; la résolution (coupe exacte, fusion) est celle de l'appelant.
    pub fn contacts(&self) -> Vec<TestMassContact> {
        let t_g = self.config.params.grid_origin_tdb_s;
        self.particles
            .iter()
            .enumerate()
            .filter_map(|(particle, p)| {
                p.contact.map(|c| TestMassContact {
                    t_tdb_s: t_g + c.t_rel_s,
                    body: c.body,
                    particle,
                })
            })
            .collect()
    }

    /// État commun (position, vitesse) de la masse-test `i` au temps validé.
    ///
    /// # Panics
    /// `i` hors du jeu.
    pub fn validated_state(&self, i: usize) -> ([f64; 3], [f64; 3]) {
        (self.particles[i].x, self.particles[i].v)
    }

    // ------------------------------------------------------------------------------------------------------
    // Propagation

    /// Propage toutes les particules de l'état commun à `end_rel_s` (sens selon la position de `end_rel_s`).
    pub(super) fn propagate_span(
        &mut self,
        end_rel_s: f64,
        dir: Direction,
    ) -> Result<(), SimError> {
        let t_g = self.config.params.grid_origin_tdb_s;
        let start_rel_s = self.t_common_rel_s;
        let tolerance = 1.0e-3;
        let (ring_start, ring_end) = (
            self.ring.start_tdb_s().map_or(f64::INFINITY, |a| a - t_g),
            self.ring.end_tdb_s().map_or(f64::NEG_INFINITY, |b| b - t_g),
        );
        let covered = match dir {
            Direction::Forward => {
                ring_end >= end_rel_s - tolerance && ring_start <= start_rel_s + tolerance
            }
            Direction::Backward => {
                ring_start <= end_rel_s + tolerance && ring_end >= start_rel_s - tolerance
            }
        };
        // Sans masse-test il n'y a rien à lire dans l'anneau : seuls les blocs avancent.
        if !covered && !self.particles.is_empty() {
            return Err(SimError::Invalid(format!(
                "l'anneau [{ring_start}, {ring_end}] s ne couvre pas la propagation [{start_rel_s}, {end_rel_s}] s                  (temps relatifs à l'origine de grille)"
            )));
        }
        let record = dir == Direction::Forward;
        if record {
            // Les entrées de Roche sont celles de la propagation (et des événements) qui suivent (lot P6e1).
            for p in &mut self.particles {
                p.tidal_entries.clear();
            }
        }
        if let Some(work) = &self.work {
            work.charge(work.units_per_substep())?;
        }
        self.run_armed_checks()?;
        self.epoch += 1;
        let n = self.particles.len();
        let start_state = record.then(|| self.particles.clone());
        let mut records: Vec<Vec<f64>> = vec![Vec::new(); n];
        // En arrière, `start_state` n'est pas gardé pour la sortie : une copie sert au retour en cas d'échec.
        let backup = (!record).then(|| self.particles.clone());
        let pair_caps = self.pair_caps(start_rel_s, end_rel_s);
        let result = {
            let mut ctx = make_context(
                &self.config,
                &self.ring,
                self.prs_factor,
                self.epoch,
                self.work.as_ref(),
            );
            ctx.pair_caps = pair_caps;
            run_shards(
                &ctx,
                self.pool.as_deref(),
                &mut self.scratch,
                &mut self.particles,
                &mut records,
                start_rel_s,
                end_rel_s,
                dir,
                record,
            )
        };
        let stats = match result {
            Ok(stats) => stats,
            Err(e) => {
                // Une propagation en échec laisse les particules à des instants différents (celle qui a échoué, et les
                // fragments déjà finis) : on revient à l'état commun de départ, que `t_common_rel_s` décrit toujours.
                if let Some(saved) = start_state.as_ref().or(backup.as_ref()) {
                    self.particles.clone_from(saved);
                }
                return Err(e);
            }
        };
        self.stats.merge(&stats);
        self.t_common_rel_s = end_rel_s;
        match dir {
            Direction::Forward => {
                self.spans.push_back(Span {
                    start_rel_s,
                    records: Arc::new(records.into_iter().map(Arc::new).collect()),
                    start_state,
                    events: Vec::new(),
                });
                self.drop_oldest_spans();
                self.replay_pending()?;
            }
            // Les blocs gardés décrivent un futur qui n'existe plus.
            Direction::Backward => self.spans.clear(),
        }
        Ok(())
    }
}
