#include "pandora/app/frame_log.hpp"

#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <string>

TEST_CASE("frames.csv: en-tete et lignes coherentes", "[app][csv]") {
    const std::string header = pandora::app::frames_csv_header();
    CHECK(header.starts_with(
        "frame,t_wall_s,cpu_frame_ms,cpu_submit_ms,gpu_total_ms,gpu_atmosphere_lut_ms"));
    CHECK(header.ends_with(",gpu_ui_ms,sim_t_tdb_s,sim_clamped,cam_altitude_m"));

    pandora::app::FrameRow row;
    row.frame = 7;
    row.sim_t_tdb_s = 820497600.0;
    row.sim_clamped = true;
    const auto count_commas = [](const std::string& s) {
        return std::count(s.begin(), s.end(), ',');
    };
    CHECK(count_commas(pandora::app::frames_csv_row(row)) == count_commas(header));

    const auto path = std::filesystem::temp_directory_path() / "pandora_frames_test.csv";
    pandora::app::write_frames_csv(path, {row, row});
    int lines = 0;
    {
        std::ifstream in(path);
        std::string line;
        while (std::getline(in, line)) {
            ++lines;
        }
    }
    CHECK(lines == 3);
    std::filesystem::remove(path);
}
