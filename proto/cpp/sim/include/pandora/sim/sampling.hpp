// Echantillonnage de reference (spec 002, 2.2 et P2) : l'etat a l'instant cible est la sortie dense
// du pas naturel qui contient cet instant. La suite de pas n'est jamais coupee (pas de step_to).
#pragma once

#include "pandora/sim/ias15.hpp"
#include "pandora/sim/state.hpp"

namespace pandora::sim {

// Sortie dense du dernier pas accepte en t_target (std::out_of_range si ce pas ne contient pas
// t_target).
State natural_dense_state(const Ias15& integrator, double t_target_tdb_s);

// Fait des pas naturels tant que le temps courant est < t_target, puis evalue la sortie dense du
// dernier pas en t_target. Si l'integrateur a deja depasse t_target, utilise le dernier pas (il
// doit contenir t_target, sinon std::out_of_range). Leve std::invalid_argument si aucun pas n'a ete
// fait et t_target n'est pas le temps courant.
State advance_to_natural_sample(Ias15& integrator, double t_target_tdb_s);

}  // namespace pandora::sim
