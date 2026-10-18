# Module sim-cli (proprietaire : physics-dev) : executable pandora-sim (spec 4.2).
pandora_add_module(sim_cli
  DEPS pandora::sim pandora::procgen nlohmann_json::nlohmann_json
  EXECUTABLE pandora-sim)

# Commit du depot (champ gitCommit de la sortie `run`) : en-tete regenere a chaque build, suffixe -dirty si
# l'arbre de travail est modifie (git_commit.cmake).
set(PANDORA_GIT_COMMIT_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated")
add_custom_target(pandora_sim_cli_git_commit ALL
  COMMAND "${CMAKE_COMMAND}" "-DSRC=${CMAKE_CURRENT_SOURCE_DIR}"
          "-DOUT=${PANDORA_GIT_COMMIT_DIR}/pandora_git_commit.hpp" -P "${CMAKE_CURRENT_SOURCE_DIR}/git_commit.cmake"
  BYPRODUCTS "${PANDORA_GIT_COMMIT_DIR}/pandora_git_commit.hpp"
  COMMENT "Generation de pandora_git_commit.hpp"
  VERBATIM)
add_dependencies(pandora_sim_cli pandora_sim_cli_git_commit)
file(MAKE_DIRECTORY "${PANDORA_GIT_COMMIT_DIR}")
target_include_directories(pandora_sim_cli PRIVATE "${PANDORA_GIT_COMMIT_DIR}")

# Tests : donnees partagees de la spec (proto/shared, lecture seule).
if(TARGET sim_cli_tests)
  get_filename_component(PANDORA_SHARED_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../shared" ABSOLUTE)
  target_compile_definitions(sim_cli_tests PRIVATE PANDORA_SHARED_DIR="${PANDORA_SHARED_DIR}")
endif()
