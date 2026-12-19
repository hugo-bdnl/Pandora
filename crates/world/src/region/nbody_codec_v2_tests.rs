//! Codec `nbody-ias15` en version 2 (lot 1g d'E1.2, ADR-0027 point 7, ADR-0029 amendement 6 point E) : les deux sections
//! facultatives de la version 1 (rangs d'origine des membres vivants, primaire membre de Roche) et le champ zonal sont des
//! champs normaux, écrits à chaque fois, sous une version de codec distincte.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_codec_is_version_two_and_version_one_is_refused` | version 2 connue, version 1 refusée (`save-section`, `codec`) |
//! | `the_current_zonal_field_is_stored_and_restored_from_the_file` | un J2 courant différent de la source survit au codec et à `restore` |
//! | `a_snapshot_without_a_zonal_field_stores_that_too` | `None` écrit, relu `None` ; octets de reste refusés |
//! | `the_ranks_of_every_live_system_are_written_even_when_they_are_the_identity` | une section de rangs par système vivant, toujours |
//! | `a_mixed_world_round_trips_its_ranks_and_its_hash` | Io retiré de Jupiter, Saturne intact : rangs et hachage D7 conservés |
//! | `a_member_primary_of_a_roche_entry_round_trips` | primaire membre relu égal ; primaire masse-test refusé |
//! | `truncated_or_extended_sections_are_refused` | aucune section facultative : tronquer ou allonger refuse |

use std::sync::Arc;

use pandora_scenario::save::SaveError;
use pandora_sim::codec::ByteReader;
use pandora_sim::{Ias15, Integrator, ZonalBody, ZonalBodySpec, ZonalField};
use sha2::Digest;

use super::codec_tests::{
    T0_TDB_S, concrete_region, encode_decode, region_and_snapshot, region_build,
};
use super::replay::ReplayBudget;
use super::tidal::PendingEntry;
use super::{Local, NBodyRegion, NBodySnapshot};
use crate::WorldError;
use crate::region::codec::{KNOWN_CODECS, decode_snapshot};
use crate::region::{MassiveEdit, RegionPropagator};
use pandora_sim::constants::DAY_S;

fn encode(snapshot: &NBodySnapshot<Ias15>) -> Vec<u8> {
    let mut bytes = Vec::new();
    snapshot.encode_ias15(&mut bytes);
    bytes
}

fn decode(bytes: &[u8]) -> Result<NBodySnapshot<Ias15>, pandora_sim::SimError> {
    NBodySnapshot::<Ias15>::decode_ias15(
        &mut ByteReader::new(bytes),
        &ReplayBudget::for_file_load(),
    )
}

fn region_hash(region: &NBodyRegion<Ias15>) -> [u8; 32] {
    let mut h = sha2::Sha256::new();
    RegionPropagator::hash_into(region, &mut h);
    h.finalize().into()
}

/// Le même champ, J2 de chaque corps multiplié par `factor` (un J2 « courant » qui n'est plus celui de la source).
fn with_scaled_j2(field: &ZonalField, factor: f64) -> ZonalField {
    ZonalField::new(
        field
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
fn the_codec_is_version_three_and_versions_one_and_two_are_refused() {
    assert_eq!(super::codec::VERSION, 3);
    assert!(KNOWN_CODECS.contains(&("nbody-ias15", 3)));
    assert!(!KNOWN_CODECS.contains(&("nbody-ias15", 1)));
    let build = region_build();
    let (_, snapshot) = region_and_snapshot(&build, false);
    let bytes = encode(&snapshot);
    let refused = decode_snapshot("nbody-ias15", 1, &bytes, &ReplayBudget::for_file_load());
    assert!(matches!(
        refused,
        Err(WorldError::Save(SaveError::Section { what: "codec" }))
    ));
    // Lot 4b : la version 2 (B à `mu_S` dans le global) est refusée avec un message clair, jamais lue.
    assert!(matches!(
        decode_snapshot("nbody-ias15", 2, &bytes, &ReplayBudget::for_file_load()),
        Err(WorldError::Save(SaveError::PreBarycentreGm))
    ));
    assert!(matches!(
        decode_snapshot("analytic-region", 1, &[], &ReplayBudget::for_file_load()),
        Err(WorldError::Save(SaveError::PreBarycentreGm))
    ));
    decode_snapshot("nbody-ias15", 3, &bytes, &ReplayBudget::for_file_load())
        .expect("la version 3 est lue");
}

#[test]
fn the_current_zonal_field_is_stored_and_restored_from_the_file() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    let source = snapshot
        .zonal
        .clone()
        .expect("Jupiter dissous : un corps aplati");
    let edited = Arc::new(with_scaled_j2(&source, 1.01));
    assert_ne!(*edited, *source, "le cas discrimine");
    snapshot.zonal = Some(Arc::clone(&edited));
    let decoded = encode_decode(&snapshot).expect("décodage");
    assert_eq!(decoded.zonal.as_deref(), Some(&*edited), "champ relu");
    // `restore` le pose tel quel dans la région, sans le recomposer des constantes de `data/`.
    let mut fresh = concrete_region(&build);
    RegionPropagator::restore(&mut fresh, &decoded).expect("restauration");
    assert_eq!(fresh.massive.zonal().as_deref(), Some(&*edited));
    // Enregistrer, charger, enregistrer : mêmes octets.
    assert_eq!(encode(&decoded), encode(&snapshot));
}

#[test]
fn a_snapshot_without_a_zonal_field_stores_that_too() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, false);
    snapshot.zonal = None;
    let bytes = encode(&snapshot);
    let decoded = decode(&bytes).expect("décodage");
    assert!(decoded.zonal.is_none());
    let mut with_zonal = snapshot;
    with_zonal.zonal = Some(Arc::new(ZonalField::default()));
    assert!(
        decode(&encode(&with_zonal))
            .expect("champ vide")
            .zonal
            .is_some()
    );
}

#[test]
fn the_ranks_of_every_live_system_are_written_even_when_they_are_the_identity() {
    let build = region_build();
    let (_, snapshot) = region_and_snapshot(&build, false);
    let live = snapshot.systems.as_ref().expect("systèmes").live.len();
    assert!(live >= 2, "plusieurs systèmes vivants");
    let members: usize = snapshot
        .systems
        .as_ref()
        .expect("systèmes")
        .live
        .iter()
        .map(|l| l.ranks.len())
        .sum();
    let full = encode(&snapshot).len();
    let mut snapshot = snapshot;
    for l in &mut snapshot.systems.as_mut().expect("systèmes").live {
        l.ranks.clear();
    }
    // Sans rang, chaque système n'écrit plus que son effectif (8 octets) : la différence est celle des rangs, un `u64` par membre.
    assert_eq!(full - encode(&snapshot).len(), 8 * members);
}

#[test]
fn a_mixed_world_round_trips_its_ranks_and_its_hash() {
    let build = region_build();
    let mut region = concrete_region(&build);
    region.advance_to(T0_TDB_S + DAY_S).expect("avance");
    let io = region
        .locals
        .iter()
        .position(|l| {
            *l == Local::Member {
                system: 0,
                member: 1,
            }
        })
        .expect("Io");
    RegionPropagator::apply_massive(
        &mut region,
        T0_TDB_S + DAY_S,
        &[MassiveEdit::Remove { local: io }],
    )
    .expect("retrait d'Io");
    let snapshot = RegionPropagator::snapshot(&region);
    let snapshot: &NBodySnapshot<Ias15> = snapshot.as_any().downcast_ref().expect("snapshot");
    let ranks: Vec<Vec<usize>> = snapshot
        .systems
        .as_ref()
        .expect("systèmes")
        .live
        .iter()
        .map(|l| l.ranks.clone())
        .collect();
    assert!(
        ranks.iter().any(|r| r.iter().copied().ne(0..r.len())),
        "un système a perdu Io"
    );
    assert!(
        ranks.iter().any(|r| r.iter().copied().eq(0..r.len())),
        "un autre est intact"
    );
    let decoded = encode_decode(snapshot).expect("décodage");
    let back: Vec<Vec<usize>> = decoded
        .systems
        .as_ref()
        .expect("systèmes")
        .live
        .iter()
        .map(|l| l.ranks.clone())
        .collect();
    assert_eq!(back, ranks);
    let mut fresh = concrete_region(&build);
    RegionPropagator::restore(&mut fresh, &decoded).expect("restauration");
    assert_eq!(region_hash(&fresh), region_hash(&region));
}

#[test]
fn a_member_primary_of_a_roche_entry_round_trips() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, false);
    let system = snapshot.systems.as_ref().expect("systèmes").live[0].system;
    let entry = |primary| PendingEntry {
        t_tdb_s: snapshot.time_tdb_s + 10.0,
        primary,
        secondary: Local::Massive(0),
    };
    let member = Local::Member { system, member: 1 };
    snapshot.tidal = vec![entry(member), entry(Local::Massive(0))];
    let decoded = encode_decode(&snapshot).expect("décodage");
    assert_eq!(decoded.tidal.len(), 2);
    assert_eq!(decoded.tidal[0].primary, member);
    assert_eq!(decoded.tidal[1].primary, Local::Massive(0));
    // Une masse-test n'est jamais primaire (R-1) : refusée.
    snapshot.tidal = vec![entry(Local::TestMass(0))];
    assert!(encode_decode(&snapshot).is_err());
}

#[test]
fn truncated_or_extended_sections_are_refused() {
    let build = region_build();
    for dissolved in [false, true] {
        let (_, snapshot) = region_and_snapshot(&build, dissolved);
        let bytes = encode(&snapshot);
        for cut in [8, 16, 24, 400] {
            assert!(
                decode(&bytes[..bytes.len() - cut]).is_err(),
                "coupé de {cut}"
            );
        }
        let mut longer = bytes;
        longer.extend_from_slice(&0_u64.to_le_bytes());
        let refused = decode_snapshot("nbody-ias15", 3, &longer, &ReplayBudget::for_file_load());
        assert!(refused.is_err(), "octets de reste");
    }
}

/// Lot 4b (§ 4.2) : le GM du point B du global restauré est contrôlé. Un point B à `mu_S` (partie d'avant le lot, ou corrompue) est
/// refusé ; le GM de production (`mu_S + delta_B`) passe.
#[test]
fn a_barycentre_without_its_residual_is_refused_at_restore() {
    let build = region_build();
    let (mut region, _) = region_and_snapshot(&build, false);
    region
        .check_barycentre_gm()
        .expect("le GM de production passe");
    let mut state = region.massive.state();
    let (slot, residual) = {
        let subs = region.subs.as_ref().expect("sous-systèmes");
        let l = &subs.live[0];
        (
            l.barycentre,
            subs.context.defs[l.system].residual_gm_m3_per_s2,
        )
    };
    assert!(
        residual.abs() > 1.0e8,
        "Jupiter porte un résidu : {residual}"
    );
    state.bodies[slot].gm_m3_per_s2 -= residual;
    region.massive.reset(&state, region.forces).expect("reset");
    let refused = region.check_barycentre_gm();
    assert!(refused.is_err(), "B à mu_S : refusé");
}
