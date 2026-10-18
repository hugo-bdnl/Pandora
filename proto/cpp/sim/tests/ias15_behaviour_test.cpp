// Comportement de l'integrateur : determinisme, snapshot / restore bit a bit (CA-15, partie
// snapshot), echantillonnage sans coupure de pas, step_to, erreurs d'usage.
#include <oneapi/tbb/info.h>

#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <limits>
#include <stdexcept>
#include <string>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

sim::Scene r1() {
    return sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
}

double at_year(const sim::Scene& scene, double years) {
    return scene.epoch_tdb_s + years * sim::kJulianYearS;
}

}  // namespace

TEST_CASE("determinisme: deux executions donnent le meme hachage a chaque annee",
          "[sim][determinism]") {
    const sim::Scene scene = r1();
    sim::Ias15 a(tst::config_for(scene, true));
    sim::Ias15 b(tst::config_for(scene, true));
    a.reset(sim::scene_initial_state(scene));
    b.reset(sim::scene_initial_state(scene));
    for (int k = 1; k <= 5; ++k) {
        const sim::State sa = sim::advance_to_natural_sample(a, at_year(scene, k));
        const sim::State sb = sim::advance_to_natural_sample(b, at_year(scene, k));
        REQUIRE(sim::state_hash(sa) == sim::state_hash(sb));
    }
    REQUIRE(a.step_count() == b.step_count());
}

TEST_CASE("CA-15 (snapshot): la restauration au milieu redonne l'etat final bit a bit",
          "[sim][ca15][snapshot]") {
    const sim::Scene scene = r1();
    sim::Ias15 continuous(tst::config_for(scene, true));
    continuous.reset(sim::scene_initial_state(scene));

    sim::Ias15 donor(tst::config_for(scene, true));
    donor.reset(sim::scene_initial_state(scene));
    (void)sim::advance_to_natural_sample(donor, at_year(scene, 1.0));
    const sim::Ias15Snapshot snap = donor.snapshot();

    // Reference continue, 3 ans.
    const sim::State ref = sim::advance_to_natural_sample(continuous, at_year(scene, 3.0));

    SECTION("restauration dans un integrateur neuf") {
        sim::Ias15 fresh(tst::config_for(scene, true));
        fresh.restore(snap);
        REQUIRE(fresh.step_count() == donor.step_count());
        const sim::State got = sim::advance_to_natural_sample(fresh, at_year(scene, 3.0));
        REQUIRE(sim::state_hash(got) == sim::state_hash(ref));
        REQUIRE(fresh.step_count() == continuous.step_count());
        REQUIRE(fresh.iteration_count() == continuous.iteration_count());
    }
    SECTION("restauration dans l'integrateur qui a continue, apres avoir avance") {
        (void)sim::advance_to_natural_sample(donor, at_year(scene, 2.0));
        donor.restore(snap);
        const sim::State got = sim::advance_to_natural_sample(donor, at_year(scene, 3.0));
        REQUIRE(sim::state_hash(got) == sim::state_hash(ref));
        REQUIRE(donor.step_count() == continuous.step_count());
    }
    SECTION("l'instantane est une copie independante") {
        sim::Ias15Snapshot copy;
        copy = snap;  // copie par affectation : l'instantane restaure est independant de `snap`
        sim::Ias15 fresh(tst::config_for(scene, true));
        fresh.restore(copy);
        const sim::State got = sim::advance_to_natural_sample(fresh, at_year(scene, 3.0));
        REQUIRE(sim::state_hash(got) == sim::state_hash(ref));
    }
    SECTION("la sortie dense restauree est celle du pas du snapshot") {
        sim::Ias15 fresh(tst::config_for(scene, true));
        fresh.restore(snap);
        const double t = at_year(scene, 1.0);
        std::vector<glm::dvec3> p1(14);
        std::vector<glm::dvec3> v1(14);
        std::vector<glm::dvec3> p2(14);
        std::vector<glm::dvec3> v2(14);
        donor.restore(snap);
        donor.dense_output_into(t, p1, v1);
        fresh.dense_output_into(t, p2, v2);
        REQUIRE(p1 == p2);
        REQUIRE(v1 == v2);
    }
}

TEST_CASE("echantillonnage: la suite de pas ne depend pas des instants d'echantillonnage",
          "[sim][ca15]") {
    const sim::Scene scene = r1();
    sim::Ias15 coarse(tst::config_for(scene, true));
    sim::Ias15 fine(tst::config_for(scene, true));
    coarse.reset(sim::scene_initial_state(scene));
    fine.reset(sim::scene_initial_state(scene));
    for (int k = 1; k <= 600; ++k) {  // 600 sous-intervalles de 0,005 an = 3 ans
        (void)sim::advance_to_natural_sample(fine, at_year(scene, 0.005 * k));
    }
    const sim::State a = sim::advance_to_natural_sample(coarse, at_year(scene, 3.0));
    const sim::State b = sim::advance_to_natural_sample(fine, at_year(scene, 3.0));
    REQUIRE(sim::state_hash(a) == sim::state_hash(b));
    REQUIRE(coarse.step_count() == fine.step_count());
}

TEST_CASE("step_to: arrive exactement a la cible", "[sim][ias15]") {
    const sim::Scene scene = r1();
    sim::Ias15 integ(tst::config_for(scene, true));
    integ.reset(sim::scene_initial_state(scene));
    const double target = at_year(scene, 0.37);
    integ.step_to(target);
    REQUIRE(integ.time_tdb_s() == target);
    REQUIRE(integ.state().t_tdb_s == target);
    REQUIRE_THROWS_AS(integ.step_to(target), std::out_of_range);
}

TEST_CASE("Ias15: erreurs d'usage explicites", "[sim][ias15]") {
    const sim::Scene scene = r1();
    sim::Ias15Config bad = tst::config_for(scene, true);
    bad.eps = 0.0;
    REQUIRE_THROWS_AS(sim::Ias15(bad), std::invalid_argument);
    bad.eps = std::nan("");
    REQUIRE_THROWS_AS(sim::Ias15(bad), std::invalid_argument);

    sim::Ias15 integ(tst::config_for(scene, true));
    REQUIRE_THROWS_AS(integ.step(), std::logic_error);
    REQUIRE_THROWS_AS(integ.snapshot(), std::logic_error);

    sim::State s = sim::scene_initial_state(scene);
    s.gm_m3_per_s2.pop_back();
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);

    sim::Ias15Config bad_primary = tst::config_for(scene, true);
    bad_primary.primary_index = 14;
    sim::Ias15 integ2(bad_primary);
    REQUIRE_THROWS_AS(integ2.reset(sim::scene_initial_state(scene)), std::invalid_argument);

    integ.reset(sim::scene_initial_state(scene));
    std::vector<glm::dvec3> p(14);
    std::vector<glm::dvec3> v(14);
    REQUIRE_THROWS_AS(integ.dense_output_into(scene.epoch_tdb_s, p, v),
                      std::out_of_range);  // aucun pas
    integ.step();
    REQUIRE_THROWS_AS(integ.dense_output_into(integ.time_tdb_s() + 1.0, p, v), std::out_of_range);
    REQUIRE_NOTHROW(integ.dense_output_into(integ.time_tdb_s(), p, v));
    REQUIRE_THROWS_AS(sim::Ias15(tst::config_for(scene, true)).restore(sim::Ias15Snapshot{}),
                      std::invalid_argument);
}

TEST_CASE("Ias15: reset refuse les valeurs non finies et les GM non positifs", "[sim][ias15]") {
    const sim::Scene scene = r1();
    sim::Ias15 integ(tst::config_for(scene, true));
    const double nan = std::nan("");
    const double inf = std::numeric_limits<double>::infinity();

    sim::State s = sim::scene_initial_state(scene);
    s.position_m[3].y = nan;
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);
    s = sim::scene_initial_state(scene);
    s.velocity_m_per_s[5].z = inf;
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);
    s = sim::scene_initial_state(scene);
    s.gm_m3_per_s2[2] = nan;
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);
    s = sim::scene_initial_state(scene);
    s.gm_m3_per_s2[2] = 0.0;
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);
    s = sim::scene_initial_state(scene);
    s.t_tdb_s = inf;
    REQUIRE_THROWS_AS(integ.reset(s), std::invalid_argument);
    REQUIRE_NOTHROW(integ.reset(sim::scene_initial_state(scene)));
}

namespace {

sim::Ias15Config per_target_config(const sim::Scene& scene, int threads, bool pn = true) {
    sim::Ias15Config c = tst::config_for(scene, pn);
    c.kernel = sim::Kernel::PerTarget;
    c.threads = threads;
    return c;
}

}  // namespace

TEST_CASE("CA-14: per-target sur bench, 1, 2, 3 et 6 fils donnent le meme etat bit a bit",
          "[sim][ca14]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/bench-massive.json"));
    const double target = at_year(scene, 0.5);

    sim::Ias15 pairwise(tst::config_for(scene, true));
    pairwise.reset(sim::scene_initial_state(scene));
    const std::string want = sim::state_hash(sim::advance_to_natural_sample(pairwise, target));

    for (const int threads : {1, 2, 3, 6}) {
        sim::Ias15 integ(per_target_config(scene, threads));
        integ.reset(sim::scene_initial_state(scene));
        const sim::State s = sim::advance_to_natural_sample(integ, target);
        INFO("fils = " << threads);
        REQUIRE(integ.effective_threads() ==
                std::min(threads, oneapi::tbb::info::default_concurrency()));
        REQUIRE(sim::state_hash(s) ==
                want);  // identique a pairwise : meme ordre de sommation par cible
        REQUIRE(integ.step_count() == pairwise.step_count());
        REQUIRE(integ.iteration_count() == pairwise.iteration_count());
    }
}

TEST_CASE("CA-14: per-target sans 1PN et avec step_to donnent aussi le meme etat selon les fils",
          "[sim][ca14]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/bench-massive.json"));
    const double target = at_year(scene, 0.1);
    std::string want;
    for (const int threads : {1, 4}) {
        sim::Ias15 integ(per_target_config(scene, threads, false));
        integ.reset(sim::scene_initial_state(scene));
        integ.step_to(target);
        const std::string h = sim::state_hash(integ.state());
        if (want.empty()) {
            want = h;
        }
        REQUIRE(h == want);
        REQUIRE(integ.time_tdb_s() == target);
    }
}

TEST_CASE("per-target: r1 (14 corps) reste serie et donne le meme etat que pairwise",
          "[sim][ca14]") {
    const sim::Scene scene = r1();
    sim::Ias15 a(tst::config_for(scene, true));
    sim::Ias15 b(per_target_config(scene, 6));
    a.reset(sim::scene_initial_state(scene));
    b.reset(sim::scene_initial_state(scene));
    REQUIRE(b.effective_threads() == 1);
    REQUIRE(a.effective_threads() == 1);
    const double t = at_year(scene, 2.0);
    REQUIRE(sim::state_hash(sim::advance_to_natural_sample(a, t)) ==
            sim::state_hash(sim::advance_to_natural_sample(b, t)));
}

TEST_CASE("Ias15: threads invalide et snapshot/restore avec le noyau parallele", "[sim][ca14]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/bench-massive.json"));
    sim::Ias15Config bad = per_target_config(scene, 0);
    REQUIRE_THROWS_AS(sim::Ias15(bad), std::invalid_argument);

    sim::Ias15 donor(per_target_config(scene, 3));
    donor.reset(sim::scene_initial_state(scene));
    (void)sim::advance_to_natural_sample(donor, at_year(scene, 0.1));
    const sim::Ias15Snapshot snap = donor.snapshot();
    const sim::State ref = sim::advance_to_natural_sample(donor, at_year(scene, 0.2));

    sim::Ias15 fresh(per_target_config(scene, 2));  // autre nombre de fils : meme resultat
    fresh.restore(snap);
    REQUIRE(sim::state_hash(sim::advance_to_natural_sample(fresh, at_year(scene, 0.2))) ==
            sim::state_hash(ref));
}
