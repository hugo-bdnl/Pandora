# Options de compilation communes (spec 2.4 : D1, D2 ; spec 3.3 : lint /W4 /WX /permissive-).
if(NOT MSVC)
  message(FATAL_ERROR "La variante cpp cible MSVC (cl) uniquement (spec 3.2).")
endif()

# D1 : /fp:precise, jamais /fp:fast ni /fp:contract. D2 : pas d'/arch:AVX* (x86-64 de base, SSE2).
foreach(var CMAKE_CXX_FLAGS CMAKE_C_FLAGS CMAKE_CXX_FLAGS_DEBUG CMAKE_CXX_FLAGS_RELEASE
            CMAKE_CXX_FLAGS_RELWITHDEBINFO)
  if("${${var}}" MATCHES "/fp:(fast|contract)|/arch:|/Qpar")
    message(FATAL_ERROR "${var} contient un drapeau interdit par la spec 2.4 (D1/D2) : ${${var}}")
  endif()
endforeach()

add_compile_options(
  /utf-8 /EHsc /permissive- /fp:precise /W4 /WX
  /external:W0 /external:anglebrackets)
add_compile_definitions(NOMINMAX WIN32_LEAN_AND_MEAN GLM_FORCE_SILENT_WARNINGS)
# Runtime dynamique partout (triplet x64-windows, et exigence de /fsanitize=address).
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>DLL")
set(CMAKE_MSVC_DEBUG_INFORMATION_FORMAT "$<$<CONFIG:Debug,Release>:ProgramDatabase>")
# Debug optimise (/O2, sans /RTC1) : assertions actives, suite de tests <= 5 min (spec 3.3).
set(CMAKE_CXX_FLAGS_DEBUG "/O2 /Ob2")
set(CMAKE_CXX_FLAGS_RELEASE "/O2 /Ob2 /DNDEBUG")
set(CMAKE_EXE_LINKER_FLAGS_DEBUG "/DEBUG /INCREMENTAL:NO")
set(CMAKE_EXE_LINKER_FLAGS_RELEASE "/DEBUG /INCREMENTAL:NO /OPT:REF /OPT:ICF")
set(CMAKE_SHARED_LINKER_FLAGS_DEBUG "/DEBUG /INCREMENTAL:NO")

# Preset asan : /fsanitize=address (exige /MD(d), pas de /RTC, pas d'edit-and-continue).
option(PANDORA_ASAN "Compile avec AddressSanitizer" OFF)
if(PANDORA_ASAN)
  add_compile_options(/fsanitize=address)
  # Les bibliotheques vcpkg ne sont pas compilees avec ASan : desactive l'annotation des conteneurs STL
  # (sinon LNK2038 'annotate_vector' / 'annotate_string').
  add_compile_definitions(_DISABLE_VECTOR_ANNOTATION _DISABLE_STRING_ANNOTATION)
  add_link_options(/INCREMENTAL:NO)
endif()
