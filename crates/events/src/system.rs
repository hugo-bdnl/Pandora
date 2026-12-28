//! Rapport de système (EF-66, `docs/physics/evenements-astres.md` § 4, « EVA ») : données typées, sans aucun texte
//! destiné à l'utilisateur, et contrat de leur calcul. Le calcul est livré par `content` (il connaît les catégories) et
//! enregistré dans l'`EventRegistry` ; `world` fournit les deux instantanés. Un rapport est une LECTURE : il ne change ni
//! l'état ni les hachages, et n'est pas enregistré dans la partie.

use std::collections::BTreeMap;

use pandora_model::{CategoryId, CategoryRegistry, ObjectId, ObjectStore, RegionId, StateVector};

use crate::change::Change;

/// Titre du rapport d'un événement qui n'en donnait aucun autre (clé i18n ; son texte : lot A2b).
pub const SYSTEM_REPORT_TITLE: &str = "event-report-system";

/// Ce qui a déclenché le rapport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCause {
    Supernova,
    Disruption,
    StarAdded,
    /// Retrait ou fusion d'une étoile.
    StarRemoved,
    /// À la demande : du départ de la partie (ou du dernier chargement) à l'instant affiché.
    OnDemand,
}

/// Reste d'une supernova.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remnant {
    NeutronStar,
    BlackHole,
}

/// Ce qu'un événement fait à un astre et que la comparaison des états ne peut pas deviner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyFate {
    /// Fusion dont il n'est pas le survivant.
    Absorbed,
    /// Étoile détruite sans reste.
    Destroyed,
    /// Devenu amas de débris, par marée ou sur ordre.
    Disrupted,
    /// Second amas, nouvel objet, issu de la rupture de `of`.
    Fragment { of: ObjectId },
    /// Étoile devenue ce reste.
    Remnant(Remnant),
}

/// Déclaration d'un type d'événement (`EventType::system_marks`) : pure, comme `apply`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemMarks {
    /// `Supernova` ou `Disruption` ; `None` : le déclenchement se déduit des étoiles ajoutées ou retirées.
    pub cause: Option<SystemCause>,
    pub fates: Vec<(ObjectId, BodyFate)>,
}

/// Verdict (EVA § 4), dans l'ordre de priorité : le premier qui s'applique l'emporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Absorbed,
    Destroyed,
    Removed,
    Disrupted,
    Released,
    Present,
}

/// Précision d'un verdict (EVA § 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerdictNote {
    /// Lune encore liée à une planète libérée.
    ReleasedWithPlanet,
    /// Lune qui quitte sa planète et reste liée à une étoile : « présente, tourne maintenant autour de l'étoile ».
    NowOrbitsStar,
    /// « Présent, déjà non lié » : non lié à une étoile avant l'événement comme après.
    AlreadyUnbound,
    /// Étoile « présente, sans compagne » : aucune de ses anciennes compagnes n'existe plus ; pas de `v∞`.
    NoCompanionLeft,
}

/// Un astre nommé tel qu'il était : il peut ne plus être au magasin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyRef {
    pub id: ObjectId,
    pub name: String,
    pub horizons_id: Option<String>,
}

/// Éléments osculateurs autour de l'hôte, `μ` = hôte + corps, inclinaison sur l'écliptique J2000.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elements {
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub period_s: f64,
    pub periapsis_m: f64,
    pub mu_m3_per_s2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Motion {
    Bound(Elements),
    /// `v∞ = √(2ε)`, `ε ≥ 0`.
    Unbound {
        v_inf_m_per_s: f64,
    },
    /// Plus aucune étoile : `|v_i(après) − v_G(avant)|`, « vitesse par rapport à l'étoile disparue » (`G` : l'hôte
    /// d'avant). N'est pas un `v∞`. Jamais dans un rapport à la demande.
    VanishedStar {
        speed_m_per_s: f64,
        host: Vec<BodyRef>,
    },
    /// `ε < 0` sans ellipse à deux corps autour du barycentre de l'hôte : « orbite non calculée ».
    NotComputed,
    /// Pas d'hôte : corps central, étoile sans compagne, aucune étoile.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Temperature {
    /// Température d'équilibre sans atmosphère (`creation-astres.md` § 3).
    Equilibrium(f64),
    /// Température effective d'une étoile ou d'un reste.
    Effective(f64),
    /// « Non calculée » : aucune étoile lumineuse.
    NoLuminousStar,
    /// Corps sans albédo de Bond dans les données (tous les corps réels en E2.1).
    NoAlbedo,
    /// Étoile sans émission (trou noir).
    NoEmission,
}

/// Valeurs d'un astre à un instant.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyValues {
    /// Hôte : vide, un corps, les deux d'une paire, ou toutes les étoiles d'un groupe.
    pub host: Vec<BodyRef>,
    /// Distance au centre de l'hôte (barycentre).
    pub distance_m: Option<f64>,
    pub motion: Motion,
    pub temperature: Temperature,
}

/// Une ligne du tableau.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyReport {
    pub body: BodyRef,
    pub region: RegionId,
    /// Catégorie après, ou avant si l'astre a disparu.
    pub category: CategoryId,
    pub verdict: Verdict,
    /// Cumul : « rompu et libéré ».
    pub also_released: bool,
    pub note: Option<VerdictNote>,
    pub remnant: Option<Remnant>,
    /// `None` : l'astre n'existait pas avant.
    pub before: Option<BodyValues>,
    /// `None` : l'astre n'existe plus après.
    pub after: Option<BodyValues>,
}

impl BodyReport {
    /// Faux : montrer les deux noms et ne pas soustraire les éléments (EVA § 4).
    pub fn same_host(&self) -> bool {
        match (&self.before, &self.after) {
            (Some(a), Some(b)) => {
                a.host.len() == b.host.len()
                    && a.host.iter().zip(&b.host).all(|(x, y)| x.id == y.id)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemReport {
    pub cause: SystemCause,
    /// Astres de l'événement (étoile explosée, corps rompus, étoiles ajoutées ou retirées) ; vide à la demande.
    pub subjects: Vec<BodyRef>,
    /// Instant de « avant » : `t_e`, ou le départ pour un rapport à la demande.
    pub from_tdb_s: f64,
    pub to_tdb_s: f64,
    /// Étoiles, planètes, lunes et planètes naines, par région puis identifiant.
    pub bodies: Vec<BodyReport>,
    /// Les autres (astéroïdes, comètes, masses-tests) : comptes par verdict seulement.
    pub counted: BTreeMap<Verdict, u32>,
}

impl SystemReport {
    fn rows(&self, f: impl Fn(&BodyReport) -> bool) -> u32 {
        u32::try_from(self.bodies.iter().filter(|b| f(b)).count()).unwrap_or(u32::MAX)
    }

    fn counted_as(&self, verdict: Verdict) -> u32 {
        self.counted.get(&verdict).copied().unwrap_or(0)
    }

    /// « { n } astres libérés » (TX-38), « rompu et libéré » compris.
    pub fn released_count(&self) -> u32 {
        self.rows(|b| b.verdict == Verdict::Released || b.also_released)
            + self.counted_as(Verdict::Released)
    }

    /// « { m } rompus ou détruits » (TX-38).
    pub fn broken_count(&self) -> u32 {
        self.rows(|b| matches!(b.verdict, Verdict::Disrupted | Verdict::Destroyed))
            + self.counted_as(Verdict::Disrupted)
            + self.counted_as(Verdict::Destroyed)
    }
}

/// Le monde à un instant, tel que le rapport le lit (états dans le repère local de la région de chaque objet).
#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub t_tdb_s: f64,
    pub objects: ObjectStore,
    pub states: BTreeMap<ObjectId, StateVector>,
}

/// Entrée d'un calcul de rapport.
#[derive(Debug, Clone, Copy)]
pub struct SystemComparison<'a> {
    pub cause: SystemCause,
    pub fates: &'a [(ObjectId, BodyFate)],
    pub before: &'a SystemSnapshot,
    pub after: &'a SystemSnapshot,
    pub categories: &'a CategoryRegistry,
}

pub trait SystemReporter: Send + Sync {
    /// Cause du rapport qu'un événement doit produire, `None` : aucun. `objects` : le magasin avant l'événement.
    fn cause(
        &self,
        changes: &[Change],
        marks: &SystemMarks,
        objects: &ObjectStore,
    ) -> Option<SystemCause>;

    /// Fonction pure.
    fn report(&self, comparison: &SystemComparison<'_>) -> SystemReport;
}
