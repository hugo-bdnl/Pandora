//! Lot 1d d'E1.2, point 6 de `docs/SUIVIS.md` : l'ordre des membres d'un système est figé (hachage D7, noyau `Pairwise` en ordre
//! d'indice).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_member_order_is_the_data_order_with_miranda_last` | l'ordre de `SystemDef::members` est celui de `member_horizons_ids` du fichier brut `data/bodies/subsystems.json` ; Uranus : 701, 702, 703, 704, 705 (Miranda dernière) |

mod e12_1d_common;

use e12_1d_common::real;
use pandora_world::solar_systems::systems_context;

#[test]
fn the_member_order_is_the_data_order_with_miranda_last() {
    let (root, ds) = real();
    // Fichier brut : indépendant du chargeur de `pandora-data`.
    let path = root.dir().join("data/bodies/subsystems.json");
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("subsystems.json"))
            .expect("JSON");
    let raw_systems = raw["systems"].as_array().expect("systèmes");
    let context = systems_context(&ds)
        .expect("contexte")
        .expect("sous-systèmes");
    assert_eq!(
        context.defs.len(),
        5,
        "Jupiter, Saturne, Uranus, Neptune, Pluton"
    );
    let horizons_of = |id| {
        ds.bodies
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.horizons_id.clone())
            .expect("corps")
    };
    for def in &context.defs {
        let raw = raw_systems
            .iter()
            .find(|s| s["barycentre_horizons_id"] == def.barycentre_horizons_id)
            .expect("système du fichier");
        let expected: Vec<String> = raw["member_horizons_ids"]
            .as_array()
            .expect("membres")
            .iter()
            .map(|v| v.as_str().expect("identifiant").to_owned())
            .collect();
        let got: Vec<String> = def.members.iter().map(|m| horizons_of(*m)).collect();
        assert_eq!(got, expected, "{} : ordre des membres", def.name);
        // Le rang d'un membre est son rang dans la liste, la planète étant le rang 0 : c'est l'ordre de `Local::Member`.
        assert_eq!(
            context.member_of(def.planet),
            Some((context.system_of_planet(def.planet).unwrap(), 0))
        );
        for (k, m) in def.members.iter().enumerate() {
            assert_eq!(context.member_of(*m).map(|(_, rank)| rank), Some(k + 1));
        }
    }
    let uranus = context
        .defs
        .iter()
        .find(|d| d.name == "Uranus")
        .expect("Uranus");
    let ids: Vec<String> = uranus.members.iter().map(|m| horizons_of(*m)).collect();
    assert_eq!(
        ids,
        ["701", "702", "703", "704", "705"],
        "Miranda (705) est la dernière"
    );
}
