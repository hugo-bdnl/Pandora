#include "pandora/procgen/galaxy.hpp"

#include <limits>
#include <numeric>
#include <stdexcept>
#include <utility>

#include "pandora/procgen/splitmix64.hpp"

namespace pandora::procgen {

namespace {
constexpr std::string_view kShufflePrefix = "shuffle:";
}

std::optional<std::uint64_t> parse_u64_decimal(std::string_view text) {
    if (text.empty()) {
        return std::nullopt;
    }
    constexpr std::uint64_t kMax = std::numeric_limits<std::uint64_t>::max();
    std::uint64_t value = 0;
    for (const char c : text) {
        if (c < '0' || c > '9') {
            return std::nullopt;
        }
        const auto digit = static_cast<std::uint64_t>(c - '0');
        if (value > (kMax - digit) / 10) {
            return std::nullopt;  // depasse 2^64 - 1
        }
        value = value * 10 + digit;
    }
    return value;
}

std::optional<VisitOrder> parse_visit_order(std::string_view text) {
    if (text == "forward") {
        return VisitOrder{VisitOrder::Kind::Forward, 0};
    }
    if (text == "reverse") {
        return VisitOrder{VisitOrder::Kind::Reverse, 0};
    }
    if (text.substr(0, kShufflePrefix.size()) == kShufflePrefix) {
        const auto seed = parse_u64_decimal(text.substr(kShufflePrefix.size()));
        if (seed) {
            return VisitOrder{VisitOrder::Kind::Shuffle, *seed};
        }
    }
    return std::nullopt;
}

std::uint64_t checked_object_count(std::uint64_t regions, std::uint64_t per_region) {
    if (regions != 0 && per_region > std::numeric_limits<std::uint64_t>::max() / regions) {
        throw std::length_error("procgen: regions * per_region deborde d'un u64");
    }
    return regions * per_region;
}

std::vector<std::uint64_t> visit_sequence(std::uint64_t count, const VisitOrder& order) {
    std::vector<std::uint64_t> seq(count);
    std::iota(seq.begin(), seq.end(), std::uint64_t{0});
    switch (order.kind) {
        case VisitOrder::Kind::Forward:
            break;
        case VisitOrder::Kind::Reverse:
            for (std::uint64_t i = 0; i < count / 2; ++i) {
                std::swap(seq[i], seq[count - 1 - i]);
            }
            break;
        case VisitOrder::Kind::Shuffle: {
            SplitMix64Stream stream(order.shuffle_seed);
            for (std::uint64_t i = count; i > 1; --i) {  // i = taille de la zone encore a melanger
                const std::uint64_t j = stream.next() % i;
                std::swap(seq[i - 1], seq[j]);
            }
            break;
        }
    }
    return seq;
}

std::vector<GalaxyObject> generate_galaxy(std::uint64_t seed, std::uint64_t regions,
                                          std::uint64_t per_region, std::uint32_t version,
                                          const VisitOrder& order) {
    const std::uint64_t count = checked_object_count(regions, per_region);
    const std::vector<std::uint64_t> seq = visit_sequence(count, order);
    std::vector<GalaxyObject> out(
        count);  // rempli dans l'ordre canonique, visite dans l'ordre `seq`
    for (const std::uint64_t flat : seq) {
        out[flat] = generate(seed, flat / per_region, flat % per_region, version);
    }
    return out;
}

}  // namespace pandora::procgen
