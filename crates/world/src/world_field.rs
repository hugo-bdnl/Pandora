//! Lectures de cohérence du champ massif (lot P5b, evenements-corps-massifs.md § 6.2, T15) et instant lisible des
//! propagateurs : méthodes de [`World`], fichier séparé de `world.rs` (lot P6c2, limite de 800 lignes).

use pandora_model::{DynamicsRole, keys};

use crate::error::WorldError;
use crate::region::invalid;
use crate::world::World;

impl World {
    /// Plus ancien instant lisible dans tous les propagateurs (`publish`, `state_at`) : `t_e` du dernier événement massif
    /// tant que les sorties denses d'avant la coupe sont abandonnées (ADR-0021/0022). L'hôte ramène l'horloge de
    /// simulation à cet instant quand un événement massif vient d'être appliqué. `None` : pas de limite.
    pub fn earliest_readable_tdb_s(&self) -> Option<f64> {
        // Une région créée ne borne pas les lectures d'avant sa naissance : elle y est omise (ADR-0030).
        let births = self.region_births();
        self.engines
            .iter()
            .zip(self.regions.iter())
            .filter_map(|(e, region)| {
                e.propagator
                    .earliest_readable_tdb_s()
                    .filter(|t| births.get(&region.id).is_none_or(|born| t > born))
            })
            .max_by(f64::total_cmp)
    }

    /// Contrôle de cohérence du champ massif (evenements-corps-massifs.md § 6.2, T15), à faire après chaque événement
    /// massif et chaque restauration : pour chaque région N-corps, l'état de l'intégrateur, la table du propagateur et
    /// le gabarit sont égaux bit à bit entre eux et au magasin (`gm`, `radius` de chaque corps massif, dans l'ordre des
    /// indices locaux), le primaire de la table est celui de la région et le 1PN n'est actif qu'avec un primaire.
    ///
    /// # Errors
    /// `Sim(Invalid)` nommant la première incohérence.
    pub fn check_field_consistency(&self) -> Result<(), WorldError> {
        for (rank, engine) in self.engines.iter().enumerate() {
            let Some(report) = engine.propagator.field_report() else {
                continue;
            };
            let bits = |v: &[(f64, f64)]| -> Vec<(u64, u64)> {
                v.iter().map(|(a, b)| (a.to_bits(), b.to_bits())).collect()
            };
            let stored: Vec<(f64, f64)> = engine
                .locals
                .iter()
                .filter_map(|id| self.store.get(*id))
                .filter(|o| {
                    self.categories
                        .get(&o.category)
                        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
                })
                .map(|o| {
                    let q = |k: &str| {
                        o.properties
                            .get(&pandora_model::PropertyKey::new(k))
                            .map_or(0.0, |q| q.value_si)
                    };
                    (q(keys::GM), q(keys::RADIUS))
                })
                .collect();
            let first_massive = engine.locals.iter().position(|id| {
                self.store.get(*id).is_some_and(|o| {
                    self.categories
                        .get(&o.category)
                        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
                })
            });
            let primary_ok = match (self.regions[rank].primary, report.primary) {
                (None, None) => true,
                (Some(id), Some(i)) => {
                    engine.locals.get(first_massive.unwrap_or(0) + i) == Some(&id)
                }
                _ => false,
            };
            let same = bits(&report.state) == bits(&report.table)
                && bits(&report.state) == bits(&report.template)
                && bits(&report.state) == bits(&stored)
                && primary_ok
                && report.table_1pn == report.forces_1pn
                && (!report.table_1pn || report.primary.is_some());
            if !same {
                return Err(invalid(format!(
                    "région {} : champ massif incohérent entre l'état, la table du propagateur, le gabarit et le magasin",
                    self.regions[rank].id.0
                )));
            }
        }
        Ok(())
    }
}
