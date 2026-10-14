// Integrateur IAS15 (spec 2.1 F9, 4.1). API vide au lot L0 : implementee par le lot P2.
#pragma once

#include <cstdint>
#include <glm/glm.hpp>
#include <memory>
#include <span>

#include "pandora/sim/state.hpp"

namespace pandora::sim {

enum class Kernel : std::uint8_t { Pairwise, PerTarget };

struct Ias15Config {
    double eps;
    bool pn;
    Kernel kernel;
    int threads;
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

    void reset(const State& initial);
    void step();
    void step_to(double t_tdb_s);
    [[nodiscard]] const State& state() const;
    [[nodiscard]] Ias15Snapshot snapshot() const;
    void restore(const Ias15Snapshot& snapshot);
    // Sortie dense au temps t (dans le dernier pas accepte), sans modifier l'integrateur.
    void dense_output_into(double t_tdb_s, std::span<glm::dvec3> position_m,
                           std::span<glm::dvec3> velocity_m_per_s) const;

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::sim
