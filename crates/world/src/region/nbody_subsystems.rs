//! Sous-systèmes planétocentriques de la région N-corps (lot 1d d'E1.2 ; ADR-0029 § 1 à 3, lunes-et-aplatissement.md).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). L'intégration globale porte le barycentre de chaque système
//! (corps SANS objet, GM `mu_S`) ; chaque système vit dans un [`SubsystemIntegrator`] forcé EN SENS UNIQUE par la sortie dense du
//! global (l'anneau du propagateur de masses-tests). Ordre de production, par tranche (ADR-0029 § 2) :
//!
//! 1. le global produit des pas naturels (`produce_step`) ;
//! 2. les sous-systèmes avancent par pas naturels dont la fin tient dans le temps du global ([`NBodyRegion::advance_subsystems`]),
//!    leurs nouveaux polynômes rejoignent les anneaux annexes des masses-tests ([`NBodyRegion::sync_member_rings`]) ;
//! 3. les masses-tests valident un bloc quand l'anneau global ET ceux des sous-systèmes le couvrent (`produce_until`) ;
//! 4. les survenues (contacts, entrées de Roche, ruptures de hiérarchie) sont relevées par `occurrences`.
//!
//! Les pas d'un sous-système ne sont JAMAIS coupés par le temps du global ni par l'horloge : un arrêt ne fait que différer le
//! pas suivant, qui sera le même. Seule une coupe dure (événement massif, impact, dissolution) coupe un sous-système, à `t_e`
//! ([`NBodyRegion::cut_subsystems_to`]) : le sous-système est repris de l'état d'avant le pas qui contient `t_e`
//! (`restore_resume_at`), puis coupé. Les coupes sont donc des fonctions de l'état et du journal, jamais du nombre de
//! masses-tests (EF-03).
//!
//! **Lecture du global par les sous-systèmes : origine de grille constante (point 7 de `docs/SUIVIS.md`).** Le `TideField` lit
//! l'anneau global avec `ring_origin_tdb_s = 0` ([`TIDE_RING_ORIGIN_TDB_S`]), jamais l'origine de la grille des masses-tests : celle-ci
//! change à chaque événement (`reanchor`), et `h = (t - (t0 - origin)) / dt` arrondirait autrement ; avec 0, le résultat d'un
//! pas du sous-système ne dépend que des polynômes lus et de l'instant.
//!
//! **Anneaux (point 7).** `drop_ring_before` des sous-systèmes est branché sur le plus ancien consommateur : [`NBodyRegion::prune_subsystems`]
//! garde, derrière le début du bloc retenu des masses-tests, le pas de reprise qui le contient (snapshots) ; l'anneau global garde de
//! quoi relire ce pas.
//!
//! Mutation sur place : les sous-systèmes avancent en place dans leur `SubsystemSet` (hors de la boucle chaude du global, qui
//! reste séquentielle) ; tout ce qui sort (états, snapshots) est une copie.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_model::StateVector;
use pandora_sim::subsystem::{
    BlockSystem, BreakMotif, HILL_FRACTION, HierarchyWatch, SubsystemInit, SubsystemIntegrator,
    SubsystemSet, SubsystemSnapshot, TideField,
};
use pandora_sim::testmass::{MemberOrbit, PbConfig, PbSystem};
use pandora_sim::{BodyState, Integrator, SimError, ZonalField};

use super::{Local, NBodyRegion, sim};
use crate::error::WorldError;
use crate::region::invalid;
use crate::solar_systems::{SystemDef, SystemsContext};

/// Origine de grille des lectures du global par les sous-systèmes (voir le module).
pub(crate) const TIDE_RING_ORIGIN_TDB_S: f64 = 0.0;

/// Tolérance de contiguïté des anneaux (comme `PolynomialRing::push`), s.
const RING_TOLERANCE_S: f64 = 1.0e-3;

/// Marge d'une entrée de sous-système « neuve » pour l'anneau annexe : la fin d'une entrée doit dépasser la fin déjà copiée de
/// plus que l'arrondi (bien au-dessous du plus petit pas d'une coupe : 1 ms).
const NEW_ENTRY_MARGIN_S: f64 = 1.0e-6;

/// Identifiant de survenue d'une rupture de hiérarchie (`Occurrence::HierarchyBreak`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreakRecord {
    pub t_tdb_s: f64,
    /// Rang du système dans `SystemsContext::defs`.
    pub system: usize,
    pub motif: BreakMotif,
    /// Rang d'origine de la lune en cause (0 : aucune, intrusion).
    pub member_rank: usize,
    /// Autres lunes libérées au même instant, rangs d'origine (bit `r`) par motif (D137).
    pub others_unbound_ranks: u64,
    pub others_hill_exit_ranks: u64,
}

/// Masque des rangs d'origine (bit `r`, `r < 64`) d'un masque d'indices COURANTS de membres (bit `m`) : `ranks[m]` est le rang
/// d'origine du membre courant `m`.
fn original_ranks(ranks: &[usize], current: u64) -> u64 {
    ranks
        .iter()
        .enumerate()
        .filter(|(m, r)| *m < 64 && **r < 64 && current >> m & 1 == 1)
        .fold(0, |mask, (_, r)| mask | 1 << r)
}

/// Un système encore en sous-système.
#[derive(Debug, Clone)]
pub(super) struct Live {
    /// Rang dans `SystemsContext::defs`.
    pub system: usize,
    /// Indice du barycentre dans l'état massif.
    pub barycentre: usize,
    /// Fin du dernier polynôme du sous-système copié dans l'anneau annexe des masses-tests, s TDB.
    pub pushed_end_s: f64,
    /// Orbites osculatrices des lunes à l'événement le plus récent (D118 : recalculées après chaque événement, constantes
    /// entre deux) : plafond de pas intérieur et limiteur de rencontre des masses-tests.
    pub orbits: Vec<MemberOrbit>,
    /// Rang d'ORIGINE de chaque membre dans le système (0 : la planète ; 1.. : les lunes dans l'ordre du jeu de données), de
    /// même longueur que les membres ; strictement croissant. Identité tant qu'aucune lune n'a été retirée (lot 1f, EF-20 :
    /// le système reste vivant sans la lune retirée). Toute constante par membre (figure propre) s'indexe par ce rang,
    /// jamais par la position (comme `Dissolved::ranks`).
    pub ranks: Vec<usize>,
}

/// Un système dissous (repli en un bloc) : indices massifs de ses membres, la planète d'abord (celle de l'ancien barycentre).
///
/// Un membre retiré (`remove-body`) sort de `members` mais les autres gardent leur constante : `ranks[m]` est le rang
/// d'ORIGINE du membre `members[m]` dans le système (0 : la planète ; 1.. : les lunes dans l'ordre du jeu de données). Toute
/// constante par membre (la figure propre, `SystemModel::figure_k_m2`) s'indexe par ce rang, jamais par la position dans
/// `members` (revue du lot 1d, M2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dissolved {
    pub system: usize,
    pub members: Vec<usize>,
    /// Rang d'origine de chaque membre, de même longueur que `members` ; strictement croissant, `ranks[0] == 0`.
    pub ranks: Vec<usize>,
}

/// L'ensemble des sous-systèmes d'une région : constantes, systèmes vivants (ordre croissant du rang : celui du hachage D7),
/// intégrateurs et systèmes dissous (ordre de dissolution).
pub(super) struct Subsystems {
    pub(super) context: Arc<SystemsContext>,
    pub(super) live: Vec<Live>,
    pub(super) set: SubsystemSet,
    pub(super) dissolved: Vec<Dissolved>,
    /// Systèmes figés pendant une avance longue (ADR-0033 § 3), par rang croissant. Jamais dans un fichier.
    pub(super) frozen: Vec<super::suspend::Frozen>,
    /// Systèmes intégrés seulement parce qu'une masse-test est dans leur voisinage, à refiger quand elle l'a quitté :
    /// rang, et fin du premier bloc de masses-tests qui les trouve dégagés.
    pub(super) waiting: BTreeMap<usize, Option<f64>>,
    /// Fils du pool des sous-systèmes (le résultat n'en dépend pas).
    pub(super) threads: usize,
}

/// Soleil (primaire) du champ des masses-tests, s'il y en a un avec son 1PN.
fn primary_1pn(config: &pandora_sim::TestMassConfig) -> Option<usize> {
    config.solar_1pn.then_some(config.primary).flatten()
}

/// Surveillance de la hiérarchie d'un système : `f_H` et le Soleil (primaire) du champ.
fn watch_of(primary: Option<usize>) -> HierarchyWatch {
    HierarchyWatch {
        hill_fraction: HILL_FRACTION,
        sun: primary,
    }
}

impl Subsystems {
    /// Construit un sous-système vivant depuis ses conditions initiales (`init`) et l'active : anneau et reprise gardés,
    /// surveillance de la hiérarchie.
    pub(super) fn integrator(
        init: &SubsystemInit,
        primary: Option<usize>,
    ) -> Result<SubsystemIntegrator, SimError> {
        let mut sub = SubsystemIntegrator::new(init, true)?;
        sub.set_keep_resume(true);
        sub.set_hierarchy_watch(Some(watch_of(primary)));
        Ok(sub)
    }

    /// La règle P-B pour les systèmes vivants, avec les orbites gardées de leur dernier événement. `None` sans système vivant.
    pub(super) fn pb_config_of(&self) -> Option<PbConfig> {
        if self.live.is_empty() {
            return None;
        }
        let systems: Vec<PbSystem> = self
            .live
            .iter()
            .zip(self.set.systems())
            .map(|(live, sys)| {
                self.def(live.system)
                    .pb_from_orbits(live.barycentre, sys.gm(), live.orbits.clone())
            })
            .collect();
        Some(PbConfig {
            systems,
            inner_cap_scale: None,
            quadrupole_far: false,
        })
    }

    /// Recalcule les orbites des lunes depuis l'état courant des sous-systèmes (après un événement, D118). Le rayon de chaque
    /// membre est conservé (`orbits[m].radius_m` est son rayon COURANT : un événement EF-16 l'a pu changer, lot 1e) : seuls les
    /// éléments osculatoires sont recalculés.
    pub(super) fn refresh_orbits(&mut self) {
        let Self {
            live, set, context, ..
        } = self;
        for (l, sys) in live.iter_mut().zip(set.systems()) {
            let (rho, drho) = sys.current_state();
            let mut orbits = context.defs[l.system].member_orbits(sys.gm(), &rho, &drho);
            for (new, old) in orbits.iter_mut().zip(&l.orbits) {
                new.radius_m = old.radius_m;
            }
            l.orbits = orbits;
        }
    }

    /// Le Soleil (primaire) surveillé par la hiérarchie : à remettre à jour quand le primaire change (retrait, restauration).
    pub(super) fn set_primary(&mut self, primary: Option<usize>) {
        for sys in self.set.systems_mut() {
            sys.set_hierarchy_watch(Some(watch_of(primary)));
        }
    }

    /// Définition du système `rank`.
    pub(super) fn def(&self, rank: usize) -> &SystemDef {
        &self.context.defs[rank]
    }

    /// Remet à chaque système vivant le modèle qui correspond à son GM de planète courant (A2 de la revue du lot 1e) : après une
    /// restauration, l'état porte le GM d'avant ou d'après un événement sur la planète, le modèle doit le suivre.
    ///
    /// # Errors
    /// Rangs d'origine incohérents avec le modèle du système.
    pub(super) fn sync_models(&mut self) -> Result<(), SimError> {
        let Self {
            context, live, set, ..
        } = self;
        for (l, sys) in live.iter().zip(set.systems_mut()) {
            let def = &context.defs[l.system];
            let gm = sys.gm()[0];
            let alone = def.mu_planet_alone_for(gm);
            let figures_match = sys.model().figure_k_m2.len() == l.ranks.len()
                && l.ranks.iter().enumerate().all(|(m, r)| {
                    let k = if *r == 0 {
                        0.0
                    } else {
                        def.figure_k_m2[*r - 1]
                    };
                    sys.model().figure_k_m2[m].to_bits() == k.to_bits()
                });
            if alone.to_bits() != sys.model().mu_planet_alone_m3_per_s2.to_bits() || !figures_match
            {
                sys.set_model(def.model_for_ranks(gm, &l.ranks)?);
            }
        }
        Ok(())
    }

    /// Position du système `rank` parmi les vivants.
    pub(super) fn slot_of(&self, rank: usize) -> Option<usize> {
        self.live.iter().position(|l| l.system == rank)
    }

    /// Les systèmes dissous sous la forme que l'intégrateur global applique (figure propre et 1PN de la planète) : le modèle de
    /// chacun est réduit aux membres restants, chaque lune gardant la constante de son rang d'origine. Le modèle suit le GM
    /// COURANT de la planète (`bodies[members[0]]`, GM effectif) comme [`SystemDef::model_for`] : `mu_P = mu_P' - GM replié`
    /// (lunes-et-aplatissement.md § 6.1, suivi du lot 1e : un GM de planète édité après la dissolution). `bodies` est l'état
    /// massif DONT les indices sont ceux de `Dissolved::members`.
    pub(super) fn block_systems(&self, bodies: &[BodyState]) -> Result<Vec<BlockSystem>, SimError> {
        self.dissolved
            .iter()
            .map(|d| {
                let def = self.context.defs.get(d.system).ok_or_else(|| {
                    SimError::Invalid(format!("système dissous de rang {} inconnu", d.system))
                })?;
                let planet = bodies.get(d.members[0]).ok_or_else(|| {
                    SimError::Invalid(format!(
                        "système dissous {} : planète hors de l'état massif",
                        d.system
                    ))
                })?;
                Ok(BlockSystem {
                    model: Arc::new(def.model_for(planet.gm_m3_per_s2).restricted_to(&d.ranks)?),
                    members: d.members.clone(),
                })
            })
            .collect()
    }
}

/// Le membre de rang d'origine `rank` (0 : la planète) du système `system` devient un amas, seul : le système est-il
/// dissous (EVA § 2.4) ? Oui pour la planète, pour une lune à figure propre, et pour toute lune d'un système dont les
/// `ΔJ_n` ne sont pas nuls. Règle unique de la rupture et de la reformation au changement de niveau.
pub(crate) fn cluster_dissolves(context: &SystemsContext, system: usize, rank: usize) -> bool {
    let Some(def) = context.defs.get(system) else {
        return false;
    };
    let Some(moon) = rank.checked_sub(1) else {
        return true;
    };
    // Constantes de `defs`, pas `context.oblate` : ce dernier peut avoir été filtré de ses amas, et survivre à un retour
    // arrière avant leur rupture.
    def.figure_k_m2.get(moon).is_some_and(|k| *k != 0.0)
        || def.delta_j2 != 0.0
        || def.delta_j4 != 0.0
}

impl<I: Integrator> NBodyRegion<I> {
    /// Champ du global pour les sous-systèmes : l'anneau du propagateur, ses GM, le Soleil pour le 1PN.
    fn with_tide<T>(&mut self, run: impl FnOnce(&mut Subsystems, &TideField) -> T) -> Option<T> {
        let Self {
            propagator, subs, ..
        } = self;
        let subs = subs.as_mut()?;
        let config = propagator.config();
        let tide = TideField {
            ring: propagator.ring(),
            ring_origin_tdb_s: TIDE_RING_ORIGIN_TDB_S,
            global_gm_m3_per_s2: &config.gm_m3_per_s2,
            barycentre: 0,
            primary_1pn: primary_1pn(config),
        };
        Some(run(subs, &tide))
    }

    /// Construit les sous-systèmes de la région depuis `build` (états à l'ancre `t_grid_tdb_s`) et règle `config` (règle P-B
    /// des masses-tests, orbites osculatrices des lunes). `barycentres` : `(rang du système, indice massif du barycentre)`.
    pub(super) fn build_subsystems(
        build: &crate::solar_systems::SystemsBuild,
        barycentres: &[(usize, usize)],
        bodies: &[BodyState],
        primary: Option<usize>,
        t_grid_tdb_s: f64,
        shards: usize,
        config: &mut pandora_sim::TestMassConfig,
    ) -> Result<Subsystems, WorldError> {
        let mut integrators = Vec::new();
        let mut live = Vec::new();
        for sb in &build.systems {
            let Some(&(_, barycentre)) = barycentres.iter().find(|(r, _)| *r == sb.system) else {
                return Err(invalid(format!(
                    "région N-corps : barycentre du système {} absent de l'état massif",
                    sb.system
                )));
            };
            let def = &build.context.defs[sb.system];
            let gm = bodies[barycentre].gm_m3_per_s2;
            let _ = gm;
            let spec = def.spec(barycentre, &sb.rho, t_grid_tdb_s)?;
            let init = SubsystemInit {
                model: def.model(),
                barycentre,
                gm_m3_per_s2: std::iter::once(spec.mu_planet_effective_m3_per_s2)
                    .chain(spec.member_gm_m3_per_s2.iter().copied())
                    .collect(),
                rho_m: spec.rho_m.clone(),
                drho_m_per_s: spec.drho_m_per_s.clone(),
                t0_tdb_s: t_grid_tdb_s,
                eps: spec.eps,
            };
            let orbits = def.member_orbits(&init.gm_m3_per_s2, &init.rho_m, &init.drho_m_per_s);
            let ranks = (0..init.gm_m3_per_s2.len()).collect();
            integrators.push(Self::subsystem_integrator(&init, primary)?);
            live.push(Live {
                system: sb.system,
                barycentre,
                pushed_end_s: t_grid_tdb_s,
                orbits,
                ranks,
            });
        }
        let set = SubsystemSet::new(integrators, shards.max(1)).map_err(sim)?;
        let gms: Vec<f64> = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        let residuals: Vec<f64> = build
            .systems
            .iter()
            .map(|sb| build.context.defs[sb.system].residual_gm_m3_per_s2)
            .collect();
        set.check_global_gm_with_residual(&gms, &residuals)
            .map_err(sim)?;
        let subs = Subsystems {
            context: Arc::clone(&build.context),
            live,
            set,
            dissolved: Vec::new(),
            frozen: Vec::new(),
            waiting: BTreeMap::new(),
            threads: shards.max(1),
        };
        config.pb = subs.pb_config_of();
        Ok(subs)
    }

    fn subsystem_integrator(
        init: &SubsystemInit,
        primary: Option<usize>,
    ) -> Result<SubsystemIntegrator, WorldError> {
        Subsystems::integrator(init, primary).map_err(sim)
    }

    /// Systèmes dissous, sous la forme que l'intégrateur global applique (vide sans sous-système).
    pub(super) fn block_systems(
        &self,
        bodies: &[BodyState],
    ) -> Result<Vec<BlockSystem>, WorldError> {
        self.subs
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |s| s.block_systems(bodies))
            .map_err(sim)
    }

    /// Rapport de cohérence du champ pour une région à sous-systèmes, DANS L'ORDRE DES INDICES LOCAUX des corps massifs : un
    /// membre vivant se lit dans son sous-système (état), dans la règle P-B (table) et dans les constantes du système (gabarit).
    /// Les barycentres, sans objet, n'y figurent pas.
    pub(super) fn subsystem_field_report(&self) -> Option<crate::region::FieldReport> {
        let subs = self.subs.as_ref()?;
        let cfg = self.propagator.config();
        let state_bodies = self.massive.state().bodies;
        let (mut state, mut table, mut template) = (Vec::new(), Vec::new(), Vec::new());
        for local in &self.locals {
            match *local {
                Local::Massive(i) => {
                    state.push((state_bodies[i].gm_m3_per_s2, state_bodies[i].radius_m));
                    table.push((cfg.gm_m3_per_s2[i], cfg.radius_m[i]));
                    template.push((
                        self.massive_template[i].gm_m3_per_s2,
                        self.massive_template[i].radius_m,
                    ));
                }
                Local::Member { system, member } => {
                    // GM et rayon COURANTS du membre (lot 1e : un événement EF-16 les change) : le GM dans l'état du système, le
                    // rayon dans `Live::orbits` (porté par le snapshot et le codec). La table P-B du propagateur est une copie
                    // indépendante (`PbSystem`), celle que le contrôle compare ; le gabarit du membre est l'état du système.
                    let slot = subs.slot_of(system)?;
                    let radius = subs.live[slot].orbits.get(member)?.radius_m;
                    let gm = *subs.set.systems()[slot].gm().get(member)?;
                    state.push((gm, radius));
                    let pb = cfg.pb.as_ref()?.systems.get(slot)?;
                    let pb_radius = pb.member_orbits.get(member)?.radius_m;
                    table.push((*pb.member_gm_m3_per_s2.get(member)?, pb_radius));
                    template.push((gm, radius));
                }
                Local::TestMass(_) | Local::Parked => {}
            }
        }
        Some(crate::region::FieldReport {
            state,
            table,
            template,
            primary: cfg.primary,
            table_1pn: cfg.solar_1pn,
            forces_1pn: self.forces.solar_1pn,
        })
    }

    /// Systèmes vivants que les retraits de `edits` (EF-20) font cesser d'être des systèmes, par rang croissant : la planète est
    /// retirée (`PlanetRemoved`), ou il ne reste aucune lune (`LastMoonRemoved`). Ils sont repliés en un bloc à `t_e` AVANT le
    /// retrait (`RegionPropagator::apply_massive`), puis la dissolution est journalisée à `t_e` avec ce motif (lot 1f, ADR-0029
    /// § 4). Un retrait qui laisse au moins une lune ne figure pas ici : le système reste vivant, reconstruit sans la lune
    /// (`nbody_member_edit.rs`). `member_local` : indice local de la lune retirée en dernier (`LastMoonRemoved`).
    pub(super) fn removal_dissolutions(
        &self,
        edits: &[crate::region::MassiveEdit],
    ) -> Vec<crate::region::SystemDissolution> {
        use crate::region::{MassiveEdit, SystemDissolution};
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        // `(système, membre, indice local)` des retraits de membres de systèmes vivants.
        let mut removed: Vec<(usize, usize, usize)> = edits
            .iter()
            .filter_map(|edit| match edit {
                MassiveEdit::Remove { local } => match self.locals.get(*local) {
                    Some(Local::Member { system, member }) => Some((*system, *member, *local)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        removed.sort_unstable();
        removed.dedup();
        let mut out: Vec<SystemDissolution> = Vec::new();
        for &(system, _, local) in &removed {
            if out.iter().any(|d| d.system == system) {
                continue;
            }
            let Some(slot) = subs.slot_of(system) else {
                continue;
            };
            let members = subs.set.systems()[slot].members();
            let of_system: Vec<&(usize, usize, usize)> =
                removed.iter().filter(|r| r.0 == system).collect();
            let planet = of_system.iter().any(|r| r.1 == 0);
            let moons_removed = of_system.iter().filter(|r| r.1 > 0).count();
            if planet {
                out.push(SystemDissolution {
                    system,
                    motif: pandora_sim::subsystem::BreakMotif::PlanetRemoved,
                    member_local: None,
                });
            } else if members - 1 <= moons_removed {
                // La dernière lune retirée (par l'ordre des indices locaux) donne son nom à la dissolution.
                let last = of_system.iter().map(|r| r.2).max().unwrap_or(local);
                out.push(SystemDissolution {
                    system,
                    motif: pandora_sim::subsystem::BreakMotif::LastMoonRemoved,
                    member_local: Some(last),
                });
            }
        }
        out
    }

    /// Membre `(rang du système, rang du membre)` d'un corps de contact VIRTUEL (indice >= nombre de corps massifs : le membre
    /// `body - n` de la liste plate des membres des systèmes de la règle P-B, voir `sim::testmass::contact`).
    pub(super) fn virtual_member(&self, body: usize) -> Option<(usize, usize)> {
        let subs = self.subs.as_ref()?;
        let mut k = body.checked_sub(self.propagator.config().gm_m3_per_s2.len())?;
        for (live, sys) in subs.live.iter().zip(subs.set.systems()) {
            let count = sys.members();
            if k < count {
                return Some((live.system, k));
            }
            k -= count;
        }
        None
    }

    /// Indice local du corps touché par une masse-test : un corps massif, ou un membre d'un système (planète, lune).
    pub(super) fn local_of_contact_body(&self, body: usize) -> Result<usize, WorldError> {
        match self.virtual_member(body) {
            Some((system, member)) => self
                .locals
                .iter()
                .position(|l| *l == Local::Member { system, member })
                .ok_or_else(|| invalid("région N-corps : membre touché sans indice local")),
            None => self.local_of_massive(body),
        }
    }

    /// Position (à l'instant de l'état `state`) et rayon du corps touché, corps massif ou membre.
    pub(super) fn contact_body_geometry(
        &self,
        state: &pandora_sim::State,
        body: usize,
    ) -> Result<([f64; 3], f64), WorldError> {
        match self.virtual_member(body) {
            Some((system, member)) => {
                let position = self.member_state(system, member, state.t_tdb_s)?.position_m;
                let radius = self
                    .subs
                    .as_ref()
                    .and_then(|s| s.slot_of(system).map(|slot| &s.live[slot]))
                    .and_then(|live| live.orbits.get(member))
                    .map(|o| o.radius_m)
                    .ok_or_else(|| invalid("région N-corps : membre touché sans système"))?;
                Ok((position, radius))
            }
            None => {
                let b = &state.bodies[body];
                Ok((b.position_m, b.radius_m))
            }
        }
    }

    /// Après le retrait des indices massifs `removed` : les barycentres des sous-systèmes vivants et les membres des systèmes
    /// dissous suivent le décalage. Une lune retirée d'un système dissous sort de ses membres ET de ses rangs : les lunes
    /// restantes gardent la constante de figure de leur rang d'origine (`Dissolved::ranks`). Le système cesse d'en être un
    /// quand il n'a plus de lune, ou quand sa planète est retirée.
    pub(super) fn rebase_subsystems(
        &mut self,
        removed: &std::collections::BTreeSet<usize>,
    ) -> Result<(), WorldError> {
        let Some(subs) = self.subs.as_mut() else {
            return Ok(());
        };
        // Un système dissous dont la planète est retirée perd sa force propre (figure, 1PN) : il n'est plus un système ; une lune
        // retirée sort de la liste, et le système n'en est plus un sous le deuxième membre.
        for d in &mut subs.dissolved {
            if removed.contains(&d.members[0]) {
                d.members.clear();
                d.ranks.clear();
            } else {
                let kept: Vec<bool> = d.members.iter().map(|m| !removed.contains(m)).collect();
                let mut keep = kept.iter();
                d.members.retain(|_| *keep.next().unwrap_or(&false));
                let mut keep = kept.iter();
                d.ranks.retain(|_| *keep.next().unwrap_or(&false));
            }
        }
        subs.dissolved.retain(|d| d.members.len() >= 2);
        let shift = |i: usize| i - removed.range(..i).count();
        for (live, sys) in subs.live.iter_mut().zip(subs.set.systems_mut()) {
            live.barycentre = shift(live.barycentre);
            sys.set_barycentre(live.barycentre);
        }
        for d in &mut subs.dissolved {
            for m in &mut d.members {
                *m = shift(*m);
            }
        }
        Ok(())
    }

    /// Le corps massif `index` devient un amas : une planète dissoute n'a plus de force propre (figure, 1PN), une lune
    /// sort de son système dissous.
    pub(super) fn forget_dissolved(&mut self, index: usize) {
        let Some(subs) = self.subs.as_mut() else {
            return;
        };
        for d in &mut subs.dissolved {
            if d.members.first() == Some(&index) {
                d.members.clear();
                d.ranks.clear();
            } else if let Some(k) = d.members.iter().position(|m| *m == index) {
                d.members.remove(k);
                d.ranks.remove(k);
            }
        }
        subs.dissolved.retain(|d| d.members.len() >= 2);
    }

    /// Systèmes vivants qu'une rupture dissout (EVA § 2.4) : [`cluster_dissolves`], ou une lune qui donne deux amas
    /// (`splits` : l'événement ajoute un corps).
    pub(super) fn disruption_dissolutions(
        &self,
        edits: &[crate::region::MassiveEdit],
    ) -> Vec<crate::region::SystemDissolution> {
        use crate::region::{MassiveEdit, SystemDissolution};
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        let splits = edits.iter().any(|e| matches!(e, MassiveEdit::Add { .. }));
        let mut out: Vec<SystemDissolution> = Vec::new();
        for edit in edits {
            let MassiveEdit::PointMass { local } = edit else {
                continue;
            };
            let Some(Local::Member { system, member }) = self.locals.get(*local) else {
                continue;
            };
            let Some(slot) = subs.slot_of(*system) else {
                continue;
            };
            let rank = subs.live[slot].ranks.get(*member).copied().unwrap_or(0);
            let dissolves = splits || cluster_dissolves(&subs.context, *system, rank);
            if dissolves && out.iter().all(|d| d.system != *system) {
                out.push(SystemDissolution {
                    system: *system,
                    motif: pandora_sim::subsystem::BreakMotif::Disrupted,
                    member_local: (*member > 0).then_some(*local),
                });
            }
        }
        out.sort_by_key(|d| d.system);
        out
    }

    /// Contact en attente (massif ou interne) : chaque sous-système sans contact interne avance par pas naturels jusqu'à son
    /// instant `t_c`, tant que le pas tient dans l'anneau du global (fin du pas du contact massif). Un contact interne constaté plus tôt
    /// devient le contact en attente et ramène `t_c` : les autres sous-systèmes sont alors couverts jusque-là (point fixe, `t_c`
    /// ne fait que décroître). Sans contact en attente, rien n'est fait.
    ///
    /// Les pas pris sont ceux que le sous-système ferait de toute façon : la résolution reprend le sous-système du début du pas
    /// qui contient son instant de coupe (`rewind_subsystems_to`), donc l'état à `t_c` ne dépend pas de ce que cette couverture
    /// a déjà avancé. Un pas qui ne tient pas dans l'anneau reste à la coupe (`cover_subsystems_at_contact`), sans balayage. Il ne
    /// contient en général aucun contact : il n'est pas borné par le limiteur, donc n'approche aucune paire dépistée. Deux cas y
    /// échappent (`docs/physics/modele-dynamique.md`, « Couverture naturelle avant la coupe », limite résiduelle) : un pas non
    /// dépisté à son début (`r . w >= 0` ou `b_lin >= 2 R_cap`, physiquement improbable), et un pas borné au plancher de 1 ms avec un
    /// contact à moins de 1 ms de la fin de l'anneau. Le contact est alors daté à l'instant de la coupe s'il y a recouvrement (retard
    /// inférieur à la durée du pas), manqué sinon.
    pub(super) fn cover_subsystems_naturally(&mut self) -> Result<(), WorldError> {
        while let Some(t_c) = self.pending_contact_time() {
            self.advance_subsystems_with(|set, tide, max_steps| {
                set.advance_covering_limited(tide, t_c, max_steps)
            })?;
            self.sync_member_rings()?;
            // Les entrées de Roche des pas pris ici : la reprise de la résolution vide celles du sous-système (`restore_resume_at`)
            // et `push_tidal` jette celles d'avant l'instant de coupe ; relevées maintenant, elles survivent (sans doublon : le
            // sous-système les rend une seule fois, `push_tidal` ignore une entrée déjà présente).
            self.harvest_member_tidal(self.time_tdb_s);
            if !self.pending_contact_time().is_some_and(|t| t < t_c) {
                break;
            }
        }
        Ok(())
    }

    /// La production du global s'est arrêtée à un contact massif (son pas ne finit pas à `need`) et un sous-système ne couvre
    /// pas `need` : il est coupé pour que les masses-tests puissent lire ses membres.
    ///
    /// La coupe est à l'instant du contact `t_c` (au moins `need`, au plus l'instant du global), jamais à `need` seul : `need`
    /// dépend de la cible de l'image et des masses-tests, donc de la cadence des `advance_to`, alors que la résolution du
    /// contact recoupe de toute façon les sous-systèmes à `t_c` (`hard_sync`). Une coupe intermédiaire à `to < t_c` resterait
    /// dans l'histoire (`rewind_subsystems_to` ne reprend rien d'un sous-système qui n'a pas dépassé `t_e`) : l'état des lunes
    /// à `t_c` dépendrait de la cadence (ENF-08, EF-03, D7). À `t_c`, l'histoire produite est celle de la résolution ; un
    /// événement d'utilisateur à `t_u < t_c` reprend le sous-système du début du pas coupé (`rewind_subsystems_to`, le
    /// sous-système est au-delà de `t_u`), comme tout pas qui enjambe l'événement.
    pub(super) fn cover_subsystems_at_contact(
        &mut self,
        need_tdb_s: f64,
    ) -> Result<(), WorldError> {
        // Avant toute coupe : chaque sous-système avance par pas NATURELS jusqu'au contact en attente, pour que ses propres contacts
        // d'avant ce contact soient vus sur le polynôme d'un pas naturel (m-A). Un pas coupé n'est jamais balayé : le contact
        // dépendrait de la cadence (D7) ; et le limiteur de rencontre ferait traverser la planète par pas d'une milliseconde.
        self.cover_subsystems_naturally()?;
        if let Some(t_pending) = self.pending_contact_time()
            && !self.subsystems_cover(need_tdb_s)
        {
            let (t_c, t_g) = (t_pending, self.massive.time_tdb_s());
            // Règle par sous-système, selon son instant `t_s` : avant le contact (`t_s < t_c`), la coupe est à `t_c` même si
            // `need > t_c` (le balayage s'arrête au contact, `sync_to_massive_contact`, les masses-tests ne lisent pas les
            // lunes au-delà de `t_c`). Une coupe à `need` ferait un pas `[t_s, need]` ; rejeté, `step_to` le remplace par un pas
            // intermédiaire `[t_s, t_s + x]` qui dépend de `need` donc de la cadence, et qui, s'il finit avant `t_c`, reste dans
            // l'histoire que la résolution restaure. Après le contact (`t_s >= t_c`), le pas qui le contient est un pas naturel
            // antérieur, que la résolution reprend : couper à `need` est sans risque.
            // Entrées de Roche des pas coupés : celles d'après `t_c` ne sont pas gardées. Le pas coupé à `need` (`t_s >= t_c`) dépend
            // de la cible de l'`advance_to` : ses entrées d'après `t_c` ne seraient jamais rendues, mais elles entreraient dans le
            // snapshot et la sauvegarde, et l'état dépendrait de la cadence (D7). La résolution les redétecte.
            self.cut_subsystems_by(
                |t_s| {
                    if t_s < t_c {
                        t_c.min(t_g)
                    } else {
                        need_tdb_s.min(t_g)
                    }
                },
                t_c,
            )?;
        }
        Ok(())
    }

    /// Vrai si la région a des sous-systèmes (vivants ou dissous).
    pub(super) fn has_subsystems(&self) -> bool {
        self.subs.is_some()
    }

    /// Les intégrateurs des sous-systèmes vivants, par rang croissant (lecture seule : diagnostic et bancs de mesure, par exemple
    /// le coût du clonage d'un instantané par pas, `crates/world/tests/e12_1d_throughput.rs`).
    pub fn subsystem_integrators(&self) -> &[pandora_sim::subsystem::SubsystemIntegrator] {
        self.subs.as_ref().map_or(&[], |s| s.set.systems())
    }

    /// Étape 2 : les sous-systèmes avancent par pas naturels dont la fin tient dans le temps du global, puis leurs nouveaux
    /// polynômes rejoignent les anneaux annexes des masses-tests.
    pub(super) fn advance_subsystems(&mut self) -> Result<(), WorldError> {
        let t_g = self.massive.time_tdb_s();
        self.advance_subsystems_with(|set, tide, max_steps| {
            set.advance_within_limited(tide, t_g, max_steps)
        })?;
        self.sync_member_rings()
    }

    /// Fait avancer les sous-systèmes par `advance` (qui reçoit la borne de pas par système) et prélève leurs pas sur le budget de
    /// rejeu du chargement d'un fichier, s'il y en a un (`nbody_replay.rs`, lot 1g). Sans budget (toute exécution normale, tout
    /// retour arrière) la borne est `u64::MAX` et rien n'est prélevé : mêmes pas, mêmes bits. Avec un budget, un sous-système
    /// arrêté par la borne vide le budget et refuse : sans elle, un `eps` de 1e-100 dans l'état d'un sous-système donnait des pas de
    /// l'ordre de l'ulp, sans fin, qu'aucun budget ne comptait.
    fn advance_subsystems_with(
        &mut self,
        advance: impl FnOnce(
            &mut pandora_sim::subsystem::SubsystemSet,
            &TideField,
            u64,
        ) -> Result<(u64, bool), SimError>,
    ) -> Result<(), WorldError> {
        let budget = self.replay_budget.clone();
        let cost = self.subsystem_step_cost();
        // La borne est par système : divisée par le nombre de systèmes vivants, la somme des pas permis reste dans ce qui reste du
        // budget, quel que soit le nombre de fils (revue du lot 1g, M1). Fonction de l'état seul : le refus est reproductible.
        let systems = self
            .subs
            .as_ref()
            .map_or(1, |s| s.set.systems().len().max(1)) as u64;
        let max_steps = budget
            .as_ref()
            .map_or(u64::MAX, |b| b.remaining_units() / cost.max(1) / systems);
        let (steps, capped) = self
            .with_tide(|subs, tide| advance(&mut subs.set, tide, max_steps))
            .transpose()
            .map_err(sim)?
            .unwrap_or((0, false));
        if let Some(budget) = budget {
            if capped {
                budget.drain();
                return Err(super::replay::exhausted());
            }
            budget.charge(steps.saturating_mul(cost))?;
        }
        Ok(())
    }

    /// Unités de rejeu d'un pas de sous-système : celui du plus grand système vivant (`replay_step_cost`).
    fn subsystem_step_cost(&self) -> u64 {
        let members = self.subs.as_ref().map_or(0, |s| {
            s.set
                .systems()
                .iter()
                .map(|x| x.members())
                .max()
                .unwrap_or(0)
        });
        super::replay::replay_step_cost(members)
    }

    /// Les sous-systèmes couvrent `need` (leur temps l'atteint, à la tolérance des anneaux près).
    pub(super) fn subsystems_cover(&self, need: f64) -> bool {
        self.subs.as_ref().is_none_or(|subs| {
            subs.set
                .systems()
                .iter()
                .all(|s| s.time_tdb_s() >= need - RING_TOLERANCE_S)
        })
    }

    /// Copie vers les anneaux annexes du propagateur les entrées de l'anneau de chaque sous-système qui n'y sont pas encore
    /// (sans copie de polynôme : l'anneau annexe tient l'entrée, mêmes bits).
    pub(super) fn sync_member_rings(&mut self) -> Result<(), WorldError> {
        let Self {
            propagator, subs, ..
        } = self;
        let Some(subs) = subs.as_mut() else {
            return Ok(());
        };
        if propagator.pb().is_none() {
            return Ok(());
        }
        for (slot, (live, sys)) in subs.live.iter_mut().zip(subs.set.systems()).enumerate() {
            let ring = sys.ring();
            // Entrées neuves : celles qui suivent, dans l'anneau du sous-système, la dernière entrée de l'anneau annexe (même
            // `Arc`, pas de comparaison de temps : une coupe peut faire des pas d'un ulp). Anneau annexe vide : tout est neuf.
            let attached = propagator.ring().attached(slot);
            let attached_last =
                attached.and_then(|a| a.len().checked_sub(1).and_then(|k| a.shared_entry(k)));
            let first = match attached_last {
                None => 0,
                Some(last) => (0..ring.len())
                    .rev()
                    .find(|&k| {
                        ring.shared_entry(k)
                            .is_some_and(|e| std::sync::Arc::ptr_eq(e, last))
                    })
                    .map_or_else(
                        // Dernière entrée annexe inconnue du sous-système (histoire reprise) : repli sur le temps.
                        || {
                            let end = last.poly.t0_tdb_s + last.poly.dt_s;
                            (0..ring.len())
                                .find(|&k| {
                                    ring.entry(k).is_some_and(|e| {
                                        e.poly.t0_tdb_s + e.poly.dt_s > end + NEW_ENTRY_MARGIN_S
                                    })
                                })
                                .unwrap_or(ring.len())
                        },
                        |k| k + 1,
                    ),
            };
            for k in first..ring.len() {
                let entry = ring
                    .shared_entry(k)
                    .ok_or_else(|| invalid("anneau de sous-système : entrée absente"))?;
                propagator.push_member_entry(slot, entry).map_err(sim)?;
                live.pushed_end_s = entry.poly.t0_tdb_s + entry.poly.dt_s;
            }
        }
        Ok(())
    }

    /// Libère ce que plus aucun consommateur ne lit (ne change aucun résultat) : les anneaux et états de reprise des
    /// sous-systèmes derrière `keep_from` (début du bloc retenu des masses-tests), en gardant le pas qui le contient. Rend
    /// l'instant avant lequel l'anneau global et la liste de reprise du global peuvent être libérés : au plus `keep_from`, et au
    /// plus le début du plus ancien pas de reprise gardé d'un sous-système (la reprise lit le global depuis là).
    pub(super) fn prune_subsystems(&mut self, keep_from: f64) -> f64 {
        let Some(subs) = self.subs.as_mut() else {
            return keep_from;
        };
        let mut keep_global = keep_from;
        for sys in subs.set.systems_mut() {
            sys.drop_resume_before(keep_from);
            if let Some(start) = sys.oldest_resume_tdb_s() {
                keep_global = keep_global.min(start);
            }
            sys.drop_ring_before(keep_from);
        }
        keep_global
    }

    /// Reprend chaque sous-système de l'état d'avant le pas qui contient `t_e` ; rend le plus ancien début de pas repris
    /// (`None` : aucun sous-système au-delà de `t_e`).
    pub(super) fn rewind_subsystems_to(
        &mut self,
        t_e_tdb_s: f64,
    ) -> Result<Option<f64>, WorldError> {
        let Self {
            subs, propagator, ..
        } = self;
        let Some(subs) = subs.as_mut() else {
            return Ok(None);
        };
        let mut earliest: Option<f64> = None;
        for (slot, (live, sys)) in subs.live.iter_mut().zip(subs.set.systems_mut()).enumerate() {
            if sys.time_tdb_s() <= t_e_tdb_s
                && sys.oldest_resume_tdb_s().is_none_or(|t| t > t_e_tdb_s)
            {
                continue;
            }
            let start = sys.restore_resume_at(t_e_tdb_s).map_err(sim)?;
            live.pushed_end_s = start;
            propagator.truncate_member_ring_from(slot, start);
            earliest = Some(earliest.map_or(start, |e: f64| e.min(start)));
        }
        Ok(earliest)
    }

    /// Coupe chaque sous-système à `t_e` exactement (`step_to`, ADR-0029 § 2) ; l'anneau global lu va jusqu'à `t_e` (coupe du
    /// global faite avant). Les polynômes rejoignent les anneaux annexes des masses-tests.
    pub(super) fn cut_subsystems_to(&mut self, t_e_tdb_s: f64) -> Result<(), WorldError> {
        self.cut_subsystems_by(|_| t_e_tdb_s, t_e_tdb_s)
    }

    /// Comme [`Self::cut_subsystems_to`], l'instant de coupe de chaque sous-système étant fonction de son instant courant.
    fn cut_subsystems_by(
        &mut self,
        target: impl Fn(f64) -> f64,
        tidal_until_tdb_s: f64,
    ) -> Result<(), WorldError> {
        self.with_tide(|subs, tide| -> Result<(), SimError> {
            for sys in subs.set.systems_mut() {
                // Un système au contact interne constaté est déjà au-delà de `t_c` : le couper plus loin traverserait les deux corps
                // (force singulière). Les masses-tests ne lisent pas ses membres au-delà de `t_c`.
                if sys.member_contact().is_some() {
                    continue;
                }
                let t_e_tdb_s = target(sys.time_tdb_s());
                if sys.time_tdb_s() < t_e_tdb_s {
                    sys.step_to(tide, t_e_tdb_s)?;
                }
            }
            Ok(())
        })
        .transpose()
        .map_err(sim)?;
        self.sync_member_rings()?;
        // Entrées de Roche des pas coupés (M1b) : relevées tout de suite, avant que la résolution ne reprenne le sous-système.
        self.harvest_member_tidal_until(self.time_tdb_s, tidal_until_tdb_s);
        Ok(())
    }

    /// Fin d'une coupe dure à `t_e` : l'anneau global est vidé, l'histoire des sous-systèmes d'avant `t_e` n'est plus lue.
    pub(super) fn finish_subsystems_cut(&mut self) {
        let Some(subs) = self.subs.as_mut() else {
            return;
        };
        for (live, sys) in subs.live.iter_mut().zip(subs.set.systems_mut()) {
            sys.clear_history();
            live.pushed_end_s = sys.time_tdb_s();
        }
    }

    /// La règle P-B des masses-tests pour les systèmes vivants, avec les orbites osculatrices des lunes à l'état courant des
    /// sous-systèmes (D118 : recalculées après chaque événement). `None` sans système vivant.
    pub(super) fn pb_config(&self) -> Option<PbConfig> {
        self.subs.as_ref()?.pb_config_of()
    }

    /// État du membre `member` (0 : la planète) du système `system` à `t_tdb_s` : `r_B(t) + rho(t)`, `v_B(t) + drho(t)`, une
    /// addition par composante (ADR-0029 § 1). `r_B` est lu comme celui de tout corps massif (état courant ou anneau), `rho`
    /// sur l'état courant du sous-système s'il est à `t_tdb_s`, sinon sur son anneau.
    pub(super) fn member_state(
        &self,
        system: usize,
        member: usize,
        t_tdb_s: f64,
    ) -> Result<StateVector, WorldError> {
        let subs = self
            .subs
            .as_ref()
            .ok_or_else(|| invalid("région sans sous-système"))?;
        if let Some(f) = subs.frozen.iter().find(|f| f.live.system == system) {
            return self.frozen_member_state(f, member, t_tdb_s);
        }
        let slot = subs.slot_of(system).ok_or_else(|| {
            invalid(format!(
                "région N-corps : le système {system} n'est plus un sous-système"
            ))
        })?;
        let (live, sys) = (&subs.live[slot], &subs.set.systems()[slot]);
        let (rho, drho) = if t_tdb_s == sys.time_tdb_s() {
            sys.current_state()
        } else {
            sys.rho_at(t_tdb_s)
                .map_err(|_| WorldError::OutOfRange(t_tdb_s))?
        };
        let (Some(r), Some(v)) = (rho.get(member), drho.get(member)) else {
            return Err(invalid(format!(
                "région N-corps : membre {member} absent du système {system}"
            )));
        };
        let b = self.massive_state(live.barycentre, t_tdb_s)?;
        Ok(StateVector {
            position_m: std::array::from_fn(|c| b.position_m[c] + r[c]),
            velocity_m_per_s: std::array::from_fn(|c| b.velocity_m_per_s[c] + v[c]),
        })
    }

    /// Copies des anneaux des sous-systèmes vivants, pour la vue de lecture (lecture des membres sans le sous-système).
    pub(super) fn member_rings_copy(&self) -> Vec<crate::region::read_view::MemberRing> {
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        subs.live
            .iter()
            .zip(subs.set.systems())
            .map(|(live, sys)| crate::region::read_view::MemberRing {
                system: live.system,
                barycentre: live.barycentre,
                members: sys.members(),
                ring: sys.ring().clone(),
                time_tdb_s: sys.time_tdb_s(),
                current: sys.current_state(),
            })
            .collect()
    }

    /// Les sous-systèmes à `t_s` pour un snapshot : chaque système vivant à l'état d'avant le pas qui contient `t_s`. Rend
    /// aussi l'instant de reprise du global : le plus ancien début de pas (le sous-système relit le global depuis là).
    pub(super) fn subsystems_snapshot(&self, t_s: f64) -> Option<(SubsystemsSnapshot, f64)> {
        let subs = self.subs.as_ref()?;
        let mut t_r = t_s;
        let mut live = Vec::new();
        for (l, sys) in subs.live.iter().zip(subs.set.systems()) {
            let (start, state) = sys
                .resume_snapshot_at(t_s)
                .unwrap_or_else(|| (sys.time_tdb_s(), sys.snapshot()));
            t_r = t_r.min(start);
            live.push(LiveSnapshot {
                system: l.system,
                barycentre: l.barycentre,
                state,
                orbits: l.orbits.clone(),
                ranks: l.ranks.clone(),
            });
        }
        Some((
            SubsystemsSnapshot {
                live,
                frozen: subs.frozen.clone(),
                waiting: subs.waiting.clone(),
                dissolved: subs.dissolved.clone(),
            },
            t_r,
        ))
    }

    /// Remet les sous-systèmes dans l'état d'un snapshot : ceux qui existent encore sont restaurés, ceux que le snapshot a
    /// et que la région a dissous depuis sont recréés, le reste est retiré. Le global doit être restauré à l'instant de reprise
    /// du snapshot (un sous-système relit le global depuis le début de son pas).
    pub(super) fn restore_subsystems(
        &mut self,
        snapshot: Option<&SubsystemsSnapshot>,
        primary: Option<usize>,
    ) -> Result<(), WorldError> {
        let (Some(subs), Some(snap)) = (self.subs.as_mut(), snapshot) else {
            return if self.subs.is_none() && snapshot.is_none() {
                Ok(())
            } else {
                Err(invalid(
                    "snapshot : sous-systèmes absents d'un côté (région et snapshot d'une autre construction)",
                ))
            };
        };
        // Même structure : restauration sur place (pas de nouveau pool de fils).
        if subs.live.len() == snap.live.len()
            && subs.live.iter().zip(&snap.live).all(|(l, s)| {
                l.system == s.system && l.barycentre == s.barycentre && l.ranks == s.ranks
            })
        {
            for ((l, sys), ls) in subs
                .live
                .iter_mut()
                .zip(subs.set.systems_mut())
                .zip(&snap.live)
            {
                sys.restore(&ls.state).map_err(sim)?;
                sys.clear_history();
                l.pushed_end_s = sys.time_tdb_s();
                l.orbits.clone_from(&ls.orbits);
            }
            subs.dissolved.clone_from(&snap.dissolved);
            subs.frozen.clone_from(&snap.frozen);
            subs.waiting.clone_from(&snap.waiting);
            subs.sync_models().map_err(sim)?;
            subs.set_primary(primary);
            return Ok(());
        }
        let mut old: Vec<(usize, SubsystemIntegrator)> = Vec::new();
        while !subs.set.systems().is_empty() {
            let rank = subs.live.remove(0).system;
            old.push((rank, subs.set.remove(0)));
        }
        let mut integrators = Vec::new();
        let mut live = Vec::new();
        for ls in &snap.live {
            // Un intégrateur de même rang n'est repris que s'il a les mêmes membres (lot 1f : une lune retirée change la taille
            // et le modèle) ; sinon un neuf, de la taille de l'instantané, que `restore` remplit.
            let reusable = old
                .iter()
                .position(|(r, s)| *r == ls.system && s.members() == ls.state.members());
            let mut sys = match reusable {
                Some(k) => old.remove(k).1,
                None => {
                    let def = subs.def(ls.system);
                    let n = ls.state.members();
                    let all_gm: Vec<f64> = std::iter::once(def.mu_planet_effective_m3_per_s2)
                        .chain(def.member_gm_m3_per_s2.iter().copied())
                        .collect();
                    let init = SubsystemInit {
                        model: def
                            .model_for_ranks(def.mu_planet_effective_m3_per_s2, &ls.ranks)
                            .map_err(sim)?,
                        barycentre: ls.barycentre,
                        gm_m3_per_s2: ls
                            .ranks
                            .iter()
                            .map(|r| {
                                all_gm.get(*r).copied().ok_or_else(|| {
                                    invalid(format!(
                                        "snapshot : rang de membre {r} hors du système {}",
                                        ls.system
                                    ))
                                })
                            })
                            .collect::<Result<Vec<f64>, WorldError>>()?,
                        rho_m: (0..n)
                            .map(|i| [1.0e6 * (i as f64 + 1.0), 0.0, 0.0])
                            .collect(),
                        drho_m_per_s: vec![[0.0; 3]; n],
                        t0_tdb_s: ls.state.time_tdb_s(),
                        eps: pandora_sim::constants::DEFAULT_EPS,
                    };
                    Subsystems::integrator(&init, primary).map_err(sim)?
                }
            };
            sys.set_barycentre(ls.barycentre);
            sys.restore(&ls.state).map_err(sim)?;
            sys.clear_history();
            let end = sys.time_tdb_s();
            integrators.push(sys);
            live.push(Live {
                system: ls.system,
                barycentre: ls.barycentre,
                pushed_end_s: end,
                orbits: ls.orbits.clone(),
                ranks: ls.ranks.clone(),
            });
        }
        subs.set = SubsystemSet::new(integrators, subs.threads).map_err(sim)?;
        subs.live = live;
        subs.dissolved.clone_from(&snap.dissolved);
        subs.frozen.clone_from(&snap.frozen);
        subs.waiting.clone_from(&snap.waiting);
        subs.sync_models().map_err(sim)?;
        subs.set_primary(primary);
        Ok(())
    }

    /// Le GM du point B de chaque système vivant, dans le global restauré, vaut `mu_S + delta_B` (`lunes-et-aplatissement.md` § 4.2,
    /// règles 2 et 6) : une partie d'avant le lot 4b (B à `mu_S`) ou corrompue est refusée, pas chargée avec une physique incohérente.
    ///
    /// # Errors
    /// GM du barycentre différent de `mu_S + delta_B` (tolérance de `check_global_gm_with_residual`).
    pub(super) fn check_barycentre_gm(&self) -> Result<(), WorldError> {
        let Some(subs) = self.subs.as_ref() else {
            return Ok(());
        };
        let gms: Vec<f64> = self
            .massive
            .state()
            .bodies
            .iter()
            .map(|b| b.gm_m3_per_s2)
            .collect();
        let residuals: Vec<f64> = subs
            .live
            .iter()
            .map(|l| {
                subs.context
                    .defs
                    .get(l.system)
                    .map_or(f64::NAN, |d| d.residual_gm_m3_per_s2)
            })
            .collect();
        subs.set
            .check_global_gm_with_residual(&gms, &residuals)
            .map_err(sim)
    }

    /// Premières ruptures de hiérarchie constatées, par rang de système croissant.
    pub(super) fn hierarchy_breaks(&self) -> Vec<BreakRecord> {
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        subs.live
            .iter()
            .zip(subs.set.systems())
            .filter_map(|(live, sys)| {
                sys.hierarchy_break().map(|b| BreakRecord {
                    t_tdb_s: b.t_tdb_s,
                    system: live.system,
                    motif: b.motif,
                    member_rank: live.ranks.get(b.member).copied().unwrap_or(0),
                    others_unbound_ranks: original_ranks(&live.ranks, b.others.unbound),
                    others_hill_exit_ranks: original_ranks(&live.ranks, b.others.hill_exit),
                })
            })
            .collect()
    }

    /// Premiers contacts internes constatés (lot 1f, passe 2), un par système au plus, par rang de système croissant : instant et
    /// indices LOCAUX `a < b` des deux membres.
    pub(super) fn member_contacts(&self) -> Vec<pandora_sim::Contact> {
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        let local_of = |system: usize, member: usize| {
            self.locals
                .iter()
                .position(|l| *l == Local::Member { system, member })
        };
        subs.live
            .iter()
            .zip(subs.set.systems())
            .filter_map(|(live, sys)| {
                let c = sys.member_contact()?;
                let (a, b) = (local_of(live.system, c.a)?, local_of(live.system, c.b)?);
                Some(pandora_sim::Contact {
                    t_tdb_s: c.t_tdb_s,
                    a: a.min(b),
                    b: a.max(b),
                })
            })
            .collect()
    }

    /// Instant du contact en attente le plus précoce : contact massif–massif ou contact interne d'un système (lot 1f, passe 2).
    /// La production s'arrête là et la résolution recoupe tout à cet instant.
    pub(super) fn pending_contact_time(&self) -> Option<f64> {
        let massive = self.massive_contact.map(|c| c.t_tdb_s);
        self.member_contacts()
            .into_iter()
            .map(|c| c.t_tdb_s)
            .chain(massive)
            .min_by(f64::total_cmp)
    }

    /// Contact interne constaté d'instant `<= t_tdb_s` (le balayage s'arrête après le bloc qui le contient).
    pub(super) fn has_member_contact_until(&self, t_tdb_s: f64) -> bool {
        self.member_contacts().iter().any(|c| c.t_tdb_s <= t_tdb_s)
    }

    /// Rupture constatée d'instant `<= t_tdb_s` (le balayage s'arrête après le bloc qui la contient).
    pub(super) fn has_hierarchy_break_until(&self, t_tdb_s: f64) -> bool {
        self.hierarchy_breaks().iter().any(|b| b.t_tdb_s <= t_tdb_s)
    }

    /// Corps aplatis du global pour la mise en page massive courante : les corps de `zonal` hors systèmes dissous restent, un
    /// système dissous apporte le corps aplati de sa planète (lunes-et-aplatissement.md § 7).
    pub(super) fn zonal_with_dissolved(
        base: Option<&Arc<ZonalField>>,
        dissolved: &[Dissolved],
        context: &SystemsContext,
    ) -> Result<Option<Arc<ZonalField>>, WorldError> {
        let mut bodies: Vec<pandora_sim::ZonalBody> =
            base.map_or_else(Vec::new, |z| z.bodies().to_vec());
        for d in dissolved {
            let def = &context.defs[d.system];
            if let Some(body) = def.zonal_body(d.members[0], d.members[1..].to_vec())? {
                bodies.push(body);
            }
        }
        if bodies.is_empty() {
            return Ok(None);
        }
        bodies.sort_by_key(pandora_sim::ZonalBody::index);
        let field = ZonalField::new(bodies).map_err(sim)?;
        Ok(Some(Arc::new(field)))
    }
}

/// États absolus `r_B + rho` d'un système à l'instant exact courant de ses membres et du barycentre `b` (une addition par
/// composante : TOL-69).
pub(super) fn absolute_members(
    barycentre: &BodyState,
    rho: &[[f64; 3]],
    drho: &[[f64; 3]],
) -> Vec<([f64; 3], [f64; 3])> {
    rho.iter()
        .zip(drho)
        .map(|(r, v)| {
            (
                std::array::from_fn(|c| barycentre.position_m[c] + r[c]),
                std::array::from_fn(|c| barycentre.velocity_m_per_s[c] + v[c]),
            )
        })
        .collect()
}

/// Un état de sous-système prêt à être restauré : son instantané et les orbites P-B de la règle des masses-tests.
#[derive(Debug, Clone)]
pub(super) struct LiveSnapshot {
    pub system: usize,
    pub barycentre: usize,
    pub state: SubsystemSnapshot,
    pub orbits: Vec<MemberOrbit>,
    /// Rangs d'origine des membres (voir [`Live::ranks`]).
    pub ranks: Vec<usize>,
}

/// Structure et états des sous-systèmes à la prise d'un snapshot (ADR-0029 § 4) : les systèmes vivants avec l'état exact IAS15
/// de leur pas de reprise, les systèmes dissous.
#[derive(Debug, Clone)]
pub(super) struct SubsystemsSnapshot {
    pub live: Vec<LiveSnapshot>,
    pub frozen: Vec<super::suspend::Frozen>,
    pub waiting: BTreeMap<usize, Option<f64>>,
    pub dissolved: Vec<Dissolved>,
}

impl SubsystemsSnapshot {
    /// Octets occupés, tas compris (une place de snapshot, hors anneaux).
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .live
                .iter()
                .map(|l| {
                    std::mem::size_of::<LiveSnapshot>()
                        + l.state.bytes()
                        + l.orbits.capacity() * std::mem::size_of::<MemberOrbit>()
                })
                .sum::<usize>()
            + self
                .dissolved
                .iter()
                .map(|d| std::mem::size_of::<Dissolved>() + d.members.capacity() * 8)
                .sum::<usize>()
    }
}
