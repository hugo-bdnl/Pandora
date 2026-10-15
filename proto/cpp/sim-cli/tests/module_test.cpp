// Tests de la CLI pandora-sim, sous-commande procgen (spec 002, 4.2 ; CA-16, CA-17).
// Hachages de reference : `procgen/tests/reference/procgen_ref.py` (Python pur, independant).
#include <atomic>
#include <catch2/catch_test_macros.hpp>
#include <cstddef>
#include <filesystem>
#include <fstream>
#include <nlohmann/json.hpp>
#include <string>
#include <string_view>
#include <vector>

#include "pandora/sim_cli/cli.hpp"

namespace fs = std::filesystem;
using pandora::sim_cli::kExitInvalidArguments;
using pandora::sim_cli::kExitOk;
using pandora::sim_cli::kExitRuntimeError;

namespace {

constexpr const char* kHashSeed42_10x1000_v1 =
    "85c7d43e749d197c3f1b24feb68bcbe95e60525537758d1f8f80b9ac3935fa27";
constexpr const char* kHashSeed42_10x1000_v2 =
    "5e09b95e4565eeee4b6630a68f325a0d592c9851ca4772a0cf589c33e452ef19";

int run(const std::vector<std::string>& words) {
    std::vector<std::string_view> args(words.begin(), words.end());
    return pandora::sim_cli::run_cli(args);
}

fs::path temp_out(const char* tag) {
    static std::atomic<int> counter{0};
    return fs::temp_directory_path() /
           ("pandora-simcli-" + std::string(tag) + "-" + std::to_string(counter++) + ".json");
}

std::vector<std::string> procgen_args(const std::string& order, const std::string& version,
                                      const fs::path& out) {
    return {"procgen",   "--seed", "42",      "--regions", "10",    "--per-region", "1000",
            "--version", version,  "--order", order,       "--out", out.string()};
}

nlohmann::json read_json(const fs::path& p) {
    std::ifstream f(p);
    REQUIRE(f);
    return nlohmann::json::parse(f);
}

}  // namespace

TEST_CASE("sim-cli procgen: sortie conforme (schema, parametres, hachage de reference)",
          "[sim-cli][procgen]") {
    const fs::path out = temp_out("ok");
    REQUIRE(run(procgen_args("forward", "1", out)) == kExitOk);
    const nlohmann::json doc = read_json(out);
    fs::remove(out);

    REQUIRE(doc.at("schema") == "pandora-procgen/1");
    REQUIRE(doc.at("seed") == 42);
    REQUIRE(doc.at("regions") == 10);
    REQUIRE(doc.at("perRegion") == 1000);
    REQUIRE(doc.at("version") == 1);
    REQUIRE(doc.at("order") == "forward");
    REQUIRE(doc.at("count") == 10000);
    REQUIRE(doc.at("paramsSha256") == kHashSeed42_10x1000_v1);
    REQUIRE(doc.at("generationWallS").is_number());
    REQUIRE(doc.at("generationWallS").get<double>() >= 0.0);
}

TEST_CASE("sim-cli procgen: CA-16, hachage identique pour forward, reverse, shuffle:42",
          "[sim-cli][procgen][ca16]") {
    std::vector<std::string> hashes;
    for (const char* order : {"forward", "reverse", "shuffle:42", "shuffle:42"}) {
        const fs::path out = temp_out("ca16");
        REQUIRE(run(procgen_args(order, "1", out)) == kExitOk);
        hashes.push_back(read_json(out).at("paramsSha256").get<std::string>());
        fs::remove(out);
    }
    for (const auto& h : hashes) {
        REQUIRE(h == kHashSeed42_10x1000_v1);
    }

    const fs::path out = temp_out("v2");
    REQUIRE(run(procgen_args("forward", "2", out)) == kExitOk);
    const auto h2 = read_json(out).at("paramsSha256").get<std::string>();
    fs::remove(out);
    REQUIRE(h2 != hashes.front());
    REQUIRE(h2 == kHashSeed42_10x1000_v2);
}

TEST_CASE("sim-cli procgen: arguments invalides, code 2", "[sim-cli][procgen]") {
    const fs::path out = temp_out("bad");
    const auto base = procgen_args("forward", "1", out);

    auto with = [&](std::size_t value_pos, const std::string& value) {
        auto a = base;
        a[value_pos] = value;
        return a;
    };
    // base : [0]=procgen [1]=--seed [2]=42 [3]=--regions [4]=10 [5]=--per-region [6]=1000
    //        [7]=--version [8]=1 [9]=--order [10]=forward [11]=--out [12]=chemin

    SECTION("sans argument / sous-commande inconnue") {
        REQUIRE(run({}) == kExitInvalidArguments);
        REQUIRE(run({"bogus"}) == kExitInvalidArguments);
    }
    SECTION("valeurs numeriques invalides") {
        REQUIRE(run(with(2, "-1")) == kExitInvalidArguments);
        REQUIRE(run(with(2, "abc")) == kExitInvalidArguments);
        REQUIRE(run(with(2, "18446744073709551616")) == kExitInvalidArguments);
        REQUIRE(run(with(2, "")) == kExitInvalidArguments);
        REQUIRE(run(with(4, "0")) == kExitInvalidArguments);
        REQUIRE(run(with(6, "0")) == kExitInvalidArguments);
        REQUIRE(run(with(8, "4294967296")) == kExitInvalidArguments);
        REQUIRE(run(with(8, "-1")) == kExitInvalidArguments);
    }
    SECTION("produit regions x per-region qui deborde") {
        auto a = with(4, "18446744073709551615");
        a[6] = "2";
        REQUIRE(run(a) == kExitInvalidArguments);
    }
    SECTION("nombre d'objets au-dela de la borne documentee (2^26)") {
        auto a = with(4, "4611686018427387904");
        a[6] = "1";
        REQUIRE(run(a) == kExitInvalidArguments);
        auto b = with(4, "1000000000");
        b[6] = "1";
        REQUIRE(run(b) == kExitInvalidArguments);
        auto c = with(4, "67108865");
        c[6] = "1";
        REQUIRE(run(c) == kExitInvalidArguments);
    }
    SECTION("ordre invalide") {
        REQUIRE(run(with(10, "sideways")) == kExitInvalidArguments);
        REQUIRE(run(with(10, "shuffle:")) == kExitInvalidArguments);
        REQUIRE(run(with(10, "shuffle:-3")) == kExitInvalidArguments);
    }
    SECTION("option manquante (aucune valeur par defaut silencieuse)") {
        for (std::size_t drop : {1U, 3U, 5U, 7U, 9U, 11U}) {
            auto a = base;
            a.erase(a.begin() + static_cast<std::ptrdiff_t>(drop),
                    a.begin() + static_cast<std::ptrdiff_t>(drop) + 2);
            INFO("option retiree : " << base[drop]);
            REQUIRE(run(a) == kExitInvalidArguments);
        }
    }
    SECTION("option inconnue, dupliquee, sans valeur, argument positionnel") {
        auto unknown = base;
        unknown.insert(unknown.end(), {"--verbose", "1"});
        REQUIRE(run(unknown) == kExitInvalidArguments);

        auto dup = base;
        dup.insert(dup.end(), {"--seed", "43"});
        REQUIRE(run(dup) == kExitInvalidArguments);

        auto no_value = base;
        no_value.pop_back();
        REQUIRE(run(no_value) == kExitInvalidArguments);

        auto positional = base;
        positional.push_back("extra");
        REQUIRE(run(positional) == kExitInvalidArguments);
    }
    REQUIRE_FALSE(fs::exists(out));  // aucun refus n'a ecrit de fichier
}

TEST_CASE("sim-cli procgen: erreur d'execution (sortie non inscriptible), code 1",
          "[sim-cli][procgen]") {
    const fs::path missing_dir = fs::temp_directory_path() / "pandora-simcli-absent-dir" / "x.json";
    REQUIRE_FALSE(fs::exists(missing_dir.parent_path()));
    REQUIRE(run(procgen_args("forward", "1", missing_dir)) == kExitRuntimeError);
}

TEST_CASE("sim-cli procgen: le champ order est ecrit sous forme canonique", "[sim-cli][procgen]") {
    const fs::path out = temp_out("canon");
    REQUIRE(run(procgen_args("shuffle:042", "1", out)) == kExitOk);
    const nlohmann::json doc = read_json(out);
    fs::remove(out);
    REQUIRE(doc.at("order") == "shuffle:42");
    REQUIRE(doc.at("paramsSha256") == kHashSeed42_10x1000_v1);
}
