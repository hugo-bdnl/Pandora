// Integrateur IAS15 de Gauss-Radau d'ordre 15 (Rein & Spiegel 2015, MNRAS 446:1424) avec le critere
// de pas PRS23 (Pham, Rein & Spiegel 2024) ; spec 002, 2.1 F9 et 4.1. Port du TS de reference
// (ias15.ts) : memes operations flottantes, memes pas. Etat immuable a la frontiere du module
// (State, Ias15Snapshot) ; mises a jour sur place seulement dans les boucles chaudes de ias15.cpp
// (documente la-bas).
#pragma once

#include <cstddef>
#include <cstdint>
#include <glm/glm.hpp>
#include <memory>
#include <span>

#include "pandora/sim/state.hpp"
#include "pandora/sim/step_polynomial.hpp"

namespace pandora::sim {

enum class Kernel : std::uint8_t { Pairwise, PerTarget };

struct Ias15Config {
    double eps;
    bool pn;
    Kernel kernel;
    int threads;
    // Indice du corps primaire (Soleil) du terme 1PN avec reaction ; ignore si pn == false. Ajout
    // du lot P2 : le State de la spec n'a pas ce champ.
    std::size_t primary_index = 0;
};

// Etat complet de l'integrateur (copie opaque), pour snapshot / restore.
class Ias15Snapshot {
public:
    Ias15Snapshot();
    ~Ias15Snapshot();
    Ias15Snapshot(const Ias15Snapshot& other);
    Ias15Snapshot(Ias15Snapshot&&) noexcept;
    Ias15Snapshot& operator=(const Ias15Snapshot& other);
    Ias15Snapshot& operator=(Ias15Snapshot&&) noexcept;

    struct Impl;
    std::unique_ptr<Impl> impl;
};

class Ias15 {
public:
    explicit Ias15(const Ias15Config& config);  // Ias15::new
    ~Ias15();
    Ias15(const Ias15&) = delete;
    Ias15& operator=(const Ias15&) = delete;

    // Initialise l'integrateur (compteurs a zero, premier pas d'essai 0,01 j). Leve
    // std::invalid_argument si l'etat est incoherent (tailles, indice primaire, valeurs non
    // finies).
    void reset(const State& initial);
    // Un pas naturel accepte (suite de pas libre : ne depend que de l'etat).
    void step();
    // Avance exactement a t en coupant le dernier pas (regle de stepTo du TS) ; n'est jamais
    // utilise par l'echantillonnage de reference ni par l'horloge du rendu.
    void step_to(double t_tdb_s);
    [[nodiscard]] const State& state() const;
    [[nodiscard]] Ias15Snapshot snapshot() const;
    void restore(const Ias15Snapshot& snapshot);
    // Compteurs depuis reset() : pas acceptes, iterations du correcteur sommees sur les pas
    // acceptes, tentatives rejetees, evaluations de force.
    // Copie le polynome du dernier pas accepte dans `out` (tampons reutilises). A appeler juste
    // apres step() : la tentative suivante ecrase les tableaux de travail.
    void copy_last_polynomial(StepPolynomial& out) const;
    // Fils effectivement utilises par le noyau (1 pour `pairwise`, ou si le nombre de corps est
    // inferieur a kParallelMinBodies = 128).
    [[nodiscard]] int effective_threads() const;
    [[nodiscard]] double time_tdb_s() const;  // temps courant sans copier l'etat
    [[nodiscard]] std::uint64_t step_count() const;
    [[nodiscard]] std::uint64_t iteration_count() const;
    [[nodiscard]] std::uint64_t rejection_count() const;
    [[nodiscard]] std::uint64_t force_eval_count() const;
    // Sortie dense au temps t (dans le dernier pas accepte), sans modifier l'integrateur.
    void dense_output_into(double t_tdb_s, std::span<glm::dvec3> position_m,
                           std::span<glm::dvec3> velocity_m_per_s) const;

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::sim
