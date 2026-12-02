//! Lot 1e d'E1.2, M2 de la revue : la lecture retardée réutilise le tampon de sortie en régime établi (EF-04b (3), CA-122 volet CPU).
//!
//! Aucun `unsafe` dans le dépôt (CA-03) : pas d'allocateur compteur ; la preuve porte sur le tampon de sortie.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_retarded_read_of_the_26_bodies_reuses_its_output_buffer` | 26 corps : pointeur et capacité de `out` stables sur 200 appels, mêmes bits |
//!
//! Ce que cette preuve ne couvre plus : les allocations internes à `retarded_positions_into` (vecteurs temporaires, tas dans la
//! vue) ne sont plus comptées ; seule la croissance du tampon de sortie fourni par l'appelant est exclue.

mod e12_1d_common;

use e12_1d_common::{JUPITER, T0_TDB_S, product_world};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;

#[test]
fn the_retarded_read_of_the_26_bodies_reuses_its_output_buffer() {
    let mut world = product_world(true, false, 1);
    world.advance_to(T0_TDB_S + 40.0 * DAY_S).expect("avance");
    let view = world.publication_view().expect("vue de publication");
    let at = T0_TDB_S + 30.0 * DAY_S;
    let receiver = view.state_at(JUPITER, at).expect("Jupiter").position;
    let ids: Vec<ObjectId> = world.objects().iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 26);
    let mut out = Vec::with_capacity(ids.len());
    view.retarded_positions_into(receiver, at, &ids, &mut out)
        .expect("premier appel");
    let first = out.clone();
    let (pointer, capacity) = (out.as_ptr(), out.capacity());
    for call in 0..200 {
        view.retarded_positions_into(receiver, at, &ids, &mut out)
            .expect("appel suivant");
        assert_eq!(out.as_ptr(), pointer, "appel {call} : tampon déplacé");
        assert_eq!(out.capacity(), capacity, "appel {call} : capacité changée");
        assert_eq!(out, first, "appel {call} : mêmes bits");
    }
}
