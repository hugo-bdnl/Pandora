#include "pandora/sim/runner.hpp"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <deque>
#include <exception>
#include <mutex>
#include <stdexcept>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/fp_environment.hpp"
#include "pandora/sim/step_polynomial.hpp"

namespace pandora::sim::runner {

namespace {

using Clock = std::chrono::steady_clock;

constexpr double kLeadWallS = 0.25;  // avance de la physique sur l'horloge (s d'horloge)
constexpr std::size_t kRingBudgetBytes = 64U << 20U;  // budget memoire de l'anneau de polynomes
constexpr std::size_t kRingMin = 64;
constexpr std::size_t kRingMax = 8192;
constexpr auto kIdleSleep = std::chrono::milliseconds(1);

void atomic_max(std::atomic<double>& target, double value) {
    double current = target.load(std::memory_order_relaxed);
    while (value > current &&
           !target.compare_exchange_weak(current, value, std::memory_order_relaxed)) {
    }
}

bool state_is_finite(const State& s) {
    const auto finite3 = [](const glm::dvec3& v) {
        return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z);
    };
    return std::all_of(s.position_m.begin(), s.position_m.end(), finite3) &&
           std::all_of(s.velocity_m_per_s.begin(), s.velocity_m_per_s.end(), finite3);
}

}  // namespace

struct Handle::Impl {
    Ias15Config config;
    State initial;
    std::size_t body_count = 0;
    double epoch_tdb_s = 0.0;
    double sim_s_per_wall_s = 0.0;
    std::size_t ring_capacity = kRingMin;
    Clock::time_point wall_start;

    mutable std::mutex mutex;  // protege ring, error, ready
    std::condition_variable ready_cv;
    std::deque<std::shared_ptr<const StepPolynomial>> ring;  // contigus : t_end_k = t0_{k+1}
    std::exception_ptr error;
    std::string error_message;
    bool ready = false;

    std::atomic<bool> stop_requested{false};
    std::atomic<double> requested_max_tdb_s{0.0};
    std::atomic<double> t_sim_tdb_s{0.0};
    std::atomic<std::uint64_t> steps{0};
    std::atomic<std::uint64_t> clamp_count{0};
    std::atomic<std::int64_t> busy_ns{0};
    std::thread worker;

    double target_tdb_s() const {
        const double elapsed = std::chrono::duration<double>(Clock::now() - wall_start).count();
        const double lead = sim_s_per_wall_s * kLeadWallS;
        const double by_clock = epoch_tdb_s + sim_s_per_wall_s * elapsed + lead;
        return std::max(by_clock, requested_max_tdb_s.load(std::memory_order_relaxed) + lead);
    }

    void fail(const std::exception& e) {
        const std::lock_guard<std::mutex> lock(mutex);
        error = std::current_exception();
        error_message = e.what();
        ready = true;
        ready_cv.notify_all();
    }

    void publish(std::shared_ptr<const StepPolynomial> poly) {
        {
            const std::lock_guard<std::mutex> lock(mutex);
            ring.push_back(std::move(poly));
            while (ring.size() > ring_capacity) {
                ring.pop_front();
            }
            ready = true;
        }
        ready_cv.notify_all();
    }

    // Corps du fil physique : D6, puis pas naturels tant que l'horloge (ou une demande) le reclame.
    void run() {
        try {
            require_clean_fp_environment("fil physique");
            Ias15 integrator(config);
            integrator.reset(initial);
            const auto advance_one_step = [&] {
                const auto t0 = Clock::now();
                integrator.step();
                auto poly = std::make_shared<StepPolynomial>();
                integrator.copy_last_polynomial(
                    *poly);  // copie immediate : la tentative suivante l'ecrase
                busy_ns.fetch_add(
                    std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now() - t0).count(),
                    std::memory_order_relaxed);
                if (!state_is_finite(integrator.state())) {
                    throw std::runtime_error("runner : etat non fini apres un pas accepte");
                }
                t_sim_tdb_s.store(poly->t_end_tdb_s, std::memory_order_relaxed);
                steps.store(integrator.step_count(), std::memory_order_relaxed);
                publish(std::move(poly));
            };
            // Premier pas sans condition : sinon, avec un warp minuscule ou nul, la cible
            // s'arrondit a l'epoque, aucun pas n'est fait et start() attendrait indefiniment.
            advance_one_step();
            while (!stop_requested.load(std::memory_order_relaxed)) {
                if (integrator.time_tdb_s() >= target_tdb_s()) {
                    std::this_thread::sleep_for(kIdleSleep);
                    continue;
                }
                advance_one_step();
            }
        } catch (const std::exception& e) {
            fail(e);
        }
    }
};

Handle::Handle(std::unique_ptr<Impl> impl) : impl_(std::move(impl)) {}

Handle::~Handle() {
    stop();
}

Handle::Handle(Handle&&) noexcept = default;

Handle& Handle::operator=(Handle&& other) noexcept {
    if (this != &other) {
        stop();
        impl_ = std::move(other.impl_);
    }
    return *this;
}

std::size_t Handle::body_count() const {
    return impl_->body_count;
}

State Handle::last_published_state() const {
    const Impl& m = *impl_;
    std::shared_ptr<const StepPolynomial> poly;
    {
        const std::lock_guard<std::mutex> lock(m.mutex);
        if (m.error) {
            throw std::runtime_error("runner : le fil physique a echoue : " + m.error_message);
        }
        if (m.ring.empty()) {
            throw std::logic_error("runner : aucun polynome publie");
        }
        poly = m.ring.back();
    }
    State out{poly->t_end_tdb_s, std::vector<glm::dvec3>(m.body_count),
              std::vector<glm::dvec3>(m.body_count), m.initial.gm_m3_per_s2};
    evaluate_step_polynomial(*poly, poly->t_end_tdb_s, out.position_m, out.velocity_m_per_s);
    return out;
}

Sample Handle::sample_into(double t_tdb_s, std::span<glm::dvec3> positions_out) {
    Impl& m = *impl_;
    if (positions_out.size() < m.body_count) {
        throw std::invalid_argument("runner::sample_into : positions_out trop court");
    }
    if (!std::isfinite(t_tdb_s)) {
        throw std::invalid_argument("runner::sample_into : t doit etre fini");
    }
    atomic_max(m.requested_max_tdb_s, t_tdb_s);
    std::shared_ptr<const StepPolynomial> poly;
    double t = t_tdb_s;
    bool clamped = false;
    {
        const std::lock_guard<std::mutex> lock(m.mutex);
        if (m.error) {
            throw std::runtime_error("runner : le fil physique a echoue : " + m.error_message);
        }
        if (m.ring.empty()) {
            throw std::logic_error("runner : aucun polynome publie");
        }
        const double first = m.ring.front()->t0_tdb_s;
        const double last = m.ring.back()->t_end_tdb_s;
        if (t > last) {
            t = last;
            clamped = true;
        } else if (t < first) {
            t = first;
            clamped = true;
        }
        const auto it = std::lower_bound(m.ring.begin(), m.ring.end(), t,
                                         [](const std::shared_ptr<const StepPolynomial>& p,
                                            double v) { return p->t_end_tdb_s < v; });
        poly = it == m.ring.end() ? m.ring.back() : *it;
    }
    if (clamped) {
        m.clamp_count.fetch_add(1, std::memory_order_relaxed);
    }
    thread_local std::vector<glm::dvec3> velocity_scratch;
    velocity_scratch.resize(m.body_count);
    evaluate_step_polynomial(*poly, t, positions_out, velocity_scratch);
    return Sample{clamped};
}

Stats Handle::stats() const {
    const Impl& m = *impl_;
    const double wall = std::chrono::duration<double>(Clock::now() - m.wall_start).count();
    const double busy = static_cast<double>(m.busy_ns.load(std::memory_order_relaxed)) * 1e-9;
    return Stats{m.t_sim_tdb_s.load(std::memory_order_relaxed),
                 m.steps.load(std::memory_order_relaxed),
                 m.clamp_count.load(std::memory_order_relaxed),
                 wall > 0.0 ? std::min(1.0, busy / wall) : 0.0};
}

void Handle::stop() {
    if (!impl_) {
        return;
    }
    impl_->stop_requested.store(true, std::memory_order_relaxed);
    if (impl_->worker.joinable()) {
        impl_->worker.join();
    }
}

Handle start(const Scene& scene, const Ias15Config& config, double warp_years_per_s) {
    if (!(std::isfinite(warp_years_per_s) && warp_years_per_s >= 0.0)) {
        throw std::invalid_argument("runner::start : warp_years_per_s doit etre fini et >= 0");
    }
    require_clean_fp_environment("fil appelant de runner::start");  // D6
    auto impl = std::make_unique<Handle::Impl>();
    impl->config = config;
    impl->config.primary_index = scene.primary_index;
    impl->initial = scene_initial_state(scene);
    impl->body_count = scene.bodies.size();
    impl->epoch_tdb_s = scene.epoch_tdb_s;
    impl->sim_s_per_wall_s = warp_years_per_s * kJulianYearS;
    impl->t_sim_tdb_s.store(scene.epoch_tdb_s);
    impl->requested_max_tdb_s.store(scene.epoch_tdb_s);
    const std::size_t poly_bytes = 240U * std::max<std::size_t>(1, impl->body_count);
    impl->ring_capacity = std::clamp(kRingBudgetBytes / poly_bytes, kRingMin, kRingMax);
    impl->wall_start = Clock::now();
    Handle handle(std::move(impl));
    Handle::Impl* raw = handle.impl_.get();
    raw->worker = std::thread([raw] { raw->run(); });
    {
        std::unique_lock<std::mutex> lock(raw->mutex);
        raw->ready_cv.wait(lock, [raw] { return raw->ready; });
        if (raw->error) {
            const std::string message = raw->error_message;
            lock.unlock();
            handle.stop();
            throw std::runtime_error("runner::start : " + message);
        }
    }
    return handle;
}

}  // namespace pandora::sim::runner
