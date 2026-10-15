# Module app (proprietaire : render-dev principal) : executable pandora-proto (spec 4.3).
pandora_add_module(app
  DEPS pandora::render pandora::coords pandora::sim pandora::procgen glm::glm
       nlohmann_json::nlohmann_json glfw imgui::imgui
  EXECUTABLE pandora-proto)

# Donnees partagees (lecture seule) et commit : fixes au configure. PANDORA_GIT_COMMIT (variable
# d'environnement) l'emporte a l'execution.
get_filename_component(PANDORA_SHARED_DIR_ABS "${CMAKE_SOURCE_DIR}/../shared" ABSOLUTE)
execute_process(COMMAND git rev-parse HEAD WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
  OUTPUT_VARIABLE PANDORA_GIT_COMMIT_VALUE OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
if(NOT PANDORA_GIT_COMMIT_VALUE)
  set(PANDORA_GIT_COMMIT_VALUE "unknown")
endif()
target_compile_definitions(pandora_app PUBLIC
  PANDORA_SHARED_DIR="${PANDORA_SHARED_DIR_ABS}"
  PANDORA_GIT_COMMIT="${PANDORA_GIT_COMMIT_VALUE}")
