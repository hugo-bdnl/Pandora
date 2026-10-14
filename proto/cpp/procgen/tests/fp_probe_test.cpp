#include "pandora/procgen/fp_probe.hpp"

#include <catch2/catch_test_macros.hpp>

TEST_CASE("garde FMA: la bibliotheque procgen n'est pas fusionnee", "[procgen][determinism]") {
    REQUIRE(pandora::procgen::fp_probe() == 0.0);
}
