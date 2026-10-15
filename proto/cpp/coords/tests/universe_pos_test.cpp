// CA-22 (spec 8.3) : precision multi-echelle numerique, mesuree par les tests de `coords`.
#include "pandora/coords/universe_pos.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>

using pandora::coords::CELL_SIZE_M;
using pandora::coords::HALF_CELL_M;
using pandora::coords::UniversePos;

namespace {
constexpr double kOneMillimetre = 1.0e-3;

bool is_normalized(const UniversePos& p) {
    for (int axis = 0; axis < 3; ++axis) {
        if (p.offset_m[axis] < -HALF_CELL_M || p.offset_m[axis] >= HALF_CELL_M) {
            return false;
        }
    }
    return true;
}
}  // namespace

TEST_CASE("coords: constantes 2^40 et 2^39", "[coords]") {
    STATIC_REQUIRE(CELL_SIZE_M == 1099511627776.0);
    STATIC_REQUIRE(HALF_CELL_M == 549755813888.0);
}

TEST_CASE("coords: normalisation |decalage| <= 2^39", "[coords]") {
    const UniversePos raw{{1, -2, 3},
                          {3.0 * CELL_SIZE_M + 5.0, -2.5 * CELL_SIZE_M, 0.25 * CELL_SIZE_M}};
    const UniversePos n = raw.normalize();
    CHECK(is_normalized(n));
    CHECK(n.cell[0] == 4);
    CHECK(n.offset_m.x == 5.0);
    CHECK(n.cell[1] ==
          -4);  // -2.5 cellules => -0.5 cellule (= -2^39, borne incluse) et deux cellules en moins
    CHECK(n.offset_m.y == -HALF_CELL_M);
    CHECK(pandora::coords::sub(n, raw) == glm::dvec3(0.0));  // meme position physique
}

TEST_CASE("coords: valeurs enormes restent normalisees et exactes", "[coords]") {
    const UniversePos far = pandora::coords::from_meters({1.0e26, -3.0e25, 2.0e24});
    CHECK(is_normalized(far));
    const glm::dvec3 back = pandora::coords::to_meters(far);
    CHECK(back.x == 1.0e26);
    CHECK(back.y == -3.0e25);
    CHECK(back.z == 2.0e24);
}

TEST_CASE("CA-22: deux objets a 10 km, en 0, 1e21 et 1e26 m, |d - 10000| <= 1 mm",
          "[coords][CA-22]") {
    for (const double distance_from_origin : {0.0, 1.0e21, 1.0e26}) {
        const UniversePos a = pandora::coords::from_meters({distance_from_origin, 0.0, 0.0});
        const UniversePos b = a.add({10000.0, 0.0, 0.0});
        const glm::dvec3 d = pandora::coords::sub(b, a);
        INFO("distance a l'origine = " << distance_from_origin);
        CHECK(std::abs(glm::length(d) - 10000.0) <= kOneMillimetre);
        CHECK(std::abs(d.x - 10000.0) <= kOneMillimetre);

        // Diagonale et chemin retour : b -> a -> b.
        const UniversePos c = b.add({-3000.0, 4000.0, 0.0});
        const glm::dvec3 e = pandora::coords::sub(c, a);
        CHECK(std::abs(glm::length(e) - std::hypot(7000.0, 4000.0)) <= kOneMillimetre);
        const glm::vec3 rel = b.to_camera_relative_f32(a);
        CHECK(std::abs(static_cast<double>(rel.x) - 10000.0) <= kOneMillimetre);
    }
}

TEST_CASE("coords: add repetes sans derive entre cellules", "[coords]") {
    UniversePos p =
        pandora::coords::from_meters({5.0e11, 0.0, 0.0});  // proche d'une frontiere de cellule
    const UniversePos start = p;
    for (int i = 0; i < 1000; ++i) {
        p = p.add({1000.0, 0.0, 0.0});
    }
    const glm::dvec3 d = pandora::coords::sub(p, start);
    CHECK(std::abs(d.x - 1.0e6) <= kOneMillimetre);
    CHECK(is_normalized(p));
}
