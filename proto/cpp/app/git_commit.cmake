# Genere git_commit.hpp a chaque build (cmake -P) ; le fichier n'est reecrit que si le contenu change,
# donc rien n'est recompile inutilement. "-dirty" : fichiers de proto/cpp ou proto/shared modifies ou non suivis.
# Le harnais peut aussi imposer la valeur a l'execution via la variable d'environnement PANDORA_GIT_COMMIT.
execute_process(COMMAND git rev-parse HEAD WORKING_DIRECTORY "${SOURCE_DIR}"
  OUTPUT_VARIABLE commit OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
execute_process(COMMAND git status --porcelain -- :/proto/cpp :/proto/shared
  WORKING_DIRECTORY "${SOURCE_DIR}" OUTPUT_VARIABLE dirty OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
if(NOT commit)
  set(commit "unknown")
endif()
if(dirty)
  string(APPEND commit "-dirty")
endif()
set(content "#pragma once\n#define PANDORA_GIT_COMMIT \"${commit}\"\n")
if(EXISTS "${OUTPUT_FILE}")
  file(READ "${OUTPUT_FILE}" existing)
  if(existing STREQUAL content)
    return()
  endif()
endif()
file(WRITE "${OUTPUT_FILE}" "${content}")
