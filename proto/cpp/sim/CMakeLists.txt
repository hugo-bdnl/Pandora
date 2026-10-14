# Module sim (proprietaire : physics-dev). det_math/ et son code tiers sont compiles dans cette cible.
pandora_add_module(sim
  DEPS glm::glm nlohmann_json::nlohmann_json picosha2::picosha2 TBB::tbb
  EXTRA_SOURCE_DIRS det_math)
target_include_directories(pandora_sim PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")  # "det_math/det_math.hpp"
