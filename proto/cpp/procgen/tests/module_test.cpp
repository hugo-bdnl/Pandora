// Tests du generateur procedural (spec 002, 2.3 ; CA-16, CA-17).
//
// Valeurs de reference : calculees par `tests/reference/procgen_ref.py` (Python pur, independant du
// code C++), jamais par ce module. Les flottants sont en hexadecimal exact et compares bit a bit
// (==).
#include <algorithm>
#include <array>
#include <catch2/catch_test_macros.hpp>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

#include "pandora/procgen/galaxy.hpp"
#include "pandora/procgen/procgen.hpp"
#include "pandora/procgen/splitmix64.hpp"

namespace pg = pandora::procgen;

namespace {

struct ReferenceObject {
    std::uint64_t seed;
    std::uint64_t region;
    std::uint64_t index;
    std::uint32_t version;
    std::array<std::int64_t, 3> cell;
    std::array<double, 3> offset_m;
    double luminosity_rel;
    double color_u;
};

const std::vector<ReferenceObject>& reference_objects() {
    static const std::vector<ReferenceObject> refs = {
        {0,
         0,
         0,
         0,
         {349316387, -62399474, -22396711},
         {0x1.0084ac0000000p+39, 0x1.fbf7c70000000p+37, 0x1.0f404cc000000p+38},
         0x1.f1177150e4990p-1,
         0x1.b39896a51a870p-4},
        {42,
         3,
         17,
         1,
         {32337827, 319565987, 12550944},
         {0x1.f2e10e2000000p+39, 0x1.cb1e4a0000000p+39, 0x1.2cdfb00000000p+31},
         0x1.acf2bf7028c22p-1,
         0x1.ebcd1a19bc696p-1},
        {0xDEADBEEFCAFEF00DULL,
         9,
         999,
         7,
         {-328264764, -263464983, -3479811},
         {0x1.95a6600000000p+35, 0x1.44fd1c0000000p+38, 0x1.1f509dc000000p+37},
         0x1.823c9361bca80p-6,
         0x1.d4b2c703fb7b9p-1},
        {UINT64_MAX,
         UINT64_MAX,
         UINT64_MAX,
         UINT32_MAX,
         {-279174504, -212062326, -13208020},
         {0x1.9f41f40000000p+38, 0x1.58e27a0000000p+39, 0x1.60bf382000000p+38},
         0x1.c0d936165415fp-1,
         0x1.e0ebf45942203p-1},
    };
    return refs;
}

constexpr const char* kHashSeed42_10x1000_v1 =
    "85c7d43e749d197c3f1b24feb68bcbe95e60525537758d1f8f80b9ac3935fa27";
constexpr const char* kHashSeed42_10x1000_v2 =
    "5e09b95e4565eeee4b6630a68f325a0d592c9851ca4772a0cf589c33e452ef19";
constexpr const char* kHashSeed123456789_10x1000_v1 =
    "e73eb712fc41cfbeaf84b495f345d35b952f8138e9f7700c877e1bf01ab72b2a";

template <typename T>
T must(const std::optional<T>& v) {
    REQUIRE(v.has_value());
    return v.value_or(T{});
}

const pg::VisitOrder kForward{pg::VisitOrder::Kind::Forward, 0};
const pg::VisitOrder kReverse{pg::VisitOrder::Kind::Reverse, 0};
const pg::VisitOrder kShuffle42{pg::VisitOrder::Kind::Shuffle, 42};

}  // namespace

TEST_CASE("procgen: finaliseur SplitMix64 (valeurs connues)", "[procgen][reference]") {
    // Premiere sortie du flux SplitMix64 de graine 0 : mix(0x9E3779B97F4A7C15) (publiee, Vigna).
    REQUIRE(pg::splitmix64_mix(0x9E3779B97F4A7C15ULL) == 0xE220A8397B1DCDAFULL);
    REQUIRE(pg::splitmix64_mix(0) == 0);
    REQUIRE(pg::splitmix64_mix(1) == 0x5692161D100B05E5ULL);

    pg::SplitMix64Stream stream(0);
    REQUIRE(stream.next() == 0xE220A8397B1DCDAFULL);
}

TEST_CASE("procgen: generate() egale les valeurs de reference independantes (CA-17)",
          "[procgen][reference]") {
    for (const ReferenceObject& ref : reference_objects()) {
        const pg::GalaxyObject obj = pg::generate(ref.seed, ref.region, ref.index, ref.version);
        INFO("seed=" << ref.seed << " region=" << ref.region << " index=" << ref.index);
        REQUIRE(obj.cell == ref.cell);
        REQUIRE(obj.offset_m == ref.offset_m);  // egalite bit a bit
        REQUIRE(obj.luminosity_rel == ref.luminosity_rel);
        REQUIRE(obj.color_u == ref.color_u);
    }
}

TEST_CASE("procgen: invariants (offset dans [0 ; 2^40), uniformes dans [0 ; 1))", "[procgen]") {
    constexpr double kCell = 1099511627776.0;  // 2^40
    for (std::uint64_t i = 0; i < 2000; ++i) {
        const pg::GalaxyObject o = pg::generate(7, i % 13, i, 3);
        for (const double off : o.offset_m) {
            REQUIRE(off >= 0.0);
            REQUIRE(off < kCell);
        }
        REQUIRE(o.luminosity_rel >= 0.0);
        REQUIRE(o.luminosity_rel < 1.0);
        REQUIRE(o.color_u >= 0.0);
        REQUIRE(o.color_u < 1.0);
    }
}

TEST_CASE("procgen: params_hash de reference", "[procgen][reference]") {
    // SHA-256 de la chaine vide (FIPS 180-4).
    REQUIRE(pg::params_hash({}) ==
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");

    std::vector<pg::GalaxyObject> one{pg::generate(0, 0, 0, 0)};
    REQUIRE(pg::params_hash(one) ==
            "931bf5138e92e41801910a2de856f5cf1bca1a6b219bec8d7a6134c10650a992");

    const std::vector<pg::GalaxyObject> small = pg::generate_galaxy(42, 2, 3, 1, kForward);
    REQUIRE(small.size() == 6);
    REQUIRE(pg::params_hash(small) ==
            "a7ce125c0a47cf76cf3f8692a82360d537d6990bf95420d03ae8336b2c160d43");
}

TEST_CASE("procgen: CA-16, meme hachage quel que soit l'ordre de visite", "[procgen][ca16]") {
    const auto h_forward = pg::params_hash(pg::generate_galaxy(42, 10, 1000, 1, kForward));
    const auto h_reverse = pg::params_hash(pg::generate_galaxy(42, 10, 1000, 1, kReverse));
    const auto h_shuffle = pg::params_hash(pg::generate_galaxy(42, 10, 1000, 1, kShuffle42));

    REQUIRE(h_forward == kHashSeed42_10x1000_v1);  // valeur du script independant
    REQUIRE(h_reverse == h_forward);
    REQUIRE(h_shuffle == h_forward);

    SECTION("deux lancements identiques") {
        REQUIRE(pg::params_hash(pg::generate_galaxy(42, 10, 1000, 1, kShuffle42)) == h_forward);
    }
    SECTION("autre graine de melange : meme hachage") {
        const pg::VisitOrder other{pg::VisitOrder::Kind::Shuffle, 7};
        REQUIRE(pg::params_hash(pg::generate_galaxy(42, 10, 1000, 1, other)) == h_forward);
    }
    SECTION("version + 1 : hachage different") {
        const auto h_v2 = pg::params_hash(pg::generate_galaxy(42, 10, 1000, 2, kForward));
        REQUIRE(h_v2 != h_forward);
        REQUIRE(h_v2 == kHashSeed42_10x1000_v2);
    }
    SECTION("autre graine : hachage different et de reference") {
        REQUIRE(pg::params_hash(pg::generate_galaxy(123456789, 10, 1000, 1, kReverse)) ==
                kHashSeed123456789_10x1000_v1);
    }
}

TEST_CASE("procgen: sequences de visite", "[procgen][ca16]") {
    constexpr std::uint64_t n = 1000;

    const auto fwd = pg::visit_sequence(n, kForward);
    REQUIRE(fwd.size() == n);
    REQUIRE(fwd.front() == 0);
    REQUIRE(fwd.back() == n - 1);

    const auto rev = pg::visit_sequence(n, kReverse);
    REQUIRE(rev.front() == n - 1);
    REQUIRE(rev.back() == 0);

    const auto shuf = pg::visit_sequence(n, kShuffle42);
    REQUIRE(shuf != fwd);
    REQUIRE(shuf != rev);
    REQUIRE(shuf == pg::visit_sequence(n, kShuffle42));  // deterministe
    auto sorted = shuf;
    std::sort(sorted.begin(), sorted.end());
    REQUIRE(sorted == fwd);  // permutation

    REQUIRE(pg::visit_sequence(0, kShuffle42).empty());
}

TEST_CASE("procgen: analyse de l'ordre de visite", "[procgen]") {
    REQUIRE(must(pg::parse_visit_order("forward")).kind == pg::VisitOrder::Kind::Forward);
    REQUIRE(must(pg::parse_visit_order("reverse")).kind == pg::VisitOrder::Kind::Reverse);
    const auto s = must(pg::parse_visit_order("shuffle:42"));
    REQUIRE(s.kind == pg::VisitOrder::Kind::Shuffle);
    REQUIRE(s.shuffle_seed == 42);
    REQUIRE(pg::parse_visit_order("shuffle:18446744073709551615").has_value());

    for (const char* bad : {"", "Forward", "shuffle", "shuffle:", "shuffle:-1", "shuffle:4x",
                            "shuffle: 4", "shuffle:18446744073709551616", "backward"}) {
        INFO(bad);
        REQUIRE_FALSE(pg::parse_visit_order(bad).has_value());
    }
}

TEST_CASE("procgen: parse_u64_decimal strict", "[procgen]") {
    REQUIRE(must(pg::parse_u64_decimal("0")) == 0);
    REQUIRE(must(pg::parse_u64_decimal("18446744073709551615")) == UINT64_MAX);
    for (const char* bad : {"", "-1", "+1", " 1", "1 ", "1.0", "0x10", "1e3",
                            "18446744073709551616", "99999999999999999999"}) {
        INFO(bad);
        REQUIRE_FALSE(pg::parse_u64_decimal(bad).has_value());
    }
}

TEST_CASE("procgen: generate_galaxy refuse un nombre d'objets qui deborde", "[procgen]") {
    REQUIRE_THROWS_AS(pg::generate_galaxy(1, UINT64_MAX, 2, 0, kForward), std::length_error);
    REQUIRE_THROWS_AS(pg::checked_object_count(UINT64_MAX, 2), std::length_error);
    REQUIRE(pg::checked_object_count(10, 1000) == 10000);
}
