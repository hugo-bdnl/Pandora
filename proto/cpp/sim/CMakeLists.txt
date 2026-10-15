# Module sim (proprietaire : physics-dev). det_math/ et son code tiers sont compiles dans cette cible.
pandora_add_module(sim
  DEPS glm::glm nlohmann_json::nlohmann_json picosha2::picosha2 TBB::tbb
  EXTRA_SOURCE_DIRS det_math)
target_include_directories(pandora_sim PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")  # "det_math/det_math.hpp"

# Code tiers de det_math (det_math/third_party/) : pas de clang-tidy, /W4 /WX assoupli (/W3, sans /WX).
file(GLOB_RECURSE PANDORA_DET_MATH_THIRD_PARTY CONFIGURE_DEPENDS
  "${CMAKE_CURRENT_SOURCE_DIR}/det_math/third_party/*.c"
  "${CMAKE_CURRENT_SOURCE_DIR}/det_math/third_party/*.cpp")
if(PANDORA_DET_MATH_THIRD_PARTY)
  set_source_files_properties(${PANDORA_DET_MATH_THIRD_PARTY} PROPERTIES
    SKIP_LINTING ON COMPILE_OPTIONS "/W3;/WX-")
endif()

# Tests : donnees partagees de la spec (proto/shared, lecture seule) et en-tetes prives de la bibliotheque.
if(TARGET sim_tests)
  get_filename_component(PANDORA_SHARED_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../shared" ABSOLUTE)
  target_compile_definitions(sim_tests PRIVATE PANDORA_SHARED_DIR="${PANDORA_SHARED_DIR}")
  target_include_directories(sim_tests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
endif()
