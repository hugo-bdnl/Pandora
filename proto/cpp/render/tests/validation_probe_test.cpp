#include <algorithm>
#include <catch2/catch_test_macros.hpp>

#include "pandora/render/validation.hpp"

// Preuve que le compteur compte (spec 2.1 F1, CA-25) : un appel valide ne produit aucune erreur, un
// appel volontairement invalide (tampon de taille 0) en produit au moins une, avec un identifiant
// VUID. Necessite un GPU Vulkan 1.3 et les couches de validation du SDK.
TEST_CASE("validation: le compteur compte les erreurs de validation", "[render][validation]") {
    const auto result = pandora::render::run_validation_probe();
    REQUIRE(result.errors_after_valid_call == 0);
    REQUIRE(result.errors_after_invalid_call >= 1);
    REQUIRE(result.invalid_call_aborted_by_layer);  // VK_TRUE : l'appel n'atteint pas le pilote
    REQUIRE_FALSE(result.messages.empty());
    const bool has_vuid =
        std::any_of(result.messages.begin(), result.messages.end(),
                    [](const std::string& m) { return m.find("VUID-") != std::string::npos; });
    REQUIRE(has_vuid);
}
