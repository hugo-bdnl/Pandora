// Contextes passes aux passes de rendu (spec 3.1 : G1 cree le graphe de frame, G3 et G4 ne
// remplissent que leurs sous-dossiers). Vides au lot L0 : G1 y place device, allocateur VMA,
// command buffer, cibles HDR, UBO de camera, etc. G3 et G4 ne font que les LIRE.
#pragma once

namespace pandora::render {

// Ressources vivant toute la duree de l'application (device, allocateur, repertoires d'assets).
struct RenderContext {};

// Etat d'une frame en cours d'enregistrement (command buffer, index de frame, camera, ...).
struct FrameContext {};

}  // namespace pandora::render
