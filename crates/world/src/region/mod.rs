//! Propagateurs de région par niveau de fidélité (ADR-0013).

pub mod analytic;
pub(crate) mod codec;
pub mod frozen;
pub mod nbody;
pub mod read_view;
pub mod testmass_start;

use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{CategoryId, Fidelity, ModelId, Object, PropertyKey, StateVector, keys};
use pandora_sim::testmass::TestMassProps;
use pandora_sim::tidal::impact_mass_m3_per_s2;
use pandora_sim::{BodyState, Contact, SimError};
use sha2::Digest;

use crate::error::WorldError;

pub(crate) use analytic::group_barycentre as analytic_group_barycentre;
pub use analytic::{AnalyticGroup, AnalyticRegion};
pub use frozen::FrozenRegion;
pub use nbody::{NBodyRegion, NBodySnapshot, RebuildableIntegrator, ReplayBudget};
pub use read_view::{PositionReader, RegionReadView};

/// Un changement d'un corps massif d'une région N-corps (lot P5b, evenements-corps-massifs.md § 2), désigné par son
/// indice local AVANT l'événement. Plusieurs changements d'un même événement forment UNE coupe.
#[derive(Debug, Clone, PartialEq)]
pub enum MassiveEdit {
    /// Nouveau GM, m^3/s^2 (fini, > 0). Position et vitesse inchangées (règle de la vitesse conservée, § 4.1).
    SetGm { local: usize, gm_m3_per_s2: f64 },
    /// Nouveau rayon, m (fini, > 0). La force ne change pas.
    SetRadius { local: usize, radius_m: f64 },
    /// Nouvel état, repère local de la région.
    SetState { local: usize, state: StateVector },
    /// Vitesse augmentée de `velocity_change_m_per_s`, position inchangée ; corps massif du bloc seulement.
    Kick {
        local: usize,
        velocity_change_m_per_s: [f64; 3],
    },
    /// Retrait du corps, sans redistribution ni recentrage.
    Remove { local: usize },
    /// Le corps devient un point massif sans aplatissement ni figure (amas de débris, EVA § 2.4). GM, rayon et état ne
    /// changent que par leurs propres éditions.
    PointMass { local: usize },
    /// Nouveau corps massif (EF-21), ajouté en FIN d'état massif après les retraits : le primaire ne change jamais.
    /// Aucun refus de recouvrement (le contact est détecté à `t_e` par la production suivante, lot P6c1).
    Add { body: BodyState },
}

/// Survenue d'instant rendue par [`RegionPropagator::occurrences_until`] (ADR-0023 point 1), indices LOCAUX.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Occurrence {
    /// Contact candidat ; masse-test–massif : `a` = corps massif, `b` = masse-test ; massif–massif : `a < b`.
    Contact(Contact),
    /// Entrée sous la limite de Roche sans contact prévu (EF-29b), rendue par le lot P6e2.
    TidalEntry {
        t_tdb_s: f64,
        primary: usize,
        secondary: usize,
    },
    /// Rupture de hiérarchie d'un sous-système (lot 1d d'E1.2, ADR-0029 § 4) : le système de rang `system` (rang dans
    /// `SystemsContext::defs`) doit se replier en un bloc à `t_tdb_s`.
    HierarchyBreak {
        t_tdb_s: f64,
        system: usize,
        motif: pandora_sim::subsystem::BreakMotif,
        /// Rang d'ORIGINE de la lune qui cause la rupture dans son système (1.. : l'ordre du jeu de données) ; 0 : aucune
        /// (intrusion). Le monde en fait l'objet nommé par la notification EF-45 (lot 1f).
        member_rank: usize,
        /// Autres lunes libérées au même instant (D137), rangs d'ORIGINE (bit `r`, `1 <= r < 64`), par motif : une notification
        /// chacune, journalisée avec la rupture.
        others_unbound_ranks: u64,
        others_hill_exit_ranks: u64,
    },
    /// Plus aucune masse-test suivie dans le voisinage d'un système réveillé par elle : il se refige.
    Refreeze { t_tdb_s: f64, system: usize },
    /// Un corps massif atteint un système figé (ADR-0033 § 3) : le système doit reprendre son intégration.
    Wake {
        t_tdb_s: f64,
        system: usize,
        keep_awake: bool,
    },
    /// Lune devenue non liée à sa planète SANS sous-système (D137, EF-45) : le critère de § 6 (`Unbound` ou `HillExit`) du couple
    /// planète–lune du global (Lune terrestre, ancien membre d'un système dissous), faux au début du pas et vrai à sa fin. Une
    /// observation : aucune trajectoire ne change. Indices LOCAUX.
    MoonUnbound {
        t_tdb_s: f64,
        planet: usize,
        moon: usize,
        motif: pandora_sim::subsystem::BreakMotif,
    },
}

impl Occurrence {
    /// Instant de la survenue, s TDB.
    pub fn t_tdb_s(&self) -> f64 {
        match self {
            Self::Contact(c) => c.t_tdb_s,
            Self::TidalEntry { t_tdb_s, .. }
            | Self::Wake { t_tdb_s, .. }
            | Self::Refreeze { t_tdb_s, .. }
            | Self::HierarchyBreak { t_tdb_s, .. }
            | Self::MoonUnbound { t_tdb_s, .. } => *t_tdb_s,
        }
    }
}

/// Résultat de [`RegionPropagator::scan_occurrences`] : les survenues et l'instant jusqu'où elles sont COMPLÈTES.
#[derive(Debug, Clone, PartialEq)]
pub struct OccurrenceScan {
    /// Toute survenue d'instant dans `[instant de la région, examined_until_tdb_s]` est dans `occurrences` ; au-delà,
    /// rien n'est garanti. Le monde n'engage jamais une région plus loin sans survenue (revue P6e2, B1).
    pub examined_until_tdb_s: f64,
    /// Survenues d'instant `<= examined_until_tdb_s`, triées `(instant, indices)`.
    pub occurrences: Vec<Occurrence>,
}

/// Résultat de [`RegionPropagator::resolve_contact`] (règle 5 d'ADR-0009, ADR-0023 point 2).
#[derive(Debug, Clone, PartialEq)]
pub struct ContactResolution {
    /// Instant atteint par la région (<= `t_c` demandé) : contact confirmé, ou `t_c` si le contact a disparu.
    pub t_tdb_s: f64,
    /// Contacts confirmés à cet instant, indices locaux (triés) ; vide si le contact a disparu.
    pub contacts: Vec<Contact>,
    /// Nombre de coupes exécutées (une = confirmé du premier coup).
    pub iterations: u32,
}

/// Ce que l'application d'un événement massif apprend à l'appelant (le monde met à jour magasin, `locals`, index).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MassiveApplied {
    /// `(indice local, état exact à t_e avant le changement)` pour chaque `SetState` dans l'ordre des changements, puis pour chaque `Kick`.
    pub previous_states: Vec<(usize, StateVector)>,
    /// Indices locaux retirés, croissants.
    pub removed_locals: Vec<usize>,
    /// Le primaire de la région a été retiré : la région n'en a plus (1PN coupé).
    pub primary_removed: bool,
    /// Corps massifs après l'événement (S'), dans l'ordre de l'état massif : sert au marquage « hors domaine » (D27).
    pub bodies_after: Vec<pandora_sim::BodyState>,
    /// Indice du primaire dans `bodies_after`.
    pub primary_after: Option<usize>,
    /// Indices (dans `bodies_after`) des corps modifiés par l'événement et non retirés, croissants. Les corps
    /// ajoutés n'y sont PAS (le monde les connaît par `added_locals`, C8 de plan-p6.md).
    pub changed_after: Vec<usize>,
    /// Indices locaux des corps ajoutés (`MassiveEdit::Add`), dans l'ordre des changements.
    pub added_locals: Vec<usize>,
    /// Corps « virtuels » des membres de sous-systèmes édités (lot 1e) : état absolu, GM, rayon. Hors de `bodies_after` (ils ne
    /// sont pas dans l'état massif : les entrées de Roche et les examens armés, qui indexent l'état massif, ne les voient pas :
    /// lot 1f) ; le monde les concatène derrière `bodies_after` pour les seuls avertissements « hors domaine » (D27).
    pub members_after: Vec<pandora_sim::BodyState>,
    /// Indices dans `members_after` des membres édités, croissants.
    pub changed_members_after: Vec<usize>,
    /// `(système, rang COURANT)` des membres édités (hors retrait) : les masses-tests sont examinées face à eux à `t_e` (R-2 b, lot 1f,
    /// passe 5, `tidal_after_massive`).
    pub changed_member_ranks: Vec<(usize, usize)>,
    /// Systèmes repliés à `t_e` par l'événement (retrait de la planète ou de la dernière lune, EF-20, lot 1f), par rang croissant :
    /// le monde en journalise la dissolution à `t_e` (`dissolve-subsystem`, source d'EF-45).
    pub dissolved: Vec<SystemDissolution>,
    /// Lunes du global devenues non liées à leur planète PAR l'événement (faux avant, vrai après ; D137, EF-45), indices LOCAUX
    /// d'AVANT l'événement : le monde les journalise à `t_e` (notification), comme les dissolutions.
    pub moons_unbound: Vec<MoonUnbound>,
}

/// Une lune du global devenue non liée à sa planète à l'instant d'un événement (voir [`MassiveApplied::moons_unbound`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoonUnbound {
    pub planet_local: usize,
    pub moon_local: usize,
    pub motif: pandora_sim::subsystem::BreakMotif,
}

/// Dissolution causée par un événement utilisateur (retrait de la planète ou de la dernière lune d'un système, EF-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemDissolution {
    /// Rang du système dans `SystemsContext::defs`.
    pub system: usize,
    pub motif: pandora_sim::subsystem::BreakMotif,
    /// Indice local (AVANT l'événement) de la lune retirée en dernier, pour `LastMoonRemoved`.
    pub member_local: Option<usize>,
}

/// Les copies du champ massif d'une région N-corps (evenements-corps-massifs.md § 6.2) : état de l'intégrateur,
/// table du propagateur de masses-tests et gabarit, chacune en `(GM, rayon)` par corps massif dans l'ordre de l'état.
/// Une seule source (`S'`), trois copies faites à la même étape : elles doivent être égales bit à bit.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldReport {
    pub state: Vec<(f64, f64)>,
    pub table: Vec<(f64, f64)>,
    pub template: Vec<(f64, f64)>,
    /// Primaire de la table du propagateur, et son 1PN.
    pub primary: Option<usize>,
    pub table_1pn: bool,
    /// 1PN du modèle de forces du massif.
    pub forces_1pn: bool,
}

/// Un système de lunes vu par [`RegionPropagator::moon_offsets`].
#[derive(Debug, Clone, PartialEq)]
pub struct SystemOffsets {
    /// Rang dans `SystemsContext::defs`.
    pub system: usize,
    /// État du barycentre dans le global, m et m/s, repère local de la région.
    pub barycentre: StateVector,
    /// Positions (m) et vitesses (m/s) des membres par rapport au barycentre, la planète en tête.
    pub rho_m: Vec<[f64; 3]>,
    pub drho_m_per_s: Vec<[f64; 3]>,
}

/// Ce que le monde fournit pour recréer un propagateur depuis un snapshot ([`PropagatorSnapshot::instantiate`]) : ce
/// qui ne dépend pas de l'état sauvegardé mais de l'hôte (`WorldConfig::threads`, registre de catégories).
#[derive(Debug, Clone, PartialEq)]
pub struct RebuildContext {
    /// Fragments de masses-tests (le résultat n'en dépend pas, D5).
    pub shards: usize,
    /// Catégories à rôle de masse-test, admises par `AddObject`.
    pub test_mass_categories: Vec<CategoryId>,
    /// Corps aplatis du jeu de données (J2 / J4, lot 1b) : la scène à laquelle le champ zonal d'un FICHIER est confronté au chargement
    /// (revue du lot 1g, m1). Vide : aucun contrôle (snapshot en mémoire, tests).
    pub oblate: Arc<Vec<pandora_data::OblateBody>>,
    /// Amas de débris (`J_n = 0`) : le contrôle zonal d'un fichier n'attend aucun terme d'eux. Vide avec `local_ids` vide.
    pub debris: std::collections::BTreeSet<pandora_model::ObjectId>,
    /// Identifiant de chaque indice local du snapshot à instancier (même ordre que `NBodySnapshot::locals`) ; vide : aucun contrôle.
    pub local_ids: Vec<pandora_model::ObjectId>,
    /// Constantes des sous-systèmes (lot 1d d'E1.2, ADR-0029) : requises pour instancier un snapshot qui en porte. `None` :
    /// région d'un seul bloc.
    pub systems: Option<Arc<crate::solar_systems::SystemsContext>>,
    /// Planètes aplaties sans système (lot 1h) : leur ellipsoïde de collision, tenu par la région sans exiger de sous-système.
    pub flat_planets: Arc<Vec<crate::solar_systems::FlatPlanet>>,
}

pub trait RegionPropagator: Send {
    fn fidelity(&self) -> Fidelity;
    /// Pour `Provenance::Derived` des états.
    fn model(&self) -> ModelId;
    fn time_tdb_s(&self) -> f64;
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError>;
    /// Fils que le noyau massif emploie réellement (1 : séquentiel, ou région sans noyau parallèle) : diagnostic et tests.
    fn massive_force_threads(&self) -> usize {
        1
    }
    /// Repère local de la région.
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>;
    /// Positions (repère local) des objets locaux `0..n_locals` à `t_tdb_s`, dans l'ordre des indices locaux : la lecture
    /// par lot de `World::publish_reporting` (D93), qui évite de refaire par objet ce qui ne dépend que de l'instant.
    /// Chaque `Some` est BIT À BIT `state(local, t).position_m` ; `None` : objet illisible (ou lot refusé), que
    /// l'appelant relit seul par `state` pour obtenir l'erreur exacte. Par défaut : une lecture `state` par objet.
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        (0..n_locals)
            .map(|local| self.state(local, t_tdb_s).ok().map(|s| s.position_m))
            .collect()
    }
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError>;
    /// Indice dans l'état massif (celui de [`MassiveApplied::bodies_after`]) du corps d'indice local `local`. `None` :
    /// pas un corps massif de l'état (masse-test, membre d'un sous-système) ou région sans état massif.
    fn massive_index(&self, local: usize) -> Option<usize> {
        let _ = local;
        None
    }
    /// Majorant du nombre de corps massifs de la région, état courant comme état après toute dissolution de sous-système :
    /// corps massifs et membres de sous-systèmes (audit 2026-12-08 (1), M1). Sert au plafond `MAX_MASSIVE_BODIES` posé
    /// avant tout snapshot. Par défaut : 0 (régions sans corps massif dynamique).
    fn massive_body_bound(&self) -> usize {
        0
    }
    /// L'astre massif d'indice local `local` peut-il se scinder en deux sans dépasser un plafond de corps massifs ?
    fn fits_a_fragment(&self, local: usize) -> bool {
        let _ = local;
        true
    }
    /// Synchronisation dure à `t_e` (le monde y est déjà) et changements de corps massifs, en une seule coupe
    /// (evenements-corps-massifs.md § 2). Par défaut : refus (régions analytique et figée).
    ///
    /// # Errors
    /// Demande invalide (avant toute coupe : la région est inchangée) ; échec numérique (après la coupe : l'appelant
    /// restaure un snapshot).
    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        let _ = (t_e_tdb_s, edits);
        Err(invalid(
            "région sans corps massif dynamique : changement d'un corps massif refusé",
        ))
    }
    /// États de tous les objets locaux à `t_e`, EXACTS : le monde est déjà à `t_e` (changement de niveau, ADR-0013).
    /// N-corps : synchronisation dure à `t_e` (coupe, pas la sortie dense) puis lecture ; analytique et figé : `state`.
    /// Par défaut : refus (un propagateur de test qui ne sait pas lire à l'instant exact).
    ///
    /// # Errors
    /// Instant antérieur à celui de la région, échec numérique ; la région N-corps est alors à reprendre par `restore`.
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        let _ = t_e_tdb_s;
        Err(invalid("lecture exacte à t_e non prise en charge"))
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot>;
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError>;
    /// Vérifie, sans rien modifier, que `restore(s)` serait accepté (type du snapshot, cohérence avec la région).
    /// `World::rewind_to` l'appelle sur toutes les régions avant de restaurer la première : un refus ne change rien.
    /// Par défaut, accepte (le propagateur détecte alors son refus dans `restore`).
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let _ = s;
        Ok(())
    }
    /// Valide jusqu'à couvrir `t_tdb_s` SANS changer l'instant de la région et rend les survenues d'instant dans
    /// `[instant de la région, t]`, triées `(instant, indices)` (ADR-0023 point 1). Si un contact massif–massif
    /// précède `t`, la validation s'arrête à lui et seules les survenues jusqu'à lui sont rendues. Défaut : aucune
    /// (régions analytique et figée : pas de détection).
    ///
    /// # Errors
    /// Instant non fini ou antérieur à celui de la région, échec numérique.
    fn occurrences_until(&mut self, t_tdb_s: f64) -> Result<Vec<Occurrence>, WorldError> {
        let _ = t_tdb_s;
        Ok(Vec::new())
    }
    /// Comme [`Self::occurrences_until`], avec l'instant jusqu'où les survenues ont réellement été examinées : une
    /// région peut s'arrêter avant `t_tdb_s` (première survenue trouvée, contact massif–massif). Le monde ne lit les
    /// survenues que par ici et n'engage aucune région au-delà de cet instant (revue P6e2, B1). Défaut : celles
    /// d'`occurrences_until`, examinées jusqu'à `t_tdb_s` (régions sans détection ; un propagateur qui s'arrête plus
    /// tôt DOIT redéfinir cette méthode).
    ///
    /// # Errors
    /// Celles d'`occurrences_until`.
    fn scan_occurrences(&mut self, t_tdb_s: f64) -> Result<OccurrenceScan, WorldError> {
        Ok(OccurrenceScan {
            examined_until_tdb_s: t_tdb_s,
            occurrences: self.occurrences_until(t_tdb_s)?,
        })
    }
    /// Règle 5 (ADR-0023 point 2) : coupe exacte à `t_c`, confirmation des paires en contact, reprise à un contact
    /// antérieur ; la région est ensuite à l'instant rendu. Défaut : refus.
    ///
    /// # Errors
    /// `t_c` antérieur à l'instant de la région ou à ce que la fenêtre retenue permet de reprendre ; échec numérique
    /// (la région est alors à reprendre par `restore`).
    fn resolve_contact(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError> {
        let _ = t_c_tdb_s;
        Err(invalid(
            "région sans détection de contact : résolution refusée",
        ))
    }
    /// Vrai si `snapshot` n'a pas la STRUCTURE de cette région (sous-systèmes présents d'un côté seulement, lot 1d d'E1.2) :
    /// la restauration en place est alors impossible, le monde remplace le propagateur par une instance neuve du snapshot.
    /// Défaut : faux.
    fn needs_instance_for(&self, snapshot: &dyn PropagatorSnapshot) -> bool {
        let _ = snapshot;
        false
    }
    /// Replie en un bloc le sous-système de rang `system` à `t_tdb_s` (coupe dure, ADR-0029 § 4). Défaut : refusé.
    ///
    /// # Errors
    /// Région sans sous-système, instant non reprenable, échec numérique.
    fn dissolve_subsystem(&mut self, t_tdb_s: f64, system: usize) -> Result<(), WorldError> {
        let _ = (t_tdb_s, system);
        Err(invalid("région sans sous-système : dissolution refusée"))
    }
    /// Propriétés de contact (rayon, masse d'impact) d'une masse-test, copie du magasin (C4 de plan-p6.md) : aucune
    /// trajectoire ne change. Défaut : sans effet.
    ///
    /// # Errors
    /// Indice local qui n'est pas une masse-test, propriétés invalides.
    fn set_contact_props(&mut self, local: usize, props: TestMassProps) -> Result<(), WorldError> {
        let _ = (local, props);
        Ok(())
    }
    /// Facteur `L/L☉` de la force non gravitationnelle de l'objet d'indice `local`.
    fn non_gravity_scale(&self, local: usize) -> Option<f64> {
        let _ = local;
        None
    }
    /// Nouveau facteur `L/L☉` (visiteurs réels, § 3.1), à l'instant de la région ; sans effet hors du niveau N-corps et
    /// sans visiteur.
    ///
    /// # Errors
    /// Échec de la synchronisation des masses-tests.
    fn set_non_gravity_scale(&mut self, scale: f64) -> Result<(), WorldError> {
        let _ = scale;
        Ok(())
    }
    /// Durée (s) du balayage en avance que la région tient en mémoire d'un seul tour : `retained_spans` blocs de
    /// masses-tests (lot P6c2, MJ2). Le monde ne demande jamais `occurrences_until` plus loin que cette durée après son
    /// instant : sans survenue dans la fenêtre il engage les régions à la fin de la fenêtre puis reboucle, ce qui borne
    /// les blocs épinglés quelle que soit la longueur de l'avance. `None` : pas de balayage en avance (régions
    /// analytique et figée), aucune borne à imposer.
    fn sweep_window_s(&self) -> Option<f64> {
        None
    }
    /// Nombre de blocs de sortie dense de masses-tests actuellement retenus (diagnostic en lecture seule, mesure de la
    /// mémoire de la longue avance). `0` hors région N-corps.
    fn retained_blocks(&self) -> usize {
        0
    }
    /// Nombre de sous-systèmes planétocentriques vivants (lot 1d d'E1.2, diagnostic en lecture seule) : `0` hors région N-corps
    /// à sous-systèmes, et après la dissolution de chacun d'eux.
    fn live_subsystems(&self) -> usize {
        0
    }
    /// Le système de rang `system` (rang dans `SystemsContext::defs`) est un sous-système vivant de cette région (lot 1d d'E1.2,
    /// revue m1) : `process_dissolve` ne dissout que dans les régions qui le portent. `false` par défaut.
    fn has_live_subsystem(&self, _system: usize) -> bool {
        false
    }
    /// Couples (planète, lune) en indices LOCAUX que la région observe pour la notification « lune non liée » (D137, EF-45), hors
    /// sous-système : le monde les règle avant chaque balayage et chaque événement massif (les indices locaux changent avec les
    /// retraits). Observation seule : aucune trajectoire n'en dépend. Défaut : sans effet.
    fn set_moon_watch(&mut self, pairs: &[(usize, usize)]) {
        let _ = pairs;
    }
    fn hash_into(&self, h: &mut sha2::Sha256);
    /// Vue de lecture immuable de la région à son état présent (ADR-0028) : lisible sans le verrou du monde, depuis un
    /// autre fil, et qui rend les bits que la région rend maintenant. `None` par défaut : une région sans vue (propagateur
    /// de test) garde le chemin de lecture sous verrou.
    fn read_view(&self) -> Option<Arc<dyn RegionReadView>> {
        None
    }
    // ------------------------------------------------------------------------------- suspension (ADR-0033 § 3)

    /// Retire du calcul les masses-tests d'indices locaux `locals`, qui restent réservés. Défaut : sans effet.
    ///
    /// # Errors
    /// Indice qui n'est pas une masse-test suivie.
    fn park(&mut self, locals: &[usize]) -> Result<(), WorldError> {
        let _ = locals;
        Ok(())
    }
    /// Remet au calcul, aux états donnés `(indice local, état, propriétés)`, des masses-tests retirées par
    /// [`Self::park`] ; les autres sont ignorées.
    ///
    /// # Errors
    /// État refusé, échec numérique.
    fn unpark(&mut self, bodies: &[(usize, StateVector, TestMassProps)]) -> Result<(), WorldError> {
        let _ = bodies;
        Ok(())
    }
    /// Une masse-test est en contact à l'instant même de la région, pas encore traité.
    fn has_contact_now(&self) -> bool {
        false
    }
    /// Rangs des systèmes de lunes intégrés.
    fn integrated_systems(&self) -> Vec<usize> {
        Vec::new()
    }
    /// Fige les systèmes `ranks` par rapport à leur barycentre, sauf ceux dont la hiérarchie est rompue ou qu'un corps
    /// massif traverse. Le global n'est pas coupé.
    ///
    /// # Errors
    /// Échec numérique.
    fn freeze_systems(&mut self, ranks: &[usize]) -> Result<(), WorldError> {
        let _ = ranks;
        Ok(())
    }
    /// Reprend l'intégration des systèmes figés de `ranks` (tous si `None`), dans la configuration gardée.
    ///
    /// # Errors
    /// Échec numérique.
    fn thaw_systems(&mut self, ranks: Option<&[usize]>) -> Result<(), WorldError> {
        let _ = ranks;
        Ok(())
    }
    /// Chaque système de lunes, figé ou intégré : barycentre (celui du global) et membres par rapport à lui.
    fn moon_offsets(&self) -> Vec<SystemOffsets> {
        Vec::new()
    }
    /// Copies du champ massif, pour le contrôle de cohérence (T15) ; `None` hors région N-corps.
    fn field_report(&self) -> Option<FieldReport> {
        None
    }
    /// Forces propres des planètes aplaties et de leurs systèmes pour le bac à sable du tir visé (lot 1f), dans la numérotation
    /// de `locals` (le corps `k` du bac à sable est `locals[k]`) ; `None` : aucune.
    ///
    /// # Errors
    /// Constante de système invalide.
    fn aim_model(
        &self,
        _locals: &[usize],
    ) -> Result<Option<pandora_sim::aim::AimModel>, WorldError> {
        Ok(None)
    }
    /// Plus ancien instant dont `state` sait rendre l'état (début des sorties denses retenues). Après une
    /// synchronisation dure l'anneau est vidé : c'est `t_e` (ADR-0022, « Effets » ; l'hôte y ramène l'horloge). `None` :
    /// pas de limite connue (régions analytique et figée, lisibles partout).
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        None
    }
    /// Indice local du primaire pour un propagateur qui en a un en propre (région analytique) ; `None` sinon.
    /// Sert à `World::from_parts` pour vérifier la cohérence avec `Region::primary`.
    fn primary_local(&self) -> Option<usize> {
        None
    }
}

pub trait PropagatorSnapshot: Send + Sync {
    fn bytes(&self) -> usize;
    /// Nom et version du codec binaire de ce snapshot (ADR-0027 point 3, A-43) ; `None` : non sérialisable (snapshot de
    /// test), `World::to_game` le refuse.
    fn codec(&self) -> Option<(&'static str, u32)> {
        None
    }
    /// Ajoute l'encodage du snapshot à `out` ; sans effet quand [`Self::codec`] rend `None`.
    fn encode(&self, out: &mut Vec<u8>) {
        let _ = out;
    }
    /// Le snapshot est écrivable dans une partie : un état de plus de `MAX_MASSIVE_BODIES` corps massifs serait refusé au
    /// chargement (`ias15_codec`), il l'est donc déjà à l'écriture (défense en profondeur, audit 2026-12-08 (1)). Par défaut :
    /// toujours.
    ///
    /// # Errors
    /// État non écrivable.
    fn check_writable(&self) -> Result<(), WorldError> {
        Ok(())
    }
    fn as_any(&self) -> &dyn std::any::Any;
    /// Niveau du propagateur qui a produit ce snapshot ; `None` : inconnu (snapshot de test), le monde restaure alors
    /// sur le propagateur vivant comme avant le lot P5d.
    fn fidelity(&self) -> Option<Fidelity> {
        None
    }
    /// Propagateur NEUF de la forme de ce snapshot, déjà restauré à l'instant du snapshot (ADR-0021, préalables P5d) :
    /// paramètres portés par le snapshot, jamais pris par défaut ; `ctx` ne donne que ce qui vient de l'hôte.
    ///
    /// # Errors
    /// Snapshot incohérent ou non instanciable (par défaut : refus).
    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        let _ = ctx;
        Err(invalid("snapshot : instanciation non prise en charge"))
    }
}

/// Propriétés de contact d'une masse-test, copie du magasin (C4 de plan-p6.md) : le rayon, et la masse d'impact de la
/// règle A5 (`gm` si > 0, sinon `G x mass`, sinon inconnue = 0, `pandora_sim::tidal::impact_mass_m3_per_s2`). Elles ne
/// changent aucune trajectoire : seule la détection les lit.
pub(crate) fn contact_props_of(object: &Object) -> TestMassProps {
    let quantity = |key: &str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    TestMassProps {
        radius_m: quantity(keys::RADIUS),
        gm_m3_per_s2: impact_mass_m3_per_s2(quantity(keys::GM), quantity(keys::MASS))
            .unwrap_or(0.0),
    }
}

/// Erreur d'entrée invalide d'un propagateur (message technique, clé i18n `sim-invalid`).
pub(crate) fn invalid(what: impl Into<String>) -> WorldError {
    WorldError::Sim(SimError::Invalid(what.into()))
}

/// Un état dont une composante n'est pas finie est refusé à la frontière du propagateur.
pub(crate) fn check_finite_state(s: &StateVector) -> Result<(), WorldError> {
    let finite = s
        .position_m
        .iter()
        .chain(s.velocity_m_per_s.iter())
        .all(|c| c.is_finite());
    if finite {
        Ok(())
    } else {
        Err(invalid("état non fini"))
    }
}

/// Avancer : l'instant cible est fini et n'est pas antérieur à l'instant courant (le retour en arrière passe par
/// `restore`, jamais par `advance_to`).
pub(crate) fn check_advance(current_tdb_s: f64, target_tdb_s: f64) -> Result<(), WorldError> {
    if target_tdb_s.is_finite() && target_tdb_s >= current_tdb_s {
        Ok(())
    } else {
        Err(WorldError::OutOfRange(target_tdb_s))
    }
}

/// Accumulation d'octets dans un hachage : toujours little-endian, ordre fixe (D7).
pub(crate) fn hash_f64(h: &mut sha2::Sha256, v: f64) {
    h.update(v.to_bits().to_le_bytes());
}

pub(crate) fn hash_u64(h: &mut sha2::Sha256, v: u64) {
    h.update(v.to_le_bytes());
}

pub(crate) fn hash_state(h: &mut sha2::Sha256, s: &StateVector) {
    for v in s.position_m.iter().chain(s.velocity_m_per_s.iter()) {
        hash_f64(h, *v);
    }
}

#[cfg(test)]
mod tests {
    use pandora_model::{ObjectId, Provenance, Quantity, RegionId, SourceId, Unit};

    use super::*;

    #[test]
    fn advance_target_must_be_finite_and_not_in_the_past() {
        assert!(check_advance(1.0, 1.0).is_ok());
        assert!(check_advance(1.0, 2.0).is_ok());
        assert!(matches!(
            check_advance(1.0, 0.5),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::NAN),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::INFINITY),
            Err(WorldError::OutOfRange(_))
        ));
    }

    fn object_with(properties: &[(&str, f64, Unit)]) -> Object {
        let provenance = Provenance::Real {
            source: SourceId(1),
        };
        Object {
            id: ObjectId(1),
            category: CategoryId::new("speck"),
            name: "test".to_owned(),
            horizons_id: None,
            region: RegionId(0),
            provenance: provenance.clone(),
            state_provenance: provenance.clone(),
            properties: properties
                .iter()
                .map(|(key, value, unit)| {
                    (
                        PropertyKey::new(key),
                        Quantity {
                            value_si: *value,
                            unit: *unit,
                            provenance: provenance.clone(),
                        },
                    )
                })
                .collect(),
        }
    }

    /// A5 (impacts.md § Masse d'impact) : `gm` s'il est > 0, sinon `G x mass`, sinon inconnue (0) ; rayon copié.
    #[test]
    fn contact_props_follow_the_impact_mass_rule() {
        use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
        let both = object_with(&[
            (keys::RADIUS, 1.0e3, Unit::M),
            (keys::GM, 446_300.0, Unit::M3PerS2),
            (keys::MASS, 1.0e12, Unit::Kg),
        ]);
        assert_eq!(
            contact_props_of(&both),
            TestMassProps {
                radius_m: 1.0e3,
                gm_m3_per_s2: 446_300.0
            }
        );
        let mass_only = object_with(&[(keys::MASS, 1.0e12, Unit::Kg)]);
        assert_eq!(contact_props_of(&mass_only).gm_m3_per_s2, G * 1.0e12);
        assert_eq!(contact_props_of(&mass_only).radius_m, 0.0);
        assert_eq!(
            contact_props_of(&object_with(&[])),
            TestMassProps::default()
        );
    }

    #[test]
    fn non_finite_states_are_refused() {
        let ok = StateVector {
            position_m: [1.0; 3],
            velocity_m_per_s: [0.0; 3],
        };
        assert!(check_finite_state(&ok).is_ok());
        let bad = StateVector {
            velocity_m_per_s: [0.0, f64::NAN, 0.0],
            ..ok
        };
        assert!(check_finite_state(&bad).is_err());
    }
}
