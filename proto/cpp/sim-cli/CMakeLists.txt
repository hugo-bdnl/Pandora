# Module sim-cli (proprietaire : physics-dev) : executable pandora-sim (spec 4.2).
pandora_add_module(sim_cli
  DEPS pandora::sim pandora::procgen nlohmann_json::nlohmann_json
  EXECUTABLE pandora-sim)

# Commit du depot, fige au configure (champ gitCommit de la sortie `run`) ; "unknown" si git est indisponible.
find_package(Git QUIET)
set(PANDORA_GIT_COMMIT "unknown")
if(GIT_FOUND)
  execute_process(COMMAND "${GIT_EXECUTABLE}" rev-parse --short=12 HEAD
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
    OUTPUT_VARIABLE PANDORA_GIT_COMMIT_OUT OUTPUT_STRIP_TRAILING_WHITESPACE
    RESULT_VARIABLE PANDORA_GIT_RESULT ERROR_QUIET)
  if(PANDORA_GIT_RESULT EQUAL 0 AND PANDORA_GIT_COMMIT_OUT)
    set(PANDORA_GIT_COMMIT "${PANDORA_GIT_COMMIT_OUT}")
  endif()
endif()
target_compile_definitions(pandora_sim_cli PRIVATE PANDORA_GIT_COMMIT="${PANDORA_GIT_COMMIT}")

# Tests : donnees partagees de la spec (proto/shared, lecture seule).
if(TARGET sim_cli_tests)
  get_filename_component(PANDORA_SHARED_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../shared" ABSOLUTE)
  target_compile_definitions(sim_cli_tests PRIVATE PANDORA_SHARED_DIR="${PANDORA_SHARED_DIR}")
endif()
