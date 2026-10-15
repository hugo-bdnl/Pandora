// frames.csv et run.json (spec 4.3). Le harnais calcule ses statistiques depuis frames.csv.
//
// Definitions des colonnes :
//   t_wall_s      secondes depuis le debut de la boucle de rendu, au debut de la frame
//   cpu_frame_ms  intervalle entre les debuts de cette frame et de la precedente (0 pour la 1re)
//   cpu_submit_ms enregistrement + soumission, apres l'acquisition de l'image
//   gpu_*_ms      timestamps GPU par emplacement (kPassSlotNames) ; gpu_total_ms = premier a
//   dernier sim_*, cam_*  temps TDB simule, drapeau de bornage d'horloge, altitude camera (m)
// Toutes les frames sont ecrites, chauffe comprise ; run.json donne warmupS pour l'exclure.
#pragma once

#include <array>
#include <cstdint>
#include <filesystem>
#include <string>
#include <vector>

#include "pandora/render/frame_context.hpp"

namespace pandora::app {

struct FrameRow {
    std::uint64_t frame = 0;
    double t_wall_s = 0.0;
    double cpu_frame_ms = 0.0;
    double cpu_submit_ms = 0.0;
    double gpu_total_ms = 0.0;
    std::array<double, render::kPassSlotCount> gpu_pass_ms{};
    double sim_t_tdb_s = 0.0;
    bool sim_clamped = false;
    double cam_altitude_m = 0.0;
};

std::string frames_csv_header();
std::string frames_csv_row(const FrameRow& row);
// Ecrit l'en-tete et toutes les lignes ; leve std::runtime_error si le fichier est inecrivable.
void write_frames_csv(const std::filesystem::path& path, const std::vector<FrameRow>& rows);

}  // namespace pandora::app
