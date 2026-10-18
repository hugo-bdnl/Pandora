// Fil physique (spec 2.1 F10, 4.1). Un fil integre en avance sur l'horloge de presentation (vitesse
// warp_years_per_s, plus une avance de 0,25 s d'horloge et tout instant deja demande) et publie,
// apres chaque pas accepte, une COPIE du polynome du pas dans un anneau. Le rendu evalue la sortie
// dense au temps presente, sans jamais couper un pas ni modifier la suite de pas : les etats
// obtenus sont ceux de Ias15 en pas naturels (bit a bit). D6 : le fil verifie FTZ/DAZ = 0 a son
// demarrage ; start() leve std::runtime_error sinon.
#pragma once

#include <cstddef>
#include <cstdint>
#include <glm/glm.hpp>
#include <memory>
#include <span>

#include "pandora/sim/ias15.hpp"
#include "pandora/sim/scene.hpp"
#include "pandora/sim/state.hpp"

namespace pandora::sim::runner {

struct Sample {
    bool clamped;
};

struct Stats {
    double t_sim;
    std::uint64_t steps;
    std::uint64_t clamp_count;
    double busy_ratio;
};

class Handle {
public:
    ~Handle();
    Handle(Handle&&) noexcept;
    Handle& operator=(Handle&&) noexcept;
    Handle(const Handle&) = delete;
    Handle& operator=(const Handle&) = delete;

    // Evalue la sortie dense au temps presente, sans jamais couper un pas. Si t sort de la fenetre
    // des polynomes publies (en avance sur la physique, ou plus ancien que l'anneau), t est ramene
    // au bord, clamped vaut true et clamp_count est incremente. positions_out doit avoir
    // body_count() elements. Leve std::runtime_error si le fil physique a echoue (message
    // d'origine).
    Sample sample_into(double t_tdb_s, std::span<glm::dvec3> positions_out);
    [[nodiscard]] std::size_t body_count() const;
    // Etat complet (positions, vitesses, GM) a la fin du dernier pas publie : sortie dense de son
    // polynome en t_end. Lecture seule de l'anneau (le chemin de publication n'est pas touche).
    // Leve std::runtime_error si le fil physique a echoue.
    [[nodiscard]] State last_published_state() const;
    [[nodiscard]] Stats stats() const;
    void stop();

    struct Impl;

private:
    friend Handle start(const Scene& scene, const Ias15Config& config, double warp_years_per_s);
    explicit Handle(std::unique_ptr<Impl> impl);
    std::unique_ptr<Impl> impl_;
};

// warp_years_per_s >= 0 (0 = temps fige : seul le premier pas est publie, plus ceux que reclament
// les instants demandes a sample_into). Leve std::invalid_argument sinon, et std::runtime_error si
// le fil physique echoue au demarrage (FTZ/DAZ, etat invalide).
Handle start(const Scene& scene, const Ias15Config& config, double warp_years_per_s);

}  // namespace pandora::sim::runner
