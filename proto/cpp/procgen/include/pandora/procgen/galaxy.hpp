// Generation d'une galaxie factice entiere dans un ordre de visite donne (spec 002, 2.3).
// Le resultat est toujours range dans l'ordre canonique (region croissante, puis index croissant),
// quel que soit l'ordre de visite : c'est ce qui rend le hachage independant de cet ordre.
#pragma once

#include <cstdint>
#include <optional>
#include <string_view>
#include <vector>

#include "pandora/procgen/procgen.hpp"

namespace pandora::procgen {

struct VisitOrder {
    enum class Kind : std::uint8_t { Forward, Reverse, Shuffle };
    Kind kind = Kind::Forward;
    std::uint64_t shuffle_seed = 0;  // utilise seulement pour Shuffle
};

// "forward", "reverse" ou "shuffle:<u64 decimal>" ; tout autre texte donne std::nullopt.
std::optional<VisitOrder> parse_visit_order(std::string_view text);

// Entier decimal non signe strict (chiffres seulement, pas de signe ni d'espace, <= 2^64 - 1).
std::optional<std::uint64_t> parse_u64_decimal(std::string_view text);

// Borne du nombre d'objets d'un appel de generate_galaxy (usage CLI) : 2^26 = 67 108 864 objets,
// soit ~4,3 Go d'objets (64 o) + ~0,5 Go de sequence de visite ; au-dela, refus (code 2 cote CLI).
inline constexpr std::uint64_t kMaxObjectCount = std::uint64_t{1} << 26;

// regions * per_region ; std::length_error si le produit deborde d'un u64.
std::uint64_t checked_object_count(std::uint64_t regions, std::uint64_t per_region);

// Permutation de [0 ; count) donnant l'ordre de visite des objets (indice plat = region *
// per_region + index). Shuffle : Fisher-Yates descendant (i de count-1 a 1, j = flux.next() % (i +
// 1)).
std::vector<std::uint64_t> visit_sequence(std::uint64_t count, const VisitOrder& order);

// Genere regions x per_region objets en visitant dans `order`, renvoie l'ordre canonique.
std::vector<GalaxyObject> generate_galaxy(std::uint64_t seed, std::uint64_t regions,
                                          std::uint64_t per_region, std::uint32_t version,
                                          const VisitOrder& order);

}  // namespace pandora::procgen
