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
# Refus au configure (D1, D2, CA-05) : une cible du projet ne peut pas porter /arch:*, /fp:fast|contract
# ni /Qpar dans ses options (COMPILE_OPTIONS, INTERFACE_COMPILE_OPTIONS, COMPILE_FLAGS). Les cibles sont
# enregistrees par pandora_add_module et verifiees par pandora_check_target_flags(), appelee en fin du
# CMakeLists racine (donc apres tous les CMakeLists de modules).
function(pandora_check_target_flags)
  get_property(targets GLOBAL PROPERTY PANDORA_TARGETS)
  foreach(target IN LISTS targets)
    _pandora_check_one_target(${target})
  endforeach()
endfunction()

function(_pandora_check_one_target target)
  foreach(prop COMPILE_OPTIONS INTERFACE_COMPILE_OPTIONS COMPILE_FLAGS)
    get_target_property(opts ${target} ${prop})
    if(opts AND "${opts}" MATCHES "[/-](arch:|fp:(fast|contract)|Qpar)")
      message(FATAL_ERROR "Cible ${target} : ${prop} contient un drapeau interdit par la spec 2.4 "
                          "(D1/D2) : ${opts}")
    endif()
  endforeach()
endfunction()

# imgui[vulkan-binding] tire le port vulkan-loader 1.4.357 que le deploiement app-local copierait a cote de
# l'exe ; on retire cette DLL pour que le loader systeme (pilote GPU, >= SDK) soit utilise (spec 3.2).
function(_pandora_use_system_vulkan_loader target)
  add_custom_command(TARGET ${target} POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E rm -f "$<TARGET_FILE_DIR:${target}>/vulkan-1.dll"
    VERBATIM)
endfunction()

function(pandora_add_module name)
  cmake_parse_arguments(ARG "" "EXECUTABLE" "DEPS;PRIVATE_DEPS;EXTRA_SOURCE_DIRS" ${ARGN})
  set(dir "${CMAKE_CURRENT_SOURCE_DIR}")
  set(lib "pandora_${name}")

  file(GLOB_RECURSE srcs CONFIGURE_DEPENDS "${dir}/src/*.cpp")
  foreach(extra IN LISTS ARG_EXTRA_SOURCE_DIRS)
    file(GLOB_RECURSE more CONFIGURE_DEPENDS "${dir}/${extra}/*.cpp" "${dir}/${extra}/*.c")
    list(APPEND srcs ${more})
  endforeach()
  file(GLOB_RECURSE hdrs CONFIGURE_DEPENDS "${dir}/include/*.hpp" "${dir}/src/*.hpp")

  add_library(${lib} STATIC ${srcs} ${hdrs})
  add_library(pandora::${name} ALIAS ${lib})
  set_property(GLOBAL APPEND PROPERTY PANDORA_TARGETS ${lib})
  target_include_directories(${lib} PUBLIC "${dir}/include")
  target_include_directories(${lib} PRIVATE "${dir}/src")
  target_link_libraries(${lib} PUBLIC ${ARG_DEPS} PRIVATE ${ARG_PRIVATE_DEPS})

  file(GLOB_RECURSE test_srcs CONFIGURE_DEPENDS "${dir}/tests/*.cpp")
  if(test_srcs)
    add_executable(${name}_tests ${test_srcs})
    target_link_libraries(${name}_tests PRIVATE ${lib} Catch2::Catch2WithMain)
    target_include_directories(${name}_tests PRIVATE "${dir}/tests")
  set_property(GLOBAL APPEND PROPERTY PANDORA_TARGETS ${name}_tests)
    _pandora_use_system_vulkan_loader(${name}_tests)
    include(Catch)
    catch_discover_tests(${name}_tests DISCOVERY_MODE PRE_TEST PROPERTIES LABELS "${name}")
  endif()

  if(ARG_EXECUTABLE)
    file(GLOB_RECURSE exe_srcs CONFIGURE_DEPENDS "${dir}/main/*.cpp")
    add_executable(${ARG_EXECUTABLE} ${exe_srcs})
    target_link_libraries(${ARG_EXECUTABLE} PRIVATE ${lib})
  set_property(GLOBAL APPEND PROPERTY PANDORA_TARGETS ${ARG_EXECUTABLE})
    _pandora_use_system_vulkan_loader(${ARG_EXECUTABLE})
  endif()
endfunction()
