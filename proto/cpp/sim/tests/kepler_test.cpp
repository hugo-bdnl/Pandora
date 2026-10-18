// CA-10, Kepler a deux corps (validation.md, "Kepler a deux corps") : TOL-16, TOL-17, TOL-18.
// Seuils : docs/physics/tolerances.md. Configuration : Soleil (GM DE440) a l'origine, sonde de GM
// 1, a = 1 au, plan Rz(0,7) Rx(0,3) Rz(0,4), depart au periastre, Newton pur (1PN desactive), eps =
// 1e-9. L'etat a l'instant cible est la sortie dense du pas naturel qui le contient (jamais de pas
// coupe).
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <iostream>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

// T0 = 2026-01-01 00:00 TDB (s apres J2000) : configuration des mesures appariees de validation.md.
constexpr double kT0 = 820497600.0;
constexpr double kTol16 = 1e-10;  // TOL-16 : Kepler e = 0, 1000 periodes, |dr|/a
constexpr double kTol17 =
    1e-8;  // TOL-17 : Kepler e = 0,9, 1000 periodes ou temps intermediaire, |dr|/a
constexpr double kTol18 =
    1e-10;  // TOL-18 : reversibilite e = 0,9, 10 periodes aller-retour, |dr|/a

sim::Ias15Config kepler_config() {
    sim::Ias15Config c{};
    c.eps = 1e-9;
    c.pn = false;
    c.kernel = sim::Kernel::Pairwise;
    c.threads = 1;
    c.primary_index = 0;
    return c;
}

glm::dvec3 relative_position(const sim::State& s) {
    return s.position_m[1] - s.position_m[0];
}

void report(const char* id, const char* config, double measured, double tol, std::uint64_t steps) {
    std::cout << "[CA-10] " << id << " | " << config << " | mesure " << measured << " | seuil "
              << tol << " | pas " << steps << " | " << (measured <= tol ? "PASS" : "FAIL") << '\n';
}

}  // namespace

TEST_CASE("TOL-16: Kepler e = 0, 1000 periodes", "[sim][ca10][kepler]") {
    const tst::KeplerSetup k = tst::make_kepler(sim::kAuM, 0.0, kT0);
    sim::Ias15 integ(kepler_config());
    integ.reset(k.initial);
    const double t_end = kT0 + 1000.0 * k.period_s;
    const sim::State s = sim::advance_to_natural_sample(integ, t_end);
    const double err = glm::length(relative_position(s) - relative_position(k.initial)) / k.a_m;
    report("TOL-16", "e=0, a=1 au, 1000 P", err, kTol16, integ.step_count());
    REQUIRE(err <= kTol16);
}

TEST_CASE("TOL-17: Kepler e = 0,9, 1000 periodes", "[sim][ca10][kepler]") {
    const tst::KeplerSetup k = tst::make_kepler(sim::kAuM, 0.9, kT0);
    sim::Ias15 integ(kepler_config());
    integ.reset(k.initial);
    const sim::State s = sim::advance_to_natural_sample(integ, kT0 + 1000.0 * k.period_s);
    const double err = glm::length(relative_position(s) - relative_position(k.initial)) / k.a_m;
    report("TOL-17", "e=0,9, a=1 au, depart periastre, 1000 P", err, kTol17, integ.step_count());
    REQUIRE(err <= kTol17);
}

TEST_CASE("TOL-17: Kepler e = 0,9, t = 10,37 P contre l'equation de Kepler",
          "[sim][ca10][kepler]") {
    const tst::KeplerSetup k = tst::make_kepler(sim::kAuM, 0.9, kT0);
    sim::Ias15 integ(kepler_config());
    integ.reset(k.initial);
    const double t = 10.37 * k.period_s;
    const sim::State s = sim::advance_to_natural_sample(integ, kT0 + t);
    const glm::dvec3 want = tst::kepler_relative_position(k, t);
    const double err = glm::length(relative_position(s) - want) / k.a_m;
    report("TOL-17", "e=0,9, t=10,37 P, position analytique", err, kTol17, integ.step_count());
    REQUIRE(err <= kTol17);
}

TEST_CASE("TOL-18: reversibilite e = 0,9, 10 periodes aller-retour", "[sim][ca10][kepler]") {
    const tst::KeplerSetup k = tst::make_kepler(sim::kAuM, 0.9, kT0);
    sim::Ias15 forward(kepler_config());
    forward.reset(k.initial);
    const double span = 10.0 * k.period_s;
    sim::State turn = sim::advance_to_natural_sample(forward, kT0 + span);
    // Retour : vitesses inversees, 10 periodes de plus ; on retombe sur la position initiale.
    turn.t_tdb_s = kT0;
    for (auto& v : turn.velocity_m_per_s) {
        v = -v;
    }
    sim::Ias15 backward(kepler_config());
    backward.reset(turn);
    const sim::State end = sim::advance_to_natural_sample(backward, kT0 + span);
    const double err = glm::length(relative_position(end) - relative_position(k.initial)) / k.a_m;
    report("TOL-18", "e=0,9, 10 P aller puis 10 P retour (vitesses inversees)", err, kTol18,
           forward.step_count() + backward.step_count());
    REQUIRE(err <= kTol18);
}
