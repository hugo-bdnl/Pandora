#include "pandora/render/window.hpp"

#include <GLFW/glfw3.h>

#include <iostream>
#include <stdexcept>
#include <string>

namespace pandora::render {

namespace {
void glfw_error_callback(int code, const char* description) {
    // Pas d'exception a travers une frame C : on journalise, l'appelant verifie les retours.
    std::cerr << "GLFW erreur " << code << " : " << description << "\n";
}
}  // namespace

Window::Window(std::uint32_t width, std::uint32_t height, const std::string& title) {
    glfwSetErrorCallback(&glfw_error_callback);
    if (glfwInit() != GLFW_TRUE) {
        throw std::runtime_error("glfwInit a echoue");
    }
    if (glfwVulkanSupported() != GLFW_TRUE) {
        glfwTerminate();
        throw std::runtime_error("GLFW : Vulkan non supporte (loader introuvable)");
    }
    glfwWindowHint(GLFW_CLIENT_API, GLFW_NO_API);
    glfwWindowHint(GLFW_RESIZABLE, GLFW_FALSE);
    glfwWindowHint(GLFW_DECORATED,
                   GLFW_FALSE);  // zone client exactement 1920 x 1080 (pas de barre de titre)
    window_ = glfwCreateWindow(static_cast<int>(width), static_cast<int>(height), title.c_str(),
                               nullptr, nullptr);
    if (window_ == nullptr) {
        glfwTerminate();
        throw std::runtime_error("glfwCreateWindow a echoue");
    }
}

Window::~Window() {
    glfwDestroyWindow(window_);
    glfwTerminate();
}

void Window::poll_events() const {
    glfwPollEvents();
}

bool Window::should_close() const {
    return glfwWindowShouldClose(window_) == GLFW_TRUE;
}

bool Window::key_down(int glfw_key) const {
    return glfwGetKey(window_, glfw_key) == GLFW_PRESS;
}

bool Window::mouse_down(int glfw_button) const {
    return glfwGetMouseButton(window_, glfw_button) == GLFW_PRESS;
}

void Window::cursor_pos(double& x, double& y) const {
    glfwGetCursorPos(window_, &x, &y);
}

void Window::framebuffer_size(std::uint32_t& width, std::uint32_t& height) const {
    int w = 0;
    int h = 0;
    glfwGetFramebufferSize(window_, &w, &h);
    width = w > 0 ? static_cast<std::uint32_t>(w) : 0U;
    height = h > 0 ? static_cast<std::uint32_t>(h) : 0U;
}

}  // namespace pandora::render
