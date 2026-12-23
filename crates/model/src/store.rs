//! Magasin d'objets immuable à partage structurel (lot P7, ADR-0011).
//!
//! Chaque modification rend un nouveau magasin : la table `BTreeMap<ObjectId, Arc<Object>>` est copiée (O(n)
//! pointeurs, les objets inchangés restent partagés), l'ancien magasin reste valide (snapshots, annulation EF-15).
//! Aucune mutation en place.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::category::CategoryRegistry;
use crate::composition::Composition;
use crate::error::ModelError;
use crate::ids::{ObjectId, PropertyKey, keys};
use crate::object::Object;
use crate::provenance::Provenance;
use crate::quantity::Quantity;
use crate::source::SourceTable;

#[derive(Debug, Clone)]
pub struct ObjectStore {
    objects: Arc<BTreeMap<ObjectId, Arc<Object>>>,
    next_id: u64,
}

impl ObjectStore {
    pub fn empty() -> Self {
        Self {
            objects: Arc::new(BTreeMap::new()),
            next_id: 0,
        }
    }

    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id).map(Arc::as_ref)
    }

    /// Ordre croissant d'`ObjectId` (déterminisme).
    pub fn iter(&self) -> impl Iterator<Item = &Object> {
        self.objects.values().map(Arc::as_ref)
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Id suivant `id` ; `u64::MAX` est refusé (le suivant réutiliserait un id : `OutOfRange` sur la clé `id`).
    fn successor(id: ObjectId) -> Result<u64, ModelError> {
        id.0.checked_add(1).ok_or(ModelError::OutOfRange {
            key: PropertyKey::new("id"),
            value_si: id.0 as f64,
        })
    }

    /// Valide `o` contre sa catégorie (catégorie inconnue : erreur).
    fn validated(o: &Object, reg: &CategoryRegistry) -> Result<(), ModelError> {
        reg.get(&o.category)
            .ok_or_else(|| ModelError::UnknownCategory(o.category.clone()))?
            .validate(o)
    }

    /// Objet entier (ajout, chargement) : sa catégorie, puis les contrôles entre grandeurs, qui ne s'appliquent pas aux
    /// états intermédiaires d'un événement.
    fn validated_whole(o: &Object, reg: &CategoryRegistry) -> Result<(), ModelError> {
        Self::validated(o, reg)?;
        Composition::check_object(o)
    }

    fn with_table(&self, objects: BTreeMap<ObjectId, Arc<Object>>, next_id: u64) -> Self {
        Self {
            objects: Arc::new(objects),
            next_id,
        }
    }

    /// Id déjà présent : erreur. L'objet est validé par sa catégorie.
    pub fn with_object(&self, o: Object, reg: &CategoryRegistry) -> Result<Self, ModelError> {
        if self.objects.contains_key(&o.id) {
            return Err(ModelError::DuplicateObject(o.id));
        }
        Self::validated_whole(&o, reg)?;
        let next_id = self.next_id.max(Self::successor(o.id)?);
        let mut table = (*self.objects).clone();
        table.insert(o.id, Arc::new(o));
        Ok(self.with_table(table, next_id))
    }

    /// Ajoute plusieurs objets en une seule copie de la table : O(n log n), là où n appels de `with_object` coûtent
    /// O(n²) (chargement des 10⁴ masses-tests). Atomique : à la première erreur (id en double, y compris dans le lot,
    /// catégorie inconnue, objet invalide), rien n'est ajouté.
    pub fn with_objects(
        &self,
        objects: impl IntoIterator<Item = Object>,
        reg: &CategoryRegistry,
    ) -> Result<Self, ModelError> {
        let mut table = (*self.objects).clone();
        let mut next_id = self.next_id;
        for o in objects {
            if table.contains_key(&o.id) {
                return Err(ModelError::DuplicateObject(o.id));
            }
            Self::validated_whole(&o, reg)?;
            next_id = next_id.max(Self::successor(o.id)?);
            table.insert(o.id, Arc::new(o));
        }
        Ok(self.with_table(table, next_id))
    }

    /// Retire l'objet ; son id n'est jamais réutilisé (`next_id` ne recule pas).
    pub fn without(&self, id: ObjectId) -> Result<Self, ModelError> {
        if !self.objects.contains_key(&id) {
            return Err(ModelError::UnknownObject(id));
        }
        let mut table = (*self.objects).clone();
        table.remove(&id);
        Ok(self.with_table(table, self.next_id))
    }

    /// Remplace (ou ajoute) une grandeur ; la grandeur est validée par la catégorie de l'objet. La provenance est
    /// celle de `q` : `Modified { event, original, rule }`, posée par l'événement (`rule: None`, valeur saisie) ou
    /// par le monde quand une loi recalcule la grandeur (ADR-0024).
    pub fn with_property(
        &self,
        id: ObjectId,
        key: PropertyKey,
        q: Quantity,
        reg: &CategoryRegistry,
    ) -> Result<Self, ModelError> {
        let mut object = self.get(id).ok_or(ModelError::UnknownObject(id))?.clone();
        object.properties.insert(key, q);
        Self::validated(&object, reg)?;
        Ok(self.replacing(object))
    }

    pub fn with_state_provenance(&self, id: ObjectId, p: Provenance) -> Result<Self, ModelError> {
        let mut object = self.get(id).ok_or(ModelError::UnknownObject(id))?.clone();
        object.state_provenance = p;
        Ok(self.replacing(object))
    }

    /// Remplace un objet existant (l'appelant a vérifié sa présence).
    fn replacing(&self, object: Object) -> Self {
        let mut table = (*self.objects).clone();
        table.insert(object.id, Arc::new(object));
        self.with_table(table, self.next_id)
    }

    /// Identité de la table partagée : deux magasins qui partagent la même table (clones, snapshots) rendent la même
    /// valeur. Sert à ne compter qu'une fois la mémoire d'une table partagée (ADR-0021 règle 3).
    pub fn table_id(&self) -> usize {
        Arc::as_ptr(&self.objects) as usize
    }

    /// Octets de la table elle-même (clé, pointeur et surcoût de nœud par objet). Les objets, partagés par `Arc` d'une
    /// table à l'autre, ne sont pas comptés : un événement n'en copie que quelques-uns.
    pub fn table_bytes(&self) -> usize {
        const NODE_OVERHEAD_BYTES: usize = 16;
        std::mem::size_of::<Self>()
            + self.objects.len()
                * (std::mem::size_of::<ObjectId>()
                    + std::mem::size_of::<Arc<Object>>()
                    + NODE_OVERHEAD_BYTES)
    }

    /// Prochain id libre : jamais un id déjà vu, même supprimé.
    pub fn next_id(&self) -> ObjectId {
        ObjectId(self.next_id)
    }

    /// Réserve les ids inférieurs à `min` (ex. `data::FIRST_RUNTIME_OBJECT_ID`) : `next_id` ne recule jamais.
    pub fn with_min_next_id(&self, min: u64) -> Self {
        self.with_table((*self.objects).clone(), self.next_id.max(min))
    }

    /// Contrôle automatique d'ENF-24 / CA-53 : liste les objets et grandeurs dont la provenance n'est pas
    /// consultable (source inconnue, nom de modèle ou de générateur vide ; voir [`Provenance::is_complete`]).
    /// `(id, None)` : provenance de l'objet ; `(id, Some(clé))` : une grandeur, ou l'état dynamique (clé
    /// [`keys::STATE`]). Vide si tout est complet. Ordre : `ObjectId`, puis objet, grandeurs par clé, état.
    pub fn provenance_gaps(&self, sources: &SourceTable) -> Vec<(ObjectId, Option<PropertyKey>)> {
        let mut gaps = Vec::new();
        for o in self.iter() {
            if !o.provenance.is_complete(sources) {
                gaps.push((o.id, None));
            }
            for (key, q) in &o.properties {
                if !q.provenance.is_complete(sources) {
                    gaps.push((o.id, Some(key.clone())));
                }
            }
            if !o.state_provenance.is_complete(sources) {
                gaps.push((o.id, Some(PropertyKey::new(keys::STATE))));
            }
        }
        gaps
    }
}
