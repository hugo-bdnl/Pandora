# Prototype de depart rust vs c++ (spec 002), variante cpp. Fichier gele apres L0 (spec 3.1).
cmake_minimum_required(VERSION 3.28)

project(pandora_proto_cpp VERSION 0.0.0 LANGUAGES C CXX)

list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

option(PANDORA_CLANG_TIDY "Execute clang-tidy a la compilation (preset lint)" OFF)
if(PANDORA_CLANG_TIDY)
  find_program(CLANG_TIDY_EXE clang-tidy REQUIRED)
  set(CMAKE_CXX_CLANG_TIDY "${CLANG_TIDY_EXE}" "--quiet" "--extra-arg=/EHsc")
endif()

include(PandoraCompileOptions)
include(PandoraModule)
include(PandoraShaders)

enable_testing()

find_package(Catch2 CONFIG REQUIRED)
find_package(glfw3 CONFIG REQUIRED)
find_package(glm CONFIG REQUIRED)
find_package(imgui CONFIG REQUIRED)
find_package(nlohmann_json CONFIG REQUIRED)
find_package(TBB CONFIG REQUIRED)
find_package(vk-bootstrap CONFIG REQUIRED)
find_package(VulkanMemoryAllocator CONFIG REQUIRED)

# Vulkan : en-tetes (Vulkan-Hpp), bibliotheque d'import et glslc du SDK 1.4.363.0 (x.cmd fixe VULKAN_SDK).
if(NOT DEFINED ENV{VULKAN_SDK})
  message(FATAL_ERROR "VULKAN_SDK non defini : lancer via x.cmd")
endif()
set(Vulkan_INCLUDE_DIR "$ENV{VULKAN_SDK}/Include" CACHE PATH "" FORCE)
set(Vulkan_LIBRARY "$ENV{VULKAN_SDK}/Lib/vulkan-1.lib" CACHE FILEPATH "" FORCE)
find_package(Vulkan REQUIRED COMPONENTS glslc)
find_path(STB_INCLUDE_DIRS "stb_image.h" REQUIRED)
find_path(PICOSHA2_INCLUDE_DIR "picosha2.h" REQUIRED)  # port header-only, sans fichier de config CMake
add_library(picosha2_headers INTERFACE)
add_library(picosha2::picosha2 ALIAS picosha2_headers)
target_include_directories(picosha2_headers SYSTEM INTERFACE "${PICOSHA2_INCLUDE_DIR}")

# Un module = un dossier, un proprietaire (spec 3.1). Chaque module se decouvre par
# GLOB_RECURSE ... CONFIGURE_DEPENDS dans son propre CMakeLists.txt : ajouter un fichier
# source ne demande aucune modification d'un fichier commun.
add_subdirectory(sim)
add_subdirectory(procgen)
add_subdirectory(sim-cli)
add_subdirectory(coords)
add_subdirectory(render)
add_subdirectory(app)

# D1/D2, CA-05 : refuse /arch:*, /fp:fast|contract, /Qpar dans les options de toute cible du projet.
pandora_check_target_flags()

# Verification de formatage (lint) : clang-format --dry-run --Werror sur tout le code du projet.
find_program(CLANG_FORMAT_EXE clang-format)
if(CLANG_FORMAT_EXE)
  file(GLOB_RECURSE PANDORA_FORMAT_FILES CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/*.cpp" "${CMAKE_CURRENT_SOURCE_DIR}/*.hpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/*.h")
  list(FILTER PANDORA_FORMAT_FILES EXCLUDE REGEX "/(build|vcpkg_installed)/")
  list(FILTER PANDORA_FORMAT_FILES EXCLUDE REGEX "/third_party/")
  add_custom_target(format-check
    COMMAND "${CLANG_FORMAT_EXE}" --dry-run --Werror ${PANDORA_FORMAT_FILES}
    COMMENT "clang-format --dry-run --Werror"
    VERBATIM)
endif()
