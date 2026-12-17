//! Lot 3g d'E1.2 (D136) : coût par image de l'orientation publiée, et tampon de sortie réutilisé (aucune allocation de plus).
//!
//! Aucun `unsafe` dans le dépôt (CA-03) : pas d'allocateur compteur ; la preuve d'absence d'allocation porte sur le tampon de sortie
//! (pointeur et capacité de `FrameState::objects` stables sur 2 000 images) et sur le code (`orientation_at` ne manipule que des
//! tableaux de pile et des tranches du modèle).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_orientation_of_26_bodies_costs_little_per_frame` | 26 modèles de pôle + `W` + quaternion : < 1 % du budget d'une image à 60 Hz ; coût de `publish` mesuré |

mod e12_1d_common;

use std::time::Instant;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_sim::constants::DAY_S;
use pandora_world::FrameState;
use pandora_world::orientation::{OrientationTable, orientation_at};

/// Budget d'une image à 60 Hz, s.
const FRAME_BUDGET_S: f64 = 1.0 / 60.0;
const FRAMES: usize = 2_000;

#[test]
fn the_orientation_of_26_bodies_costs_little_per_frame() {
    let mut world = product_world(true, false, 1);
    world.advance_to(T0_TDB_S + 10.0 * DAY_S).expect("avance");
    let (_, ds) = e12_1d_common::real();
    let table = OrientationTable::from_dataset(&ds).expect("table");
    assert_eq!(table.len(), 26);
    let poles: Vec<_> = ds
        .subsystems
        .as_ref()
        .expect("subsystems.json")
        .poles()
        .into_iter()
        .map(|(h, _)| table.get(h).expect("modèle").clone())
        .collect();

    // Orientation seule : 26 corps, instants distincts à chaque image (pas de mémoïsation possible).
    let begin = Instant::now();
    let mut sink = 0.0;
    for frame in 0..FRAMES {
        let t = T0_TDB_S + 5.0 * DAY_S + frame as f64 * 16.7e-3 * 86_400.0;
        for pole in &poles {
            sink += orientation_at(pole, t).w;
        }
    }
    let orientation_s = begin.elapsed().as_secs_f64() / FRAMES as f64;
    assert!(sink.is_finite());

    // `publish` complet (26 corps, positions et orientations), tampon de sortie réutilisé.
    let mut out = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    world
        .publish(T0_TDB_S + 5.0 * DAY_S, &mut out)
        .expect("première image");
    let (pointer, capacity) = (out.objects.as_ptr(), out.objects.capacity());
    let begin = Instant::now();
    for frame in 0..FRAMES {
        let t = T0_TDB_S + 5.0 * DAY_S + frame as f64 * 16.7e-3 * 86_400.0 / 100.0;
        world.publish(t, &mut out).expect("image");
        assert_eq!(
            out.objects.as_ptr(),
            pointer,
            "image {frame} : tampon déplacé"
        );
        assert_eq!(
            out.objects.capacity(),
            capacity,
            "image {frame} : capacité changée"
        );
    }
    let publish_s = begin.elapsed().as_secs_f64() / FRAMES as f64;
    println!(
        "orientation de 26 corps : {:.1} us par image ; publish complet : {:.1} us par image ({:.3} % du budget à 60 Hz pour l'orientation)",
        orientation_s * 1.0e6,
        publish_s * 1.0e6,
        100.0 * orientation_s / FRAME_BUDGET_S
    );
    assert!(
        orientation_s < 0.01 * FRAME_BUDGET_S,
        "{:.1} us par image",
        orientation_s * 1.0e6
    );
}
