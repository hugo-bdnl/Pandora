#include "pandora/sim/ias15.hpp"

#include <stdexcept>
#include <string>

namespace pandora::sim {

namespace {
[[noreturn]] void not_implemented(const char* what) {
    throw std::logic_error(std::string("sim: non implemente (lot P2) : ") + what);
}
}  // namespace

struct Ias15Snapshot::Impl {};
Ias15Snapshot::Ias15Snapshot() = default;
Ias15Snapshot::~Ias15Snapshot() = default;
Ias15Snapshot::Ias15Snapshot(const Ias15Snapshot& other)
    : impl(other.impl ? std::make_unique<Impl>(*other.impl) : nullptr) {}
Ias15Snapshot::Ias15Snapshot(Ias15Snapshot&&) noexcept = default;
Ias15Snapshot& Ias15Snapshot::operator=(const Ias15Snapshot& other) {
    if (this != &other) {
        impl = other.impl ? std::make_unique<Impl>(*other.impl) : nullptr;
    }
    return *this;
}
Ias15Snapshot& Ias15Snapshot::operator=(Ias15Snapshot&&) noexcept = default;

struct Ias15::Impl {
    Ias15Config config;
    State state;
};

Ias15::Ias15(const Ias15Config& config)
    : impl_(std::make_unique<Impl>(Impl{config, State{0.0, {}, {}, {}}})) {}
Ias15::~Ias15() = default;

void Ias15::reset(const State&) {
    not_implemented("Ias15::reset");
}
void Ias15::step() {
    not_implemented("Ias15::step");
}
void Ias15::step_to(double) {
    not_implemented("Ias15::step_to");
}
const State& Ias15::state() const {
    return impl_->state;
}
Ias15Snapshot Ias15::snapshot() const {
    not_implemented("Ias15::snapshot");
}
void Ias15::restore(const Ias15Snapshot&) {
    not_implemented("Ias15::restore");
}
void Ias15::dense_output_into(double, std::span<glm::dvec3>, std::span<glm::dvec3>) const {
    not_implemented("Ias15::dense_output_into");
}

}  // namespace pandora::sim
