// Orientation des corps depuis les elements de rotation IAU (spec 2.1 F5). Source : NAIF
// pck00011.tpc (IAU WGCCRE, Archinal et al. 2018), https://naif.jpl.nasa.gov/pub/naif/generic_
// kernels/pck/pck00011.tpc ; valeurs reprises de src/render/orientation.ts (branche
// feat/perf-prototype, consultees 2026-10-11 par ce fichier). Precession du pole et termes de
// libration ignores (approximation signalee : sous le degre sur l'echelle du prototype).
#pragma once

#include <glm/glm.hpp>
#include <glm/gtc/quaternion.hpp>
#include <optional>
#include <string_view>

namespace pandora::app {

struct RotationElements {
    double pole_ra_deg = 0.0;
    double pole_dec_deg = 0.0;
    double w0_deg = 0.0;  // meridien origine a J2000
    double w_rate_deg_per_day = 0.0;
};

// nullopt pour les corps sans element (Ceres, Pallas, Vesta).
std::optional<RotationElements> rotation_elements(std::string_view body_id);

// Angle W (rad, dans [0, 2 pi)) a `t_tdb_s` secondes apres J2000 TDB.
double prime_meridian_rad(const RotationElements& elements, double t_tdb_s);

// Rotation repere du corps (Z = pole, X = longitude 0, Y = est) -> ICRF :
// Rz(alpha + 90) Rx(90 - delta) Rz(W).
glm::dquat body_to_icrf(const RotationElements& elements, double t_tdb_s);

// Identite si le corps n'a pas d'element de rotation.
glm::dquat body_orientation(std::string_view body_id, double t_tdb_s);

}  // namespace pandora::app
