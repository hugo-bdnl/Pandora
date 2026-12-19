//! Lot 4b d'E1.2 : le refus d'une partie d'avant le correctif des masses des systèmes de lunes est une variante typée, avec
//! la clé `save-pre-barycentre-gm` et sans argument. La détection au chargement est testée dans `pandora-world`
//! (`nbody_codec_v2_tests`).

use pandora_scenario::save::SaveError;

#[test]
fn the_refusal_is_typed_with_its_key_and_no_argument() {
    let err = SaveError::PreBarycentreGm;
    assert_eq!(err.message_key(), "save-pre-barycentre-gm");
    assert!(err.message_args().is_empty());
}
