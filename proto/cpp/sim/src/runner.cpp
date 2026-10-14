#include "pandora/sim/runner.hpp"

#include <stdexcept>
#include <utility>

namespace pandora::sim::runner {

struct Handle::Impl {};

Handle::Handle(std::unique_ptr<Impl> impl) : impl_(std::move(impl)) {}
Handle::~Handle() = default;
Handle::Handle(Handle&&) noexcept = default;
Handle& Handle::operator=(Handle&&) noexcept = default;

Sample Handle::sample_into(double, std::span<glm::dvec3>) {
    throw std::logic_error("sim: non implemente (lot P3) : Handle::sample_into");
}
Stats Handle::stats() const {
    throw std::logic_error("sim: non implemente (lot P3) : Handle::stats");
}
void Handle::stop() {}

Handle start(const Scene&, const Ias15Config&, double) {
    throw std::logic_error("sim: non implemente (lot P3) : runner::start");
}

}  // namespace pandora::sim::runner
