//! Snapshot de la région N-corps et intégrateur reconstructible (lot P5d ; ADR-0021, préalables). Découpé de
//! `nbody.rs` (lot P6c1, étape 0, sans changement de comportement).
//!
//! Sous-module de `nbody` : les champs `pub(super)` sont lus et écrits par `NBodyRegion` (`snapshot`, `restore`,
//! `check_snapshot`), qui est dans le module parent.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::Arc;

use pandora_model::Fidelity;
use pandora_sim::{
    BodyState, ForceModel, Integrator, SimError, StepParams, TestMassConfig, TestMassField,
    TestMassPropagator, TestMassSet, TestMassSnapshot,
};
use pandora_sim::{Ias15, Ias15Config};

use super::{Local, NBodyRegion, ReplayBudget, sim};
use crate::error::WorldError;
use crate::region::{PropagatorSnapshot, RebuildContext, RegionPropagator};

/// Un intégrateur massif qu'on sait recréer depuis sa configuration (ADR-0021, préalables P5d) : le snapshot d'une
/// région N-corps porte cette configuration, `instantiate` en tire un intégrateur neuf puis y restaure l'état. Aucune
/// valeur par défaut : ce qui n'est pas dans le snapshot est une erreur, pas un repli.
pub trait RebuildableIntegrator: Integrator + Sized {
    /// Configuration propre à l'instance (hors état restauré par `Integrator::restore`).
    type Config: Clone + Send + Sync + 'static;
    /// Configuration de cette instance.
    fn rebuild_config(&self) -> Self::Config;
    /// Intégrateur neuf, non initialisé (`restore` l'initialise).
    ///
    /// # Errors
    /// Configuration refusée par l'intégrateur.
    fn rebuild(config: &Self::Config) -> Result<Self, SimError>;
}

impl RebuildableIntegrator for Ias15 {
    type Config = Ias15Config;

    fn rebuild_config(&self) -> Ias15Config {
        self.config()
    }

    fn rebuild(config: &Ias15Config) -> Result<Self, SimError> {
        Ias15::new(*config)
    }
}

/// Snapshot en un point de synchronisation `t_S` : massif = état de reprise au début du pas qui contient `t_S`
/// (ADR-0009 règle 7) ; masses-tests = état commun à `t_S`. Les trois premiers champs sont obligatoires.
///
/// `time_tdb_s` (ajout au contrat) est l'instant de la région à la prise du snapshot : `restore` y revient en
/// rejouant le massif et les blocs depuis `t_S`. `locals` (ajout au contrat) est la correspondance indice local ->
/// corps massif / masse-test à cet instant : `restore` la rétablit (ajouts et retraits de masses-tests compris).
///
/// Lot P5b (ADR-0021, Préalables ; evenements-corps-massifs.md § 8, E3) : le snapshot porte le CHAMP complet, champs
/// obligatoires, jamais de défaut : `field` (GM, rayons, primaire, 1PN des masses-tests), `forces` (noyau et 1PN du
/// massif) et `massive_template`. `dt_max`, `epsilon` et `t_g` sont dans `test_masses`. Un événement massif change
/// le nombre de corps : sans ces champs, annuler un retrait laisserait les masses-tests sur le mauvais champ.
///
/// Lot P5d (ADR-0021, préalables) : il porte aussi de quoi INSTANCIER un propagateur neuf (`integrator`,
/// `shared_level_max`, `retained_spans`), pour restaurer une région dont le propagateur vivant n'est pas du même type.
pub struct NBodySnapshot<I: RebuildableIntegrator> {
    pub massive: I::Snapshot,
    pub test_masses: TestMassSnapshot,
    pub params: StepParams,
    pub time_tdb_s: f64,
    pub(super) locals: Vec<Local>,
    pub(super) field: TestMassField,
    pub(super) forces: ForceModel,
    pub(super) massive_template: Vec<BodyState>,
    pub(super) integrator: I::Config,
    /// Corps aplatis de la région à la prise du snapshot (J2 / J4 courants, lot 1b d'E1.2) : écrits par le codec de fichier
    /// (version 2, lot 1g), jamais recomposés des constantes de `data/` au chargement.
    pub(super) zonal: Option<Arc<pandora_sim::ZonalField>>,
    /// Sous-systèmes à la prise du snapshot (lot 1d, ADR-0029 § 4) ; `None` : région d'un seul bloc.
    pub(super) systems: Option<super::subsystems::SubsystemsSnapshot>,
    pub(super) shared_level_max: u32,
    pub(super) retained_spans: usize,
    /// Entrées de Roche à rendre à l'instant du snapshot (lot P6e2, `nbody_tidal.rs`).
    pub(super) tidal: Vec<super::tidal::PendingEntry>,
    /// Budget de rejeu de `restore`, partagé par toutes les sections du fichier d'où ce snapshot est décodé
    /// (`nbody_replay.rs`) ; `None` : sans borne. Hors codec : `None` pour un snapshot pris dans ce processus (de
    /// confiance : un retour arrière ne doit jamais être refusé), `Some` pour un snapshot décodé d'un fichier
    /// (`decode_ias15`), dont le rejeu doit rester fini quoi que le fichier contienne.
    pub(super) replay_budget: Option<Arc<ReplayBudget>>,
}

impl<I: RebuildableIntegrator> NBodySnapshot<I> {
    /// Champ massif des masses-tests porté par le snapshot.
    pub fn field(&self) -> &TestMassField {
        &self.field
    }

    /// Modèle de forces du massif porté par le snapshot.
    pub fn forces(&self) -> ForceModel {
        self.forces
    }

    /// Gabarit des corps massifs porté par le snapshot.
    pub fn massive_template(&self) -> &[BodyState] {
        &self.massive_template
    }

    /// `dt_max` des masses-tests porté par le snapshot, s.
    pub fn dt_max_s(&self) -> f64 {
        self.test_masses.dt_max_s()
    }
}

impl<I: RebuildableIntegrator + 'static> NBodySnapshot<I> {
    /// Région N-corps neuve, de la forme du snapshot (paramètres de pas, champ, forces, gabarit et configuration de
    /// l'intégrateur portés par le snapshot ; `ctx` : fragments de masses-tests et catégories admises, qui viennent du
    /// monde), puis le `restore` existant. Rien n'est lu d'une région vivante.
    ///
    /// # Errors
    /// Snapshot incohérent (champ invalide, indices locaux, paramètres de pas), échec de création de l'intégrateur ou
    /// du propagateur de masses-tests, échec du rejeu jusqu'à l'instant du snapshot.
    pub fn instantiate_region(&self, ctx: &RebuildContext) -> Result<NBodyRegion<I>, WorldError>
    where
        I::Snapshot: Sync,
    {
        if let (Some(systems), Some(context)) = (&self.systems, &ctx.systems) {
            systems.check_against(context).map_err(sim)?;
        }
        // Fichier (`local_ids` connus) : le champ zonal ne doit différer de celui de la scène que par J2, J4 et leurs écarts.
        if !ctx.local_ids.is_empty() {
            self.check_zonal_against_scene(ctx)?;
        }
        let mut massive = I::rebuild(&self.integrator).map_err(sim)?;
        massive.set_force_threads(ctx.shards.max(1)).map_err(sim)?;
        // Champ zonal : celui du snapshot, porté par le fichier (codec version 2, lot 1g) comme par un snapshot en mémoire.
        let zonal = self.zonal.clone();
        massive.set_zonal(zonal.clone()).map_err(sim)?;
        let mut config = TestMassConfig::new(
            self.field.gm_m3_per_s2.clone(),
            self.field.radius_m.clone(),
            self.field.primary,
            self.field.solar_1pn,
            self.params.clone(),
        );
        config.shards = ctx.shards.max(1);
        config.shared_level_max = self.shared_level_max;
        config.retained_spans = self.retained_spans;
        config.zonal.clone_from(&zonal);
        let propagator = TestMassPropagator::new(TestMassSet::empty(), config).map_err(sim)?;
        let mut region = NBodyRegion {
            massive,
            forces: self.forces,
            time_tdb_s: self.time_tdb_s,
            locals: Vec::new(),
            massive_template: self.massive_template.clone(),
            test_mass_categories: ctx.test_mass_categories.clone(),
            propagator,
            resume: VecDeque::new(),
            massive_contact: None,
            replay_budget: None,
            tidal: Vec::new(),
            flat_planets: Arc::clone(&ctx.flat_planets),
            moon_watch: Vec::new(),
            moon_cut: Vec::new(),
            subs: match (&self.systems, &ctx.systems) {
                (Some(_), Some(context)) => Some(super::subsystems::Subsystems {
                    context: Arc::clone(context),
                    live: Vec::new(),
                    set: pandora_sim::subsystem::SubsystemSet::new(Vec::new(), ctx.shards.max(1))
                        .map_err(sim)?,
                    dissolved: Vec::new(),
                    frozen: Vec::new(),
                    waiting: Default::default(),
                    threads: ctx.shards.max(1),
                }),
                (None, _) => None,
                (Some(_), None) => {
                    return Err(WorldError::Sim(SimError::Invalid(
                        "snapshot : sous-systèmes sans constantes de système dans le contexte"
                            .into(),
                    )));
                }
            },
        };
        RegionPropagator::restore(&mut region, self)?;
        Ok(region)
    }
}

impl<I: RebuildableIntegrator + 'static> NBodySnapshot<I> {
    /// Champ zonal que donnent les constantes du jeu de données pour l'état de ce snapshot (`zonal_field_for_ids` puis
    /// `zonal_with_dissolved`), confronté à celui du fichier (revue du lot 1g, m1) : mêmes corps, mêmes indices, mêmes membres, mêmes
    /// constantes sourcées (`R_ref`, GM de la planète seule, GM replié, pôle). Seuls J2, J4 et leurs écarts COURANTS peuvent différer.
    ///
    /// # Errors
    /// `SaveMismatch { what: "zonal" }` si le champ ne correspond pas à la scène ; erreurs de recomposition.
    fn check_zonal_against_scene(&self, ctx: &RebuildContext) -> Result<(), WorldError> {
        if ctx.local_ids.len() != self.locals.len() {
            // Fichier incohérent sur ses objets : `World::from_game` le refuse en « locals » après l'instanciation. Ici, rien à
            // confronter (les identifiants ne correspondent pas aux indices), et le refus par le budget de rejeu reste premier.
            return Ok(());
        }
        let mut ids = vec![None; self.massive_template.len()];
        if let Some(s) = &self.systems {
            // Barycentres des systèmes vivants : des corps sans objet (hors du champ des corps aplatis).
            for l in &s.live {
                if let Some(slot) = ids.get_mut(l.barycentre) {
                    *slot = Some(super::NO_OBJECT);
                }
            }
        }
        for (local, id) in self.locals.iter().zip(&ctx.local_ids) {
            if let Local::Massive(k) = local {
                // Planète et lunes d'un système dissous : leur champ vient de `zonal_with_dissolved`.
                let dissolved = self
                    .systems
                    .as_ref()
                    .is_some_and(|s| s.dissolved.iter().any(|d| d.members.contains(k)));
                let id = if dissolved { &super::NO_OBJECT } else { id };
                *ids.get_mut(*k).ok_or_else(|| {
                    WorldError::Sim(SimError::Invalid(
                        "snapshot : indice massif hors du gabarit".into(),
                    ))
                })? = Some(*id);
            }
        }
        let ids: Vec<_> = ids.into_iter().flatten().collect();
        if ids.len() != self.massive_template.len() {
            return Err(WorldError::Sim(SimError::Invalid(
                "snapshot : corps massif sans identifiant pour contrôler le champ zonal".into(),
            )));
        }
        let base = crate::zonal::zonal_field_for_ids(&ids, &ctx.oblate)?;
        let expected = match (&self.systems, &ctx.systems) {
            (Some(s), Some(context)) if !s.dissolved.is_empty() => {
                NBodyRegion::<I>::zonal_with_dissolved(base.as_ref(), &s.dissolved, context)?
            }
            _ => base,
        };
        // Un amas n'a plus de terme zonal (EVA § 2.4). Il peut rester dans la liste des membres d'un système dissous après
        // sa rupture (`ΔJ_n` nuls) : les listes se comparent sans les amas.
        let mut debris = std::collections::BTreeSet::new();
        for (local, id) in self.locals.iter().zip(&ctx.local_ids) {
            if let Local::Massive(k) = local
                && ctx.debris.contains(id)
            {
                debris.insert(*k);
            }
        }
        let expected = expected.map(|field| {
            debris.iter().fold((*field).clone(), |f, &k| {
                if f.bodies().iter().any(|b| b.index() == k) {
                    f.without_oblateness(k)
                } else {
                    f
                }
            })
        });
        let empty = pandora_sim::ZonalField::default();
        let (got, want) = (
            self.zonal.as_deref().unwrap_or(&empty),
            expected.as_ref().unwrap_or(&empty),
        );
        let same_scene = got.bodies().len() == want.bodies().len()
            && got.bodies().iter().zip(want.bodies()).all(|(a, b)| {
                a.index() == b.index()
                    && a.members()
                        .iter()
                        .filter(|m| !debris.contains(m))
                        .eq(b.members().iter().filter(|m| !debris.contains(m)))
                    && a.r_ref_m().to_bits() == b.r_ref_m().to_bits()
                    && a.construction_mu_alone_m3_per_s2().to_bits()
                        == b.construction_mu_alone_m3_per_s2().to_bits()
                    && a.folded_gm_m3_per_s2().to_bits() == b.folded_gm_m3_per_s2().to_bits()
                    && a.pole() == b.pole()
            });
        if same_scene {
            Ok(())
        } else {
            Err(WorldError::SaveMismatch { what: "zonal" })
        }
    }
}

impl<I: RebuildableIntegrator + 'static> PropagatorSnapshot for NBodySnapshot<I>
where
    I::Snapshot: Sync,
{
    fn fidelity(&self) -> Option<Fidelity> {
        Some(Fidelity::NBody)
    }

    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        Ok(Box::new(self.instantiate_region(ctx)?))
    }

    /// Octets occupés, tas compris : états de reprise des masses-tests, paramètres de pas, snapshot de
    /// l'intégrateur massif (`Integrator::snapshot_bytes`) et correspondance des indices locaux (mesure d'ADR-0015).
    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.test_masses.bytes()
            + I::snapshot_bytes(&self.massive)
            + self.locals.capacity() * std::mem::size_of::<Local>()
            + (self.field.gm_m3_per_s2.capacity() + self.field.radius_m.capacity())
                * std::mem::size_of::<f64>()
            + self.massive_template.capacity() * std::mem::size_of::<BodyState>()
            + self
                .systems
                .as_ref()
                .map_or(0, super::subsystems::SubsystemsSnapshot::bytes)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn codec(&self) -> Option<(&'static str, u32)> {
        self.as_ias15().map(|s| {
            let version = if s.test_masses.non_gravity().is_empty() {
                super::codec::VERSION
            } else {
                super::codec::VERSION_WITH_NON_GRAVITY
            };
            (super::codec::CODEC, version)
        })
    }

    fn check_writable(&self) -> Result<(), WorldError> {
        if self.locals.contains(&Local::Parked)
            || self.systems.as_ref().is_some_and(|s| !s.frozen.is_empty())
        {
            return Err(super::invalid(
                "région N-corps : un état suspendu ne s'enregistre pas",
            ));
        }
        let n = self.massive_template.len();
        if n > pandora_sim::codec::MAX_MASSIVE_BODIES {
            return Err(super::invalid(format!(
                "région N-corps : {n} corps massifs à écrire, au plus {}",
                pandora_sim::codec::MAX_MASSIVE_BODIES
            )));
        }
        Ok(())
    }

    fn encode(&self, out: &mut Vec<u8>) {
        if let Some(snapshot) = self.as_ias15() {
            snapshot.encode_ias15(out);
            snapshot.encode_non_gravity(out);
        }
    }
}

impl<I: RebuildableIntegrator + 'static> NBodySnapshot<I> {
    /// Ce snapshot s'il porte l'intégrateur IAS15 (le seul que les codecs savent écrire).
    fn as_ias15(&self) -> Option<&NBodySnapshot<Ias15>> {
        (self as &dyn Any).downcast_ref::<NBodySnapshot<Ias15>>()
    }
}
