//! Décodage des snapshots de région (ADR-0027 point 3, A-43) : le nom et la version du codec consignés dans l'en-tête de
//! la partie désignent le décodeur ; un codec ou une version inconnus sont refusés (`save-section`, `codec`).

use std::sync::Arc;

use pandora_scenario::save::SaveError;
use pandora_sim::codec::ByteReader;

use super::{PropagatorSnapshot, ReplayBudget, analytic, frozen, nbody};
use crate::error::WorldError;

/// Les (nom, version) de codec que `decode_snapshot` connaît : `scenario::save::check_known_codecs`.
pub(crate) const KNOWN_CODECS: &[(&str, u32)] = &[
    (nbody::CODEC, nbody::CODEC_VERSION),
    (nbody::CODEC, nbody::VERSION_WITH_NON_GRAVITY),
    // Connue pour être refusée avec un message clair (lot 4b), voir `decode_snapshot`.
    (nbody::CODEC, nbody::VERSION_BEFORE_4B),
    (analytic::CODEC, analytic::CODEC_VERSION),
    (analytic::CODEC, analytic::VERSION_BEFORE_4B),
    (analytic::CODEC, analytic::VERSION_WITH_UNBOUND),
    (frozen::CODEC, frozen::CODEC_VERSION),
];

/// Décode `bytes` en snapshot de propagateur ; des octets de reste sont refusés. `budget` est le budget de rejeu du
/// chargement du fichier : toutes les sections d'un même fichier reçoivent le même (`nbody_replay.rs`).
///
/// # Errors
/// `Save(Section { codec })` : codec ou version inconnus ; `Sim(Invalid)` : octets tronqués, valeur refusée.
pub(crate) fn decode_snapshot(
    codec: &str,
    version: u32,
    bytes: &[u8],
    budget: &Arc<ReplayBudget>,
) -> Result<Box<dyn PropagatorSnapshot>, WorldError> {
    let mut r = ByteReader::new(bytes);
    let snapshot = if (codec, version) == (nbody::CODEC, nbody::CODEC_VERSION) {
        nbody::decode_snapshot(&mut r, budget)
    } else if (codec, version) == (nbody::CODEC, nbody::VERSION_WITH_NON_GRAVITY) {
        nbody::decode_snapshot_with_non_gravity(&mut r, budget)
    } else if (codec, version) == (nbody::CODEC, nbody::VERSION_BEFORE_4B)
        || (codec, version) == (analytic::CODEC, analytic::VERSION_BEFORE_4B)
    {
        return Err(WorldError::Save(SaveError::PreBarycentreGm));
    } else if (codec, version) == (analytic::CODEC, analytic::CODEC_VERSION) {
        analytic::decode_snapshot(&mut r)
    } else if (codec, version) == (analytic::CODEC, analytic::VERSION_WITH_UNBOUND) {
        analytic::decode_snapshot_with_unbound(&mut r)
    } else if (codec, version) == (frozen::CODEC, frozen::CODEC_VERSION) {
        frozen::decode_snapshot(&mut r)
    } else {
        return Err(WorldError::Save(SaveError::Section { what: "codec" }));
    }
    .map_err(WorldError::Sim)?;
    r.finish().map_err(WorldError::Sim)?;
    Ok(snapshot)
}
