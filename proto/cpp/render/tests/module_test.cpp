#include <GLFW/glfw3.h>
#include <VkBootstrap.h>
#include <imgui.h>
#include <vk_mem_alloc.h>

#include <catch2/catch_test_macros.hpp>
#include <filesystem>
#include <string>
#include <vulkan/vulkan_raii.hpp>

#include "pandora/render/frame_context.hpp"

// Test vide du module (L0) : verifie que Vulkan-Hpp, VMA, vk-bootstrap, GLFW, Dear ImGui et le
// shader compile par glslc sont disponibles, sans creer ni fenetre ni device.
TEST_CASE("render: test vide du module (L0)", "[render]") {
    STATIC_REQUIRE(VK_HEADER_VERSION_COMPLETE >= VK_MAKE_API_VERSION(0, 1, 3, 0));
    REQUIRE(!std::string(ImGui::GetVersion()).empty());
    REQUIRE(!std::string(glfwGetVersionString()).empty());
    REQUIRE(std::filesystem::exists(std::filesystem::path(PANDORA_SHADER_DIR) / "common" /
                                    "fullscreen.vert.spv"));
}
