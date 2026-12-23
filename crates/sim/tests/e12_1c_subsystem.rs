//! Lot 1c d'E1.2 : API de production d'un sous-système planétocentrique (ADR-0029 § 1 à 3), jeux de données synthétiques.
//!
//! | Test | Critère |
//! |---|---|
//! | `a_spec_builds_the_model_with_the_folded_zonals_and_the_effective_planet` | `J2 + ΔJ2`, `J4 + ΔJ4` aux membres, GM de la planète effective en tête, figure sans slot planète |
//! | `a_spec_with_inconsistent_data_is_refused` | longueurs, GM effectif < GM seul, valeur non finie |
//! | `the_global_gm_of_the_barycentre_must_be_the_system_gm` | invariant d'ADR-0029 § 1 (`GM_B = mu_S`) |
//! | `absolute_states_are_the_global_barycentre_plus_rho` | `r_B + rho`, `v_B + drho`, une addition par composante, bit à bit |
//! | `absolute_states_fail_outside_the_global_ring` | jamais un état silencieusement faux |
//!
//! Les seuils physiques (TOL-79, TOL-63) sont dans `e12_1c_scene.rs` ; ici, la plomberie.

mod common;
mod e12_1c_support;

use e12_1c_support::{static_global_ring, synthetic_spec};
use pandora_sim::subsystem::{SubsystemIntegrator, SubsystemSet, TideField};
use pandora_sim::testmass::ring::PolynomialRing;

const T0: f64 = 8.2e8;
const DAY: f64 = 86_400.0;

fn field<'a>(ring: &'a PolynomialRing, gm: &'a [f64], barycentre: usize) -> TideField<'a> {
    TideField {
        ring,
        ring_origin_tdb_s: T0,
        global_gm_m3_per_s2: gm,
        barycentre,
        primary_1pn: None,
    }
}

#[test]
fn a_spec_builds_the_model_with_the_folded_zonals_and_the_effective_planet() {
    let spec = synthetic_spec(T0);
    let init = spec.clone().into_init().expect("spec valide");
    assert_eq!(init.barycentre, spec.barycentre);
    // Planète effective en tête, puis les membres : l'ordre du hachage D7.
    assert_eq!(init.gm_m3_per_s2[0], spec.mu_planet_effective_m3_per_s2);
    assert_eq!(&init.gm_m3_per_s2[1..], &spec.member_gm_m3_per_s2[..]);
    // J2, J4 vus par les membres : planète plus lunes repliées (lunes-et-aplatissement.md § 3.5).
    assert_eq!(init.model.j2_members, spec.j2 + spec.delta_j2);
    assert_eq!(init.model.j4_members, spec.j4 + spec.delta_j4);
    // GM de la planète SEULE pour l'amplitude du zonal (§ 3.3), effectif pour la réaction.
    assert_eq!(
        init.model.mu_planet_alone_m3_per_s2,
        spec.mu_planet_alone_m3_per_s2
    );
    assert_eq!(init.model.figure_k_m2.len(), init.gm_m3_per_s2.len());
    assert_eq!(init.model.figure_k_m2[0], 0.0);
    assert_eq!(&init.model.figure_k_m2[1..], &spec.figure_k_m2[..]);
    let sum = init.gm_m3_per_s2.iter().sum::<f64>();
    assert_eq!(spec.system_gm_m3_per_s2(), sum);
}

#[test]
fn a_spec_with_inconsistent_data_is_refused() {
    let base = synthetic_spec(T0);
    let mut bad = base.clone();
    bad.rho_m.pop();
    assert!(
        bad.into_init().is_err(),
        "états et GM de longueurs différentes"
    );
    let mut bad = base.clone();
    bad.figure_k_m2.push(1.0);
    assert!(bad.into_init().is_err(), "figures et membres");
    let mut bad = base.clone();
    bad.mu_planet_effective_m3_per_s2 = 0.5 * base.mu_planet_alone_m3_per_s2;
    assert!(bad.into_init().is_err(), "GM effectif inférieur au GM seul");
    let mut bad = base.clone();
    bad.drho_m_per_s[1][2] = f64::NAN;
    assert!(bad.into_init().is_err(), "vitesse non finie");
    let mut bad = base.clone();
    bad.member_gm_m3_per_s2[0] = -1.0;
    assert!(bad.into_init().is_err(), "GM négatif");
    let mut bad = base;
    bad.eps = 0.0;
    assert!(bad.into_init().is_err(), "eps nul");
}

#[test]
fn the_global_gm_of_the_barycentre_must_be_the_system_gm() {
    let spec = synthetic_spec(T0);
    let mu_s = spec.system_gm_m3_per_s2();
    let sys = SubsystemIntegrator::new(&spec.into_init().unwrap(), false).unwrap();
    let set = SubsystemSet::new(vec![sys], 1).unwrap();
    // Soleil en 0, barycentre en 1.
    assert!(set.check_global_gm(&[1.0e20, mu_s]).is_ok());
    assert!(
        set.check_global_gm(&[1.0e20, mu_s * (1.0 + 1.0e-9)])
            .is_err(),
        "un GM de barycentre qui n'est pas la somme de ses membres"
    );
    assert!(
        set.check_global_gm(&[1.0e20]).is_err(),
        "indice hors du global"
    );
}

/// Lot 4b (`lunes-et-aplatissement.md` § 4.2) : le global porte `mu_S + δ_B` (GM système de DE440), `δ_B` de l'un ou l'autre signe.
#[test]
fn the_global_gm_of_the_barycentre_is_the_system_gm_plus_the_residual() {
    let spec = synthetic_spec(T0);
    let mu_s = spec.system_gm_m3_per_s2();
    let sys = SubsystemIntegrator::new(&spec.into_init().unwrap(), false).unwrap();
    let set = SubsystemSet::new(vec![sys], 1).unwrap();
    for delta in [1.0e12, -4.0e12] {
        let gm = [1.0e20, mu_s + delta];
        assert!(set.check_global_gm_with_residual(&gm, &[delta]).is_ok());
        assert!(set.check_global_gm(&gm).is_err(), "sans résidu : refusé");
        assert!(
            set.check_global_gm_with_residual(&gm, &[0.5 * delta])
                .is_err(),
            "un autre résidu"
        );
    }
}

#[test]
fn absolute_states_are_the_global_barycentre_plus_rho() {
    let spec = synthetic_spec(T0);
    let sys_init = spec.into_init().unwrap();
    let mut sys = SubsystemIntegrator::new(&sys_init, true).unwrap();
    // Global : Soleil et B immobiles (polynôme nul : position constante, vitesse nulle).
    let ring = static_global_ring(T0, 40.0 * DAY, [[0.0; 3], [7.78e11, 1.0e9, -2.0e8]]);
    let gm = [1.327e20, sys_init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = field(&ring, &gm, 1);
    sys.advance_within(&tide, T0 + 5.0 * DAY).unwrap();
    let t = T0 + 2.5 * DAY;
    let abs = sys.absolute_states_at(t, &tide).expect("états absolus");
    let (r_b, v_b) = ring.body_state_at(t, 1).unwrap();
    assert_eq!(abs.position_m.len(), sys.members());
    for k in 0..sys.members() {
        let (rho, drho) = sys.rho_at(t).map(|(r, v)| (r[k], v[k])).unwrap();
        for c in 0..3 {
            assert_eq!(abs.position_m[k][c], r_b[c] + rho[c], "position {k}.{c}");
            assert_eq!(
                abs.velocity_m_per_s[k][c],
                v_b[c] + drho[c],
                "vitesse {k}.{c}"
            );
        }
    }
    // Le sous-système n'a rien écrit dans le global : l'anneau est inchangé (même fin, même nombre d'entrées).
    assert_eq!(ring.len(), 1);
}

#[test]
fn absolute_states_fail_outside_the_global_ring() {
    let spec = synthetic_spec(T0);
    let sys_init = spec.into_init().unwrap();
    let mut sys = SubsystemIntegrator::new(&sys_init, true).unwrap();
    let ring = static_global_ring(T0, 40.0 * DAY, [[0.0; 3], [7.78e11, 0.0, 0.0]]);
    let gm = [1.327e20, sys_init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = field(&ring, &gm, 1);
    sys.advance_within(&tide, T0 + 5.0 * DAY).unwrap();
    assert!(
        sys.absolute_states_at(T0 + 400.0 * DAY, &tide).is_err(),
        "instant après le sous-système et le global"
    );
    assert!(
        sys.absolute_states_at(T0 - DAY, &tide).is_err(),
        "instant avant le sous-système"
    );
}

/// Planète et Callisto seule (la plus lente : peu de pas par an), barycentre recentré : un anneau de dizaines d'années.
fn slow_two_body_spec(t0: f64) -> pandora_sim::subsystem::SubsystemSpec {
    let mut spec = synthetic_spec(t0);
    let k = spec.member_gm_m3_per_s2.len() - 1;
    spec.member_gm_m3_per_s2 = vec![spec.member_gm_m3_per_s2[k]];
    spec.figure_k_m2 = vec![spec.figure_k_m2[k]];
    let (moon_r, moon_v) = (spec.rho_m[k + 1], spec.drho_m_per_s[k + 1]);
    let (planet0_r, planet0_v) = (spec.rho_m[0], spec.drho_m_per_s[0]);
    let (mu_m, mu_p) = (
        spec.member_gm_m3_per_s2[0],
        spec.mu_planet_effective_m3_per_s2,
    );
    let total = mu_p + mu_m;
    // Position et vitesse planétocentriques de Callisto, puis partage autour du barycentre.
    let (mut planet_r, mut planet_v, mut rho, mut drho) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
    for c in 0..3 {
        let (rel_r, rel_v) = (moon_r[c] - planet0_r[c], moon_v[c] - planet0_v[c]);
        rho[c] = mu_p / total * rel_r;
        drho[c] = mu_p / total * rel_v;
        planet_r[c] = -mu_m / total * rel_r;
        planet_v[c] = -mu_m / total * rel_v;
    }
    spec.rho_m = vec![planet_r, rho];
    spec.drho_m_per_s = vec![planet_v, drho];
    spec
}

/// Sous-système (planète + Callisto) avec anneau, avancé sur `span_years` dans un global immobile.
fn run_with_ring(t0: f64, span_years: f64) -> SubsystemIntegrator {
    let init = slow_two_body_spec(t0).into_init().unwrap();
    let mut sys = SubsystemIntegrator::new(&init, true).unwrap();
    let span = span_years * 365.25 * DAY;
    let ring = static_global_ring(t0, span + 10.0 * DAY, [[0.0; 3], [7.78e11, 1.0e9, -2.0e8]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = TideField {
        ring_origin_tdb_s: t0,
        ..field(&ring, &gm, 1)
    };
    sys.advance_within(&tide, t0 + span).unwrap();
    sys
}

fn bits(r: &(Vec<[f64; 3]>, Vec<[f64; 3]>)) -> Vec<u64> {
    r.0.iter()
        .chain(&r.1)
        .flat_map(|v| v.iter().map(|x| x.to_bits()))
        .collect()
}

#[test]
fn rho_at_does_not_depend_on_the_ring_purges() {
    // M1 : t0 < 0 (anneau de 1990 à 2026 : `t - start` dépasse 2^30 s, l'ancienne formule arrondissait) et t0 > 0.
    const YEARS: f64 = 36.0;
    for t0 in [-3.0e8, 8.2e8] {
        let mut sys = run_with_ring(t0, YEARS);
        let end = t0 + YEARS * 365.25 * DAY;
        let times: Vec<f64> = (0..400)
            .map(|k| end - 300.0 * DAY + 0.7312345 * DAY * f64::from(k) + 0.37)
            .collect();
        let before: Vec<Vec<u64>> = times
            .iter()
            .map(|&t| bits(&sys.rho_at(t).unwrap()))
            .collect();
        for cut in [t0 + 10.0 * 365.25 * DAY, t0 + 30.0 * 365.25 * DAY] {
            let dropped = sys.drop_ring_before(cut);
            assert!(dropped > 0, "la purge doit retirer des entrées");
            for (&t, expected) in times.iter().zip(&before) {
                assert_eq!(
                    &bits(&sys.rho_at(t).unwrap()),
                    expected,
                    "t0 = {t0}, t = {t}"
                );
            }
        }
    }
}

#[test]
fn a_cut_then_a_resume_gives_the_bits_of_the_same_cut_redone() {
    // M2 : même découpage refait = mêmes bits ; la coupe tombe sur l'instant exact demandé.
    let t0 = 8.2e8;
    let init = synthetic_spec(t0).into_init().unwrap();
    let ring = static_global_ring(t0, 30.0 * DAY, [[0.0; 3], [7.78e11, 1.0e9, -2.0e8]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = TideField {
        ring_origin_tdb_s: t0,
        ..field(&ring, &gm, 1)
    };
    let cut = t0 + 3.337 * DAY;
    let run = || {
        let mut sys = SubsystemIntegrator::new(&init, false).unwrap();
        sys.advance_within(&tide, t0 + 1.0 * DAY).unwrap();
        sys.step_to(&tide, cut).unwrap();
        assert_eq!(sys.time_tdb_s(), cut, "coupe exacte");
        let at_cut = sys.current_state();
        sys.advance_within(&tide, t0 + 9.0 * DAY).unwrap();
        (at_cut, sys.current_state(), sys.accepted_step_count())
    };
    let (a, b) = (run(), run());
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    // Une coupe change le découpage : l'état final diffère de la marche naturelle (la coupe n'est pas un no-op).
    let mut natural = SubsystemIntegrator::new(&init, false).unwrap();
    natural.advance_within(&tide, t0 + 9.0 * DAY).unwrap();
    assert_ne!(
        format!("{:?}", natural.current_state()),
        format!("{:?}", a.1)
    );
}

#[test]
fn a_cut_beyond_the_covered_window_or_in_the_past_is_refused() {
    let t0 = 8.2e8;
    let init = synthetic_spec(t0).into_init().unwrap();
    let ring = static_global_ring(t0, 5.0 * DAY, [[0.0; 3], [7.78e11, 0.0, 0.0]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = TideField {
        ring_origin_tdb_s: t0,
        ..field(&ring, &gm, 1)
    };
    let mut sys = SubsystemIntegrator::new(&init, false).unwrap();
    assert!(
        sys.step_to(&tide, t0 + 6.0 * DAY).is_err(),
        "au-delà du global"
    );
    assert!(sys.step_to(&tide, t0).is_err(), "pas dans le futur");
    assert_eq!(sys.accepted_step_count(), 0, "un refus ne fait aucun pas");
    sys.step_to(&tide, t0 + 5.0 * DAY).unwrap();
}

#[test]
fn snapshot_restore_then_advance_gives_the_bits_of_the_continuous_run() {
    let t0 = 8.2e8;
    let init = synthetic_spec(t0).into_init().unwrap();
    let ring = static_global_ring(t0, 30.0 * DAY, [[0.0; 3], [7.78e11, 1.0e9, -2.0e8]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    let mut tide = TideField {
        ring_origin_tdb_s: t0,
        ..field(&ring, &gm, 1)
    };
    tide.primary_1pn = Some(0);
    let mut continuous = SubsystemIntegrator::new(&init, true).unwrap();
    continuous.advance_within(&tide, t0 + 4.0 * DAY).unwrap();
    continuous.step_to(&tide, t0 + 4.5 * DAY).unwrap();
    let snap = continuous.snapshot();
    assert_eq!(snap.time_tdb_s(), t0 + 4.5 * DAY);
    assert!(snap.bytes() > 0);
    continuous.advance_within(&tide, t0 + 12.0 * DAY).unwrap();
    // Instance qui a divergé (autre horizon), puis restaurée.
    let mut other = SubsystemIntegrator::new(&init, true).unwrap();
    other.advance_within(&tide, t0 + 20.0 * DAY).unwrap();
    other.restore(&snap).unwrap();
    assert_eq!(other.time_tdb_s(), t0 + 4.5 * DAY);
    other.advance_within(&tide, t0 + 12.0 * DAY).unwrap();
    assert_eq!(
        format!("{:?}", continuous.current_state()),
        format!("{:?}", other.current_state())
    );
    assert_eq!(
        continuous.accepted_step_count(),
        other.accepted_step_count()
    );
    // L'anneau restauré est raccordé : lectures identiques après la coupe.
    let t = t0 + 8.123 * DAY;
    assert_eq!(
        bits(&continuous.rho_at(t).unwrap()),
        bits(&other.rho_at(t).unwrap())
    );
}

#[test]
fn a_barycentre_or_primary_outside_the_global_is_an_error_not_a_panic() {
    let t0 = 8.2e8;
    let init = synthetic_spec(t0).into_init().unwrap();
    let ring = static_global_ring(t0, 30.0 * DAY, [[0.0; 3], [7.78e11, 0.0, 0.0]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    // Barycentre du système hors du global (anneau de 2 corps).
    let mut bad = init.clone();
    bad.barycentre = 9;
    let mut sys = SubsystemIntegrator::new(&bad, false).unwrap();
    assert!(sys.step(&field(&ring, &gm, 1)).is_err());
    // Primaire hors du global.
    let mut sys = SubsystemIntegrator::new(&init, false).unwrap();
    let mut tide = field(&ring, &gm, 1);
    tide.primary_1pn = Some(7);
    assert!(sys.step(&tide).is_err());
    // Appel direct de la marée : NaN, jamais de panique.
    let mut acc = [0.0; 6];
    tide.add(t0 + 1.0, &[1e17, 1e12], &[0.0; 6], &[0.0; 6], &mut acc);
    assert!(acc.iter().all(|a| a.is_nan()));
    let mut tide = field(&ring, &gm, 5);
    tide.primary_1pn = None;
    tide.add(t0 + 1.0, &[1e17, 1e12], &[0.0; 6], &[0.0; 6], &mut acc);
    assert!(acc.iter().all(|a| a.is_nan()));
}

#[test]
fn a_barycentre_off_the_origin_is_refused_at_tol_60_b() {
    let base = synthetic_spec(T0);
    // Planète décalée de 1 km : très au-delà de 4 ulp du plus grand rho (TOL-60 b).
    let mut bad = base.clone();
    bad.rho_m[0][0] += 1.0e3;
    assert!(bad.into_init().is_err(), "position");
    let mut bad = base.clone();
    bad.drho_m_per_s[0][1] += 1.0e-3;
    assert!(bad.into_init().is_err(), "vitesse");
    // Un décalage de l'ordre de l'arrondi est accepté.
    let mut ok = base;
    ok.rho_m[0][0] += 1.0e-7;
    assert!(ok.into_init().is_ok());
}

/// Lot 1g : `advance_within_limited` fait au plus `max_steps` pas et le dit ; avec `u64::MAX`, mêmes pas et mêmes bits que
/// `advance_within` (la borne n'existe que pour le budget de rejeu d'un fichier).
#[test]
fn a_step_cap_stops_the_advance_and_leaves_the_unbounded_one_untouched() {
    let init = synthetic_spec(T0).into_init().unwrap();
    let ring = static_global_ring(T0, 40.0 * DAY, [[0.0; 3], [7.78e11, 1.0e9, -2.0e8]]);
    let gm = [1.327e20, init.gm_m3_per_s2.iter().sum::<f64>()];
    let tide = field(&ring, &gm, 1);
    let until = T0 + 5.0 * DAY;
    let mut free = SubsystemIntegrator::new(&init, false).unwrap();
    let steps = free.advance_within(&tide, until).unwrap();
    assert!(steps > 10, "assez de pas pour borner : {steps}");
    let mut unbounded = SubsystemIntegrator::new(&init, false).unwrap();
    assert_eq!(
        unbounded
            .advance_within_limited(&tide, until, u64::MAX)
            .unwrap(),
        (steps, false)
    );
    assert_eq!(
        unbounded.time_tdb_s().to_bits(),
        free.time_tdb_s().to_bits()
    );
    let mut capped = SubsystemIntegrator::new(&init, false).unwrap();
    assert_eq!(
        capped.advance_within_limited(&tide, until, 3).unwrap(),
        (3, true)
    );
    assert!(capped.time_tdb_s() < free.time_tdb_s());
    // Une borne qui suffit n'arrête rien : `capped` faux.
    let mut enough = SubsystemIntegrator::new(&init, false).unwrap();
    assert_eq!(
        enough.advance_within_limited(&tide, until, steps).unwrap(),
        (steps, false)
    );
}
