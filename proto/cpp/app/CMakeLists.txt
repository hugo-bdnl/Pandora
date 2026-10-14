# Module app (proprietaire : render-dev principal) : executable pandora-proto (spec 4.3).
pandora_add_module(app
  DEPS pandora::render pandora::coords pandora::sim pandora::procgen glm::glm
       nlohmann_json::nlohmann_json glfw imgui::imgui
  EXECUTABLE pandora-proto)
