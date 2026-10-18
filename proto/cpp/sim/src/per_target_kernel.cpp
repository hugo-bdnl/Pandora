#include "per_target_kernel.hpp"

#include <oneapi/tbb/blocked_range.h>
#include <oneapi/tbb/info.h>
#include <oneapi/tbb/parallel_for.h>
#include <oneapi/tbb/partitioner.h>
#include <oneapi/tbb/task_arena.h>
#include <xmmintrin.h>

#include <algorithm>
#include <atomic>
#include <stdexcept>
#include <type_traits>

#include "pandora/sim/fp_environment.hpp"

namespace pandora::sim::forces {

struct PerTargetKernel::Arena {
    explicit Arena(int threads) : arena(threads) {}
    oneapi::tbb::task_arena arena;
};

PerTargetKernel::PerTargetKernel(int threads) : threads_(threads) {
    if (threads < 1) {
        throw std::invalid_argument("PerTargetKernel : threads doit etre >= 1");
    }
    if (threads > 1) {
        arena_ = std::make_unique<Arena>(threads);
        effective_threads_ = std::min(
            {threads_, arena_->arena.max_concurrency(), oneapi::tbb::info::default_concurrency()});
    }
}

void PerTargetKernel::poison_workers_with_ftz_for_testing() {
    poison_workers_ = true;
}

PerTargetKernel::~PerTargetKernel() = default;

int PerTargetKernel::effective_threads(std::size_t n) const {
    return (arena_ != nullptr && n >= kParallelMinBodies) ? effective_threads_ : 1;
}

void PerTargetKernel::resize(std::size_t n) {
    n_ = n;
    ws_.resize(n);
    da_.assign(3 * n, 0.0);
}

void PerTargetKernel::run_in_arena(void (*call)(void*), void* ctx) {
    if (effective_threads(n_) == 1 || in_arena_) {
        call(ctx);
        return;
    }
    struct Reset {
        bool& flag;
        ~Reset() { flag = false; }
    } reset{in_arena_};
    in_arena_ = true;
    arena_->arena.execute([&] { call(ctx); });
}

void PerTargetKernel::for_blocks(std::size_t items, BlockFn fn) {
    if (effective_threads(n_) == 1) {
        fn(0, items, 0);
        return;
    }
    std::atomic<bool> fp_bad{false};
    const std::size_t grain =
        std::max<std::size_t>(1, items / (static_cast<std::size_t>(threads_) * 4));
    // Corps d'un bloc ; Poison n'est vrai que pour le test de D6 (choisi une fois par appel : le
    // chemin de production ne contient aucun code de test).
    const auto make_body = [&](auto poison) {
        return [&, poison](const oneapi::tbb::blocked_range<std::size_t>& r) {
            const int index = oneapi::tbb::this_task_arena::current_thread_index();
            [[maybe_unused]] unsigned int saved_csr = 0;
            if constexpr (decltype(poison)::value) {
                saved_csr = _mm_getcsr();
                if (index > 0) {
                    _mm_setcsr(saved_csr | 0x8000U);  // FTZ sur un fil de travail, rendu ci-dessous
                }
            }
            const bool clean =
                fp_environment_clean();  // D6 : FTZ/DAZ nuls sur chaque fil de calcul
            if constexpr (decltype(poison)::value) {
                _mm_setcsr(saved_csr);
            }
            if (!clean) {
                fp_bad.store(true, std::memory_order_relaxed);
                return;
            }
            const std::size_t slot =
                index < 0 ? 0
                          : static_cast<std::size_t>(index) % static_cast<std::size_t>(threads_);
            fn(r.begin(), r.end(), slot);
        };
    };
    const auto region = [&](const auto& body) {
        oneapi::tbb::parallel_for(oneapi::tbb::blocked_range<std::size_t>(0, items, grain), body,
                                  oneapi::tbb::static_partitioner{});
    };
    const auto dispatch = [&] {
        if (poison_workers_) {
            region(make_body(std::true_type{}));
        } else {
            region(make_body(std::false_type{}));
        }
    };
    if (in_arena_) {
        dispatch();
    } else {
        arena_->arena.execute(dispatch);
    }
    if (fp_bad.load()) {
        throw std::runtime_error("D6 : FTZ/DAZ actif sur un fil de calcul (noyau per-target)");
    }
}

void PerTargetKernel::accelerations(const double* position_m, const double* velocity_m_per_s,
                                    const double* gm_m3_per_s2, std::size_t n, bool pn,
                                    std::size_t primary_index, double* acc_out) {
    ws_.load_positions(position_m, n);
    auto body = [&](std::size_t begin, std::size_t end, std::size_t /*slot*/) {
        newton_per_target_range(ws_, gm_m3_per_s2, n, begin, end, acc_out);
        if (pn) {
            solar_post_newtonian_range(position_m, velocity_m_per_s, gm_m3_per_s2, primary_index,
                                       begin, end, da_.data());
        }
    };
    for_blocks(n, BlockFn(body));
    if (pn) {
        accumulate_solar_post_newtonian(da_.data(), gm_m3_per_s2, n, primary_index, acc_out);
    }
}

void PerTargetKernel::newton(const double* position_m, const double* gm_m3_per_s2, std::size_t n,
                             double* acc_out) {
    ws_.load_positions(position_m, n);
    auto body = [&](std::size_t begin, std::size_t end, std::size_t /*slot*/) {
        newton_per_target_range(ws_, gm_m3_per_s2, n, begin, end, acc_out);
    };
    for_blocks(n, BlockFn(body));
}

void PerTargetKernel::post_newtonian(const double* position_m, const double* velocity_m_per_s,
                                     const double* gm_m3_per_s2, std::size_t n,
                                     std::size_t primary_index, double* acc_in_out) {
    auto body = [&](std::size_t begin, std::size_t end, std::size_t /*slot*/) {
        solar_post_newtonian_range(position_m, velocity_m_per_s, gm_m3_per_s2, primary_index, begin,
                                   end, da_.data());
    };
    for_blocks(n, BlockFn(body));
    accumulate_solar_post_newtonian(da_.data(), gm_m3_per_s2, n, primary_index, acc_in_out);
}

}  // namespace pandora::sim::forces
