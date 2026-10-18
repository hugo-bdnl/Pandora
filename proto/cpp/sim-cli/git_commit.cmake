# Genere <OUT> (en-tete pandora_git_commit.hpp) a CHAQUE build : commit court du depot, suffixe "-dirty" si
# l'arbre de travail a des modifications non commitees, "unknown" si git est indisponible. L'en-tete n'est
# reecrit que si son contenu change (pas de recompilation inutile). Usage : cmake -DSRC=<dossier> -DOUT=<fichier> -P.
find_program(GIT_EXE git)
set(commit "unknown")
if(GIT_EXE)
  execute_process(COMMAND "${GIT_EXE}" rev-parse --short=12 HEAD
    WORKING_DIRECTORY "${SRC}" OUTPUT_VARIABLE head RESULT_VARIABLE head_result
    OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
  if(head_result EQUAL 0 AND head)
    set(commit "${head}")
    execute_process(COMMAND "${GIT_EXE}" status --porcelain --untracked-files=normal -- ":/proto/cpp"
      WORKING_DIRECTORY "${SRC}" OUTPUT_VARIABLE changes RESULT_VARIABLE status_result
      OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
    if(NOT status_result EQUAL 0)
      set(commit "${commit}-dirty")  # etat inconnu : par prudence
    elseif(changes)
      set(commit "${commit}-dirty")
    endif()
  endif()
endif()
file(WRITE "${OUT}.tmp" "// Genere par git_commit.cmake : ne pas editer.\n#pragma once\n#define PANDORA_GIT_COMMIT \"${commit}\"\n")
execute_process(COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${OUT}.tmp" "${OUT}")
file(REMOVE "${OUT}.tmp")
