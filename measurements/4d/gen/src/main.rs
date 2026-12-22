//! Scènes des captures du lot 4d (CA-123) : l'état PUBLIÉ du monde du produit, avancé par sa physique jusqu'à l'instant de chaque
//! capture, écrit en texte. Aucune orbite de substitution : le monde part de ses états initiaux (éphémérides JPL du jeu de données)
//! à `start`, avance par l'intégrateur du produit jusqu'à `target`, puis `World::publish` donne les positions et les orientations
//! dessinées (le pont `pandora_app::bridge` leur ajoute matériaux et formes aplaties, comme le produit). Le temps de lumière des
//! ombres est celui de la vue de publication (`PublishView::retarded_positions_into`, `crates/app/src/light_time.rs`) : pour
//! chaque récepteur (corps dessiné) la position retardée du Soleil et de chaque occultant.
//!
//! Usage : `pandora-4d-scenes <racine du dépôt> <dossier de sortie>`. Le rendu ne lit que ces fichiers
//! (`crates/render/tests/e12_4d_*.rs`) : il n'a besoin ni du monde ni de `data/` sauf le catalogue d'étoiles.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_coords::UniversePos;
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, SolarBuild, World, WorldConfig, tdb_s_to_utc};

/// Une capture : nom, instant de départ du monde (1er janvier de l'année, le T0 du produit pour 2026) et instant visé (TDB).
struct Capture {
    name: &'static str,
    start: (i32, u32, u32),
    target: (i32, u32, u32, u32, u32, u32),
}

const CAPTURES: [Capture; 6] = [
    Capture { name: "a_solar_eclipse", start: (2026, 1, 1), target: (2026, 8, 12, 17, 47, 5) },
    Capture { name: "b_lunar_eclipse", start: (2026, 1, 1), target: (2026, 3, 3, 11, 34, 52) },
    Capture { name: "c_io_shadow", start: (2026, 1, 1), target: (2026, 1, 13, 4, 19, 0) },
    Capture { name: "d_saturn_rings", start: (2026, 1, 1), target: (2026, 7, 1, 0, 0, 0) },
    Capture { name: "e_charon_shadow", start: (1988, 1, 1), target: (1988, 1, 7, 1, 20, 0) },
    // Variante de (e) si l'événement de 1988 est invalidé : 2026-01-01 00:00 TDB (T0 du produit, aucune avance).
    Capture { name: "e_variant_2026", start: (2026, 1, 1), target: (2026, 1, 1, 0, 0, 0) },
];
/// Scène des six captures CA-60 (E1.1) rejouées avec les corps du produit : T0 = 2026-01-01 00:00 TDB, aucune avance.
const CA60: Capture = Capture { name: "ca60_t0", start: (2026, 1, 1), target: (2026, 1, 1, 0, 0, 0) };

/// Jours depuis 2000-01-01 pour une date civile grégorienne (algorithme de H. Hinnant).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 - 10_957
}

/// Secondes TDB depuis J2000 (2000-01-01 12:00 TDB) d'une date civile exprimée en TDB.
fn tdb_s(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> f64 {
    (days_from_civil(y, mo, d) as f64 - 0.5) * 86_400.0 + f64::from(h * 3600 + mi * 60 + s)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(root), Some(out)) = (args.next(), args.next()) else {
        eprintln!("usage : pandora-4d-scenes <racine du dépôt> <dossier de sortie>");
        std::process::exit(2);
    };
    let only: Vec<String> = args.collect();
    let data_root = pandora_data::locate_root(Some(Path::new(&root)), Path::new(".")).expect("racine des données");
    let data = Arc::new(pandora_data::load(&data_root).expect("données"));
    let registries = Arc::new(pandora_content::builtin().expect("registres"));
    let shapes = ShapeTable::from_data(&data);
    std::fs::create_dir_all(&out).expect("dossier de sortie");
    for capture in CAPTURES.iter().chain([&CA60]) {
        if !only.is_empty() && !only.iter().any(|n| n == capture.name) {
            continue;
        }
        let t0 = tdb_s(capture.start.0, capture.start.1, capture.start.2, 0, 0, 0);
        let (y, mo, d, h, mi, s) = capture.target;
        let t = tdb_s(y, mo, d, h, mi, s);
        let started = std::time::Instant::now();
        let build = SolarBuild {
            root: &data_root,
            ds: &data,
            test_masses: None,
            origin: solar_system_origin(),
            cfg: WorldConfig { snapshot_policy: SnapshotPolicy::default(), threads: 1 },
        };
        let mut world = World::new_solar(Arc::clone(&registries), &build, t0, &mut |_| {}).expect("monde");
        if t > t0 {
            world.advance_to(t).expect("avance du monde");
        }
        assert_eq!(world.time_tdb_s().to_bits(), t.to_bits(), "le monde doit être exactement à l'instant visé");
        let mut state = FrameState { t_tdb_s: t, objects: Vec::new(), test_mass_positions: Vec::new(), fidelity_by_region: Vec::new() };
        world.publish(t, &mut state).expect("publication");
        let view = world.publication_view().expect("vue de publication");
        let text = scene_text(capture, t0, &state, &shapes, &view);
        let path = Path::new(&out).join(format!("{}.scene", capture.name));
        std::fs::write(&path, text).expect("écriture");
        eprintln!("{} : {} objets, {:.1} s -> {}", capture.name, state.objects.len(), started.elapsed().as_secs_f64(), path.display());
    }
}

fn scene_text(capture: &Capture, t0: f64, state: &FrameState, shapes: &ShapeTable, view: &pandora_world::PublishView) -> String {
    let origin = solar_system_origin();
    let rel = |p: UniversePos| UniversePos::delta_m(origin, p).to_array();
    let bridged = bridge(state, shapes);
    let utc = tdb_s_to_utc(state.t_tdb_s).expect("UTC");
    let mut s = String::new();
    let w = &mut s;
    writeln!(w, "# Scène {} : état publié par le monde du produit (generateur : measurements/4d/gen).", capture.name).unwrap();
    writeln!(w, "# Positions en m relativement à l'origine du système solaire (barycentre, axes ICRF), comme `pos()` des tests de rendu.").unwrap();
    writeln!(w, "scene {}", capture.name).unwrap();
    writeln!(w, "start_tdb_s {t0:?}").unwrap();
    writeln!(w, "t_tdb_s {:?}", state.t_tdb_s).unwrap();
    writeln!(w, "utc {:04}-{:02}-{:02}T{:02}:{:02}:{:06.3}", utc.year, utc.month, utc.day, utc.hour, utc.minute, utc.second).unwrap();
    let sun = rel(bridged.sun);
    writeln!(w, "sun {:?} {:?} {:?}", sun[0], sun[1], sun[2]).unwrap();
    // Objets de la frame, dans l'ordre de `bridge` (clé = identifiant d'objet).
    for body in &bridged.bodies {
        let p = rel(body.position);
        let q = body.orientation;
        let shape = body.shape.map_or_else(|| "-".to_owned(), |sh| format!("{:?} {:?}", sh.equatorial_m, sh.polar_ratio));
        let name = state
            .objects
            .iter()
            .find(|o| o.id.0 == body.key)
            .and_then(|o| o.horizons_id.clone())
            .unwrap_or_else(|| "-".into());
        writeln!(
            w,
            "body {} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {shape}",
            body.key, body.material.0, name, body.radius_m, q.x, q.y, q.z, q.w, p[0], p[1], p[2],
        )
        .unwrap();
    }
    // Temps de lumière : pour chaque récepteur, Soleil et occultants retardés (positions retardées = `PublishView`).
    let sun_id = state.objects.iter().find(|o| o.category.0 == "star").map(|o| o.id).expect("étoile");
    let mut out = Vec::new();
    for recv in &bridged.bodies {
        // Lecture impossible (instant retardé avant le début de la vue : T0 exactement) : aucune ligne, le rendu prend la position
        // géométrique pour la paire, comme le produit (`ViewLight`, repli compté).
        if view.retarded_positions_into(recv.position, state.t_tdb_s, &[sun_id], &mut out).is_ok() {
            let p = rel(out[0].position);
            writeln!(w, "lt_sun {} {:?} {:?} {:?} {:?}", recv.key, p[0], p[1], p[2], out[0].light_time_s).unwrap();
        }
        for occ in &bridged.bodies {
            if occ.key == recv.key {
                continue;
            }
            if view.retarded_positions_into(recv.position, state.t_tdb_s, &[ObjectId(occ.key)], &mut out).is_ok() {
                let p = rel(out[0].position);
                writeln!(w, "lt_body {} {} {:?} {:?} {:?}", recv.key, occ.key, p[0], p[1], p[2]).unwrap();
            }
        }
    }
    s
}
