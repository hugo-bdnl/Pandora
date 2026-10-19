# Module render (proprietaire : render-dev principal ; sous-dossiers planet/atmosphere/tonemap : G3,
# stars/galaxy : G4). Sources et shaders decouverts par GLOB_RECURSE ... CONFIGURE_DEPENDS.
pandora_add_module(render
  DEPS pandora::coords pandora::procgen glm::glm Vulkan::Vulkan vk-bootstrap::vk-bootstrap
       GPUOpen::VulkanMemoryAllocator glfw imgui::imgui)
target_include_directories(pandora_render SYSTEM PUBLIC "${STB_INCLUDE_DIRS}")

# GLSL 4.60 -> SPIR-V par glslc a la compilation ; sortie <build>/shaders/<sous-dossier>/<nom>.spv.
set(PANDORA_SHADER_OUTPUT_DIR "${CMAKE_BINARY_DIR}/shaders")
pandora_compile_shaders(pandora_render "${CMAKE_CURRENT_SOURCE_DIR}/shaders" "${PANDORA_SHADER_OUTPUT_DIR}")
target_compile_definitions(pandora_render PUBLIC
  PANDORA_SHADER_DIR="${PANDORA_SHADER_OUTPUT_DIR}")

# Donnees partagees pour les tests GPU de rendu (textures de proto/shared, lecture seule).
if(TARGET render_tests)
  get_filename_component(PANDORA_TEST_SHARED_DIR_ABS "${CMAKE_SOURCE_DIR}/../shared" ABSOLUTE)
  target_include_directories(render_tests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
  target_compile_definitions(render_tests PRIVATE PANDORA_TEST_SHARED_DIR="${PANDORA_TEST_SHARED_DIR_ABS}")
endif()
