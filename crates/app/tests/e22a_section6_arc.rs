//! CA-253 (lot A6 d'E2.2a) : TX-57 « hors de l'arc observé » n'est pas dit dans l'arc. Au 2026-01-01, 3I/ATLAS est dans son
//! arc (2025-10-03 à 2026-10-16, `data/visitors/visitors.json`) et 2I/Borisov n'y est plus (2019-02-24 à 2020-09-30).

mod support;

use pandora_data::visitors::FIRST_VISITOR_OBJECT_ID;
use pandora_i18n::{Catalog, Lang};
use pandora_model::ObjectId;
use pandora_ui::panels::inspector::rows;
use support::{Fixture, Scene};

const BORISOV: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID + 1);
const ATLAS: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID + 2);

#[test]
fn tx57_is_said_outside_the_observed_arc_only() {
    let fx = Fixture::load_with_visitors();
    let world = fx.world(false);
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        let recomputed = c.tr("ui-visitor-recomputed", &[]);
        for (id, expected) in [(ATLAS, false), (BORISOV, true)] {
            let scene = Scene::of_world(&fx, &world, Some(id));
            let model = rows(&scene.view(Some(id)), &c).expect("fiche");
            assert_eq!(
                model.visitor.contains(&recomputed),
                expected,
                "{lang:?} {id:?} : {:?}",
                model.visitor
            );
        }
    }
}
