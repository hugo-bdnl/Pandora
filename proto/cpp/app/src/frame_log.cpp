#include "pandora/app/frame_log.hpp"

#include <format>
#include <fstream>
#include <stdexcept>

namespace pandora::app {

std::string frames_csv_header() {
    std::string header = "frame,t_wall_s,cpu_frame_ms,cpu_submit_ms,gpu_total_ms";
    for (const char* name : render::kPassSlotNames) {
        header += std::string(",gpu_") + name + "_ms";
    }
    header += ",sim_t_tdb_s,sim_clamped,cam_altitude_m";
    return header;
}

std::string frames_csv_row(const FrameRow& row) {
    std::string line = std::format("{},{:.6f},{:.6f},{:.6f},{:.6f}", row.frame, row.t_wall_s,
                                   row.cpu_frame_ms, row.cpu_submit_ms, row.gpu_total_ms);
    for (const double ms : row.gpu_pass_ms) {
        line += std::format(",{:.6f}", ms);
    }
    line += std::format(",{:.17g},{},{:.17g}", row.sim_t_tdb_s, row.sim_clamped ? 1 : 0,
                        row.cam_altitude_m);
    return line;
}

void write_frames_csv(const std::filesystem::path& path, const std::vector<FrameRow>& rows) {
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    if (!out) {
        throw std::runtime_error("impossible d'ecrire " + path.string());
    }
    out << frames_csv_header() << '\n';
    for (const FrameRow& row : rows) {
        out << frames_csv_row(row) << '\n';
    }
    out.flush();
    if (!out) {
        throw std::runtime_error("ecriture incomplete de " + path.string());
    }
}

}  // namespace pandora::app
