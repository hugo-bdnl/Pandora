// sim::runner (spec 002, 2.1 F10, 4.1 ; P3) : fil physique, anneau de polynomes, horloge de
// presentation, bornage, statistiques, D6 (FTZ/DAZ). Tous les tests de ce fichier contiennent
// "runner" dans leur nom (le harnais les retrouve ainsi).
#include "pandora/sim/runner.hpp"

#include <xmmintrin.h>

#include <catch2/catch_test_macros.hpp>
#include <chrono>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/fp_environment.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "per_target_kernel.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;
namespace rn = pandora::sim::runner;
using Clock = std::chrono::steady_clock;

namespace {

sim::Scene load(const char* name) {
    return sim::load_scene(tst::shared_path(std::string("data/scenes/") + name));
}

struct Recorded {
    double t;
    std::vector<glm::dvec3> positions;
    bool clamped;
};

// Echantillonne le runner a l'horloge de presentation (warp annees/s) pendant `seconds` s.
std::vector<Recorded> sample_clock(rn::Handle& handle, double epoch, double warp_years_per_s,
                                   double seconds) {
    std::vector<Recorded> out;
    const auto start = Clock::now();
    for (;;) {
        const double elapsed = std::chrono::duration<double>(Clock::now() - start).count();
        if (elapsed > seconds) {
            break;
        }
        Recorded r;
        r.t = epoch + warp_years_per_s * sim::kJulianYearS * elapsed;
        r.positions.resize(handle.body_count());
        r.clamped = handle.sample_into(r.t, r.positions).clamped;
        out.push_back(std::move(r));
        std::this_thread::sleep_for(std::chrono::milliseconds(3));
    }
    return out;
}

// Verifie que chaque echantillon non borne egale, bit a bit, la sortie dense de Ias15 en pas
// naturels.
void require_matches_natural_run(const sim::Scene& scene, const sim::Ias15Config& config,
                                 const std::vector<Recorded>& samples) {
    sim::Ias15Config cfg = config;
    cfg.primary_index = scene.primary_index;
    sim::Ias15 ref(cfg);
    ref.reset(sim::scene_initial_state(scene));
    std::size_t compared = 0;
    for (const Recorded& r : samples) {
        if (r.clamped) {
            continue;
        }
        const sim::State s = sim::advance_to_natural_sample(ref, r.t);
        REQUIRE(s.position_m == r.positions);
        ++compared;
    }
    REQUIRE(compared > 0);
}

}  // namespace

TEST_CASE("runner: l'horloge a 1 an/s donne les etats de Ias15 en pas naturels (CA-15)",
          "[sim][runner][ca15]") {
    const sim::Scene scene = load("r1-massive.json");
    const sim::Ias15Config cfg = tst::config_for(scene, true);
    rn::Handle handle = rn::start(scene, cfg, 1.0);
    REQUIRE(handle.body_count() == 14);
    const std::vector<Recorded> samples = sample_clock(handle, scene.epoch_tdb_s, 1.0, 10.0);
    handle.stop();
    const rn::Stats stats = handle.stats();

    REQUIRE(samples.size() > 100);
    for (const Recorded& r : samples) {
        REQUIRE_FALSE(r.clamped);  // la physique est en avance : aucun bornage a 1 an/s
    }
    REQUIRE(stats.clamp_count == 0);
    REQUIRE(stats.steps > 0);
    REQUIRE(stats.t_sim >= samples.back().t);
    REQUIRE(stats.busy_ratio >= 0.0);
    REQUIRE(stats.busy_ratio <= 1.0);
    require_matches_natural_run(scene, cfg, samples);

    // Rejeu de Ias15 en pas naturels jusqu'au meme pas (stats.steps) : le dernier polynome
    // publie, evalue a la fin du pas, doit donner le meme hachage D7 bit a bit.
    sim::Ias15 ref(cfg);
    ref.reset(sim::scene_initial_state(scene));
    for (std::uint64_t k = 0; k < stats.steps; ++k) {
        ref.step();
    }
    REQUIRE(ref.step_count() == stats.steps);
    REQUIRE(ref.time_tdb_s() == stats.t_sim);
    const sim::State want = sim::natural_dense_state(ref, ref.time_tdb_s());
    const sim::State got = handle.last_published_state();
    REQUIRE(got.t_tdb_s == want.t_tdb_s);
    REQUIRE(got.velocity_m_per_s == want.velocity_m_per_s);
    REQUIRE(sim::state_hash(got) == sim::state_hash(want));  // D7 complet, vitesses comprises
    std::cout << "[CA-15] runner 1 an/s, 10 s : " << samples.size() << " echantillons, "
              << stats.steps << " pas, bornages " << stats.clamp_count << ", occupation "
              << stats.busy_ratio << ", hachage au pas " << stats.steps << " = "
              << sim::state_hash(got) << "\n";
}

TEST_CASE("runner: warp nul ou minuscule, start() ne bloque pas", "[sim][runner]") {
    const sim::Scene scene = load("r1-massive.json");
    const sim::Ias15Config cfg = tst::config_for(scene, true);
    for (const double warp : {0.0, 1e-30}) {
        INFO(warp);
        rn::Handle handle = rn::start(scene, cfg, warp);
        std::vector<glm::dvec3> pos(14);
        const rn::Sample s = handle.sample_into(scene.epoch_tdb_s, pos);
        REQUIRE_FALSE(s.clamped);
        REQUIRE(pos == sim::scene_initial_state(scene).position_m);
        REQUIRE(handle.stats().steps >= 1);
        handle.stop();
    }
}

TEST_CASE("runner: bornage quand l'horloge depasse la physique, puis rattrapage", "[sim][runner]") {
    const sim::Scene scene = load("r1-massive.json");
    const sim::Ias15Config cfg = tst::config_for(scene, true);
    rn::Handle handle = rn::start(scene, cfg, 0.001);  // physique tres peu en avance
    std::vector<glm::dvec3> pos(14);
    const double t_far = scene.epoch_tdb_s + 5.0 * sim::kJulianYearS;

    const rn::Sample first = handle.sample_into(t_far, pos);
    REQUIRE(first.clamped);
    REQUIRE(handle.stats().clamp_count >= 1);
    REQUIRE(handle.stats().t_sim < t_far);

    // La demande fait avancer la physique : on finit par pouvoir evaluer t_far sans bornage.
    const auto deadline = Clock::now() + std::chrono::seconds(20);
    bool reached = false;
    while (Clock::now() < deadline) {
        if (!handle.sample_into(t_far, pos).clamped) {
            reached = true;
            break;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    REQUIRE(reached);

    sim::Ias15 ref(cfg);
    ref.reset(sim::scene_initial_state(scene));
    REQUIRE(sim::advance_to_natural_sample(ref, t_far).position_m == pos);
    handle.stop();
}

TEST_CASE("runner: statistiques, arret idempotent, lecture apres arret", "[sim][runner]") {
    const sim::Scene scene = load("r1-massive.json");
    rn::Handle handle = rn::start(scene, tst::config_for(scene, true), 2.0);
    std::this_thread::sleep_for(std::chrono::milliseconds(300));
    const rn::Stats before = handle.stats();
    REQUIRE(before.steps > 0);
    REQUIRE(before.t_sim > scene.epoch_tdb_s);
    handle.stop();
    handle.stop();  // idempotent
    const rn::Stats after = handle.stats();
    std::this_thread::sleep_for(std::chrono::milliseconds(100));
    REQUIRE(handle.stats().steps == after.steps);  // le fil est bien arrete
    std::vector<glm::dvec3> pos(14);
    REQUIRE_NOTHROW(handle.sample_into(scene.epoch_tdb_s, pos));  // l'anneau reste lisible
    REQUIRE(pos == sim::scene_initial_state(scene).position_m);   // t = T0 : etat initial
}

TEST_CASE("runner: arguments invalides", "[sim][runner]") {
    const sim::Scene scene = load("r1-massive.json");
    const sim::Ias15Config cfg = tst::config_for(scene, true);
    REQUIRE_THROWS_AS(rn::start(scene, cfg, -1.0), std::invalid_argument);
    REQUIRE_THROWS_AS(rn::start(scene, cfg, std::nan("")), std::invalid_argument);
    rn::Handle handle = rn::start(scene, cfg, 1.0);
    std::vector<glm::dvec3> too_short(3);
    REQUIRE_THROWS_AS(handle.sample_into(scene.epoch_tdb_s, too_short), std::invalid_argument);
    std::vector<glm::dvec3> pos(14);
    REQUIRE_THROWS_AS(handle.sample_into(std::nan(""), pos), std::invalid_argument);
    handle.stop();
}

TEST_CASE("runner: noyau per-target a 3 fils sur bench donne les etats de Ias15 (bit a bit)",
          "[sim][runner][ca14]") {
    const sim::Scene scene = load("bench-massive.json");
    sim::Ias15Config cfg = tst::config_for(scene, true);
    cfg.kernel = sim::Kernel::PerTarget;
    cfg.threads = 3;
    rn::Handle handle = rn::start(scene, cfg, 0.2);
    const std::vector<Recorded> samples = sample_clock(handle, scene.epoch_tdb_s, 0.2, 2.0);
    handle.stop();
    // Reference : noyau pairwise mono-fil (bit a bit identique au per-target, voir CA-14).
    require_matches_natural_run(scene, tst::config_for(scene, true), samples);
}

TEST_CASE("runner: D6, FTZ/DAZ actifs sur un fil sont refuses", "[sim][runner][d6]") {
    REQUIRE(sim::fp_environment_clean());
    REQUIRE_NOTHROW(sim::require_clean_fp_environment("fil de test"));

    bool clean_on_fresh_thread = false;
    bool ftz_detected = false;
    bool daz_detected = false;
    std::thread t([&] {
        clean_on_fresh_thread = sim::fp_environment_clean();
        const unsigned int saved = _mm_getcsr();
        _mm_setcsr(saved | 0x8000U);  // FTZ
        try {
            sim::require_clean_fp_environment("fil de test");
        } catch (const std::runtime_error&) {
            ftz_detected = true;
        }
        _mm_setcsr(saved | 0x0040U);  // DAZ
        try {
            sim::require_clean_fp_environment("fil de test");
        } catch (const std::runtime_error&) {
            daz_detected = true;
        }
        _mm_setcsr(saved);
    });
    t.join();
    REQUIRE(clean_on_fresh_thread);
    REQUIRE(ftz_detected);
    REQUIRE(daz_detected);
    REQUIRE(sim::fp_environment_clean());  // le fil principal n'a pas ete touche
}

TEST_CASE("runner: D6, start() echoue si FTZ est pose sur le fil appelant", "[sim][runner][d6]") {
    const sim::Scene scene = load("r1-massive.json");
    const sim::Ias15Config cfg = tst::config_for(scene, true);
    const unsigned int saved = _mm_getcsr();
    _mm_setcsr(saved | 0x8000U);
    bool threw = false;
    try {
        rn::Handle handle = rn::start(scene, cfg, 1.0);
        handle.stop();
    } catch (const std::runtime_error&) {
        threw = true;
    }
    _mm_setcsr(saved);
    REQUIRE(threw);
}

TEST_CASE("runner: D6, FTZ pose sur les fils de travail TBB est refuse (noyau per-target)",
          "[sim][runner][d6]") {
    const sim::Scene scene = load("bench-massive.json");
    const sim::State s0 = sim::scene_initial_state(scene);
    const std::size_t n = s0.gm_m3_per_s2.size();
    std::vector<double> pos(3 * n);
    for (std::size_t i = 0; i < n; ++i) {
        pos[3 * i] = s0.position_m[i].x;
        pos[3 * i + 1] = s0.position_m[i].y;
        pos[3 * i + 2] = s0.position_m[i].z;
    }
    std::vector<double> acc(3 * n);
    pandora::sim::forces::PerTargetKernel kernel(2);
    kernel.resize(n);
    if (kernel.effective_threads(n) < 2) {
        SKIP("machine a un seul fil logique : pas de fil de travail");
    }
    kernel.poison_workers_with_ftz_for_testing();
    bool threw = false;
    for (int attempt = 0; attempt < 500 && !threw; ++attempt) {  // un fil de travail doit rejoindre
        try {
            kernel.newton(pos.data(), s0.gm_m3_per_s2.data(), n, acc.data());
        } catch (const std::runtime_error&) {
            threw = true;
        }
    }
    REQUIRE(threw);
    REQUIRE(sim::fp_environment_clean());  // le fil appelant n'a pas ete touche
}

TEST_CASE("runner: un pas qui produit des NaN est refuse, pas publie", "[sim][runner]") {
    sim::Scene scene = load("r1-massive.json");
    scene.bodies.resize(3);
    scene.bodies[2].position_m = scene.bodies[1].position_m;  // corps confondus : force NaN
    scene.bodies[2].velocity_m_per_s = scene.bodies[1].velocity_m_per_s + glm::dvec3(1.0, 0.0, 0.0);
    sim::Ias15Config cfg = tst::config_for(scene, false);
    for (const sim::Kernel kernel : {sim::Kernel::Pairwise, sim::Kernel::PerTarget}) {
        cfg.kernel = kernel;
        sim::Ias15 integ(cfg);
        integ.reset(sim::scene_initial_state(scene));
        REQUIRE_THROWS_AS(integ.step(), std::runtime_error);
        REQUIRE_THROWS_AS(rn::start(scene, cfg, 1.0), std::runtime_error);
    }
}
