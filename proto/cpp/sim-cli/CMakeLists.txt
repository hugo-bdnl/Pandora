# Module sim-cli (proprietaire : physics-dev) : executable pandora-sim (spec 4.2).
pandora_add_module(sim_cli
  DEPS pandora::sim pandora::procgen nlohmann_json::nlohmann_json
  EXECUTABLE pandora-sim)
