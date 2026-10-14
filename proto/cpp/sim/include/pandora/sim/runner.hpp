// Fil physique (spec 2.1 F10, 4.1). API vide au lot L0 : implementee par le lot P3.
#pragma once

#include <cstdint>
#include <glm/glm.hpp>
#include <memory>
#include <span>

#include "pandora/sim/ias15.hpp"
#include "pandora/sim/scene.hpp"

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

    // Evalue la sortie dense au temps presente, sans jamais couper un pas.
    Sample sample_into(double t_tdb_s, std::span<glm::dvec3> positions_out);
    [[nodiscard]] Stats stats() const;
    void stop();

    struct Impl;

private:
    friend Handle start(const Scene& scene, const Ias15Config& config, double warp_years_per_s);
    explicit Handle(std::unique_ptr<Impl> impl);
    std::unique_ptr<Impl> impl_;
};

Handle start(const Scene& scene, const Ias15Config& config, double warp_years_per_s);

}  // namespace pandora::sim::runner
