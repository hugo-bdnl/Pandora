//! Visiteurs interstellaires réels dans le monde (lot A5a d'E2.2a, EF-38, `docs/physics/evenements-astres.md` § 3.1).
//!
//! L'objet du magasin porte tout ce qui les définit (`pandora_events::visitor`) : la région en tire la loi de force, une
//! partie enregistrée les garde telle qu'elle les a connus, et une partie d'avant n'en a aucun. Le facteur `L/L☉` du
//! primaire est recopié dans les particules après chaque événement ; sans primaire, aucune force.

use std::collections::BTreeMap;

use pandora_data::visitors::{Visitor, VisitorSet};
use pandora_events::is_real_visitor;
use pandora_events::visitor as keys_v;
use pandora_model::emission::LUMINOSITY_SUN_NOMINAL_W;
use pandora_model::{
    CategoryId, DerivedInput, FileDigest, ModelId, Object, ObjectId, PropertyKey, Provenance,
    Quantity, Region, Unit, keys,
};
use pandora_sim::testmass::{NonGravLaw, NonGravity};

use crate::error::WorldError;
use crate::region::nbody::MODEL_ID;
use crate::world::{SOLAR_SYSTEM_REGION, World};

fn value(object: &Object, key: &str) -> f64 {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map_or(0.0, |q| q.value_si)
}

/// La loi de force d'un visiteur réel.
pub(crate) fn law_of(object: &Object) -> Option<NonGravLaw> {
    is_real_visitor(object).then(|| NonGravLaw {
        a1_au_per_d2: value(object, keys_v::NONGRAV_A1),
        a2_au_per_d2: value(object, keys_v::NONGRAV_A2),
        a3_au_per_d2: value(object, keys_v::NONGRAV_A3),
        dt_d: value(object, keys_v::NONGRAV_DT),
        aln: value(object, keys_v::NONGRAV_ALN),
        nm: value(object, keys_v::NONGRAV_NM),
        nn: value(object, keys_v::NONGRAV_NN),
        nk: value(object, keys_v::NONGRAV_NK),
        r0_au: value(object, keys_v::NONGRAV_R0),
    })
}

/// `L/L☉` du primaire : 1 sans luminosité écrite (le Soleil réel), 0 pour un trou noir (luminosité nulle) et sans
/// primaire.
pub(crate) fn scale_of(primary: Option<&Object>) -> f64 {
    primary.map_or(0.0, |o| {
        o.properties
            .get(&PropertyKey::new(keys::LUMINOSITY))
            .map_or(1.0, |q| q.value_si / LUMINOSITY_SUN_NOMINAL_W)
    })
}

/// Forces des visiteurs réels parmi `objects`, pour une région à construire.
pub(crate) fn non_gravity_of<'a>(
    objects: impl Iterator<Item = &'a Object>,
    primary: Option<&Object>,
) -> Vec<(ObjectId, NonGravity)> {
    let scale = scale_of(primary);
    objects
        .filter_map(|o| law_of(o).map(|law| (o.id, NonGravity { law, scale })))
        .collect()
}

/// L'`Object` d'un visiteur dont l'état à l'ancre dérive de l'époque `epoch_tdb_s` (`exact` : aucun calcul).
pub(crate) fn visitor_object(v: &Visitor, epoch_tdb_s: f64, exact: bool) -> Object {
    let states = Provenance::Real {
        source: v.states_source,
    };
    let solution = Provenance::Real {
        source: v.solution_source,
    };
    let state_provenance = if exact {
        states.clone()
    } else {
        Provenance::Derived {
            model: ModelId(MODEL_ID.to_owned()),
            inputs: vec![DerivedInput::SourceState {
                object: v.id,
                epoch_tdb_s,
                source: v.states_source,
            }],
        }
    };
    let s = &v.solution;
    let values: [f64; 19] = [
        s.a1_au_per_d2,
        s.a2_au_per_d2,
        s.a3_au_per_d2,
        s.sigma_a1_au_per_d2,
        s.sigma_a2_au_per_d2,
        s.sigma_a3_au_per_d2,
        s.dt_d,
        s.aln,
        s.nm,
        s.nn,
        s.nk,
        s.r0_au,
        f64::from(s.number),
        s.date_tdb_s,
        s.first_observation_tdb_s,
        s.last_observation_tdb_s,
        v.passage_tdb_s,
        v.passage_distance_m,
        v.uncertainty_rate_m_per_year,
    ];
    let properties: BTreeMap<PropertyKey, Quantity> = keys_v::VISITOR_PROPERTIES
        .iter()
        .zip(values)
        .map(|(&(key, unit), value_si)| {
            // Le passage est calculé sur les états de Horizons, le reste est la solution publiée.
            let provenance = if unit == Unit::M || key == keys_v::PASSAGE_TIME {
                states.clone()
            } else {
                solution.clone()
            };
            let quantity = Quantity {
                value_si,
                unit,
                provenance,
            };
            (PropertyKey::new(key), quantity)
        })
        .collect();
    Object {
        id: v.id,
        category: CategoryId::new(pandora_data::testmasses::TEST_MASS_CATEGORY),
        name: v.name.clone(),
        horizons_id: Some(v.horizons_command.clone()),
        region: SOLAR_SYSTEM_REGION,
        provenance: states,
        state_provenance,
        properties,
    }
}

/// Vrai si le monde qui a ces empreintes a été construit avec les visiteurs.
pub(crate) fn built_with_visitors(digests: &[FileDigest]) -> bool {
    digests
        .iter()
        .any(|d| d.path == pandora_data::visitors::VISITORS_PATH)
}

impl World {
    /// Les visiteurs réels de cette partie, par identifiant. Vide : partie enregistrée avant leur ajout (TX-62), monde
    /// sans eux, ou visiteurs supprimés.
    pub fn real_visitors(&self) -> Vec<ObjectId> {
        self.store
            .iter()
            .filter(|o| is_real_visitor(o))
            .map(|o| o.id)
            .collect()
    }

    /// Facteur `L/L☉` de la force non gravitationnelle de `id` ; `None` : aucune force.
    pub fn non_gravity_scale(&self, id: ObjectId) -> Option<f64> {
        let &(rank, local) = self.index.get(&id)?;
        self.engines[rank].propagator.non_gravity_scale(local)
    }

    /// Recopie dans les régions le facteur `L/L☉` de leur primaire (§ 3.1). Sans visiteur : rien.
    pub(crate) fn sync_non_gravity(&mut self) -> Result<(), WorldError> {
        if !self.store.iter().any(is_real_visitor) {
            return Ok(());
        }
        let primaries: Vec<Option<ObjectId>> =
            self.regions.iter().map(|r: &Region| r.primary).collect();
        for (rank, primary) in primaries.into_iter().enumerate() {
            let scale = scale_of(primary.and_then(|id| self.store.get(id)));
            self.engines[rank].propagator.set_non_gravity_scale(scale)?;
        }
        Ok(())
    }
}

/// Les identifiants des visiteurs du jeu de données, pour les retrouver dans un monde.
pub fn visitor_ids(set: &VisitorSet) -> impl Iterator<Item = ObjectId> + '_ {
    set.visitors.iter().map(|v| v.id)
}
