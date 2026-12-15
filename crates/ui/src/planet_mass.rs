//! Masse de la planète seule (EF-02 (3), EF-10, CA-130 et CA-131, lot 3a d'E1.2).
//!
//! La dynamique emploie le GM effectif de la planète (planète et lunes repliées, `lunes-et-aplatissement.md` § 4.1), que
//! porte l'`Object`. Le panneau affiche le GM de la planète seule, avec sa propre source : `BodyRecord::gm_display_m3_per_s2`,
//! que l'objet n'a pas. Cette table, lue une fois dans les données par l'hôte, le fournit à l'interface (`UiView`).

use std::collections::BTreeMap;

use pandora_data::DataSet;
use pandora_model::{ObjectId, Quantity};

/// Lunes comprises dans le GM effectif d'une planète sans enregistrement `folded` : Mars (Phobos et Déimos, GM système de
/// DE440, `constantes.md` ligne « Mars (dynamique) »). shortcut: la liste n'est pas dans `subsystems.json`, à y
/// porter (champ du système) pour supprimer cette table.
const UNLISTED_INCLUDED_MOONS: &[(&str, &[&str])] = &[("499", &["401", "402"])];

/// Masse d'une planète dont la dynamique emploie un GM différent de celui de la planète seule.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanetMass {
    /// GM de la dynamique, m3/s2 : sert à reconnaître l'objet intact (une valeur modifiée par un événement le quitte).
    pub effective_gm_m3_per_s2: f64,
    /// GM de la planète seule (`Real`, source propre).
    pub alone: Quantity,
    /// Numéros Horizons des lunes comprises dans le GM effectif, non simulées à part.
    pub included_moons: Vec<String>,
}

pub type PlanetMasses = BTreeMap<ObjectId, PlanetMass>;

/// Les planètes dont le GM affiché diffère du GM dynamique (Jupiter à Neptune, Mars) ; Terre, Pluton, lunes : absentes.
pub fn planet_masses(ds: &DataSet) -> PlanetMasses {
    ds.bodies
        .iter()
        .filter_map(|body| {
            let alone = body.gm_display_m3_per_s2.clone()?;
            let mut included: Vec<String> = ds
                .systems
                .iter()
                .filter(|s| s.planet == body.id)
                .flat_map(|s| s.folded.iter().map(|f| f.horizons_id.clone()))
                .collect();
            if included.is_empty() {
                included = UNLISTED_INCLUDED_MOONS
                    .iter()
                    .filter(|(planet, _)| *planet == body.horizons_id)
                    .flat_map(|(_, moons)| moons.iter().map(|m| (*m).to_owned()))
                    .collect();
            }
            Some((
                body.id,
                PlanetMass {
                    effective_gm_m3_per_s2: body.gm_m3_per_s2.value_si,
                    alone,
                    included_moons: included,
                },
            ))
        })
        .collect()
}
