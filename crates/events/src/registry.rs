//! Registre des types d'événements et contexte d'application (ADR-0005), lot P5.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_model::{CategoryRegistry, ObjectId, ObjectStore, Region, RegionId, StateVector};

use crate::aim::AimQuery;
use crate::change::EventOutcome;
use crate::envelope::EventKind;
use crate::error::EventError;
use crate::system::{SystemMarks, SystemReporter};
use crate::tidal::TidalPolicy;

pub struct EventContext<'a> {
    pub t_tdb_s: f64,
    pub event: pandora_model::EventId,
    pub objects: &'a ObjectStore,
    /// États (repère local de la région de l'objet) à `t_tdb_s`.
    pub states: &'a dyn StateLookup,
    pub categories: &'a CategoryRegistry,
    pub first_runtime_object_id: u64,
    pub known_message_keys: &'a [&'a str],
}

pub trait StateLookup {
    fn state(&self, id: ObjectId) -> Option<StateVector>;

    /// État initial d'un projectile visé (EF-23, ADR-0023 point 5), dans le repère local de la région de la cible, à
    /// `ctx.t_tdb_s`. Défaut : [`EventError::AimUnavailable`] (aucun implémenteur existant n'est cassé).
    ///
    /// # Errors
    /// `AimUnavailable` sans bac à sable ; `AimFailed` si la visée n'aboutit pas (motif en clair).
    fn aimed_state(&self, query: &AimQuery) -> Result<StateVector, EventError> {
        let _ = query;
        Err(EventError::AimUnavailable)
    }

    /// `(α0, δ0)` ICRF, rad, du pôle d'un corps RÉEL à `ctx.t_tdb_s` (plan `center_equator` d'E2.1) : ses éléments ne sont
    /// pas au magasin. Un corps créé porte son pôle au magasin. `None` : sans élément.
    fn pole_radec_rad(&self, id: ObjectId) -> Option<(f64, f64)> {
        let _ = id;
        None
    }

    /// Instant des états que rend [`Self::state`]. `None` : non dit. Sert à une saisie datée de ce même instant pour
    /// refuser ce que l'application refuserait (`EventType::complete`).
    fn epoch_of_states(&self) -> Option<f64> {
        None
    }

    /// Primaire de la région (le Soleil, ou l'étoile d'un système isolé). `None` : sans primaire, ou inconnu.
    fn primary(&self, region: RegionId) -> Option<ObjectId> {
        let _ = region;
        None
    }

    /// Régions du monde, par `RegionId` croissant (ADR-0030). Défaut : aucune.
    fn regions(&self) -> Vec<Region> {
        Vec::new()
    }

    /// Décalage, en mètres, de l'origine de `region` depuis celle de la région 0. `None` : l'une des deux est inconnue.
    fn region_offset_m(&self, region: RegionId) -> Option<[f64; 3]> {
        let _ = region;
        None
    }

    /// Systèmes de lunes encore intégrés à part à `ctx.t_tdb_s` (ADR-0029) : `(planète, lunes)`. Ne sert qu'à
    /// l'évaluation d'avant validation (TX-09, TX-10), jamais à `apply`.
    fn live_moon_systems(&self) -> Vec<(ObjectId, Vec<ObjectId>)> {
        Vec::new()
    }
}

pub trait EventType: Send + Sync {
    fn kind(&self) -> EventKind;
    fn schema_version(&self) -> u32;
    /// À l'import : `ObjectId` créés >= `FIRST_RUNTIME_OBJECT_ID`, `MessageKey` connues.
    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError>;
    /// Pur : même charge utile et même contexte, même résultat (ADR-0005, ADR-0022).
    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError>;
    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError>;
    /// `ObjectId` des objets que la charge utile crée (ceux que `assign_object_ids` y a portés). À l'import d'un
    /// journal, le compteur d'identifiants du monde passe à `max(id + 1)` (ADR-0021 règle 7) : sans cette réponse, un
    /// identifiant d'un ajout planifié serait réattribué à une saisie ultérieure. OBLIGATOIRE, sans défaut : un type
    /// tiers qui crée des objets ne peut pas l'oublier ; un type qui n'en crée pas répond `Vec::new()`.
    fn created_object_ids(&self, payload: &serde_json::Value) -> Vec<u64>;
    /// Complète la saisie à la CRÉATION de l'événement, et là seulement, de ce qui doit être décidé une fois pour toutes
    /// (tirage par graine, écrit dans la charge utile) : `ctx` porte les objets à l'instant du monde. Le rejeu, la relecture
    /// et l'import ne l'appellent pas. Défaut : la saisie telle quelle.
    fn complete(
        &self,
        payload: serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<serde_json::Value, EventError> {
        let _ = ctx;
        Ok(payload)
    }
    /// Ce que l'événement fait aux astres, pour le rapport de système (EF-66). Pur, lu à `t_e` avant application.
    /// Défaut : rien.
    fn system_marks(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> SystemMarks {
        let _ = (payload, ctx);
        SystemMarks::default()
    }
    /// Charge utile à garder au journal à la place de la saisie, complétée de ce qui n'existera plus après l'événement
    /// (`effets-visuels.md` § 7). Pur, lu à `t_e` avant application. Défaut : rien à ajouter.
    fn record(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Option<serde_json::Value> {
        let _ = (payload, ctx);
        None
    }
    /// La charge utile sans ce que [`Self::record`] y a ajouté, pour un événement finalement ignoré. `None` : rien à ôter.
    fn discard_record(&self, payload: &serde_json::Value) -> Option<serde_json::Value> {
        let _ = payload;
        None
    }
    /// La même saisie, limitée pour ne pas ajouter de corps : le monde l'applique quand la région n'a plus de place.
    /// `None` : le type n'a pas de repli.
    fn with_fewer_bodies(&self, payload: &serde_json::Value) -> Option<serde_json::Value> {
        let _ = payload;
        None
    }
    /// `RegionId` des régions que la charge utile crée (ADR-0030 point 2). Défaut : aucune.
    fn created_region_ids(&self, payload: &serde_json::Value) -> Vec<u32> {
        let _ = payload;
        Vec::new()
    }
    /// Attribue à la saisie le `RegionId` de la région que l'événement crée (ADR-0030 point 2) : `first_free` est le
    /// prochain identifiant libre du monde ; rend la charge utile qui le porte et le prochain libre. Défaut : aucune.
    fn assign_region_id(
        &self,
        payload: serde_json::Value,
        first_free: u32,
    ) -> Result<(serde_json::Value, u32), EventError> {
        Ok((payload, first_free))
    }
    /// Attribue à la saisie les `ObjectId` des objets que l'événement crée (ADR-0021 règle 7) : `first_free` est le
    /// prochain identifiant libre du monde ; rend la charge utile qui les porte et le prochain identifiant libre
    /// (`first_free` + nombre d'identifiants pris). Défaut : l'événement ne crée aucun objet.
    fn assign_object_ids(
        &self,
        payload: serde_json::Value,
        first_free: u64,
    ) -> Result<(serde_json::Value, u64), EventError> {
        Ok((payload, first_free))
    }
}

#[derive(Default)]
pub struct EventRegistry {
    types: BTreeMap<EventKind, Arc<dyn EventType>>,
    system_reporter: Option<Arc<dyn SystemReporter>>,
    tidal_policy: Option<Arc<dyn TidalPolicy>>,
}

impl EventRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Un type du même `EventKind` déjà enregistré : `DuplicateKind`.
    pub fn register(mut self, t: Arc<dyn EventType>) -> Result<Self, EventError> {
        let kind = t.kind();
        if self.types.contains_key(&kind) {
            return Err(EventError::DuplicateKind(kind));
        }
        self.types.insert(kind, t);
        Ok(self)
    }

    /// Calcul du rapport de système ; sans lui, aucun rapport.
    pub fn with_system_reporter(mut self, reporter: Arc<dyn SystemReporter>) -> Self {
        self.system_reporter = Some(reporter);
        self
    }

    /// Ce que devient une entrée sous la limite de marée ; sans elle, un avertissement.
    pub fn with_tidal_policy(mut self, policy: Arc<dyn TidalPolicy>) -> Self {
        self.tidal_policy = Some(policy);
        self
    }

    pub fn tidal_policy(&self) -> Option<&Arc<dyn TidalPolicy>> {
        self.tidal_policy.as_ref()
    }

    pub fn system_reporter(&self) -> Option<&Arc<dyn SystemReporter>> {
        self.system_reporter.as_ref()
    }

    pub fn get(&self, k: &EventKind) -> Option<&dyn EventType> {
        self.types.get(k).map(Arc::as_ref)
    }

    /// Ordre croissant d'`EventKind`.
    pub fn kinds(&self) -> impl Iterator<Item = &EventKind> {
        self.types.keys()
    }
}

pub struct Registries {
    pub categories: CategoryRegistry,
    pub events: EventRegistry,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dummy(&'static str);

    impl EventType for Dummy {
        fn kind(&self) -> EventKind {
            EventKind(self.0.to_owned())
        }
        fn schema_version(&self) -> u32 {
            1
        }
        fn validate(&self, _: &serde_json::Value, _: &EventContext<'_>) -> Result<(), EventError> {
            Ok(())
        }
        fn apply(
            &self,
            _: &serde_json::Value,
            _: &EventContext<'_>,
        ) -> Result<EventOutcome, EventError> {
            Ok(EventOutcome {
                changes: Vec::new(),
                report: None,
            })
        }
        fn migrate(
            &self,
            _: u32,
            payload: serde_json::Value,
        ) -> Result<serde_json::Value, EventError> {
            Ok(payload)
        }
        fn created_object_ids(&self, _: &serde_json::Value) -> Vec<u64> {
            Vec::new()
        }
    }

    #[test]
    fn a_registry_refuses_a_second_type_of_the_same_kind() {
        let registry = EventRegistry::default()
            .register(Arc::new(Dummy("a")))
            .unwrap()
            .register(Arc::new(Dummy("b")))
            .unwrap();
        assert!(registry.get(&EventKind("a".into())).is_some());
        assert!(registry.get(&EventKind("z".into())).is_none());
        assert_eq!(registry.kinds().count(), 2);
        let err = registry.register(Arc::new(Dummy("a"))).err().unwrap();
        assert_eq!(err, EventError::DuplicateKind(EventKind("a".into())));
    }
}
