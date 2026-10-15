# Module app (proprietaire : render-dev principal) : executable pandora-proto (spec 4.3, 4.4).
pandora_add_module(app
  DEPS pandora::render pandora::coords pandora::sim pandora::procgen glm::glm
       nlohmann_json::nlohmann_json glfw imgui::imgui
  EXECUTABLE pandora-proto)

# Donnees partagees (lecture seule).
get_filename_component(PANDORA_SHARED_DIR_ABS "${CMAKE_SOURCE_DIR}/../shared" ABSOLUTE)
target_compile_definitions(pandora_app PUBLIC PANDORA_SHARED_DIR="${PANDORA_SHARED_DIR_ABS}")

# Commit : git_commit.hpp regenere a CHAQUE build (reecrit seulement s'il change), "-dirty" si proto/cpp est
# modifie. PANDORA_GIT_COMMIT (variable d'environnement) l'emporte a l'execution.
set(PANDORA_GIT_HEADER_DIR "${CMAKE_BINARY_DIR}/generated")
set(PANDORA_GIT_HEADER "${PANDORA_GIT_HEADER_DIR}/git_commit.hpp")
add_custom_target(pandora_git_commit ALL
  COMMAND "${CMAKE_COMMAND}" "-DSOURCE_DIR=${CMAKE_SOURCE_DIR}" "-DOUTPUT_FILE=${PANDORA_GIT_HEADER}"
          -P "${CMAKE_CURRENT_SOURCE_DIR}/git_commit.cmake"
  BYPRODUCTS "${PANDORA_GIT_HEADER}"
  COMMENT "git_commit.hpp"
  VERBATIM)
add_dependencies(pandora_app pandora_git_commit)
target_include_directories(pandora_app PRIVATE "${PANDORA_GIT_HEADER_DIR}")
