// Polynome d'un pas accepte d'IAS15 et sa sortie dense (Rein & Spiegel 2015, eq. 6-7). Sert au fil
// physique (sim::runner) qui copie le polynome juste apres chaque pas accepte : les tableaux de
// travail de l'integrateur sont ecrases par la tentative suivante.
//
// Layout : positions, vitesses et accelerations entrelacees [x0, y0, z0, x1, ...] ; b est range par
// puissance : b[k * 3n + i], k = 0..6.
#pragma once

#include <cstddef>
#include <glm/glm.hpp>
#include <span>
#include <vector>

namespace pandora::sim {

struct StepPolynomial {
    double t0_tdb_s = 0.0;  // debut du pas
    double dt_s = 1.0;      // longueur du pas (support du polynome : [t0, t0 + dt])
    double t_end_tdb_s =
        0.0;  // fin acceptee du pas (peut depasser t0 + dt d'un arrondi : temps compense)
    std::size_t body_count = 0;
    std::vector<double> position0_m;
    std::vector<double> velocity0_m_per_s;
    std::vector<double> acceleration0_m_per_s2;
    std::vector<double> b;
};

// Evalue position et vitesse de tous les corps a t_tdb_s dans [t0, t_end] (std::out_of_range sinon
// ; les sorties doivent avoir body_count elements). Memes formules et meme borne que
// Ias15::dense_output_into : t est ramene a min(t, t0 + dt).
void evaluate_step_polynomial(const StepPolynomial& poly, double t_tdb_s,
                              std::span<glm::dvec3> position_m,
                              std::span<glm::dvec3> velocity_m_per_s);

// Bas niveau, sur tableaux entrelaces de m = 3 n valeurs ; t_eval doit deja etre dans le support.
void evaluate_step_polynomial_raw(const double* position0, const double* velocity0,
                                  const double* acceleration0, const double* b, std::size_t m,
                                  double t0_tdb_s, double dt_s, double t_eval_tdb_s,
                                  double* position_out, double* velocity_out);

}  // namespace pandora::sim
