#include <oneapi/tbb/info.h>
#include <picosha2.h>

#include <catch2/catch_test_macros.hpp>
#include <nlohmann/json.hpp>

#include "det_math/det_math.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/runner.hpp"
#include "pandora/sim/scene.hpp"
#include "pandora/sim/state.hpp"

// Test vide du module (L0) : verifie que les en-tetes publics et les dependances (json, SHA-256,
// oneTBB) sont utilisables depuis un test.
TEST_CASE("sim: test vide du module (L0)", "[sim]") {
    REQUIRE(picosha2::hash256_hex_string(std::string("abc")) ==
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    REQUIRE(nlohmann::json::parse("{\"a\":1}")["a"] == 1);
    REQUIRE(oneapi::tbb::info::default_concurrency() >= 1);
}
