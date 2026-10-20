#include "stars/star_catalog.hpp"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <fstream>
#include <numeric>
#include <stdexcept>
#include <string>
#include <string_view>

namespace pandora::render::stars {

namespace {

constexpr std::string_view kHeader = "id,x_pc,y_pc,z_pc,mag,ci,proper";
constexpr double kMinBv = -0.4;
constexpr double kMaxBv = 2.0;

[[noreturn]] void fail(std::size_t line, const std::string& what) {
    throw std::runtime_error("catalogue HYG, ligne " + std::to_string(line) + " : " + what);
}

std::vector<std::string_view> split(std::string_view line) {
    std::vector<std::string_view> fields;
    std::size_t start = 0;
    while (true) {
        const std::size_t comma = line.find(',', start);
        if (comma == std::string_view::npos) {
            fields.push_back(line.substr(start));
            return fields;
        }
        fields.push_back(line.substr(start, comma - start));
        start = comma + 1;
    }
}

double parse_double(std::string_view text, std::size_t line, const char* name) {
    double value = 0.0;
    const auto [end, error] = std::from_chars(text.data(), text.data() + text.size(), value);
    if (error != std::errc{} || end != text.data() + text.size() || !std::isfinite(value)) {
        fail(line, std::string("champ ") + name + " invalide : '" + std::string(text) + "'");
    }
    return value;
}

// Lieu de Planck, approximation cubique de Kim et al. 2002 (chromaticite CIE 1931 x,y), valide de
// 1667 K a 25000 K (https://en.wikipedia.org/wiki/Planckian_locus, section "Approximation",
// consultee 2026-10-19).
glm::dvec2 planckian_xy(double t) {
    const double t2 = t * t;
    const double t3 = t2 * t;
    const double x = t <= 4000.0
                         ? -0.2661239e9 / t3 - 0.2343589e6 / t2 + 0.8776956e3 / t + 0.179910
                         : -3.0258469e9 / t3 + 2.1070379e6 / t2 + 0.2226347e3 / t + 0.240390;
    const double x2 = x * x;
    const double x3 = x2 * x;
    double y = 0.0;
    if (t <= 2222.0) {
        y = -1.1063814 * x3 - 1.34811020 * x2 + 2.18555832 * x - 0.20219683;
    } else if (t <= 4000.0) {
        y = -0.9549476 * x3 - 1.37418593 * x2 + 2.09137015 * x - 0.16748867;
    } else {
        y = 3.0817580 * x3 - 5.87338670 * x2 + 3.75112997 * x - 0.37001483;
    }
    return {x, y};
}

}  // namespace

std::vector<CatalogStar> parse_catalog(std::istream& in) {
    std::string line;
    std::size_t number = 0;
    if (!std::getline(in, line)) {
        fail(1, "fichier vide");
    }
    ++number;
    if (!line.empty() && line.back() == '\r') {
        line.pop_back();
    }
    if (line != kHeader) {
        fail(number, "en-tete inattendu : '" + line + "'");
    }
    std::vector<CatalogStar> stars;
    stars.reserve(100'000);
    while (std::getline(in, line)) {
        ++number;
        if (!line.empty() && line.back() == '\r') {
            line.pop_back();
        }
        if (line.empty()) {
            continue;
        }
        const std::vector<std::string_view> f = split(line);
        if (f.size() < 6) {
            fail(number, "moins de 6 champs");
        }
        CatalogStar star;
        const double id = parse_double(f[0], number, "id");
        if (id < 0.0 || id > 4.0e9 || id != std::floor(id)) {
            fail(number, "id invalide");
        }
        star.id = static_cast<std::uint32_t>(id);
        const glm::dvec3 pc(parse_double(f[1], number, "x_pc"), parse_double(f[2], number, "y_pc"),
                            parse_double(f[3], number, "z_pc"));
        if (pc == glm::dvec3(0.0)) {
            continue;  // le Soleil du catalogue est exclu (spec F7)
        }
        star.position_m = pc * kParsecM;
        star.magnitude = parse_double(f[4], number, "mag");
        if (!f[5].empty()) {
            star.color_index_bv = parse_double(f[5], number, "ci");
            star.has_color_index = true;
        }
        stars.push_back(star);
    }
    return stars;
}

std::vector<CatalogStar> load_catalog(const std::filesystem::path& path) {
    std::ifstream in(path, std::ios::binary);
    if (!in) {
        throw std::runtime_error("catalogue HYG introuvable : " + path.string());
    }
    return parse_catalog(in);
}

double flux_from_magnitude(double magnitude) {
    return kFluxAtReferenceMagnitude * std::pow(10.0, -0.4 * (magnitude - kReferenceMagnitude));
}

double temperature_from_bv(double bv) {
    const double c = std::clamp(bv, kMinBv, kMaxBv);
    return 4600.0 * (1.0 / (0.92 * c + 1.7) + 1.0 / (0.92 * c + 0.62));
}

glm::vec3 blackbody_linear_rgb(double kelvin) {
    const glm::dvec2 xy = planckian_xy(std::clamp(kelvin, 1667.0, 25000.0));
    // XYZ avec Y = 1, puis matrice XYZ -> sRGB lineaire (IEC 61966-2-1, primaires Rec. 709, D65).
    const double X = xy.x / xy.y;
    const double Z = (1.0 - xy.x - xy.y) / xy.y;
    glm::dvec3 rgb(3.2406 * X - 1.5372 - 0.4986 * Z, -0.9689 * X + 1.8758 + 0.0415 * Z,
                   0.0557 * X - 0.2040 + 1.0570 * Z);
    rgb = glm::max(rgb, glm::dvec3(0.0));
    const double luminance = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
    return glm::vec3(rgb / luminance);
}

std::vector<std::size_t> brightest(std::span<const CatalogStar> stars, std::size_t count) {
    std::vector<std::size_t> order(stars.size());
    std::iota(order.begin(), order.end(), std::size_t{0});
    count = std::min(count, order.size());
    std::partial_sort(order.begin(), order.begin() + static_cast<std::ptrdiff_t>(count),
                      order.end(), [&](std::size_t a, std::size_t b) {
                          if (stars[a].magnitude != stars[b].magnitude) {
                              return stars[a].magnitude < stars[b].magnitude;
                          }
                          return stars[a].id < stars[b].id;
                      });
    order.resize(count);
    return order;
}

}  // namespace pandora::render::stars
