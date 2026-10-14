#include <catch2/catch_test_macros.hpp>

#include "pandora/coords/universe_pos.hpp"

TEST_CASE("coords: test vide du module (L0)", "[coords]") {
    STATIC_REQUIRE(pandora::coords::CELL_SIZE_M == 1099511627776.0);
}
