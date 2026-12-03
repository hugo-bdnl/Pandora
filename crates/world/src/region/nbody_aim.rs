//! Forces propres des planètes aplaties pour le bac à sable du tir visé (lot 1f d'E1.2, suivi « Lot 1b → 1f » de `docs/SUIVIS.md`).
//!
//! Le bac à sable de `pandora_sim::aim` intègre les corps massifs de la région en UN bloc (les barycentres des systèmes n'ont pas
//! d'objet : la planète et ses lunes y sont des corps libres). Sans les forces propres des planètes aplaties, la cible visée
//! (une lune, la Terre) s'écarte de sa position réelle en quelques jours et `TOL-24` n'est plus tenue (Io : 1 900 km en 2 j).
//! [`NBodyRegion::aim_model`] rend ces forces dans la numérotation du bac à sable :
//!
//! - le champ zonal du global (Terre, ...), renuméroté ;
//! - les systèmes DISSOUS (figure propre et 1PN de la planète, `BlockSystem`), renumérotés ;
//! - les systèmes VIVANTS, présentés comme des blocs : même loi de force que le sous-système (`SystemDef::model_for_ranks`, GM
//!   courant de la planète) et corps aplati de la planète (`SystemDef::zonal_body`), comme la dissolution (§ 7, TOL-68).

use std::sync::Arc;

use pandora_sim::aim::AimModel;
use pandora_sim::ellipsoid::{BodyShape, Ellipsoid, ShapeBody};
use pandora_sim::subsystem::{BlockSystem, ContactWatch};
use pandora_sim::{Integrator, ZonalField};

use super::{Local, NBodyRegion};
use crate::error::WorldError;

impl<I: Integrator> NBodyRegion<I> {
    /// Forces propres des planètes aplaties pour les corps massifs `locals` (indices locaux, dans l'ordre de l'état du bac à
    /// sable : le corps `k` du bac à sable est `locals[k]`). `None` sans corps aplati ni système.
    ///
    /// # Errors
    /// Constante de système invalide.
    pub fn aim_model(&self, locals: &[usize]) -> Result<Option<AimModel>, WorldError> {
        // Indice du bac à sable d'un corps du global (indice massif) ou d'un membre (système, rang dans le système).
        let start_of_local = |local: usize| locals.iter().position(|l| *l == local);
        let start_of_massive = |massive: usize| {
            self.locals
                .iter()
                .position(|l| *l == Local::Massive(massive))
                .and_then(start_of_local)
        };
        let start_of_member = |system: usize, member: usize| {
            self.locals
                .iter()
                .position(|l| *l == Local::Member { system, member })
                .and_then(start_of_local)
        };
        let mut bodies: Vec<pandora_sim::ZonalBody> = self
            .massive
            .zonal()
            .map(|z| z.remapped(&start_of_massive).bodies().to_vec())
            .unwrap_or_default();
        let mut dissolved: Vec<BlockSystem> = Vec::new();
        if let Some(subs) = &self.subs {
            for block in subs
                .block_systems(&self.massive_template)
                .map_err(super::sim)?
            {
                let members: Option<Vec<usize>> =
                    block.members.iter().map(|m| start_of_massive(*m)).collect();
                if let Some(members) = members {
                    dissolved.push(BlockSystem {
                        model: block.model,
                        members,
                    });
                }
            }
            for (live, sys) in subs.live.iter().zip(subs.set.systems()) {
                let def = subs.def(live.system);
                let members: Option<Vec<usize>> = (0..sys.members())
                    .map(|m| start_of_member(live.system, m))
                    .collect();
                let Some(members) = members else { continue };
                if let Some(body) = def.zonal_body(members[0], members[1..].to_vec())? {
                    bodies.push(body);
                }
                dissolved.push(BlockSystem {
                    model: def
                        .model_for_ranks(sys.gm()[0], &live.ranks)
                        .map_err(super::sim)?,
                    members,
                });
            }
        }
        // Formes aplaties (contact sur l'ellipsoïde), dans la numérotation du bac à sable : la planète y est un corps libre.
        let mut shapes: Vec<BodyShape> = Vec::new();
        if let Some(subs) = &self.subs {
            for shape in self.planet_shapes()? {
                let start = match shape.body {
                    ShapeBody::Member { system, member } => subs
                        .live
                        .get(system)
                        .and_then(|live| start_of_member(live.system, member)),
                    ShapeBody::Global(massive) => start_of_massive(massive),
                };
                if let Some(index) = start {
                    shapes.push(BodyShape {
                        body: ShapeBody::Global(index),
                        ..shape
                    });
                }
            }
        }
        if bodies.is_empty() && dissolved.is_empty() && shapes.is_empty() {
            return Ok(None);
        }
        bodies.sort_by_key(pandora_sim::ZonalBody::index);
        let zonal = if bodies.is_empty() {
            None
        } else {
            Some(Arc::new(ZonalField::new(bodies).map_err(super::sim)?))
        };
        Ok(Some(AimModel {
            zonal,
            dissolved,
            shapes,
        }))
    }
}

impl<I: Integrator> NBodyRegion<I> {
    /// Formes aplaties des planètes qui ont un système, quel que soit l'état du système (vivant, dissous, ou sans lune après
    /// `LastMoonRemoved`), pour la détection de contact des masses-tests (EF-04 (4), D104, lunes-et-aplatissement.md § 10). Les
    /// corps sans ellipsoïde (Pluton, les lunes) restent des sphères.
    ///
    /// - Planète d'un système VIVANT : membre 0 (règle P-B), rayon courant dans `Live::orbits[0]`.
    /// - Autre planète : son corps massif, retrouvé par son corps aplati du champ zonal du global (même pôle IAU, `R_ref` et `J2`
    ///   que ceux de la définition du système) : le champ survit au retrait de la dernière lune et sort avec la planète retirée,
    ///   alors que `Subsystems::dissolved` n'en garde pas la trace (M2 de la revue du lot 1f, passe 2). Rayon courant : celui de
    ///   l'état massif.
    ///
    /// Les demi-axes des données sont mis à l'échelle de `R_courant / R_données` (M1 : `modify-body` du rayon).
    fn planet_shapes(&self) -> Result<Vec<BodyShape>, WorldError> {
        let Some(subs) = &self.subs else {
            return Ok(Vec::new());
        };
        let zonal = self.massive.zonal();
        let massive = self.massive.state();
        let mut out = Vec::new();
        for (rank, def) in subs.context.defs.iter().enumerate() {
            let Some((a_m, c_m)) = def.equatorial_polar_m else {
                continue;
            };
            let (body, radius_m) = if let Some(slot) = subs.slot_of(rank) {
                let radius = subs.live[slot].orbits.first().map(|o| o.radius_m);
                (
                    ShapeBody::Member {
                        system: slot,
                        member: 0,
                    },
                    radius,
                )
            } else {
                let index = zonal.as_ref().and_then(|z| {
                    z.bodies()
                        .iter()
                        .find(|b| {
                            def.oblate.as_ref().is_some_and(|o| {
                                b.r_ref_m().to_bits() == o.r_ref_m.value_si.to_bits()
                                    && b.j2().to_bits() == o.j2.value_si.to_bits()
                            }) && b.pole() == &def.pole
                        })
                        .map(pandora_sim::ZonalBody::index)
                });
                match index {
                    Some(i) => (
                        ShapeBody::Global(i),
                        massive.bodies.get(i).map(|b| b.radius_m),
                    ),
                    None => continue,
                }
            };
            let Some(radius_m) = radius_m.filter(|r| r.is_finite() && *r > 0.0) else {
                continue;
            };
            // Rayon inchangé (mêmes bits que les données) : aucun arrondi de plus, comportement et hachages d'avant.
            let k = if radius_m.to_bits() == def.planet_radius_m.to_bits() {
                1.0
            } else {
                radius_m / def.planet_radius_m
            };
            let ellipsoid = if k == 1.0 {
                Ellipsoid::new(a_m, c_m)
            } else {
                Ellipsoid::new(a_m * k, c_m * k)
            }
            .map_err(super::sim)?;
            out.push(BodyShape {
                body,
                ellipsoid,
                pole: def.pole.clone(),
            });
        }
        Ok(out)
    }

    /// Remet au propagateur les formes aplaties de la structure courante : à appeler après tout ce qui change la structure des
    /// systèmes ou la numérotation des corps (construction, événement massif, dissolution, restauration).
    ///
    /// # Errors
    /// Ellipsoïde invalide dans les données.
    pub(super) fn refresh_shapes(&mut self) -> Result<(), WorldError> {
        let shapes = self.planet_shapes()?;
        self.refresh_contact_watches(&shapes);
        // Limiteur de rencontre massif : le rayon équatorial des planètes aplaties du global, pas leur rayon moyen (lot 1f, passe 5).
        self.massive.set_equatorial_radii(
            shapes
                .iter()
                .filter_map(|s| match s.body {
                    ShapeBody::Global(i) => Some((i, s.ellipsoid.equatorial_m())),
                    ShapeBody::Member { .. } => None,
                })
                .collect(),
        );
        self.propagator.set_body_shapes(shapes);
        Ok(())
    }

    /// Règle la géométrie de contact interne de chaque système vivant (rayons des membres, ellipsoïde de la planète) : mêmes
    /// formes que le contact des masses-tests, mêmes rayons que la région (lot 1f, passe 2, CA-113).
    fn refresh_contact_watches(&mut self, shapes: &[BodyShape]) {
        let Some(subs) = self.subs.as_mut() else {
            return;
        };
        for (slot, (live, sys)) in subs.live.iter().zip(subs.set.systems_mut()).enumerate() {
            let planet = shapes
                .iter()
                .find(|s| {
                    s.body
                        == ShapeBody::Member {
                            system: slot,
                            member: 0,
                        }
                })
                .map(|s| s.ellipsoid);
            sys.set_contact_watch(Some(ContactWatch {
                radii_m: live.orbits.iter().map(|o| o.radius_m).collect(),
                planet,
            }));
        }
    }

    /// Distance de contact (voir `BodyShape::contact_distance_m`) du point `x_m` au corps de contact `body` (indice massif, ou
    /// corps virtuel d'un membre) centré en `body_position_m`, à `t_tdb_s` : celle de l'ellipsoïde pour une planète aplatie, la
    /// distance au centre sinon. Même critère que la détection des masses-tests, pour la confirmation après la coupe.
    pub(super) fn contact_distance_m(
        &self,
        body: usize,
        x_m: [f64; 3],
        body_position_m: [f64; 3],
        t_tdb_s: f64,
        nominal_radius_m: f64,
    ) -> f64 {
        let rel: [f64; 3] = std::array::from_fn(|c| x_m[c] - body_position_m[c]);
        let key = match self.virtual_member(body) {
            Some((system, member)) => {
                self.subs
                    .as_ref()
                    .and_then(|s| s.slot_of(system))
                    .map(|slot| ShapeBody::Member {
                        system: slot,
                        member,
                    })
            }
            None => Some(ShapeBody::Global(body)),
        };
        let shape = key.and_then(|k| self.propagator.body_shapes().iter().find(|s| s.body == k));
        match shape {
            Some(shape) => shape.contact_distance_m(rel, t_tdb_s, nominal_radius_m),
            None => (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt(),
        }
    }
}
