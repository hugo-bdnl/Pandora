// CA-11 : fidelite du portage contre le TS de reference (TOL-20) et CA-12 (cout de l'integrateur).
// Reference : proto/shared/reference/ts/r1-100y.json (TS, IAS15 eps = 1e-9, 1PN, noyau pairwise, 1
// fil, echantillons annuels par sortie dense du pas naturel). Meme echantillonnage ici. Seuils :
// TOL-20 = 1 m a + 1 an, 1 km a + 100 ans ; alerte (non eliminatoire) si > 1 m a + 100 ans.
#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <cstddef>
#include <iostream>
#include <vector>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

constexpr double kTol20At1yM = 1.0;
constexpr double kTol20At100yM = 1000.0;
constexpr double kAlert100yM = 1.0;

double max_position_error(const sim::State& s, const nlohmann::json& ref_sample,
                          std::vector<double>* per_body) {
    double worst = 0.0;
    const auto& bodies = ref_sample.at("bodies");
    for (std::size_t i = 0; i < bodies.size(); ++i) {
        const auto& p = bodies[i].at("positionM");
        const glm::dvec3 rp(p.at(0).get<double>(), p.at(1).get<double>(), p.at(2).get<double>());
        const double err = glm::length(s.position_m[i] - rp);
        if (per_body != nullptr) {
            per_body->push_back(err);
        }
        worst = std::max(worst, err);
    }
    return worst;
}

}  // namespace

TEST_CASE("CA-11: r1 100 ans contre la reference TS (TOL-20) et nombre de pas", "[sim][ca11]") {
    const auto ref = tst::read_json_file(tst::shared_path("reference/ts/r1-100y.json"));
    const auto& samples = ref.at("samples");
    REQUIRE(samples.size() == 101);
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    sim::Ias15 integ(tst::config_for(scene, true));
    integ.reset(sim::scene_initial_state(scene));

    std::vector<double> worst_by_year(101, 0.0);
    std::vector<std::vector<double>> per_body(101);
    std::vector<std::int64_t> step_diff(101, 0);
    std::size_t hash_matches = 0;
    for (std::size_t k = 1; k <= 100; ++k) {
        const double target = scene.epoch_tdb_s + static_cast<double>(k) * sim::kJulianYearS;
        REQUIRE(samples[k].at("tTdbS").get<double>() == target);
        const sim::State s = sim::advance_to_natural_sample(integ, target);
        worst_by_year[k] = max_position_error(s, samples[k], &per_body[k]);
        step_diff[k] = static_cast<std::int64_t>(integ.step_count()) -
                       samples[k].at("stepsSoFar").get<std::int64_t>();
        if (sim::state_hash(s) == samples[k].at("stateSha256").get<std::string>()) {
            ++hash_matches;
        }
    }

    std::cout << "[CA-11] ecart de position max a la reference TS (m), par corps :" << '\n';
    std::cout << "[CA-11] corps       |      +1 an |     +10 ans |    +100 ans" << '\n';
    for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
        std::cout << "[CA-11] " << scene.bodies[i].id
                  << std::string(12 - std::min<std::size_t>(11, scene.bodies[i].id.size()), ' ')
                  << "| " << per_body[1][i] << " | " << per_body[10][i] << " | " << per_body[100][i]
                  << '\n';
    }
    std::cout << "[CA-11] max tous corps | " << worst_by_year[1] << " | " << worst_by_year[10]
              << " | " << worst_by_year[100] << '\n';
    const double worst_all = *std::max_element(worst_by_year.begin(), worst_by_year.end());
    const std::int64_t worst_step_diff = *std::max_element(step_diff.begin(), step_diff.end());
    const std::int64_t min_step_diff = *std::min_element(step_diff.begin(), step_diff.end());
    std::cout << "[CA-11] ecart max sur les 100 echantillons annuels : " << worst_all
              << " m ; hachages D7 identiques au TS : " << hash_matches << "/100" << '\n';
    const double mean_iterations =
        static_cast<double>(integ.iteration_count()) / static_cast<double>(integ.step_count());
    std::cout << "[CA-12] pas: " << integ.step_count() << " (TS " << ref.at("stepCount")
              << "), ecart de pas par annee [" << min_step_diff << " ; " << worst_step_diff
              << "], iterations moyennes " << mean_iterations << " (TS " << ref.at("meanIterations")
              << "), iterations " << integ.iteration_count() << " (TS " << ref.at("iterationCount")
              << "), rejets " << integ.rejection_count() << " (TS " << ref.at("rejectionCount")
              << "), evaluations de force " << integ.force_eval_count() << " (TS "
              << ref.at("forceEvalCount") << ")" << '\n';
    std::cout << "[CA-11] TOL-20 | +1 an " << worst_by_year[1] << " m (seuil " << kTol20At1yM
              << ") | +100 ans " << worst_by_year[100] << " m (seuil " << kTol20At100yM
              << ", alerte > " << kAlert100yM << ")" << '\n';

    REQUIRE(worst_by_year[1] <= kTol20At1yM);
    REQUIRE(worst_by_year[100] <= kTol20At100yM);
    // CA-12 : pas et iterations a +-5 % du TS (hors bornes : revue astrophysicist) ; nous
    // exigeons l'egalite du nombre de pas.
    const double ts_steps = ref.at("stepCount").get<double>();
    REQUIRE(std::fabs(static_cast<double>(integ.step_count()) - ts_steps) <= 0.05 * ts_steps);
    REQUIRE(std::fabs(mean_iterations - ref.at("meanIterations").get<double>()) <=
            0.05 * ref.at("meanIterations").get<double>());
    REQUIRE(integ.step_count() == ref.at("stepCount").get<std::uint64_t>());
}
