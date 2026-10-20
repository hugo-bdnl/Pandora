#include "pandora/app/options.hpp"

#include <catch2/catch_test_macros.hpp>
#include <string_view>
#include <vector>

namespace {
pandora::app::ParseResult parse(const std::vector<std::string_view>& args) {
    return pandora::app::parse_options(args);
}
}  // namespace

TEST_CASE("options: arguments valides", "[app][cli]") {
    const auto r = parse({"--scenario", "path", "--present", "fifo", "--validation", "on",
                          "--out-dir", "out", "--duration-s", "5", "--warmup-s", "1.5"});
    if (!r.options.has_value()) {
        FAIL("options invalides : " << r.error);
    }
    const pandora::app::Options opts = *r.options;
    CHECK(opts.scenario == pandora::app::Scenario::Path);
    CHECK(opts.present == pandora::render::PresentMode::Fifo);
    CHECK(opts.validation);
    CHECK(opts.duration_s == 5.0);
    CHECK(opts.warmup_s == 1.5);
    CHECK(opts.scene == "r1");
}

TEST_CASE("options: refus explicites", "[app][cli]") {
    const std::vector<std::string_view> base = {"--scenario",   "path", "--present", "immediate",
                                                "--validation", "off",  "--out-dir", "o"};
    REQUIRE(parse(base).options.has_value());
    CHECK_FALSE(parse({}).options.has_value());
    CHECK_FALSE(
        parse({"--scenario", "nope", "--present", "fifo", "--validation", "on", "--out-dir", "o"})
            .options.has_value());
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "on"})
                    .options.has_value());  // --out-dir manquant
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "on", "--out-dir",
                       "o", "--duration-s", "-3"})
                    .options.has_value());
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "on", "--out-dir",
                       "o", "--duration-s", "12abc"})
                    .options.has_value());
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "on", "--out-dir",
                       "o", "--bogus", "1"})
                    .options.has_value());
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "on", "--out-dir",
                       "o", "--duration-s", "0"})
                    .options.has_value());  // 0 reserve a free
    CHECK(parse({"--scenario", "free", "--present", "fifo", "--validation", "on", "--out-dir", "o",
                 "--duration-s", "0"})
              .options.has_value());
    CHECK_FALSE(parse({"--scenario", "path", "--present", "fifo", "--validation", "maybe",
                       "--out-dir", "o"})
                    .options.has_value());
    CHECK_FALSE(
        parse({"--scenario", "path", "--present", "fifo", "--validation", "on", "--out-dir"})
            .options.has_value());  // valeur manquante
}

TEST_CASE("options: warp par defaut selon le scenario (spec 4.3)", "[app][cli]") {
    const auto warp_of = [](std::string_view scenario, std::vector<std::string_view> extra = {}) {
        std::vector<std::string_view> args = {"--scenario",   scenario, "--present", "fifo",
                                              "--validation", "off",    "--out-dir", "o"};
        args.insert(args.end(), extra.begin(), extra.end());
        const auto r = pandora::app::parse_options(args);
        REQUIRE(r.options.has_value());
        return r.options->warp_years_per_s;
    };
    CHECK(warp_of("path") == 1.0);    // physique r1 a 1 an/s
    CHECK(warp_of("jitter") == 1.0);  // idem (spec 4.3)
    CHECK(warp_of("free") == 1.0);
    CHECK(warp_of("shots") == 0.0);  // physique en pause a T0
    CHECK(warp_of("zfight") == 0.0);
    CHECK(warp_of("drawcalls") == 0.0);
    CHECK(warp_of("stars") == 0.0);
    CHECK(warp_of("path", {"--warp-years-per-s", "0"}) == 0.0);  // explicite l'emporte
    CHECK(warp_of("shots", {"--warp-years-per-s", "2.5"}) == 2.5);
}
