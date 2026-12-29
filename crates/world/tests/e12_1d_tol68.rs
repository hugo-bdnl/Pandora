//! Lot 1d d'E1.2, CA-106 / TOL-68 : après la dissolution d'un système, les trajectoires du global sont BIT-IDENTIQUES à celles d'une
//! intégration d'un bloc démarrée du même état à `t_d` avec la même reconstruction (même algorithme, même état, même loi de force).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_moon_made_unbound_leaves_the_global_identical_to_a_block_started_from_the_same_state` | (a) Io lancée au double de sa vitesse : rupture `Unbound`, dissolution de Jupiter à `t_d` |
//! | `a_massive_body_entering_a_system_leaves_the_global_identical_to_a_block_started_from_the_same_state` | (b) un corps massif créé à 0,2 au de Jupiter : rupture `Intrusion`, dissolution |
//!
//! La référence est bâtie sans le code des sous-systèmes de Jupiter : une région N-corps dont Jupiter et ses lunes sont des corps
//! massifs ordinaires, aux états absolus de la région dissoute à `t_d`, avec les mêmes termes de figure et de 1PN planète-lune
//! (`Ias15::set_dissolved`). Les quatre autres systèmes restent des barycentres dans les deux régions (le global ne les lit pas) :
//! seuls les objets du global, Jupiter et ses quatre lunes sont comparés.

mod e12_1d_common;

use std::sync::Arc;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{IO, JUPITER, T0_TDB_S};
use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS};
use pandora_sim::subsystem::BlockSystem;
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{MassiveEdit, NBodyRegion, Occurrence, RegionPropagator};
use pandora_world::solar_systems::{SystemBuild, SystemsBuild};
use pandora_world::world::{RegionBody, RegionBuild};

/// Rang du système de Jupiter dans `SystemsContext::defs`.
fn jupiter_rank(build: &RegionBuild) -> usize {
    let systems = build.systems.as_ref().expect("sous-systèmes");
    systems
        .context
        .defs
        .iter()
        .position(|d| d.planet == JUPITER)
        .expect("système de Jupiter")
}

fn bits(s: &StateVector) -> [u64; 6] {
    let (p, v) = (s.position_m, s.velocity_m_per_s);
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

/// Indice massif, dans la région dissoute, de chacun des 26 objets de `build` (dans l'ordre de `build.bodies`) ; `None` pour un
/// membre d'un système resté vivant. `intruder` : un corps massif ajouté avant la dissolution (il tient l'indice massif 14, les
/// lunes de Jupiter viennent après lui).
fn massive_layout(build: &RegionBuild, dissolved: usize, intruder: bool) -> Vec<Option<usize>> {
    let systems = build.systems.as_ref().expect("sous-systèmes");
    let ctx = &systems.context;
    let mut next = 0;
    let mut moons = Vec::new();
    let mut layout = Vec::new();
    for body in &build.bodies {
        match ctx.member_of(body.id) {
            Some((rank, member)) if member > 0 => {
                if rank == dissolved {
                    moons.push(layout.len());
                }
                layout.push(None);
            }
            _ => {
                layout.push(Some(next));
                next += 1;
            }
        }
    }
    let base = next + usize::from(intruder);
    for (k, position) in moons.into_iter().enumerate() {
        layout[position] = Some(base + k);
    }
    layout
}

/// La région de référence : un bloc démarré à `t_d` des états absolus de `dissolved_region` (voir le module).
fn reference_block(
    build: &RegionBuild,
    dissolved_region: &NBodyRegion<Ias15>,
    rank: usize,
    t_d: f64,
    intruder: Option<ObjectId>,
) -> (NBodyRegion<Ias15>, Vec<(usize, usize)>) {
    let systems = build.systems.as_ref().expect("sous-systèmes");
    let ctx = &systems.context;
    let layout = massive_layout(build, rank, intruder.is_some());
    let template = dissolved_region.massive_bodies();
    let state_of = |slot: usize| StateVector {
        position_m: template[slot].position_m,
        velocity_m_per_s: template[slot].velocity_m_per_s,
    };
    // Corps de la référence, dans l'ordre de l'état massif de la région dissoute : 14 du global, l'intrus, puis les lunes de Jupiter.
    let mut bodies: Vec<RegionBody> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new(); // (indice local de la région dissoute, indice local de la référence)
    let mut moons: Vec<RegionBody> = Vec::new();
    let mut moon_locals: Vec<usize> = Vec::new();
    let mut intruder_body = None;
    for (i, body) in build.bodies.iter().enumerate() {
        let Some(slot) = layout[i] else { continue };
        let member = ctx.member_of(body.id);
        let mut b = body.clone();
        b.state = state_of(slot);
        b.gm_m3_per_s2 = template[slot].gm_m3_per_s2;
        b.radius_m = template[slot].radius_m;
        match member {
            Some((r, m)) if r == rank && m > 0 => {
                moons.push(b);
                moon_locals.push(i);
            }
            // Un corps du global, ou la planète du système dissous : comparés. La planète d'un système vivant se lit `r_B + rho`,
            // `rho` venant d'un sous-système que la référence ne reproduit pas : seul son barycentre est comparable (il est le
            // même corps du global dans les deux régions, repris tel quel).
            Some((r, _)) if r != rank => bodies.push(b),
            _ => {
                pairs.push((i, bodies.len()));
                bodies.push(b);
            }
        }
    }
    if let Some(id) = intruder {
        let slot = layout.iter().flatten().count();
        intruder_body = Some(RegionBody {
            id,
            role: DynamicsRole::Massive,
            state: state_of(slot - moons.len()),
            gm_m3_per_s2: template[slot - moons.len()].gm_m3_per_s2,
            radius_m: template[slot - moons.len()].radius_m,
        });
    }
    if let Some(b) = intruder_body {
        pairs.push((build.bodies.len(), bodies.len()));
        bodies.push(b);
    }
    for (b, local) in moons.into_iter().zip(moon_locals) {
        pairs.push((local, bodies.len()));
        bodies.push(b);
    }
    // Les quatre systèmes vivants : barycentre = le corps du global de la région dissoute.
    let live: Vec<SystemBuild> = systems
        .systems
        .iter()
        .filter(|s| s.system != rank)
        .map(|s| {
            let planet = ctx.defs[s.system].planet;
            let index = build
                .bodies
                .iter()
                .position(|b| b.id == planet)
                .expect("planète");
            let slot = layout[index].expect("planète dans le global");
            SystemBuild {
                barycentre: state_of(slot),
                ..s.clone()
            }
        })
        .collect();
    let reference_build = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        t0_tdb_s: t_d,
        grid_epoch_tdb_s: t_d,
        bodies,
        systems: Some(Arc::new(SystemsBuild {
            context: Arc::clone(ctx),
            systems: live,
        })),
        ..build.clone()
    };
    // Jupiter et ses lunes : indices massifs de la référence (celui du corps de Jupiter, puis les lunes en fin d'état).
    let massive_index = |id: ObjectId| {
        reference_build
            .bodies
            .iter()
            .filter(|b| {
                b.role == DynamicsRole::Massive
                    && !matches!(ctx.member_of(b.id), Some((r, m)) if r != rank && m > 0)
            })
            .position(|b| b.id == id)
            .expect("corps massif")
    };
    // Les planètes des systèmes vivants tiennent un indice massif (leur barycentre) : mêmes indices que `massive_index`.
    let def = &ctx.defs[rank];
    let members: Vec<usize> = std::iter::once(def.planet)
        .chain(def.members.iter().copied())
        .map(massive_index)
        .collect();
    let mut integrator = Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .expect("intégrateur");
    pandora_sim::Integrator::set_dissolved(
        &mut integrator,
        vec![BlockSystem {
            model: def.model(),
            members,
        }],
    )
    .expect("système dissous");
    let region = NBodyRegion::new(
        &reference_build,
        integrator,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: reference_build.solar_1pn,
        },
        default_step_params(t_d, DEFAULT_EPS),
        1,
    )
    .expect("région de référence");
    (region, pairs)
}

/// Avance les deux régions jusqu'à chaque instant `t_d + jours` puis compare, pour chaque `(local, local de la référence)`, l'état
/// à cet instant : bit à bit. (Les régions ne gardent que les derniers blocs : on lit à mesure qu'on avance.)
fn assert_identical(
    a: &mut NBodyRegion<Ias15>,
    r: &mut NBodyRegion<Ias15>,
    pairs: &[(usize, usize)],
    t_d: f64,
    after_days: &[f64],
) -> usize {
    let mut compared = 0;
    for days in after_days {
        let t = t_d + days * DAY_S;
        a.advance_to(t).expect("avance");
        r.advance_to(t).expect("avance de la référence");
        for (la, lr) in pairs {
            let (sa, sr) = (
                a.state(*la, t).expect("région"),
                r.state(*lr, t).expect("référence"),
            );
            assert_eq!(
                bits(&sa),
                bits(&sr),
                "local {la} (référence {lr}), +{days} j après t_d"
            );
            compared += 1;
        }
    }
    compared
}

/// Cas (a) : Io au double de sa vitesse relative, non liée ; la région est amenée à `t_d` (point de synchronisation) puis Jupiter est
/// dissous. Rend l'entrée de construction, le rang de Jupiter, `t_d` et la région dissoute.
fn unbound_io_dissolved() -> (RegionBuild, usize, f64, NBodyRegion<Ias15>) {
    let mut build = product_region_build();
    let rank = jupiter_rank(&build);
    let mut systems = (**build.systems.as_ref().expect("sous-systèmes")).clone();
    let io = systems.context.defs[rank]
        .members
        .iter()
        .position(|m| *m == IO)
        .expect("Io")
        + 1;
    for sb in systems.systems.iter_mut().filter(|s| s.system == rank) {
        for c in &mut sb.rho[io].velocity_m_per_s {
            *c *= 2.0;
        }
    }
    build.systems = Some(Arc::new(systems));
    let mut region = concrete_region(&build);
    let breaks = region
        .occurrences_until(T0_TDB_S + 2.0 * DAY_S)
        .expect("balayage");
    let (t_d, system, motif) = breaks
        .iter()
        .find_map(|o| match o {
            Occurrence::HierarchyBreak {
                t_tdb_s,
                system,
                motif,
                ..
            } => Some((*t_tdb_s, *system, *motif)),
            _ => None,
        })
        .expect("une rupture de hiérarchie");
    assert_eq!((system, motif.label()), (rank, "unbound"));
    region.advance_to(t_d).expect("avance jusqu'à la rupture");
    region.dissolve_subsystem(t_d, rank).expect("dissolution");
    (build, rank, t_d, region)
}

#[test]
fn a_moon_made_unbound_leaves_the_global_identical_to_a_block_started_from_the_same_state() {
    let (build, rank, t_d, mut region) = unbound_io_dissolved();
    let (mut reference, pairs) = reference_block(&build, &region, rank, t_d, None);
    let compared = assert_identical(
        &mut region,
        &mut reference,
        &pairs,
        t_d,
        &[0.0, 1.0, 5.0, 15.0, 30.0, 40.0, 100.0, 365.0],
    );
    println!(
        "TOL-68 (a) : {compared} états comparés, tous bit-identiques ({} corps)",
        pairs.len()
    );
    assert_eq!(
        pairs.len(),
        10 + 4,
        "dix corps du global (Jupiter comprise) et ses quatre lunes"
    );
}

/// Bornes de TOL-68 (b), `docs/physics/tolerances.md` : (jours après `t_d`, mètres) pour Jupiter et ses lunes contre la référence
/// indépendante `BlockIntegrator` du banc B0-3.
const TOL68B_BOUNDS: [(f64, f64); 6] = [
    (1.0, 0.01),
    (5.0, 0.1),
    (15.0, 0.1),
    (30.0, 0.1),
    (100.0, 1.0),
    (365.0, 10.0),
];

/// TOL-68 (b), contre la référence INDÉPENDANTE du banc B0-3, `BlockIntegrator` (zonal, figure et 1PN par `add_internal_terms`),
/// démarrée du même état absolu à `t_d` ; Jupiter et ses quatre lunes s'écartent de moins que `TOL68B_BOUNDS`. La loi de force
/// est la même pour un membre sous `R_app` (écart <= 6e-20 m/s2, arrondi : aucun défaut de loi). Deux causes d'écart, toutes deux
/// attendues (revue m3, astrophysicien, `docs/physics/tolerances.md`, commit `59f5ada`) :
/// - le zonal est éteint au-delà de `1,25 R_app` dans le global alors qu'il est appliqué partout dans le bloc (écart de domaine,
///   2e-14 m/s2 à + 75 j pour Io lancée, ~1,4 m à + 365 j) ;
/// - la troncature d'IAS15 à ε = 1e-9 avec deux suites de pas différentes (le global coupe ses pas aux cibles et limite aux
///   rencontres, le bloc fait des pas naturels) : écarts d'accélération d'environ 3e-15 m/s2, croissance en t2.
///
/// Rend le rapport des pires écarts.
fn assert_within_tol68b_of_block(
    build: &RegionBuild,
    rank: usize,
    t_d: f64,
    region: &mut NBodyRegion<Ias15>,
) -> String {
    let layout = massive_layout(build, rank, false);
    let def = &build.systems.as_ref().expect("sous-systèmes").context.defs[rank];
    let bodies: Vec<usize> = std::iter::once(def.planet)
        .chain(def.members.iter().copied())
        .map(|id| build.bodies.iter().position(|b| b.id == id).expect("corps"))
        .collect();
    let slots: Vec<usize> = bodies
        .iter()
        .map(|&i| layout[i].expect("corps dans l'état dissous"))
        .collect();
    let initial = pandora_sim::State {
        t_tdb_s: t_d,
        bodies: region.massive_bodies().to_vec(),
    };
    let mut block = pandora_sim::subsystem::BlockIntegrator::new(
        &initial,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: build.solar_1pn,
        },
        vec![BlockSystem {
            model: def.model(),
            members: slots.clone(),
        }],
        DEFAULT_EPS,
    )
    .expect("référence B0-3");
    let mut report = String::new();
    for (days, bound_m) in TOL68B_BOUNDS {
        let t = t_d + days * DAY_S;
        region.advance_to(t).expect("avance");
        block.advance_past(t).expect("avance du bloc");
        let (pos, _) = block.state_at(t).expect("état du bloc");
        let mut worst_m = 0.0_f64;
        for (&body, &slot) in bodies.iter().zip(&slots) {
            let s = region.state(body, t).expect("région");
            let d = (0..3)
                .map(|c| {
                    let e = s.position_m[c] - pos[slot][c];
                    e * e
                })
                .sum::<f64>()
                .sqrt();
            worst_m = worst_m.max(d);
        }
        report += &format!(
            "+{days} j : pire écart {worst_m:.3e} m (borne {bound_m} m)
"
        );
        assert!(
            worst_m <= bound_m,
            "+{days} j : {worst_m} m > {bound_m} m
{report}"
        );
    }
    report
}

/// TOL-68 (b), cas lancé : Io au double de sa vitesse, dissolution à la rupture `Unbound`.
#[test]
fn the_dissolved_region_stays_within_tol68b_of_the_independent_b0_block_reference() {
    let (build, rank, t_d, mut region) = unbound_io_dissolved();
    let report = assert_within_tol68b_of_block(&build, rank, t_d, &mut region);
    println!(
        "TOL-68 (b), référence B0-3 indépendante :
{report}"
    );
}

/// TOL-68 (b), cas lié : dissolution forcée à `T0 + 2 j`, sans lune lancée (la troncature d'IAS15 seule, sans écart de domaine ;
/// mesuré par l'astrophysicien : Io 2,81 m, Europe 0,61 m à + 365 j).
#[test]
fn a_forced_dissolution_of_a_bound_system_stays_within_tol68b_of_the_independent_b0_block_reference()
 {
    let build = product_region_build();
    let rank = jupiter_rank(&build);
    let mut region = concrete_region(&build);
    let t_d = T0_TDB_S + 2.0 * DAY_S;
    region.advance_to(t_d).expect("avance jusqu'à T0 + 2 j");
    region.dissolve_subsystem(t_d, rank).expect("dissolution");
    let report = assert_within_tol68b_of_block(&build, rank, t_d, &mut region);
    println!(
        "TOL-68 (b), cas lié, dissolution forcée à T0 + 2 j :
{report}"
    );
}

#[test]
fn a_massive_body_entering_a_system_leaves_the_global_identical_to_a_block_started_from_the_same_state()
 {
    let build = product_region_build();
    let rank = jupiter_rank(&build);
    let mut region = concrete_region(&build);
    let t_e = T0_TDB_S + 3.0 * DAY_S;
    region.advance_to(t_e).expect("avance");
    // Un corps massif (GM d'un petit astéroïde) créé à 0,2 au de Jupiter, en orbite circulaire autour d'elle : à l'intérieur de
    // sa sphère de Hill (0,36 au), donc `Intrusion` à la fin du pas suivant du système.
    let jupiter = region.state(6, t_e).expect("Jupiter");
    let gm = 1.0e15;
    let (d, v) = (0.2 * AU_M, (1.266_865_3e17_f64 / (0.2 * AU_M)).sqrt());
    let intruder = BodyState {
        position_m: [
            jupiter.position_m[0] + d,
            jupiter.position_m[1],
            jupiter.position_m[2],
        ],
        velocity_m_per_s: [
            jupiter.velocity_m_per_s[0],
            jupiter.velocity_m_per_s[1] + v,
            jupiter.velocity_m_per_s[2],
        ],
        gm_m3_per_s2: gm,
        radius_m: 1.0e4,
    };
    region
        .apply_massive(t_e, &[MassiveEdit::Add { body: intruder }])
        .expect("ajout");
    let breaks = region
        .occurrences_until(t_e + 2.0 * DAY_S)
        .expect("balayage");
    let (t_d, system, motif) = breaks
        .iter()
        .find_map(|o| match o {
            Occurrence::HierarchyBreak {
                t_tdb_s,
                system,
                motif,
                ..
            } => Some((*t_tdb_s, *system, *motif)),
            _ => None,
        })
        .expect("une rupture de hiérarchie");
    assert_eq!((system, motif.label()), (rank, "intrusion"));
    assert!(t_d >= t_e);
    // Comme le monde : la région est amenée à `t_d` (point de synchronisation), puis coupée et dissoute.
    region.advance_to(t_d).expect("avance jusqu'à la rupture");
    region.dissolve_subsystem(t_d, rank).expect("dissolution");
    let id = ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID);
    let (mut reference, pairs) = reference_block(&build, &region, rank, t_d, Some(id));
    let compared = assert_identical(
        &mut region,
        &mut reference,
        &pairs,
        t_d,
        &[0.0, 1.0, 5.0, 15.0, 30.0, 40.0, 100.0, 365.0],
    );
    println!(
        "TOL-68 (b) : rupture {} à t_e + {:.0} s ; {compared} états comparés, tous bit-identiques ({} corps)",
        motif.label(),
        t_d - t_e,
        pairs.len()
    );
}
