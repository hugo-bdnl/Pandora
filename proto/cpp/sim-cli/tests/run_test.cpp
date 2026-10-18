// Tests de `pandora-sim run` (spec 002, 4.2) : arguments, codes de sortie, format de sortie, accord
// avec la reference TS (hachages D7 et nombre de pas), tranches (--slices) et instantane
// (--snapshot-at-years), CA-15.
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

std::string shared(const std::string& rel) {
    return std::string(PANDORA_SHARED_DIR) + "/" + rel;
}

int run(const std::vector<std::string>& words) {
    std::vector<std::string_view> args(words.begin(), words.end());
    return pandora::sim_cli::run_cli(args);
}

fs::path temp_out(const char* tag) {
    static std::atomic<int> counter{0};
    return fs::temp_directory_path() /
           ("pandora-simcli-run-" + std::string(tag) + "-" + std::to_string(counter++) + ".json");
}

nlohmann::json read_json(const fs::path& p) {
    std::ifstream f(p);
    REQUIRE(f);
    return nlohmann::json::parse(f);
}

std::vector<std::string> run_args(const fs::path& out, std::vector<std::string> extra = {}) {
    std::vector<std::string> a = {"run",       "--scene", shared("data/scenes/r1-massive.json"),
                                  "--years",   "2",       "--out",
                                  out.string()};
    a.insert(a.end(), extra.begin(), extra.end());
    return a;
}

nlohmann::json run_ok(const char* tag, std::vector<std::string> extra = {}) {
    const fs::path out = temp_out(tag);
    REQUIRE(run(run_args(out, std::move(extra))) == kExitOk);
    nlohmann::json doc = read_json(out);
    fs::remove(out);
    return doc;
}

}  // namespace

TEST_CASE(
    "sim-cli run: sortie conforme et accord avec la reference TS (hachages D7, nombre de pas)",
    "[sim-cli][run]") {
    const nlohmann::json doc = run_ok("ok", {"--sample-years", "1"});
    const auto ref = read_json(shared("reference/ts/r1-100y.json"));

    REQUIRE(doc.at("schema") == "pandora-state/1");
    REQUIRE(doc.at("variant") == "cpp");
    REQUIRE((doc.at("build") == "debug" || doc.at("build") == "release"));
    REQUIRE_FALSE(doc.at("gitCommit").get<std::string>().empty());
    REQUIRE(doc.at("scene") == "r1");
    REQUIRE(doc.at("eps") == 1e-9);
    REQUIRE(doc.at("pn") == "on");
    REQUIRE(doc.at("kernel") == "pairwise");
    REQUIRE(doc.at("threads") == 1);
    REQUIRE(doc.at("integrationWallS").get<double>() > 0.0);
    REQUIRE(doc.at("yearsPerS").get<double>() > 0.0);
    REQUIRE(doc.at("meanIterations").get<double>() > 1.0);

    REQUIRE(doc.at("samples").size() == 2);
    for (std::size_t k = 1; k <= 2; ++k) {
        const auto& got = doc.at("samples").at(k - 1);
        const auto& want = ref.at("samples").at(k);
        REQUIRE(got.at("tTdbS") == want.at("tTdbS"));
        REQUIRE(got.at("stateSha256") == want.at("stateSha256"));
        REQUIRE(got.at("stepsSoFar") == want.at("stepsSoFar"));
        REQUIRE(got.at("bodies").size() == 14);
        REQUIRE(got.at("bodies").at(3).at("positionM") == want.at("bodies").at(3).at("positionM"));
    }
    REQUIRE(doc.at("final").at("stateSha256") == ref.at("samples").at(2).at("stateSha256"));
    REQUIRE(doc.at("stepCount") == ref.at("samples").at(2).at("stepsSoFar"));
}

TEST_CASE("sim-cli run: CA-15, tranches et instantane ne changent pas l'etat final",
          "[sim-cli][run][ca15]") {
    const auto base = run_ok("base");
    const std::string want = base.at("final").at("stateSha256");

    const auto sliced = run_ok("slices", {"--slices", "3600"});
    REQUIRE(sliced.at("final").at("stateSha256") == want);
    REQUIRE(sliced.at("stepCount") == base.at("stepCount"));

    const auto snap = run_ok("snap", {"--snapshot-at-years", "0.9"});
    REQUIRE(snap.at("final").at("stateSha256") == want);
    REQUIRE(snap.at("stepCount") == base.at("stepCount"));
    REQUIRE(snap.at("snapshot").at("restoredInFreshIntegrator") == true);
    REQUIRE(snap.at("snapshot").at("tTdbS").get<double>() >= 820497600.0 + 0.9 * 31557600.0);

    const auto sampled = run_ok(
        "sampled", {"--sample-years", "0.25", "--slices", "7", "--snapshot-at-years", "1.1"});
    REQUIRE(sampled.at("samples").size() == 8);
    REQUIRE(sampled.at("final").at("stateSha256") == want);
}

TEST_CASE("sim-cli run: options eps et pn", "[sim-cli][run]") {
    const auto base = run_ok("base2");
    const auto no_pn = run_ok("nopn", {"--pn", "off"});
    REQUIRE(no_pn.at("pn") == "off");
    REQUIRE(no_pn.at("final").at("stateSha256") != base.at("final").at("stateSha256"));
    const auto loose = run_ok("eps", {"--eps", "1e-7"});
    REQUIRE(loose.at("eps") == 1e-7);
    REQUIRE(loose.at("stepCount").get<int>() < base.at("stepCount").get<int>());
}

TEST_CASE("sim-cli run: arguments invalides, code 2", "[sim-cli][run]") {
    const fs::path out = temp_out("bad");
    const auto good = run_args(out);

    const auto with_extra = [&](std::vector<std::string> extra) {
        auto a = good;
        a.insert(a.end(), extra.begin(), extra.end());
        return a;
    };
    const auto with_years = [&](const std::string& value) {
        auto a = good;
        a[4] = value;
        return a;
    };

    SECTION("annees invalides") {
        for (const char* bad : {"0", "-1", "abc", "nan", "inf", "", "1e999", "+2", " 2", "2 "}) {
            INFO(bad);
            REQUIRE(run(with_years(bad)) == kExitInvalidArguments);
        }
    }
    SECTION("options invalides") {
        for (const std::vector<std::string>& extra : std::vector<std::vector<std::string>>{
                 {"--eps", "0"},
                 {"--eps", "-1e-9"},
                 {"--eps", "x"},
                 {"--pn", "maybe"},
                 {"--kernel", "magic"},
                 {"--threads", "0"},
                 {"--threads", "2"},  // pairwise est mono-fil
                 {"--threads", "-1"},
                 {"--threads", "257", "--kernel", "per-target"},
                 {"--threads", "1000", "--kernel", "per-target"},
                 {"--sample-years", "0"},
                 {"--sample-years", "1e-12"},  // trop d'echantillons
                 {"--slices", "0"},
                 {"--slices", "x"},
                 {"--snapshot-at-years", "2"},
                 {"--snapshot-at-years", "0"},
                 {"--bogus", "1"},
                 {"--eps", "1e-9", "--eps", "1e-8"},
             }) {
            INFO(extra.front());
            REQUIRE(run(with_extra(extra)) == kExitInvalidArguments);
        }
    }
    SECTION("option obligatoire manquante") {
        for (const std::size_t drop : {1U, 3U, 5U}) {
            auto a = good;
            a.erase(a.begin() + static_cast<std::ptrdiff_t>(drop),
                    a.begin() + static_cast<std::ptrdiff_t>(drop) + 2);
            INFO(good[drop]);
            REQUIRE(run(a) == kExitInvalidArguments);
        }
    }
    REQUIRE_FALSE(fs::exists(out));
}

TEST_CASE("sim-cli run: erreurs d'execution, code 1", "[sim-cli][run]") {
    const fs::path out = temp_out("rt");
    auto missing_scene = run_args(out);
    missing_scene[2] = (fs::temp_directory_path() / "pandora-absent-scene.json").string();
    REQUIRE(run(missing_scene) == kExitRuntimeError);

    REQUIRE(run(run_args(out, {"--kernel", "per-target", "--threads", "2"})) ==
            kExitRuntimeError);  // P3

    const fs::path unwritable = fs::temp_directory_path() / "pandora-absent-dir" / "x.json";
    REQUIRE(run(run_args(unwritable)) == kExitRuntimeError);
    REQUIRE_FALSE(fs::exists(out));
}
