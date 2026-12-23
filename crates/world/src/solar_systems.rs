//! Les sous-systèmes planétocentriques du monde (lot 1d d'E1.2 ; ADR-0029 § 1) : constantes de chaque système lues dans le jeu
//! de données ([`SystemDef`], jamais de valeur de mémoire), conditions initiales de la région ([`SystemsBuild`]) et contexte
//! que le monde garde pour reconstruire une région depuis un snapshot ([`SystemsContext`]).
//!
//! Qui est un sous-système : un système de [`pandora_data::DataSet::systems`] qui a au moins une lune membre (Jupiter, Saturne,
//! Uranus, Neptune, Pluton). Mars (barycentre sans lune membre) reste un corps du global.
//!
//! **Ordre des membres (point 6 de `docs/SUIVIS.md`, lot 1d).** L'ordre des lunes d'un système est celui de
//! `DataSet::systems[..].members`, qui est celui de `data/bodies/subsystems.json` (`member_horizons_ids`) : celui du hachage D7
//! et de `SystemDef::members`. Pour Uranus, Miranda (705) est donc la DERNIÈRE (Ariel 701, Umbriel 702, Titania 703, Obéron 704,
//! Miranda 705), et non la première comme dans le prototype B0 (`crates/lab/src/b0/systems.rs`, ordre de `validation.md`). L'ordre
//! n'a aucun effet physique (noyau `Pairwise` en ordre d'indice : le résultat change à l'arrondi près selon l'ordre, d'où la
//! nécessité de le figer). Test : `e12_1d_systems::the_member_order_is_the_data_order_with_miranda_last`.

use std::sync::Arc;

use pandora_data::{DataSet, OblateBody, subsystem_bodies::Pole};
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::{AU_M, PB_CONSTANTS};
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_sim::subsystem::{SubsystemSpec, SystemModel};
use pandora_sim::testmass::{MemberOrbit, PbSystem};
use pandora_sim::{IauPole, ZonalBody, ZonalBodySpec};

use crate::error::WorldError;
use crate::region::invalid;
use crate::zonal::iau_pole;

/// Constantes d'un système planète + lunes (immuables, partagées par `Arc`).
#[derive(Debug, Clone, PartialEq)]
pub struct SystemDef {
    pub name: String,
    /// Numéro Horizons du barycentre (`5` à `9`).
    pub barycentre_horizons_id: String,
    pub planet: ObjectId,
    /// Lunes membres, dans l'ordre des données (voir le module : Miranda en dernier pour Uranus).
    pub members: Vec<ObjectId>,
    /// GM de la planète seule, de la planète effective (lunes repliées comprises) et des lunes, m^3/s^2.
    pub mu_planet_alone_m3_per_s2: f64,
    pub mu_planet_effective_m3_per_s2: f64,
    pub member_gm_m3_per_s2: Vec<f64>,
    /// Résidu `δ_B = GM_B^glob - μ_S` du système (m^3/s^2, lunes-et-aplatissement.md § 4.2) : constant, fixé par les données ;
    /// le GM du point B dans le global est `μ_S + δ_B` (GM système de DE440 à l'état initial), le sous-système ne le voit pas.
    pub residual_gm_m3_per_s2: f64,
    /// Rayons de la planète et des lunes, m (limiteur de rencontre des masses-tests sous `R_PB`).
    pub planet_radius_m: f64,
    pub member_radius_m: Vec<f64>,
    /// Rayon de référence, J2 et J4 de la planète (sans `Delta J_n`), `Delta J2`, `Delta J4` des lunes repliées.
    pub r_ref_m: f64,
    pub j2: f64,
    pub j4: f64,
    pub delta_j2: f64,
    pub delta_j4: f64,
    /// Par lune : `K_s = R_s^2 (J2_s / 2 + 3 C22_s)`, m^2, 0 sans figure propre.
    pub figure_k_m2: Vec<f64>,
    pub pole: IauPole,
    /// `R_PB` et plancher de `dt_in`, m (`pandora_sim::constants::PB_CONSTANTS`).
    pub r_pb_m: f64,
    pub d_floor_m: f64,
    /// Ellipsoïde de révolution de la planète `(équatorial, polaire)`, m (`pck00011`) : forme de COLLISION (D104, lunes § 10), à ne
    /// pas confondre avec `r_ref_m`. `None` : sphère de `planet_radius_m` (Pluton).
    pub equatorial_polar_m: Option<(f64, f64)>,
    /// Corps aplati de la planète (J2 non nul) : sert à la dissolution (zonal du global). `None` pour Pluton.
    pub oblate: Option<OblateBody>,
}

impl SystemDef {
    /// GM du point B dans le global pour un GM de sous-système `mu_s_m3_per_s2` : `μ_S + δ_B` (règle 6 du § 4.2 après un
    /// événement sur un membre, où `μ_S'` change et `δ_B` reste).
    pub fn global_gm_for(&self, mu_s_m3_per_s2: f64) -> f64 {
        mu_s_m3_per_s2 + self.residual_gm_m3_per_s2
    }

    /// Nombre de membres, planète comprise.
    pub fn member_count(&self) -> usize {
        1 + self.members.len()
    }

    /// GM de la planète SEULE pour un GM de planète effective `gm_effective_m3_per_s2` (celui que porte le système vivant) :
    /// `mu_P = gm_effective - (mu_eff,def - mu_alone,def)`, comme `ZonalBody::mu_alone_m3_per_s2` du global (coupé à 0 sous le
    /// GM replié). Un GM effectif inchangé (mêmes bits que celui des données) rend `mu_alone` des données : aucun arrondi de
    /// plus hors événement (hachages figés). A2 de la revue du lot 1e (lunes-et-aplatissement.md § 6.1).
    pub fn mu_planet_alone_for(&self, gm_effective_m3_per_s2: f64) -> f64 {
        if gm_effective_m3_per_s2.to_bits() == self.mu_planet_effective_m3_per_s2.to_bits() {
            return self.mu_planet_alone_m3_per_s2;
        }
        let folded = self.mu_planet_effective_m3_per_s2 - self.mu_planet_alone_m3_per_s2;
        let alone = gm_effective_m3_per_s2 - folded;
        if alone > 0.0 { alone } else { 0.0 }
    }

    /// Modèle de forces internes (zonal J_n + `Delta J_n`, figure, 1PN de la planète) pour le GM des données.
    pub fn model(&self) -> Arc<SystemModel> {
        self.model_for(self.mu_planet_effective_m3_per_s2)
    }

    /// Le modèle pour un GM de planète effective donné (le GM courant du système après un événement) : le champ zonal et la
    /// figure des lunes suivent `mu_P` (voir [`Self::mu_planet_alone_for`]) ; `J_n` et `R_ref` restent ceux des données.
    pub fn model_for(&self, gm_effective_m3_per_s2: f64) -> Arc<SystemModel> {
        Arc::new(SystemModel {
            name: self.name.clone(),
            mu_planet_alone_m3_per_s2: self.mu_planet_alone_for(gm_effective_m3_per_s2),
            r_ref_m: self.r_ref_m,
            j2_members: self.j2 + self.delta_j2,
            j4_members: self.j4 + self.delta_j4,
            pole: self.pole.clone(),
            figure_k_m2: std::iter::once(0.0)
                .chain(self.figure_k_m2.iter().copied())
                .collect(),
            planet_1pn: true,
        })
    }

    /// Le modèle pour un GM de planète effective donné, réduit aux membres de rang d'origine `ranks` (la planète d'abord) : un
    /// système VIVANT dont une lune a été retirée (lot 1f) applique à chaque lune restante SA constante de figure.
    ///
    /// # Errors
    /// Rangs hors du système, non croissants ou sans la planète en tête.
    pub fn model_for_ranks(
        &self,
        gm_effective_m3_per_s2: f64,
        ranks: &[usize],
    ) -> Result<Arc<SystemModel>, pandora_sim::SimError> {
        let model = self.model_for(gm_effective_m3_per_s2);
        let identity = ranks.iter().copied().eq(0..self.member_count());
        if identity {
            Ok(model)
        } else {
            model.restricted_to(ranks).map(Arc::new)
        }
    }

    /// Spécification du sous-système à partir des états `rho` (planète effective d'abord) à `t0_tdb_s`.
    pub fn spec(
        &self,
        barycentre: usize,
        rho: &[StateVector],
        t0_tdb_s: f64,
    ) -> Result<SubsystemSpec, WorldError> {
        if rho.len() != self.member_count() {
            return Err(invalid(format!(
                "système {} : {} états relatifs pour {} membres",
                self.name,
                rho.len(),
                self.member_count()
            )));
        }
        Ok(SubsystemSpec {
            name: self.name.clone(),
            barycentre,
            mu_planet_alone_m3_per_s2: self.mu_planet_alone_m3_per_s2,
            mu_planet_effective_m3_per_s2: self.mu_planet_effective_m3_per_s2,
            member_gm_m3_per_s2: self.member_gm_m3_per_s2.clone(),
            r_ref_m: self.r_ref_m,
            j2: self.j2,
            j4: self.j4,
            delta_j2: self.delta_j2,
            delta_j4: self.delta_j4,
            pole: self.pole.clone(),
            figure_k_m2: self.figure_k_m2.clone(),
            planet_1pn: true,
            rho_m: rho.iter().map(|s| s.position_m).collect(),
            drho_m_per_s: rho.iter().map(|s| s.velocity_m_per_s).collect(),
            t0_tdb_s,
            eps: pandora_sim::constants::DEFAULT_EPS,
        })
    }

    /// Le système tel que les masses-tests le voient (règle P-B, amendement 2 d'ADR-0029) : `gm` (planète effective d'abord) et
    /// états `rho`, `drho` des membres à l'instant courant ; les orbites osculatrices des lunes autour de la planète effective
    /// donnent le plafond de pas intérieur `dt_in` (D118) et le limiteur de rencontre. Recalculées à chaque reconstruction.
    pub fn pb_system(
        &self,
        barycentre: usize,
        gm: &[f64],
        rho: &[[f64; 3]],
        drho: &[[f64; 3]],
    ) -> PbSystem {
        let orbits = self.member_orbits(gm, rho, drho);
        self.pb_from_orbits(barycentre, gm, orbits)
    }

    /// Orbites osculatrices des membres (voir [`Self::pb_system`]), pour les conserver entre deux événements (D118).
    pub fn member_orbits(
        &self,
        gm: &[f64],
        rho: &[[f64; 3]],
        drho: &[[f64; 3]],
    ) -> Vec<pandora_sim::testmass::MemberOrbit> {
        (0..gm.len())
            .map(|m| {
                if m == 0 {
                    return MemberOrbit {
                        a_m: 0.0,
                        eccentricity: 0.0,
                        period_s: 0.0,
                        radius_m: self.planet_radius_m,
                    };
                }
                let r: [f64; 3] = std::array::from_fn(|c| rho[m][c] - rho[0][c]);
                let v: [f64; 3] = std::array::from_fn(|c| drho[m][c] - drho[0][c]);
                let mu = gm[0] + gm[m];
                let d = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
                let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - mu / d;
                let a = -mu / (2.0 * energy);
                let h = [
                    r[1] * v[2] - r[2] * v[1],
                    r[2] * v[0] - r[0] * v[2],
                    r[0] * v[1] - r[1] * v[0],
                ];
                let h2 = h[0] * h[0] + h[1] * h[1] + h[2] * h[2];
                MemberOrbit {
                    a_m: a,
                    eccentricity: (1.0 + 2.0 * energy * h2 / (mu * mu)).max(0.0).sqrt(),
                    // Non liée (énergie >= 0) : NaN, sautée par le plafond.
                    period_s: if energy < 0.0 {
                        std::f64::consts::TAU * (a * a * a / mu).sqrt()
                    } else {
                        f64::NAN
                    },
                    radius_m: self.member_radius_m[m - 1],
                }
            })
            .collect()
    }

    /// Le système vu par les masses-tests, avec des orbites déjà calculées.
    pub fn pb_from_orbits(
        &self,
        barycentre: usize,
        gm: &[f64],
        orbits: Vec<pandora_sim::testmass::MemberOrbit>,
    ) -> PbSystem {
        PbSystem {
            barycentre,
            r_pb_m: self.r_pb_m,
            member_gm_m3_per_s2: gm.to_vec(),
            residual_gm_m3_per_s2: self.residual_gm_m3_per_s2,
            mu_planet_alone_m3_per_s2: self.mu_planet_alone_for(gm[0]),
            r_ref_m: self.r_ref_m,
            j2: self.j2,
            j4: self.j4,
            pole: self.pole.clone(),
            member_orbits: orbits,
            d_floor_m: self.d_floor_m,
            // Piste (b) (quadripôle moyen) : option désactivée, non retenue (D119).
            folded_quadrupole_m5_per_s2: 0.0,
            r_far_m: 0.0,
        }
    }

    /// Le corps aplati de la planète d'un système DISSOUS (lunes-et-aplatissement.md § 7) : indice massif `index` de la planète
    /// (celui de l'ancien barycentre), indices massifs `members` des lunes qui ressentent `Delta J_n`. `None` pour Pluton.
    ///
    /// # Errors
    /// Constante invalide (`ZonalBody::new`), pôle mal formé.
    pub fn zonal_body(
        &self,
        index: usize,
        members: Vec<usize>,
    ) -> Result<Option<ZonalBody>, WorldError> {
        let Some(o) = &self.oblate else {
            return Ok(None);
        };
        ZonalBody::new(ZonalBodySpec {
            index,
            mu_alone_m3_per_s2: o.mu_alone_m3_per_s2.value_si,
            folded_gm_m3_per_s2: o.folded_gm_m3_per_s2,
            r_ref_m: o.r_ref_m.value_si,
            j2: o.j2.value_si,
            j4: o.j4.as_ref().map_or(0.0, |q| q.value_si),
            members,
            delta_j2: o.delta_j2,
            delta_j4: o.delta_j4,
            pole: iau_pole(&o.pole)?,
        })
        .map(Some)
        .map_err(WorldError::Sim)
    }
}

/// Ellipsoïde de collision d'une planète de demi-axes `(a_m, c_m)` (`pck00011`) et de rayon de données `data_radius_m`, au rayon
/// courant `radius_m` : demi-axes mis à l'échelle de `k = radius_m / data_radius_m` (M1 : `modify-body` du rayon). Rayon inchangé
/// (mêmes bits que les données) : `k = 1` exactement et aucun arrondi de plus (hachages d'avant). La SEULE règle de mise à
/// l'échelle : la région, le rendu et leurs tests la partagent (suivi « Revue 2c (m1) »).
///
/// # Errors
/// Demi-axes invalides (`Ellipsoid::new`).
pub fn scaled_collision_ellipsoid(
    a_m: f64,
    c_m: f64,
    data_radius_m: f64,
    radius_m: f64,
) -> Result<Ellipsoid, pandora_sim::SimError> {
    if radius_m.to_bits() == data_radius_m.to_bits() {
        Ellipsoid::new(a_m, c_m)
    } else {
        let k = radius_m / data_radius_m;
        Ellipsoid::new(a_m * k, c_m * k)
    }
}

/// Planète aplatie SANS système à lunes membres (Terre, Mars, Mercure) : son ellipsoïde de collision `pck00011` (D104, lot 1h
/// d'E1.2). Elle n'a pas de [`SystemDef`] ; la région la retrouve dans le zonal du global par `r_ref`, `J2` et pôle (corps
/// aplati de [`SystemsContext::oblate`]), comme pour une planète dont le système a été dissous.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatPlanet {
    pub planet: ObjectId,
    /// Demi-axes équatorial et polaire, m (`pck00011` `BODY<n>99_RADII`, `subsystems.json`) : `a > c`.
    pub equatorial_polar_m: (f64, f64),
    /// Rayon de la planète dans les données (corps massif), m : référence de la mise à l'échelle.
    pub planet_radius_m: f64,
    /// `R_ref` et `J2` du corps aplati, m et sans dimension : clés de recherche dans le zonal du global.
    pub r_ref_m: f64,
    pub j2: f64,
    pub pole: IauPole,
}

/// Ce que le monde garde pour reconstruire une région à sous-systèmes (snapshot, saut, chargement d'un fichier) : les
/// constantes des systèmes et les corps aplatis du jeu de données.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemsContext {
    pub defs: Vec<SystemDef>,
    pub oblate: Arc<Vec<OblateBody>>,
    /// Planètes aplaties sans système à lunes membres, par `ObjectId` croissant (lot 1h).
    pub flat_planets: Arc<Vec<FlatPlanet>>,
    /// Lunes qui ne sont membres d'aucun système (la Lune terrestre), `(planète, lune)` par `ObjectId` de lune croissant (D137,
    /// EF-45) : leur couple est observé dans le global. Voir [`free_moons`].
    pub free_moons: Vec<(ObjectId, ObjectId)>,
}

impl SystemsContext {
    /// Tous les couples `(planète, lune)` dont la rupture d'attache est notifiée (D137, EF-45) : les membres de chaque système
    /// (vivant ou dissous : la région n'évalue que ceux qui sont dans le global) puis les lunes libres.
    pub fn moon_pairs(&self) -> Vec<(ObjectId, ObjectId)> {
        self.defs
            .iter()
            .flat_map(|d| d.members.iter().map(|m| (d.planet, *m)))
            .chain(self.free_moons.iter().copied())
            .collect()
    }

    /// Rang du système dont la planète est `planet`.
    pub fn system_of_planet(&self, planet: ObjectId) -> Option<usize> {
        self.defs.iter().position(|d| d.planet == planet)
    }

    /// Ellipsoïde de collision de la planète `planet` à son rayon courant `radius_m` : celui de son système, ou celui d'une planète
    /// aplatie sans système. `None` : pas d'ellipsoïde dans les données (sphère). Lecture seule : la forme que la région construit
    /// et que le rendu dessine (voir [`scaled_collision_ellipsoid`]).
    ///
    /// # Errors
    /// Demi-axes invalides.
    pub fn collision_ellipsoid(
        &self,
        planet: ObjectId,
        radius_m: f64,
    ) -> Result<Option<Ellipsoid>, pandora_sim::SimError> {
        if let Some(def) = self.defs.iter().find(|d| d.planet == planet) {
            return def
                .equatorial_polar_m
                .map(|(a, c)| scaled_collision_ellipsoid(a, c, def.planet_radius_m, radius_m))
                .transpose();
        }
        self.flat_planets
            .iter()
            .find(|f| f.planet == planet)
            .map(|f| {
                let (a, c) = f.equatorial_polar_m;
                scaled_collision_ellipsoid(a, c, f.planet_radius_m, radius_m)
            })
            .transpose()
    }

    /// `(système, rang du membre)` de l'objet `id` ; le rang 0 est la planète.
    pub fn member_of(&self, id: ObjectId) -> Option<(usize, usize)> {
        self.defs.iter().enumerate().find_map(|(s, d)| {
            if d.planet == id {
                Some((s, 0))
            } else {
                d.members.iter().position(|m| *m == id).map(|k| (s, k + 1))
            }
        })
    }
}

/// Un système à construire : son rang, l'état de son barycentre et ses états relatifs.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemBuild {
    /// Rang dans [`SystemsContext::defs`].
    pub system: usize,
    /// État DE441 du barycentre à l'ancre (`InitialConditions::systems`).
    pub barycentre: StateVector,
    /// GM du sous-système : `mu_S`.
    pub gm_m3_per_s2: f64,
    /// GM du point B dans le global : le GM système de DE440 `GM_B^glob = mu_S + δ_B` (§ 4.2).
    pub global_gm_m3_per_s2: f64,
    /// États `rho` relatifs au centroïde du système simulé, planète effective d'abord.
    pub rho: Vec<StateVector>,
}

/// Entrée de construction d'une région à sous-systèmes.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemsBuild {
    pub context: Arc<SystemsContext>,
    /// Les systèmes à construire, par rang croissant.
    pub systems: Vec<SystemBuild>,
}

fn pole_of(ds: &DataSet, horizons_id: &str) -> Result<Pole, WorldError> {
    ds.subsystems
        .as_ref()
        .and_then(|s| s.bodies.iter().find(|b| b.horizons_id == horizons_id))
        .map(|b| b.pole.clone())
        .ok_or_else(|| invalid(format!("pôle de {horizons_id} absent de subsystems.json")))
}

/// Le contexte des sous-systèmes du jeu de données : `None` si aucun système n'a de lune membre (scène d'E1.1).
///
/// # Errors
/// Donnée absente ou invalide (corps, constante P-B du système, pôle).
pub fn systems_context(ds: &DataSet) -> Result<Option<Arc<SystemsContext>>, WorldError> {
    if ds.systems.iter().all(|s| s.members.is_empty()) {
        return Ok(None);
    }
    let oblate = Arc::new(pandora_data::oblate::oblate_bodies(ds).map_err(WorldError::Data)?);
    let record = |id: ObjectId| {
        ds.bodies
            .iter()
            .find(|b| b.id == id)
            .ok_or_else(|| invalid(format!("objet {} absent des corps massifs", id.0)))
    };
    let mut defs = Vec::new();
    for system in ds.systems.iter().filter(|s| !s.members.is_empty()) {
        let planet = record(system.planet)?;
        let constants = PB_CONSTANTS
            .iter()
            .find(|c| c.barycentre_horizons_id == system.barycentre_horizons_id)
            .ok_or_else(|| {
                invalid(format!(
                    "système {} : aucune constante P-B (pandora_sim::constants::PB_CONSTANTS)",
                    system.barycentre_horizons_id
                ))
            })?;
        let oblate_body = oblate.iter().find(|o| o.object == system.planet).cloned();
        let mut figure_k = Vec::new();
        let mut member_gm = Vec::new();
        let mut member_radius = Vec::new();
        for m in &system.members {
            let r = record(*m)?;
            member_gm.push(r.gm_m3_per_s2.value_si);
            member_radius.push(r.radius_m.value_si);
            let figure = ds
                .subsystems
                .as_ref()
                .and_then(|s| s.bodies.iter().find(|b| b.horizons_id == r.horizons_id))
                .and_then(|b| b.figure.as_ref());
            figure_k.push(figure.map_or(0.0, |(radius, j2, c22)| {
                let r_s = radius.value_si;
                r_s * r_s * (j2.value_si / 2.0 + 3.0 * c22.value_si)
            }));
        }
        let (r_ref_m, j2, j4, delta_j2, delta_j4, mu_alone) = match &oblate_body {
            Some(o) => (
                o.r_ref_m.value_si,
                o.j2.value_si,
                o.j4.as_ref().map_or(0.0, |q| q.value_si),
                o.delta_j2,
                o.delta_j4,
                o.mu_alone_m3_per_s2.value_si,
            ),
            // Pluton : J2 = 0 (PLU060), pas de rayon de référence ; 1 m évite toute division par zéro, le terme reste nul.
            None => (
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                planet
                    .gm_display_m3_per_s2
                    .as_ref()
                    .map_or(planet.gm_m3_per_s2.value_si, |q| q.value_si),
            ),
        };
        defs.push(SystemDef {
            name: system.name.clone(),
            barycentre_horizons_id: system.barycentre_horizons_id.clone(),
            planet: system.planet,
            members: system.members.clone(),
            mu_planet_alone_m3_per_s2: mu_alone,
            mu_planet_effective_m3_per_s2: planet.gm_m3_per_s2.value_si,
            member_gm_m3_per_s2: member_gm,
            residual_gm_m3_per_s2: system.residual_gm_m3_per_s2,
            planet_radius_m: planet.radius_m.value_si,
            member_radius_m: member_radius,
            r_ref_m,
            j2,
            j4,
            delta_j2,
            delta_j4,
            figure_k_m2: figure_k,
            pole: iau_pole(&pole_of(ds, &planet.horizons_id)?)?,
            r_pb_m: constants.r_pb_au * AU_M,
            d_floor_m: constants.d_floor_au * AU_M,
            equatorial_polar_m: ds
                .subsystems
                .as_ref()
                .and_then(|s| {
                    s.bodies
                        .iter()
                        .find(|b| b.horizons_id == planet.horizons_id)
                })
                .and_then(|b| b.equatorial_polar_m.as_ref())
                .map(|(eq, po)| (eq.value_si, po.value_si)),
            oblate: oblate_body,
        });
    }
    let flat_planets = Arc::new(flat_planets(ds, &defs, &oblate)?);
    let free_moons = free_moons(ds, &defs);
    Ok(Some(Arc::new(SystemsContext {
        defs,
        oblate,
        flat_planets,
        free_moons,
    })))
}

/// Lunes du jeu de données qui ne sont membres d'aucun système, avec leur planète : `(planète, lune)` par `ObjectId` de lune
/// croissant. Convention NAIF (numéros Horizons) : une lune est un corps `n01` à `n98` et sa planète le corps `n99` (la Lune `301` a
/// la Terre `399` pour planète) ; une lune dont la planète n'est pas au jeu de données est écartée. Aucune catégorie n'est nommée
/// (ENF-25).
pub fn free_moons(ds: &DataSet, defs: &[SystemDef]) -> Vec<(ObjectId, ObjectId)> {
    let mut out: Vec<(ObjectId, ObjectId)> = ds
        .bodies
        .iter()
        .filter(|b| !defs.iter().any(|d| d.members.contains(&b.id)))
        .filter_map(|b| {
            let digits = b.horizons_id.as_bytes();
            let is_moon = digits.len() == 3
                && digits.iter().all(u8::is_ascii_digit)
                && &digits[1..] != b"99"
                && &digits[1..] != b"00";
            if !is_moon {
                return None;
            }
            let planet_id = format!("{}99", char::from(digits[0]));
            let planet = ds.bodies.iter().find(|p| p.horizons_id == planet_id)?;
            Some((planet.id, b.id))
        })
        .collect();
    out.sort_by_key(|(_, m)| *m);
    out
}

/// Les planètes aplaties sans système d'un jeu de données, que des sous-systèmes existent ou non : `systems` rend les planètes à
/// système (exclues), `None` : aucune n'a de système (monde d'un seul bloc, retour au niveau N-corps sans système reformé). La
/// région garde ces formes indépendamment de `Subsystems` (revue du lot 1h, m1).
///
/// # Errors
/// Donnée absente ou invalide.
pub fn flat_planets_for(
    ds: &DataSet,
    systems: Option<&SystemsContext>,
) -> Result<Arc<Vec<FlatPlanet>>, WorldError> {
    if let Some(context) = systems {
        return Ok(Arc::clone(&context.flat_planets));
    }
    let oblate = pandora_data::oblate::oblate_bodies(ds).map_err(WorldError::Data)?;
    Ok(Arc::new(flat_planets(ds, &[], &oblate)?))
}

/// Planètes aplaties (`a != c`) sans définition de système : Mars (`bodies`), Terre et Mercure (`extras`). Vénus (`a = c`) et la
/// Lune (pas d'ellipsoïde) n'y sont pas : sphères. Un corps sans corps aplati (J2 nul) n'a pas de clé de recherche : écarté.
pub fn flat_planets(
    ds: &DataSet,
    defs: &[SystemDef],
    oblate: &[OblateBody],
) -> Result<Vec<FlatPlanet>, WorldError> {
    let Some(subs) = &ds.subsystems else {
        return Ok(Vec::new());
    };
    let candidates = subs
        .bodies
        .iter()
        .map(|b| (&b.horizons_id, &b.equatorial_polar_m))
        .chain(
            subs.extras
                .iter()
                .map(|e| (&e.horizons_id, &e.equatorial_polar_m)),
        );
    let mut out = Vec::new();
    for (horizons_id, shape) in candidates {
        let Some((equatorial, polar)) = shape else {
            continue;
        };
        let (a_m, c_m) = (equatorial.value_si, polar.value_si);
        if a_m == c_m {
            continue;
        }
        let Some(record) = ds.bodies.iter().find(|b| b.horizons_id == *horizons_id) else {
            continue;
        };
        if defs.iter().any(|d| d.planet == record.id) {
            continue;
        }
        let Some(body) = oblate.iter().find(|o| o.object == record.id) else {
            continue;
        };
        out.push(FlatPlanet {
            planet: record.id,
            equatorial_polar_m: (a_m, c_m),
            planet_radius_m: record.radius_m.value_si,
            r_ref_m: body.r_ref_m.value_si,
            j2: body.j2.value_si,
            pole: iau_pole(&body.pole)?,
        });
    }
    out.sort_by_key(|f| f.planet);
    Ok(out)
}

/// Les systèmes à construire depuis les conditions initiales `init` : un [`SystemBuild`] par système à lunes.
///
/// # Errors
/// Système des conditions initiales sans définition (jeux de données de deux générations).
pub fn systems_build(
    context: &Arc<SystemsContext>,
    init: &pandora_data::InitialConditions,
) -> Result<SystemsBuild, WorldError> {
    let mut systems = Vec::new();
    for initial in &init.systems {
        let Some((rank, def)) = context
            .defs
            .iter()
            .enumerate()
            .find(|(_, d)| d.barycentre_horizons_id == initial.barycentre_horizons_id)
        else {
            continue; // Mars : barycentre sans lune membre.
        };
        let ids: Vec<ObjectId> = std::iter::once(def.planet)
            .chain(def.members.iter().copied())
            .collect();
        let same = initial.rho.len() == ids.len()
            && initial
                .rho
                .iter()
                .zip(&ids)
                .all(|((id, _), want)| id == want);
        if !same {
            return Err(invalid(format!(
                "système {} : membres des conditions initiales différents de ceux des constantes",
                def.name
            )));
        }
        systems.push(SystemBuild {
            system: rank,
            barycentre: initial.barycentre,
            gm_m3_per_s2: initial.gm_m3_per_s2.value_si,
            global_gm_m3_per_s2: initial.global_gm_m3_per_s2.value_si,
            rho: initial.rho.iter().map(|(_, s)| *s).collect(),
        });
    }
    Ok(SystemsBuild {
        context: Arc::clone(context),
        systems,
    })
}
