//! Tests internes du lot 1f d'E1.2 (ADR-0029 § 4, lunes-et-aplatissement.md § 6.1 et § 7).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_dissolved_system_figure_follows_the_current_planet_gm` | suivi du lot 1e : le modèle de figure d'un système dissous suit le `mu_P` courant après un GM de planète édité |
//! | `a_live_system_without_europa_keeps_the_figure_of_the_other_moons` | EF-20 : rangs d'origine, constantes de figure, GM, orbites et indices locaux d'un système vivant sans Europe ; aller-retour du codec |

use pandora_sim::constants::DAY_S;

use super::codec_tests::{
    T0_TDB_S, concrete_region, encode_decode, region_and_snapshot, region_build,
};
use super::{Local, RegionPropagator};
use crate::region::MassiveEdit;

/// Suivi « Lot 1e → 1f » : `block_systems` d'un système dissous construisait le modèle avec `def.model()` (`mu_P` des données) ;
/// après un GM de planète édité il doit prendre `mu_P'(édité) - GM replié`, comme `model_for` (A2 de la revue du lot 1e).
#[test]
fn a_dissolved_system_figure_follows_the_current_planet_gm() {
    let build = region_build();
    let (mut region, _) = region_and_snapshot(&build, true);
    let (system, planet) = {
        let d = &region.subs.as_ref().expect("sous-systèmes").dissolved[0];
        (d.system, d.members[0])
    };
    let def = region
        .subs
        .as_ref()
        .expect("sous-systèmes")
        .def(system)
        .clone();
    // Valeur du script CA-23 : Jupiter + 1,02 %.
    let gm = def.mu_planet_effective_m3_per_s2 * 1.0102;
    let local = region
        .locals
        .iter()
        .position(|l| *l == Local::Massive(planet))
        .expect("la planète est un corps massif du bloc");
    RegionPropagator::apply_massive(
        &mut region,
        T0_TDB_S + DAY_S,
        &[MassiveEdit::SetGm {
            local,
            gm_m3_per_s2: gm,
        }],
    )
    .expect("édition du GM de la planète");
    let blocks = region
        .block_systems(&region.massive_template)
        .expect("systèmes dissous");
    let expected = def.mu_planet_alone_for(gm);
    assert_ne!(
        expected.to_bits(),
        def.mu_planet_alone_m3_per_s2.to_bits(),
        "le cas n'est pas vacant"
    );
    assert_eq!(
        blocks[0].model.mu_planet_alone_m3_per_s2.to_bits(),
        expected.to_bits(),
        "mu_P du modèle de figure = mu_P' édité - GM replié"
    );
}

/// EF-20 : Europe (rang 2 de Jupiter) retirée d'un système VIVANT : il reste vivant avec Io, Ganymède et Callisto, chacun gardant
/// SA constante de figure (rang d'origine), son GM, son rayon et son orbite ; les indices locaux des suivantes reculent ; le codec
/// restitue les rangs.
#[test]
fn a_live_system_without_europa_keeps_the_figure_of_the_other_moons() {
    let build = region_build();
    let (mut region, _) = region_and_snapshot(&build, false);
    let system = 0;
    let before = {
        let subs = region.subs.as_ref().expect("sous-systèmes");
        let slot = subs.slot_of(system).expect("Jupiter vivant");
        let sys = &subs.set.systems()[slot];
        (
            subs.def(system).clone(),
            sys.gm().to_vec(),
            subs.live[slot].orbits.clone(),
        )
    };
    let (def, gm, orbits) = before;
    assert_eq!(gm.len(), 5, "Jupiter, Io, Europe, Ganymède, Callisto");
    let europa = region
        .locals
        .iter()
        .position(|l| *l == Local::Member { system, member: 2 })
        .expect("Europe");
    let ganymede = region
        .locals
        .iter()
        .position(|l| *l == Local::Member { system, member: 3 })
        .expect("Ganymède");
    RegionPropagator::apply_massive(
        &mut region,
        T0_TDB_S + DAY_S,
        &[MassiveEdit::Remove { local: europa }],
    )
    .expect("retrait d'Europe");
    let subs = region.subs.as_ref().expect("sous-systèmes");
    let slot = subs.slot_of(system).expect("le système reste vivant");
    let sys = &subs.set.systems()[slot];
    assert_eq!(subs.live[slot].ranks, vec![0, 1, 3, 4]);
    assert_eq!(sys.members(), 4);
    // GM des membres restants (le GM de la planète effective est inchangé), rayons et orbites : ceux d'avant, sans Europe.
    let expected_gm: Vec<f64> = [0, 1, 3, 4].iter().map(|m| gm[*m]).collect();
    let got: Vec<u64> = sys.gm()[1..].iter().map(|g| g.to_bits()).collect();
    let want: Vec<u64> = expected_gm[1..].iter().map(|g| g.to_bits()).collect();
    assert_eq!(got, want, "GM des lunes restantes");
    let radii: Vec<u64> = subs.live[slot]
        .orbits
        .iter()
        .map(|o| o.radius_m.to_bits())
        .collect();
    let want_radii: Vec<u64> = [0, 1, 3, 4]
        .iter()
        .map(|m| orbits[*m].radius_m.to_bits())
        .collect();
    assert_eq!(radii, want_radii, "rayons");
    // Constante de figure de chaque lune restante = celle de son rang d'origine.
    let k = &def.figure_k_m2;
    let want_k = [0.0, k[0], k[2], k[3]];
    let got_k: Vec<u64> = sys
        .model()
        .figure_k_m2
        .iter()
        .map(|x| x.to_bits())
        .collect();
    let want_k: Vec<u64> = want_k.iter().map(|x| x.to_bits()).collect();
    assert_eq!(got_k, want_k, "figure propre des membres restants");
    assert_ne!(k[1].to_bits(), k[2].to_bits(), "le cas discrimine");
    // Indices locaux : Ganymède, membre 3, devient le membre 2 ; Europe n'est plus un local.
    assert!(region.locals.contains(&Local::Member { system, member: 2 }));
    assert!(
        !region.locals.iter().any(
            |l| matches!(l, Local::Member { system: s, member } if *s == system && *member >= 4)
        )
    );
    let _ = ganymede;
    // Le codec restitue les rangs, et une région neuve restaurée de ce snapshot a le même modèle.
    let snapshot = RegionPropagator::snapshot(&region);
    let snapshot: &super::NBodySnapshot<pandora_sim::Ias15> =
        snapshot.as_any().downcast_ref().expect("snapshot N-corps");
    let decoded = encode_decode(snapshot).expect("décodage");
    assert_eq!(
        decoded.systems.as_ref().expect("systèmes").live[0].ranks,
        vec![0, 1, 3, 4]
    );
    let mut fresh = concrete_region(&build);
    RegionPropagator::restore(&mut fresh, &decoded).expect("restauration");
    let restored = fresh.subs.as_ref().expect("sous-systèmes");
    let slot = restored.slot_of(system).expect("vivant");
    assert_eq!(restored.live[slot].ranks, vec![0, 1, 3, 4]);
    let k_restored: Vec<u64> = restored.set.systems()[slot]
        .model()
        .figure_k_m2
        .iter()
        .map(|x| x.to_bits())
        .collect();
    let want_k_again: Vec<u64> = [0.0, k[0], k[2], k[3]]
        .iter()
        .map(|x| x.to_bits())
        .collect();
    assert_eq!(k_restored, want_k_again);
}

/// m-b : la région neuve à T0 ne garde aucune entrée de Roche d'instant antérieur à T0 (l'invariant de la liste : instants >= instant de
/// la région), même si les pas de l'ancre de la grille à T0 en ont relevé.
#[test]
fn a_new_region_has_no_roche_entry_before_t0() {
    let build = region_build();
    let region = concrete_region(&build);
    assert!(
        region.tidal.iter().all(|e| e.t_tdb_s >= region.time_tdb_s),
        "{:?}",
        region.tidal
    );
}
