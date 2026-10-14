// det_math : seul point d'entree autorise pour pow, exp, log, sin, cos, cbrt... dans sim/ et
// procgen/ (spec 2.4, D3). Implementation portable integree au depot (port de la libm de musl,
// MIT, licence consignee dans ce dossier), ecrite par le lot P2. sqrt IEEE reste autorise.
// Code tiers : uniquement dans det_math/third_party/ (exclu du lint ; voir le README de ce
// dossier).
#pragma once

namespace pandora::det_math {

// Vide au lot L0.

}  // namespace pandora::det_math
