// Fenetre GLFW (spec 2.1 F1) : zone client 1920 x 1080, sans API client (Vulkan).
#pragma once

#include <cstdint>
#include <string>

struct GLFWwindow;

namespace pandora::render {

class Window {
public:
    Window(std::uint32_t width, std::uint32_t height, const std::string& title);
    ~Window();
    Window(const Window&) = delete;
    Window& operator=(const Window&) = delete;

    void poll_events() const;
    [[nodiscard]] bool should_close() const;
    // Taille de la zone client en pixels (0 x 0 si la fenetre est reduite).
    void framebuffer_size(std::uint32_t& width, std::uint32_t& height) const;
    // Entrees pour le scenario `free` (codes GLFW_KEY_* / GLFW_MOUSE_BUTTON_*).
    [[nodiscard]] bool key_down(int glfw_key) const;
    [[nodiscard]] bool mouse_down(int glfw_button) const;
    void cursor_pos(double& x, double& y) const;
    [[nodiscard]] GLFWwindow* handle() const { return window_; }

private:
    GLFWwindow* window_ = nullptr;
};

}  // namespace pandora::render
