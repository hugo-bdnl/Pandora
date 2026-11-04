//! Constructeur de production du monde du système solaire AVEC ses masses-tests (lot P4b).
//!
//! Un seul chemin de construction, partagé par le démarrage du produit (`World::new_solar`) et par le saut de date
//! (`World::jump_to`, EF-07) : [`initial_conditions`] pour les 14 corps massifs, puis `derive_test_mass_states` (époque
//! de départ du § 3.2 de `masses-tests-donnees.md`, propagation du schéma de production, ADR-0009) pour les
//! masses-tests de l'index. Le jeu (échantillon ou jeu complet, ADR-0019 point 4) est choisi par l'APPELANT, qui
//! journalise et affiche le repli : ce module ne lit que l'index qu'on lui donne et ne rend jamais un monde sans
//! masse-test quand un index est donné (index vide, fichier manquant ou altéré : erreur).
//!
//! Les `Object` masses-tests (décision P4b, ADR-0011 et ADR-0012) : identifiant, nom et commande Horizons de l'index ;
//! catégorie [`TEST_MASS_CATEGORY`] ; région du système solaire ; aucune grandeur (le GM publié par SBDB reste dans
//! l'index jusqu'à ce que la catégorie `test_mass` de `content` déclare cette propriété, lots P5/P6 : la masse d'une
//! masse-test n'entre dans aucune force, ADR-0008) ; `provenance` de l'objet toujours `Real { source }` (l'objet du
//! catalogue reste réel quelle que soit la date, comme les corps massifs, `initial.rs`) ; `state_provenance` `Real`
//! quand l'état est celui de Horizons à l'ancre, `Derived` du modèle de la région N-corps sinon, avec pour entrée
//! l'état de l'objet (`QuantityRef { object, key: keys::STATE }`, ADR-0012). L'époque de départ E de la dérivation
//! (`DerivedTestMass::start_epoch_tdb_s`) ne s'exprime pas dans `QuantityRef` : elle n'est pas consignée dans l'objet,
//! décision de modèle en attente (solution-architect). À raccorder dans `test_mass_object`.

use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_data::testmasses::{TEST_MASS_CATEGORY, TestMassEntry, TestMassIndex, load_year};
use pandora_data::{DataRoot, DataSet, InitialConditions, calendar, initial_conditions};
use pandora_model::{CategoryId, ModelId, Object, PropertyKey, Provenance, QuantityRef, keys};

use crate::error::WorldError;
use crate::region::invalid;
use crate::region::nbody::MODEL_ID;
use crate::region::testmass_start::{DerivedTestMass, derive_from_year};
use crate::world::{SOLAR_SYSTEM_REGION, WorldConfig};

/// Ce qu'il faut pour (re)construire le monde du système solaire à une date : données, jeu de masses-tests, origine
/// de la région et configuration. Le même `SolarBuild` sert au démarrage et à chaque saut.
#[derive(Clone)]
pub struct SolarBuild<'a> {
    pub root: &'a DataRoot,
    pub ds: &'a DataSet,
    /// Index du jeu de masses-tests à charger (`None` : monde à 14 corps massifs, sans masse-test). Conservé par le
    /// monde pour que `jump_to` recrée les masses-tests à la date cible.
    pub test_masses: Option<Arc<TestMassIndex>>,
    pub origin: UniversePos,
    pub cfg: WorldConfig,
}

/// L'`Object` d'une masse-test de l'index, dont l'état à l'ancre est `derived`.
pub fn test_mass_object(entry: &TestMassEntry, derived: &DerivedTestMass) -> Object {
    let real = Provenance::Real {
        source: entry.source,
    };
    let state_provenance = if derived.exact {
        real.clone()
    } else {
        Provenance::Derived {
            model: ModelId(MODEL_ID.to_owned()),
            inputs: vec![QuantityRef {
                object: entry.id,
                key: PropertyKey::new(keys::STATE),
            }],
        }
    };
    Object {
        id: entry.id,
        category: CategoryId::new(TEST_MASS_CATEGORY),
        name: entry.name.clone(),
        horizons_id: Some(entry.horizons_command.clone()),
        region: SOLAR_SYSTEM_REGION,
        provenance: real,
        state_provenance,
        properties: Default::default(),
    }
}

/// Conditions initiales à `t0_tdb_s` : les 14 corps massifs (grille Horizons, [`initial_conditions`]) puis, si `index`
/// est donné, ses masses-tests dans l'ordre de l'index (ids croissants), dérivées à l'ancre. `threads` : fragments de
/// la propagation des masses-tests (le résultat n'en dépend pas, ENF-08). Les empreintes de l'index et du fichier de
/// l'année s'ajoutent à `digests` (ADR-0019 : une autre génération du jeu est détectable).
///
/// `progress(f)` : 0 au début, puis fraction des groupes d'époque de départ propagés (le travail dominant), 1 à la fin
/// de la dérivation ; croissante. L'assemblage du monde qui suit (intégration du massif de l'ancre à T0, moins d'un
/// jour) n'est pas compté : `World::new_solar_with_categories` rappelle 1 une fois le monde construit.
///
/// # Errors
/// Date hors plage, données illisibles ou altérées (`WorldError::Data`), index sans masse-test, objet sans époque de
/// départ admissible, échec de la propagation.
pub fn solar_initial_conditions(
    root: &DataRoot,
    ds: &DataSet,
    index: Option<&TestMassIndex>,
    t0_tdb_s: f64,
    threads: usize,
    progress: &mut dyn FnMut(f64),
) -> Result<InitialConditions, WorldError> {
    let mut init = initial_conditions(root, ds, t0_tdb_s).map_err(WorldError::Data)?;
    let Some(index) = index else {
        progress(0.0);
        progress(1.0);
        return Ok(init);
    };
    if index.entries.is_empty() {
        return Err(invalid(format!(
            "jeu de masses-tests « {} » sans aucun objet",
            index.set.as_str()
        )));
    }
    let year =
        load_year(root, calendar::year_of_tdb_s(init.t0_tdb_s), index).map_err(WorldError::Data)?;
    let derived = derive_from_year(root, ds, index, &init, &year, threads, progress)?;
    for (entry, d) in index.entries.iter().zip(&derived) {
        if entry.id != d.id {
            return Err(invalid("états dérivés dans un autre ordre que l'index"));
        }
        init.objects.push((test_mass_object(entry, d), d.state));
    }
    init.digests.push(index.digest.clone());
    init.digests.push(year.digest);
    Ok(init)
}
