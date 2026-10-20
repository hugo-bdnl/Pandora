// Lot G4 : catalogue HYG, conversion pc -> m, flux en magnitude, couleur depuis B-V.
#include "stars/star_catalog.hpp"

#include <catch2/catch_approx.hpp>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <sstream>
#include <stdexcept>

using Catch::Approx;
using namespace pandora::render::stars;

namespace {

constexpr const char* kHeader = "id,x_pc,y_pc,z_pc,mag,ci,proper\n";

std::vector<CatalogStar> parse(const std::string& text) {
    std::istringstream in(text);
    return parse_catalog(in);
}

}  // namespace

TEST_CASE("le parsec vaut 648000/pi unites astronomiques (UAI 2015 B2)", "[stars]") {
    const double pi = std::acos(-1.0);
    CHECK(kParsecM == Approx(648000.0 / pi * 149597870700.0).epsilon(1e-15));
}

TEST_CASE("parse_catalog convertit les parsecs en metres et lit magnitude et B-V", "[stars]") {
    const auto stars =
        parse(std::string(kHeader) + "32263,-0.494323,2.476731,-0.758485,-1.44,0.009,Sirius\n" +
              "118360,1.689045,8.828648,9.308413,0.96,,\n");
    REQUIRE(stars.size() == 2);
    CHECK(stars[0].id == 32263);
    CHECK(stars[0].position_m.x == Approx(-0.494323 * kParsecM).epsilon(1e-14));
    CHECK(stars[0].position_m.y == Approx(2.476731 * kParsecM).epsilon(1e-14));
    CHECK(stars[0].position_m.z == Approx(-0.758485 * kParsecM).epsilon(1e-14));
    CHECK(stars[0].magnitude == Approx(-1.44));
    CHECK(stars[0].has_color_index);
    CHECK(stars[0].color_index_bv == Approx(0.009));
    CHECK_FALSE(stars[1].has_color_index);  // `ci` vide : B-V du Soleil
    CHECK(stars[1].color_index_bv == Approx(kDefaultColorIndexBv));
}

TEST_CASE("parse_catalog exclut le Soleil et refuse les lignes invalides", "[stars]") {
    CHECK(parse(std::string(kHeader) + "0,0,0,0,-26.7,0.656,Sol\n1,1,2,3,5,0.5,\n").size() == 1);
    CHECK_THROWS_AS(parse("id,x,y\n"), std::runtime_error);
    CHECK_THROWS_AS(parse(std::string(kHeader) + "1,1,2,abc,5,0.5,\n"), std::runtime_error);
    CHECK_THROWS_AS(parse(std::string(kHeader) + "1,1,2,3\n"), std::runtime_error);
    CHECK_THROWS_AS(parse(std::string(kHeader) + "1,1,2,3,nan,0.5,\n"), std::runtime_error);
}

TEST_CASE("le flux suit la loi de Pogson : 5 magnitudes = facteur 100", "[stars]") {
    CHECK(flux_from_magnitude(kReferenceMagnitude) == Approx(kFluxAtReferenceMagnitude));
    CHECK(flux_from_magnitude(1.0) / flux_from_magnitude(6.0) == Approx(100.0).epsilon(1e-12));
    CHECK(flux_from_magnitude(-1.44) / flux_from_magnitude(0.0) ==
          Approx(std::pow(10.0, 0.576)).epsilon(1e-12));
}

TEST_CASE("la temperature depuis B-V suit Ballesteros 2012", "[stars]") {
    // 4600 (1/(0,92 bv + 1,7) + 1/(0,92 bv + 0,62)) : Soleil (0,65) -> 5778 K ; B-V = 0 -> 10125 K.
    CHECK(temperature_from_bv(0.65) == Approx(5778.4).margin(0.5));
    CHECK(temperature_from_bv(0.0) == Approx(10125.2).margin(1.0));
    CHECK(temperature_from_bv(1.5) < temperature_from_bv(0.65));  // plus rouge = plus froid
    CHECK(std::isfinite(temperature_from_bv(-10.0)));             // bornee
    CHECK(std::isfinite(temperature_from_bv(10.0)));
}

TEST_CASE("la couleur du corps noir est normalisee en luminance et conforme au CIE", "[stars]") {
    const auto luminance = [](const glm::vec3& c) {
        return 0.2126F * c.r + 0.7152F * c.g + 0.0722F * c.b;
    };
    // Valeurs de reference : chromaticites du lieu de Planck (6500 K : x,y = 0,3135 ; 0,3237 ;
    // 3000 K : 0,4369 ; 0,4041) converties en sRGB lineaire (matrice XYZ -> Rec. 709), Y = 1.
    const glm::vec3 d65 = blackbody_linear_rgb(6500.0);
    CHECK(luminance(d65) == Approx(1.0).epsilon(1e-4));
    CHECK(d65.r == Approx(1.0425).margin(0.01));
    CHECK(d65.g == Approx(0.9839).margin(0.01));
    CHECK(d65.b == Approx(1.0346).margin(0.01));
    const glm::vec3 warm = blackbody_linear_rgb(3000.0);
    CHECK(luminance(warm) == Approx(1.0).epsilon(1e-4));
    CHECK(warm.r == Approx(1.7703).margin(0.02));
    CHECK(warm.g == Approx(0.8445).margin(0.02));
    CHECK(warm.b == Approx(0.2721).margin(0.02));
}

TEST_CASE("les etoiles bleues sont bleues et les rouges sont rouges, sans composante negative",
          "[stars]") {
    for (const double bv : {-0.4, -0.2, 0.0, 0.65, 1.0, 1.5, 2.0}) {
        const glm::vec3 c = star_color_linear_rgb(bv);
        CHECK(c.r >= 0.0F);
        CHECK(c.g >= 0.0F);
        CHECK(c.b >= 0.0F);
        CHECK(0.2126F * c.r + 0.7152F * c.g + 0.0722F * c.b == Approx(1.0).epsilon(1e-4));
    }
    const glm::vec3 blue = star_color_linear_rgb(-0.3);
    const glm::vec3 red = star_color_linear_rgb(1.5);
    CHECK(blue.b > blue.r);
    CHECK(red.r > red.b);
    const glm::vec3 sun = star_color_linear_rgb(0.65);
    CHECK(std::abs(sun.r - sun.b) < 0.2F);  // quasi blanc
}

TEST_CASE("brightest classe par magnitude puis par id", "[stars]") {
    const auto stars = parse(std::string(kHeader) + "7,1,0,0,2.0,0.5,\n3,0,1,0,-1.0,0.5,\n" +
                             "5,0,0,1,2.0,0.5,\n9,1,1,0,0.5,0.5,\n");
    const auto top = brightest(stars, 3);
    REQUIRE(top.size() == 3);
    CHECK(stars[top[0]].id == 3);
    CHECK(stars[top[1]].id == 9);
    CHECK(stars[top[2]].id == 5);  // egalite de magnitude : id le plus petit d'abord
    CHECK(brightest(stars, 10).size() == 4);
}
