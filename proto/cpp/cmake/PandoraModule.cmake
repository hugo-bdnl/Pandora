# pandora_add_module(<nom> [DEPS <cibles publiques>...] [PRIVATE_DEPS <cibles privees>...]
#                    [EXTRA_SOURCE_DIRS <dossiers>...] [EXECUTABLE <cible> [EXE_MAIN <fichier>]])
#
# Convention de dossier d'un module <dir> :
#   <dir>/include/pandora/<nom>/**  en-tetes publics
#   <dir>/src/**                    sources de la bibliotheque (GLOB_RECURSE CONFIGURE_DEPENDS)
#   <dir>/tests/**                  tests Catch2 (un executable <nom>_tests, decouvert par CTest)
#   <dir>/main/main.cpp             point d'entree de l'executable (optionnel)
# Les sources sont decouvertes automatiquement : un nouveau fichier ne demande aucune
# modification d'un fichier commun (spec 3.1).
function(pandora_add_module name)
  cmake_parse_arguments(ARG "" "EXECUTABLE" "DEPS;PRIVATE_DEPS;EXTRA_SOURCE_DIRS" ${ARGN})
  set(dir "${CMAKE_CURRENT_SOURCE_DIR}")
  set(lib "pandora_${name}")

  file(GLOB_RECURSE srcs CONFIGURE_DEPENDS "${dir}/src/*.cpp")
  foreach(extra IN LISTS ARG_EXTRA_SOURCE_DIRS)
    file(GLOB_RECURSE more CONFIGURE_DEPENDS "${dir}/${extra}/*.cpp")
    list(APPEND srcs ${more})
  endforeach()
  file(GLOB_RECURSE hdrs CONFIGURE_DEPENDS "${dir}/include/*.hpp" "${dir}/src/*.hpp")

  add_library(${lib} STATIC ${srcs} ${hdrs})
  add_library(pandora::${name} ALIAS ${lib})
  target_include_directories(${lib} PUBLIC "${dir}/include")
  target_include_directories(${lib} PRIVATE "${dir}/src")
  target_link_libraries(${lib} PUBLIC ${ARG_DEPS} PRIVATE ${ARG_PRIVATE_DEPS})

  file(GLOB_RECURSE test_srcs CONFIGURE_DEPENDS "${dir}/tests/*.cpp")
  if(test_srcs)
    add_executable(${name}_tests ${test_srcs})
    target_link_libraries(${name}_tests PRIVATE ${lib} Catch2::Catch2WithMain)
    target_include_directories(${name}_tests PRIVATE "${dir}/tests")
    include(Catch)
    catch_discover_tests(${name}_tests DISCOVERY_MODE PRE_TEST PROPERTIES LABELS "${name}")
  endif()

  if(ARG_EXECUTABLE)
    file(GLOB_RECURSE exe_srcs CONFIGURE_DEPENDS "${dir}/main/*.cpp")
    add_executable(${ARG_EXECUTABLE} ${exe_srcs})
    target_link_libraries(${ARG_EXECUTABLE} PRIVATE ${lib})
  endif()
endfunction()
