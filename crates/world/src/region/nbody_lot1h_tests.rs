//! Tests internes du lot 1h d'E1.2 (D104 : forme de collision de la Terre, de Mars et de Mercure ; revue, m1, m2, m3).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_flat_planets_have_their_shape_in_a_region_without_subsystems` | m1 : région sans sous-système, la Terre garde son ellipsoïde |
//! | `the_earth_keeps_its_shape_after_a_zonal_field_restored_with_another_j2` | m2 : zonal restauré avec `J2 x 1,01`, la Terre garde sa forme |
//! | `an_ambiguous_zonal_key_is_refused` | m2 : deux corps aplatis de même clé : refus explicite |
//! | `a_removed_earth_has_no_shape` | m3 (b) : après le retrait de la Terre, plus de forme, pas d'erreur |

use std::sync::Arc;

use pandora_sim::ellipsoid::ShapeBody;
use pandora_sim::{ZonalBody, ZonalBodySpec, ZonalField};

use super::codec_tests::{T0_TDB_S, concrete_region, region_and_snapshot, region_build};
use super::{Local, NBodyRegion};
use crate::region::{MassiveEdit, RegionPropagator};

/// Demi-axe équatorial de la Terre, `pck00011` `BODY399_RADII` (`data/bodies/subsystems.json`).
const EARTH_EQUATORIAL_M: f64 = 6_378_136.6;

/// Indice massif de la forme de la Terre dans la région (équatorial de `pck00011`, rayon inchangé), s'il y en a une.
fn earth_shape_body(region: &NBodyRegion<pandora_sim::Ias15>) -> Option<usize> {
    region
        .propagator
        .body_shapes()
        .iter()
        .find(|s| s.ellipsoid.equatorial_m().to_bits() == EARTH_EQUATORIAL_M.to_bits())
        .and_then(|s| match s.body {
            ShapeBody::Global(i) => Some(i),
            ShapeBody::Member { .. } => None,
        })
}

#[test]
fn the_flat_planets_have_their_shape_in_a_region_without_subsystems() {
    let mut build = region_build();
    assert!(!build.flat_planets.is_empty(), "le cas n'est pas vacant");
    build.systems = None;
    let region = concrete_region(&build);
    assert!(region.subs.is_none());
    assert!(
        earth_shape_body(&region).is_some(),
        "Terre aplatie sans sous-système"
    );
    // Mars et Mercure aussi.
    assert!(region.propagator.body_shapes().len() >= 3);
}

fn scaled_j2(source: &ZonalField, factor: f64) -> ZonalField {
    ZonalField::new(
        source
            .bodies()
            .iter()
            .map(|b| {
                ZonalBody::new(ZonalBodySpec {
                    index: b.index(),
                    mu_alone_m3_per_s2: b.construction_mu_alone_m3_per_s2(),
                    folded_gm_m3_per_s2: b.folded_gm_m3_per_s2(),
                    r_ref_m: b.r_ref_m(),
                    j2: b.j2() * factor,
                    j4: b.j4() * factor,
                    members: b.members().to_vec(),
                    delta_j2: b.delta_j2(),
                    delta_j4: b.delta_j4(),
                    pole: b.pole().clone(),
                })
                .expect("corps")
            })
            .collect(),
    )
    .expect("champ")
}

#[test]
fn the_earth_keeps_its_shape_after_a_zonal_field_restored_with_another_j2() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    let source = snapshot.zonal.clone().expect("champ zonal");
    snapshot.zonal = Some(Arc::new(scaled_j2(&source, 1.01)));
    assert_ne!(snapshot.zonal.as_deref(), Some(&*source), "J2 changé");
    let mut fresh = concrete_region(&build);
    RegionPropagator::restore(&mut fresh, &snapshot).expect("restauration");
    assert!(
        earth_shape_body(&fresh).is_some(),
        "la Terre garde sa forme avec J2 x 1,01"
    );
}

#[test]
fn an_ambiguous_zonal_key_is_refused() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    let source = snapshot.zonal.clone().expect("champ zonal");
    // Un second corps aplati de même rayon de référence et de même pôle que le premier (indice massif voisin).
    let first = &source.bodies()[0];
    let used: Vec<usize> = source.bodies().iter().map(ZonalBody::index).collect();
    let free = (0..snapshot.massive_template.len())
        .find(|i| !used.contains(i))
        .expect("un indice libre");
    let twin = ZonalBody::new(ZonalBodySpec {
        index: free,
        mu_alone_m3_per_s2: first.construction_mu_alone_m3_per_s2(),
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: first.r_ref_m(),
        j2: first.j2(),
        j4: first.j4(),
        members: Vec::new(),
        delta_j2: 0.0,
        delta_j4: 0.0,
        pole: first.pole().clone(),
    })
    .expect("jumeau");
    let mut bodies = source.bodies().to_vec();
    bodies.push(twin);
    snapshot.zonal = Some(Arc::new(ZonalField::new(bodies).expect("champ")));
    let mut fresh = concrete_region(&build);
    let message = RegionPropagator::restore(&mut fresh, &snapshot)
        .expect_err("clé ambiguë : refus explicite")
        .to_string();
    assert!(message.contains("ambiguë"), "{message}");
}

#[test]
fn a_removed_earth_has_no_shape() {
    let build = region_build();
    let mut region = concrete_region(&build);
    let earth = earth_shape_body(&region).expect("Terre aplatie");
    let local = region
        .locals
        .iter()
        .position(|l| *l == Local::Massive(earth))
        .expect("local de la Terre");
    RegionPropagator::apply_massive(
        &mut region,
        T0_TDB_S + 3600.0,
        &[MassiveEdit::Remove { local }],
    )
    .expect("retrait de la Terre");
    assert!(earth_shape_body(&region).is_none(), "plus de forme");
}
