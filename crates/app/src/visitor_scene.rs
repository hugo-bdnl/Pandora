//! Les visiteurs réels à l'écran (CA-248). Masses-tests du jeu de données, l'image ne les porte que comme des points :
//! sans échantillon d'objet, la caméra ne pourrait ni les rejoindre ni les suivre. L'application en ajoute un à l'image,
//! le temps de la construire : marqueur, libellé et cible de caméra, aucun disque (taille non mesurée).

use pandora_coords::glam::DQuat;
use pandora_events::is_real_visitor;
use pandora_model::{ObjectId, RenderHint};
use pandora_world::{FrameState, HostHandle, ObjectSample};

/// Rayon de CADRAGE d'un visiteur réel, m : il ne sert qu'à la distance de la caméra et à la prise au clic, jamais au
/// dessin. Convention d'affichage, et non une mesure (les tailles des trois sont des estimations de l'ordre du km).
pub const FRAMING_RADIUS_M: f64 = 1_000.0;

/// Ajoute à `frame` les visiteurs réels qu'elle ne porte pas, à leur date ; rend leurs identifiants.
pub fn add_visitor_samples(frame: &mut FrameState, host: &HostHandle) -> Vec<ObjectId> {
    let objects = host.objects();
    let ids = pandora_data::visitors::FIRST_VISITOR_OBJECT_ID..;
    let mut added = Vec::new();
    for id in ids
        .take(pandora_data::visitors::VISITOR_COUNT)
        .map(ObjectId)
    {
        let Some(object) = objects.get(id).filter(|o| is_real_visitor(o)) else {
            continue;
        };
        let Err(at) = frame.objects.binary_search_by_key(&id, |o| o.id) else {
            continue;
        };
        let Some((state, _)) = host.state_of(id, frame.t_tdb_s) else {
            continue;
        };
        frame.objects.insert(
            at,
            ObjectSample {
                id,
                position: state.position,
                radius_m: 0.0,
                orientation: DQuat::IDENTITY,
                category: object.category.clone(),
                horizons_id: object.horizons_id.clone(),
                hint: RenderHint::Point,
                emission: None,
                tint: None,
            },
        );
        added.push(id);
    }
    added
}

/// Retire les échantillons ajoutés : l'image retourne à l'hôte telle qu'il l'a remplie.
pub fn remove_visitor_samples(frame: &mut FrameState, added: &[ObjectId]) {
    if !added.is_empty() {
        frame.objects.retain(|o| !added.contains(&o.id));
    }
}
