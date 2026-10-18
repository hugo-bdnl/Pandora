// IAS15 : integrateur de Gauss-Radau d'ordre 15 (Rein & Spiegel 2015, MNRAS 446:1424,
// arXiv:1409.4779) avec le critere de pas PRS23 (Pham, Rein & Spiegel 2024, OJAp 7,
// arXiv:2401.02849). Port du TS de reference (src/sim-core/integrators/ias15.ts, branche
// feat/perf-prototype) ; ecrit d'apres les articles et docs/physics/modele-dynamique.md, rien n'est
// traduit de REBOUND (GPL, ADR-0002).
//
// Schema (par pas de longueur dt, temps adimensionne h = (t - t0) / dt dans [0, 1]) :
//  - polynome d'acceleration F(h) = a0 + b_0 h + ... + b_6 h^7 ; positions et vitesses par
//  integration exacte
//    de F (R&S eq. 6-7) ;
//  - 7 noeuds de Gauss-Radau par iteration du correcteur (h_0 = 0 reutilise la force du debut de
//  pas) ; a chaque
//    noeud la force est evaluee sur l'etat predit, les differences divisees g_k et les b sont mis a
//    jour sur place (eq. 4-5) ;
//  - arret quand max|db_6| / max|a| < 1e-16 (eq. 8 ; au moins 2 iterations), ou quand l'erreur
//  cesse de
//    decroitre (plancher d'arrondi, des la 3e iteration), ou apres 12 iterations ;
//  - estimation initiale de b au pas suivant : re-expansion exacte du polynome precedent (Everhart
//  1985) plus la
//    correction qu'avait apportee le correcteur a la prediction precedente ;
//  - controle de pas PRS23 : tau^2 = 2 |y2|^2 / (|y3|^2 + |y2||y4|), dt_new = (7! eps)^(1/7) min_p
//  tau_p ;
//    rejet (et reprise avec dt_new) si dt_new < 0,25 dt ; croissance bornee par dt / 0,25 ;
//  - sommation compensee (Kahan) des positions, vitesses et du temps (R&S 2015 sec. 3.2 ; etendue a
//  t).
//
// Determinisme : ordre de boucle fixe, seulement + - * / et sqrt dans l'integration (det_math::pow
// seulement dans le constructeur, pour (7! eps)^(1/7)). La suite de pas ne depend que de l'etat.
//
// Mutation sur place (regle 5) : dans `attempt` / `iterate` tous les tableaux de travail sont
// modifies sur place. Tout ce qui sort de la classe (`state`, `snapshot`, `dense_output_into`) est
// une copie.
#include "pandora/sim/ias15.hpp"

#include <algorithm>
#include <cmath>
#include <limits>
#include <stdexcept>
#include <string>
#include <utility>

#include "det_math/det_math.hpp"
#include "force_kernel.hpp"
#include "ias15_coefficients.hpp"
#include "pandora/sim/constants.hpp"
#include "pandora/sim/step_polynomial.hpp"
#include "per_target_kernel.hpp"

namespace pandora::sim {

namespace {

constexpr double kDefaultDtTrialS = 0.01 * kDayS;  // premier pas d'essai (modele-dynamique.md)
constexpr int kMaxIterations = 12;                 // R&S 2015 sec. 2.2
constexpr double kConvergenceThreshold = 1e-16;    // R&S 2015 eq. 8
constexpr double kStepSafetyFactor =
    0.25;  // rejet en dessous, croissance bornee par 1/facteur (PRS23)
constexpr double kMaxPredictionRatio = 20.0;  // pas de prediction de b au-dela de ce rapport de pas
constexpr int kMaxRejectionsPerStep = 200;  // garde contre les boucles de rejet (NaN, force cassee)
constexpr double kFactorial7 = 5040.0;
constexpr double kInf = std::numeric_limits<double>::infinity();
constexpr double kNaN = std::numeric_limits<double>::quiet_NaN();
// Borne superieure du pas : une annee julienne (jamais contraignante pour le systeme solaire).
constexpr double kDtMaxS = kJulianYearS;

// Pas de Kahan : sum[i] += inc, la partie basse perdue etant portee par comp[i] (valeur vraie = sum
// - comp).
inline void kahan_add(std::vector<double>& sum, std::vector<double>& comp, std::size_t i,
                      double inc) {
    const double y = inc - comp[i];
    const double s = sum[i] + y;
    comp[i] = s - sum[i] - y;
    sum[i] = s;
}

// Erreur d'arrondi exacte e du produit p = fl(a * b) : a * b = p + e (Dekker 1971, separation de
// Veltkamp 2^27+1). Pas de FMA (D1) : la separation est la methode exacte.
inline double two_product_error(double a, double b, double p) {
    constexpr double kSplitter = 134217729.0;
    double t = kSplitter * a;
    const double a_hi = t - (t - a);
    const double a_lo = a - a_hi;
    t = kSplitter * b;
    const double b_hi = t - (t - b);
    const double b_lo = b - b_hi;
    return a_hi * b_hi - p + a_hi * b_lo + a_lo * b_hi + a_lo * b_lo;
}

// Maximum d'un tableau ou NaN si une valeur est NaN (std::max_element ignorerait le NaN).
double nan_sticky_max(const std::vector<double>& values) {
    double m = 0.0;
    for (const double v : values) {
        if (std::isnan(v)) {
            return v;
        }
        m = std::max(m, v);
    }
    return m;
}

// Etat persistant complet de l'integrateur (tout ce qui est copie par snapshot / restore).
struct Persistent {
    double eps = 0.0;
    bool pn = true;
    double prs_factor = 0.0;
    double dt_max = kDtMaxS;
    std::size_t n = 0;
    std::size_t primary = 0;
    double t_hi = 0.0;
    double t_lo = 0.0;
    std::uint64_t step_count = 0;
    std::uint64_t iteration_count = 0;
    std::uint64_t force_eval_count = 0;
    std::uint64_t rejection_count = 0;
    double dt_next = kDefaultDtTrialS;
    double dt_prev = 0.0;
    bool first_step = true;
    bool has_poly = false;
    std::vector<double> gm;
    std::vector<double> pos;
    std::vector<double> vel;
    std::vector<double> cs_pos;
    std::vector<double> cs_vel;
    std::vector<double> b_prev;
    std::vector<double> be_prev;
    // Polynome du dernier pas accepte (b sert aussi de tableau de travail du correcteur).
    double poly_t0 = 0.0;
    double poly_dt = 1.0;
    std::vector<double> poly_x0;
    std::vector<double> poly_v0;
    std::vector<double> poly_a0;
    std::vector<double> poly_b;
};

double prs_factor_for(double eps) {
    return det_math::pow(kFactorial7 * eps, 1.0 / 7.0);
}

}  // namespace

struct Ias15Snapshot::Impl {
    Persistent data;
};

Ias15Snapshot::Ias15Snapshot() = default;
Ias15Snapshot::~Ias15Snapshot() = default;
Ias15Snapshot::Ias15Snapshot(const Ias15Snapshot& other)
    : impl(other.impl ? std::make_unique<Impl>(*other.impl) : nullptr) {}
Ias15Snapshot::Ias15Snapshot(Ias15Snapshot&&) noexcept = default;
Ias15Snapshot& Ias15Snapshot::operator=(const Ias15Snapshot& other) {
    if (this != &other) {
        impl = other.impl ? std::make_unique<Impl>(*other.impl) : nullptr;
    }
    return *this;
}
Ias15Snapshot& Ias15Snapshot::operator=(Ias15Snapshot&&) noexcept = default;

struct Ias15::Impl {
    Ias15Config config;
    Persistent p;
    bool initialised = false;
    // Travail du pas en cours (non persistant : refait a chaque tentative).
    bool a0_valid = false;
    bool predicted = false;
    int last_iterations = 0;
    double proposed_dt = 0.0;
    std::vector<double> e_work;
    std::vector<double> g;
    std::vector<double> xn;
    std::vector<double> vn;
    std::vector<double> acc_n;
    std::vector<double> slot_max_db6;  // max par fil (combines apres coup : exacts)
    std::vector<double> slot_max_acc;
    std::vector<double> slot_min_tau2;
    forces::ForceWorkspace workspace;                     // noyau pairwise (SoA)
    std::unique_ptr<forces::PerTargetKernel> per_target;  // noyau per-target (fils)
    mutable State state_cache{0.0, {}, {}, {}};
    mutable bool state_dirty = true;

    explicit Impl(const Ias15Config& cfg) : config(cfg) {
        if (!(std::isfinite(cfg.eps) && cfg.eps > 0.0)) {
            throw std::invalid_argument("Ias15: eps doit etre fini et > 0");
        }
        if (cfg.threads < 1) {
            throw std::invalid_argument("Ias15: threads doit etre >= 1");
        }
        p.eps = cfg.eps;
        p.pn = cfg.pn;
        p.prs_factor = prs_factor_for(cfg.eps);
        if (cfg.kernel == Kernel::PerTarget) {
            per_target = std::make_unique<forces::PerTargetKernel>(cfg.threads);
        }
        slot_max_db6.assign(static_cast<std::size_t>(cfg.threads), 0.0);
        slot_max_acc.assign(static_cast<std::size_t>(cfg.threads), 0.0);
        slot_min_tau2.assign(static_cast<std::size_t>(cfg.threads), 0.0);
    }

    void require_init() const {
        if (!initialised) {
            throw std::logic_error("Ias15: reset() ou restore() doit etre appele d'abord");
        }
    }

    void allocate(std::size_t n) {
        const std::size_t len = 3 * n;
        p.n = n;
        p.gm.assign(n, 0.0);
        p.pos.assign(len, 0.0);
        p.vel.assign(len, 0.0);
        p.cs_pos.assign(len, 0.0);
        p.cs_vel.assign(len, 0.0);
        p.b_prev.assign(7 * len, 0.0);
        p.be_prev.assign(7 * len, 0.0);
        p.poly_x0.assign(len, 0.0);
        p.poly_v0.assign(len, 0.0);
        p.poly_a0.assign(len, 0.0);
        p.poly_b.assign(7 * len, 0.0);
        e_work.assign(7 * len, 0.0);
        g.assign(7 * len, 0.0);
        xn.assign(len, 0.0);
        vn.assign(len, 0.0);
        acc_n.assign(len, 0.0);
        workspace.resize(n);
        if (per_target) {
            per_target->resize(n);
        }
        p.has_poly = false;
        a0_valid = false;
        state_dirty = true;
    }

    // Newton + (optionnel) 1PN des accelerations de tous les corps a partir de (pos, vel), dans
    // `out`.
    void evaluate_forces(const std::vector<double>& pos, const std::vector<double>& vel,
                         std::vector<double>& out) {
        if (per_target) {
            per_target->accelerations(pos.data(), vel.data(), p.gm.data(), p.n, p.pn, p.primary,
                                      out.data());
        } else {
            forces::compute_newton_accelerations(pos.data(), p.gm.data(), p.n, out.data(),
                                                 workspace);
            if (p.pn) {
                forces::add_solar_post_newtonian(pos.data(), vel.data(), p.gm.data(), p.n,
                                                 p.primary, out.data());
            }
        }
        ++p.force_eval_count;
    }

    // Partage [0, items) corps entre les fils du noyau per-target ; sur le fil appelant sinon.
    void for_blocks(std::size_t items, forces::BlockFn fn) {
        if (per_target) {
            per_target->for_blocks(items, fn);
        } else {
            fn(0, items, 0);
        }
    }
    // Execute fn dans l'arene de fils (une seule entree par pas) ; directement sinon.
    template <class F>
    void in_arena(F&& fn) {
        if (per_target) {
            per_target->run(std::forward<F>(fn));
        } else {
            fn();
        }
    }

    bool attempt(double dt, double exact_end_tdb_s);
    void predict_coefficients(double dt);
    double iterate(double dt);
    double next_step_size(double dt);
    void step_natural();
    void step_toward(double t_tdb_s);
    void evaluate_polynomial(double t_tdb_s, double* pos_out, double* vel_out) const;
};

// Une tentative de pas de longueur dt. Renvoie false quand PRS23 la rejette (proposed_dt contient
// alors le nouvel essai et seuls les tableaux de travail ont change), true quand elle est acceptee.
// `exact_end_tdb_s` fini : le pas accepte se termine exactement la (dernier pas raccourci de
// step_to).
bool Ias15::Impl::attempt(double dt, double exact_end_tdb_s) {
    const std::size_t len = 3 * p.n;
    std::vector<double>& a0 = p.poly_a0;
    if (!a0_valid) {
        p.poly_x0 = p.pos;
        p.poly_v0 = p.vel;
        evaluate_forces(p.pos, p.vel, a0);
        a0_valid = true;
    }
    predict_coefficients(dt);

    double previous_error = kInf;
    int iterations = 0;
    for (int iter = 1; iter <= kMaxIterations; ++iter) {
        const double error = iterate(dt);
        iterations = iter;
        if (!std::isfinite(error)) {
            throw std::runtime_error(
                "IAS15: valeur non finie dans le correcteur (corps confondus ou etat invalide)");
        }
        if (iter >= 2 && error < kConvergenceThreshold) {
            break;
        }
        if (iter >= 3 && error >= previous_error) {
            break;
        }
        previous_error = error;
    }
    last_iterations = iterations;

    const double dt_new = next_step_size(dt);
    if (dt_new < kStepSafetyFactor * dt) {
        proposed_dt = dt_new;
        return false;
    }

    // Acceptation : avance positions et vitesses avec sommation compensee (h = 1 de R&S eq. 6-7) et
    // prepare le predicteur du pas suivant (b_prev, be_prev). Chaque composante est independante.
    const std::vector<double>& b = p.poly_b;
    const std::vector<double>& v0 = p.poly_v0;
    auto accept = [&](std::size_t body_begin, std::size_t body_end, std::size_t /*slot*/) {
        for (std::size_t i = 3 * body_begin; i < 3 * body_end; ++i) {
            const double a = a0[i];
            const double b0 = b[i];
            const double b1 = b[len + i];
            const double b2 = b[2 * len + i];
            const double b3 = b[3 * len + i];
            const double b4 = b[4 * len + i];
            const double b5 = b[5 * len + i];
            const double b6 = b[6 * len + i];
            const double v_series =
                a + (b0 / 2 + (b1 / 3 + (b2 / 4 + (b3 / 5 + (b4 / 6 + (b5 / 7 + b6 / 8))))));
            const double x_series =
                a / 2 +
                (b0 / 6 + (b1 / 12 + (b2 / 20 + (b3 / 30 + (b4 / 42 + (b5 / 56 + b6 / 72))))));
            // x += dt v0 + dt^2 x_series, avec dt v0 separe exactement (TwoProduct) et le terme de
            // compensation de la vitesse inclus, chaque partie ajoutee avec compensation de Kahan.
            const double dtv = dt * v0[i];
            kahan_add(p.pos, p.cs_pos, i, dtv);
            kahan_add(p.pos, p.cs_pos, i, dt * (dt * x_series));
            kahan_add(p.pos, p.cs_pos, i, two_product_error(dt, v0[i], dtv) - dt * p.cs_vel[i]);
            kahan_add(p.vel, p.cs_vel, i, dt * v_series);
            for (std::size_t k = 0; k < 7; ++k) {
                const std::size_t idx = k * len + i;
                p.be_prev[idx] = predicted ? b[idx] - e_work[idx] : 0.0;
                p.b_prev[idx] = b[idx];
            }
        }
    };
    for_blocks(p.n, accept);
    p.poly_t0 = p.t_hi;
    p.poly_dt = dt;
    if (!std::isnan(exact_end_tdb_s)) {
        p.t_hi = exact_end_tdb_s;
        p.t_lo = 0.0;
    } else {
        const double y = dt - p.t_lo;
        const double s = p.t_hi + y;
        p.t_lo = s - p.t_hi - y;
        p.t_hi = s;
    }

    p.dt_prev = dt;
    p.first_step = false;
    p.has_poly = true;
    a0_valid = false;
    state_dirty = true;
    ++p.step_count;
    p.iteration_count += static_cast<std::uint64_t>(iterations);
    p.dt_next = dt_new;
    return true;
}

// Estimation initiale de b (et g) pour un pas de longueur dt : re-expansion du polynome precedent
// sur le nouveau pas plus la correction precedente ; zeros au premier pas ou apres un tres grand
// rapport de pas.
void Ias15::Impl::predict_coefficients(double dt) {
    const std::size_t len = 3 * p.n;
    std::vector<double>& b = p.poly_b;
    std::vector<double>& e = e_work;
    const double q = p.dt_prev > 0.0 ? dt / p.dt_prev : kInf;
    if (p.first_step || !(q <= kMaxPredictionRatio)) {
        std::fill(b.begin(), b.end(), 0.0);
        std::fill(e.begin(), e.end(), 0.0);
        std::fill(g.begin(), g.end(), 0.0);
        predicted = false;
        return;
    }
    predicted = true;
    const std::vector<double>& bp = p.b_prev;
    const std::vector<double>& be = p.be_prev;
    const double q2 = q * q;
    const double q3 = q2 * q;
    const double q4 = q2 * q2;
    const double q5 = q4 * q;
    const double q6 = q3 * q3;
    const double q7 = q6 * q;
    auto expand = [&](std::size_t body_begin, std::size_t body_end, std::size_t /*slot*/) {
        for (std::size_t i = 3 * body_begin; i < 3 * body_end; ++i) {
            const double p0 = bp[i];
            const double p1 = bp[len + i];
            const double p2 = bp[2 * len + i];
            const double p3 = bp[3 * len + i];
            const double p4 = bp[4 * len + i];
            const double p5 = bp[5 * len + i];
            const double p6 = bp[6 * len + i];
            // Coefficients de F(1 + q h) en puissances de h : re-expansion binomiale de somme b_k
            // h^(k+1).
            const double e0 = q * (p6 * 7 + p5 * 6 + p4 * 5 + p3 * 4 + p2 * 3 + p1 * 2 + p0);
            const double e1 = q2 * (p6 * 21 + p5 * 15 + p4 * 10 + p3 * 6 + p2 * 3 + p1);
            const double e2 = q3 * (p6 * 35 + p5 * 20 + p4 * 10 + p3 * 4 + p2);
            const double e3 = q4 * (p6 * 35 + p5 * 15 + p4 * 5 + p3);
            const double e4 = q5 * (p6 * 21 + p5 * 6 + p4);
            const double e5 = q6 * (p6 * 7 + p5);
            const double e6 = q7 * p6;
            e[i] = e0;
            e[len + i] = e1;
            e[2 * len + i] = e2;
            e[3 * len + i] = e3;
            e[4 * len + i] = e4;
            e[5 * len + i] = e5;
            e[6 * len + i] = e6;
            b[i] = e0 + be[i];
            b[len + i] = e1 + be[len + i];
            b[2 * len + i] = e2 + be[2 * len + i];
            b[3 * len + i] = e3 + be[3 * len + i];
            b[4 * len + i] = e4 + be[4 * len + i];
            b[5 * len + i] = e5 + be[5 * len + i];
            b[6 * len + i] = e6 + be[6 * len + i];
            // g = (b -> g) b
            for (std::size_t k = 0; k < 7; ++k) {
                double s = 0.0;
                for (std::size_t j = k; j < 7; ++j) {
                    s += ias15::kBToG[k * 7 + j] * b[j * len + i];
                }
                g[k * len + i] = s;
            }
        }
    };
    for_blocks(p.n, expand);
}

// Une passe predicteur-correcteur sur les 7 noeuds. Renvoie max|db_6| / max|a| (R&S eq. 8,
// estimateur global), la quantite comparee au seuil de convergence.
// Avec le noyau per-target, les boucles par composante (prediction des positions, mise a jour des
// differences divisees) sont partagees entre fils par blocs de corps : chaque composante ne depend
// que de ses propres donnees, et les max sont combines apres coup (exacts, quel que soit l'ordre).
double Ias15::Impl::iterate(double dt) {
    const std::size_t len = 3 * p.n;
    std::vector<double>& b = p.poly_b;
    const std::vector<double>& a0 = p.poly_a0;
    const std::vector<double>& x0 = p.poly_x0;
    const std::vector<double>& v0 = p.poly_v0;
    std::fill(slot_max_db6.begin(), slot_max_db6.end(), 0.0);
    std::fill(slot_max_acc.begin(), slot_max_acc.end(), 0.0);
    // Prediction des positions et vitesses des corps [body_begin, body_end) au noeud `node`.
    auto predict_node = [&](std::size_t node, std::size_t body_begin, std::size_t body_end) {
        const double h = ias15::kH[node];
        const double dth = dt * h;
        for (std::size_t i = 3 * body_begin; i < 3 * body_end; ++i) {
            const double a = a0[i];
            const double b0 = b[i];
            const double b1 = b[len + i];
            const double b2 = b[2 * len + i];
            const double b3 = b[3 * len + i];
            const double b4 = b[4 * len + i];
            const double b5 = b[5 * len + i];
            const double b6 = b[6 * len + i];
            const double v_series =
                a + h * (b0 / 2 +
                         h * (b1 / 3 +
                              h * (b2 / 4 +
                                   h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
            const double x_series =
                a / 2 +
                h * (b0 / 6 +
                     h * (b1 / 12 +
                          h * (b2 / 20 +
                               h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
            vn[i] = v0[i] + dth * v_series;
            xn[i] = x0[i] + dth * (v0[i] + dth * x_series);
        }
    };
    // Reconstruit b_j = somme_k c_jk g_k depuis les differences divisees courantes g (les sept g_k
    // viennent d'etre recalcules). La mise a jour incrementale pendant la passe garde b - c g
    // constant : l'estimation initiale (b predit, g = d b arrondi) laisserait un residu
    // b0 - c g0 ~ 1e-16 |b| dans le polynome converge, identique a chaque pas d'une orbite
    // circulaire (erreur coherente de vitesse). Cout : 28 multiply-add par composante.
    auto refresh_block = [&](std::size_t body_begin, std::size_t body_end) {
        for (std::size_t i = 3 * body_begin; i < 3 * body_end; ++i) {
            for (std::size_t j = 0; j < 7; ++j) {
                double sum = 0.0;
                for (std::size_t k = j; k < 7; ++k) {
                    sum += ias15::kGToB[j * 7 + k] * g[k * len + i];
                }
                b[j * len + i] = sum;
            }
        }
    };
    // Mise a jour des differences divisees g_node et de b des corps [body_begin, body_end), puis,
    // si node < 7, prediction du noeud suivant pour les memes corps (chaque composante ne depend
    // que de ses propres donnees : les deux etapes tiennent dans une seule region parallele) ; au
    // noeud 7, reconstruction de b depuis g.
    auto update_node = [&](std::size_t node, std::size_t body_begin, std::size_t body_end,
                           std::size_t slot) {
        const double h_inv = ias15::kHInv[node];
        const std::size_t row = (node - 1) * len;
        double local_db6 = slot_max_db6[slot];
        double local_acc = slot_max_acc[slot];
        bool nan_seen = std::isnan(local_db6) || std::isnan(local_acc);  // NaN d'un bloc precedent
        for (std::size_t i = 3 * body_begin; i < 3 * body_end; ++i) {
            // Difference divisee g_n a partir des forces aux noeuds 0..n (R&S eq. 5).
            double t = (acc_n[i] - a0[i]) * h_inv;
            for (std::size_t m = 1; m < node; ++m) {
                t = (t - g[(m - 1) * len + i]) * ias15::kRInv[8 * node + m];
            }
            const double dg = t - g[row + i];
            g[row + i] = t;
            for (std::size_t j = 0; j < node; ++j) {
                b[j * len + i] = b[j * len + i] + dg * ias15::kGToB[j * 7 + (node - 1)];
            }
            if (node == 7) {
                const double adg = std::fabs(dg);
                // !(x <= max) laisse passer un NaN ; le test de NaN n'est fait que sur ce chemin
                // rare (nouveau maximum ou NaN), l'indicateur rend le NaN definitif pour le bloc.
                if (!(adg <= local_db6)) {
                    local_db6 = adg;
                    nan_seen = nan_seen || std::isnan(adg);
                }
                const double aa = std::fabs(acc_n[i]);
                if (!(aa <= local_acc)) {
                    local_acc = aa;
                    nan_seen = nan_seen || std::isnan(aa);
                }
            }
        }
        slot_max_db6[slot] = nan_seen ? kNaN : local_db6;
        slot_max_acc[slot] = nan_seen ? kNaN : local_acc;
        if (node < 7) {
            predict_node(node + 1, body_begin, body_end);
        } else {
            refresh_block(body_begin, body_end);
        }
    };
    auto predict_first = [&](std::size_t body_begin, std::size_t body_end, std::size_t /*slot*/) {
        predict_node(1, body_begin, body_end);
    };
    for_blocks(p.n, predict_first);
    for (std::size_t node = 1; node <= 7; ++node) {
        evaluate_forces(xn, vn, acc_n);
        auto update = [&](std::size_t body_begin, std::size_t body_end, std::size_t slot) {
            update_node(node, body_begin, body_end, slot);
        };
        for_blocks(p.n, update);
    }
    const double max_db6 = nan_sticky_max(slot_max_db6);
    const double max_acc = nan_sticky_max(slot_max_acc);
    return max_acc > 0.0 ? max_db6 / max_acc : max_db6;
}

// Pas PRS23 a partir du polynome converge (modele-dynamique.md, Pham et al. 2024 eq. 15-17) :
// derivees de l'acceleration en fin de pas, par corps, minimum de tau sur les corps.
double Ias15::Impl::next_step_size(double dt) {
    const std::size_t len = 3 * p.n;
    const std::vector<double>& b = p.poly_b;
    const std::vector<double>& a0 = p.poly_a0;
    const double inv_dt = 1 / dt;
    const double inv_dt2 = inv_dt * inv_dt;
    std::fill(slot_min_tau2.begin(), slot_min_tau2.end(), kInf);
    auto tau_block = [&](std::size_t body_begin, std::size_t body_end, std::size_t slot) {
        double min_tau2 = slot_min_tau2[slot];
        for (std::size_t body = 3 * body_begin; body < 3 * body_end; body += 3) {
            double s2 = 0.0;
            double s3 = 0.0;
            double s4 = 0.0;
            for (std::size_t c = 0; c < 3; ++c) {
                const std::size_t i = body + c;
                const double b0 = b[i];
                const double b1 = b[len + i];
                const double b2 = b[2 * len + i];
                const double b3 = b[3 * len + i];
                const double b4 = b[4 * len + i];
                const double b5 = b[5 * len + i];
                const double b6 = b[6 * len + i];
                const double y2 = a0[i] + (b0 + b1 + b2 + b3 + b4 + b5 + b6);
                const double y3 =
                    (b0 + 2 * b1 + 3 * b2 + 4 * b3 + 5 * b4 + 6 * b5 + 7 * b6) * inv_dt;
                const double y4 =
                    (2 * b1 + 6 * b2 + 12 * b3 + 20 * b4 + 30 * b5 + 42 * b6) * inv_dt2;
                s2 += y2 * y2;
                s3 += y3 * y3;
                s4 += y4 * y4;
            }
            if (!(s2 > 0.0) || !std::isfinite(s2)) {
                continue;
            }
            const double tau2 = (2 * s2) / (s3 + std::sqrt(s2) * std::sqrt(s4));
            if (tau2 < min_tau2) {
                min_tau2 = tau2;
            }
        }
        slot_min_tau2[slot] = min_tau2;
    };
    for_blocks(p.n, tau_block);
    double min_tau2 = kInf;
    for (const double t : slot_min_tau2) {  // min : exact quel que soit l'ordre
        if (t < min_tau2) {
            min_tau2 = t;
        }
    }
    if (min_tau2 == kInf) {
        return std::min(dt / kStepSafetyFactor, p.dt_max);
    }
    const double dt_new = p.prs_factor * std::sqrt(min_tau2);
    if (!(dt_new > 0.0)) {
        throw std::runtime_error("IAS15: pas non positif dans le critere PRS23 (etat invalide)");
    }
    return std::min(std::min(dt_new, dt / kStepSafetyFactor), p.dt_max);
}

void Ias15::Impl::step_natural() {
    double dt = p.dt_next;
    int rejections = 0;
    for (;;) {
        if (attempt(dt, kNaN)) {
            break;
        }
        ++rejections;
        ++p.rejection_count;
        if (rejections > kMaxRejectionsPerStep) {
            throw std::runtime_error("IAS15: pas rejete trop de fois");
        }
        dt = proposed_dt;
    }
}

// Exactement UN pas accepte vers t : le pas naturel s'il est assez court, le pas qui se termine
// exactement en t si le naturel l'atteindrait ou le depasserait, ou la moitie de l'intervalle
// restant si le naturel laisserait un dernier pas minuscule (meme regle que stepTo du TS).
void Ias15::Impl::step_toward(double t_tdb_s) {
    // Temps compense : le temps exact courant est t_hi - t_lo.
    const double remaining = t_tdb_s - p.t_hi + p.t_lo;
    if (!(remaining > 0.0)) {
        throw std::out_of_range("Ias15::step_to : la cible doit etre apres le temps courant");
    }
    int rejections = 0;
    for (;;) {
        double dt = p.dt_next;
        double exact_target = kNaN;
        if (dt >= remaining) {
            dt = remaining;
            exact_target = t_tdb_s;
        } else if (2 * dt > remaining) {
            dt = 0.5 * remaining;  // moitie plutot qu'un dernier pas minuscule qui brimerait le pas
                                   // suivant
        }
        if (attempt(dt, exact_target)) {
            break;
        }
        ++rejections;
        ++p.rejection_count;
        if (rejections > kMaxRejectionsPerStep) {
            throw std::runtime_error("IAS15: pas rejete trop de fois");
        }
        p.dt_next = proposed_dt;
    }
}

// Sortie dense du dernier pas (memes formules que R&S eq. 6-7, partagees avec le runner).
void Ias15::Impl::evaluate_polynomial(double t_tdb_s, double* pos_out, double* vel_out) const {
    evaluate_step_polynomial_raw(p.poly_x0.data(), p.poly_v0.data(), p.poly_a0.data(),
                                 p.poly_b.data(), 3 * p.n, p.poly_t0, p.poly_dt, t_tdb_s, pos_out,
                                 vel_out);
}

// ----------------------------------------------------------------------------------------------
// API publique

Ias15::Ias15(const Ias15Config& config) : impl_(std::make_unique<Impl>(config)) {}
Ias15::~Ias15() = default;

void Ias15::reset(const State& initial) {
    const std::size_t n = initial.gm_m3_per_s2.size();
    if (initial.position_m.size() != n || initial.velocity_m_per_s.size() != n) {
        throw std::invalid_argument(
            "Ias15::reset : position, vitesse et GM doivent avoir la meme taille");
    }
    if (impl_->config.pn && impl_->config.primary_index >= n) {
        throw std::invalid_argument("Ias15::reset : primary_index hors des corps");
    }
    if (!std::isfinite(initial.t_tdb_s)) {
        throw std::invalid_argument("Ias15::reset : t_tdb_s doit etre fini");
    }
    const auto finite3 = [](const glm::dvec3& v) {
        return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z);
    };
    for (std::size_t i = 0; i < n; ++i) {
        if (!finite3(initial.position_m[i]) || !finite3(initial.velocity_m_per_s[i]) ||
            !std::isfinite(initial.gm_m3_per_s2[i]) || !(initial.gm_m3_per_s2[i] > 0.0)) {
            throw std::invalid_argument(
                "Ias15::reset : position, vitesse et GM doivent etre finis (GM > 0), corps " +
                std::to_string(i));
        }
    }
    Impl& m = *impl_;
    m.allocate(n);
    for (std::size_t i = 0; i < n; ++i) {
        m.p.gm[i] = initial.gm_m3_per_s2[i];
        for (std::size_t c = 0; c < 3; ++c) {
            m.p.pos[3 * i + c] = initial.position_m[i][static_cast<glm::length_t>(c)];
            m.p.vel[3 * i + c] = initial.velocity_m_per_s[i][static_cast<glm::length_t>(c)];
        }
    }
    m.p.eps = m.config.eps;
    m.p.pn = m.config.pn;
    m.p.prs_factor = prs_factor_for(m.config.eps);
    m.p.dt_max = kDtMaxS;
    m.p.primary = m.config.primary_index;
    m.p.t_hi = initial.t_tdb_s;
    m.p.t_lo = 0.0;
    m.p.step_count = 0;
    m.p.iteration_count = 0;
    m.p.force_eval_count = 0;
    m.p.rejection_count = 0;
    m.p.dt_next = kDefaultDtTrialS;
    m.p.dt_prev = 0.0;
    m.p.first_step = true;
    m.p.has_poly = false;
    m.a0_valid = false;
    m.initialised = true;
}

void Ias15::step() {
    impl_->require_init();
    impl_->in_arena([this] { impl_->step_natural(); });
}

void Ias15::step_to(double t_tdb_s) {
    impl_->require_init();
    Impl& m = *impl_;
    if (!(t_tdb_s > m.p.t_hi)) {
        throw std::out_of_range("Ias15::step_to : la cible doit etre apres le temps courant");
    }
    m.in_arena([&m, t_tdb_s] {
        while (t_tdb_s - m.p.t_hi + m.p.t_lo > 0.0) {
            m.step_toward(t_tdb_s);
        }
    });
}

const State& Ias15::state() const {
    const Impl& m = *impl_;
    m.require_init();
    if (m.state_dirty) {
        State& s = m.state_cache;
        s.t_tdb_s = m.p.t_hi;
        s.position_m.resize(m.p.n);
        s.velocity_m_per_s.resize(m.p.n);
        s.gm_m3_per_s2 = m.p.gm;
        for (std::size_t i = 0; i < m.p.n; ++i) {
            s.position_m[i] = glm::dvec3(m.p.pos[3 * i], m.p.pos[3 * i + 1], m.p.pos[3 * i + 2]);
            s.velocity_m_per_s[i] =
                glm::dvec3(m.p.vel[3 * i], m.p.vel[3 * i + 1], m.p.vel[3 * i + 2]);
        }
        m.state_dirty = false;
    }
    return m.state_cache;
}

Ias15Snapshot Ias15::snapshot() const {
    impl_->require_init();
    Ias15Snapshot out;
    out.impl = std::make_unique<Ias15Snapshot::Impl>();
    out.impl->data = impl_->p;
    return out;
}

void Ias15::restore(const Ias15Snapshot& snapshot) {
    if (!snapshot.impl) {
        throw std::invalid_argument("Ias15::restore : instantane vide");
    }
    Impl& m = *impl_;
    const Persistent& d = snapshot.impl->data;
    const std::size_t len = 3 * d.n;
    if (!(std::isfinite(d.eps) && d.eps > 0.0) || d.gm.size() != d.n || d.pos.size() != len ||
        d.vel.size() != len || d.b_prev.size() != 7 * len || d.poly_b.size() != 7 * len) {
        throw std::invalid_argument("Ias15::restore : instantane incoherent");
    }
    m.allocate(d.n);
    m.p = d;
    m.p.prs_factor = prs_factor_for(d.eps);
    m.a0_valid = false;
    m.initialised = true;
    m.state_dirty = true;
}

void Ias15::dense_output_into(double t_tdb_s, std::span<glm::dvec3> position_m,
                              std::span<glm::dvec3> velocity_m_per_s) const {
    const Impl& m = *impl_;
    m.require_init();
    if (!m.p.has_poly) {
        throw std::out_of_range("Ias15::dense_output_into : aucun pas accepte");
    }
    if (position_m.size() < m.p.n || velocity_m_per_s.size() < m.p.n) {
        throw std::invalid_argument("Ias15::dense_output_into : tableaux de sortie trop courts");
    }
    const double t0 = m.p.poly_t0;
    if (!(t_tdb_s >= t0 && t_tdb_s <= m.p.t_hi)) {
        throw std::out_of_range("Ias15::dense_output_into : t hors du dernier pas [" +
                                std::to_string(t0) + " ; " + std::to_string(m.p.t_hi) + "]");
    }
    // Le temps de fin accepte peut depasser t0 + dt d'un arrondi (temps compense) : borne au
    // support du polynome.
    const double t_eval = std::min(t_tdb_s, t0 + m.p.poly_dt);
    std::vector<double> pos(3 * m.p.n);
    std::vector<double> vel(3 * m.p.n);
    m.evaluate_polynomial(t_eval, pos.data(), vel.data());
    for (std::size_t i = 0; i < m.p.n; ++i) {
        position_m[i] = glm::dvec3(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]);
        velocity_m_per_s[i] = glm::dvec3(vel[3 * i], vel[3 * i + 1], vel[3 * i + 2]);
    }
}

void Ias15::copy_last_polynomial(StepPolynomial& out) const {
    const Impl& m = *impl_;
    m.require_init();
    if (!m.p.has_poly) {
        throw std::out_of_range("Ias15::copy_last_polynomial : aucun pas accepte");
    }
    out.t0_tdb_s = m.p.poly_t0;
    out.dt_s = m.p.poly_dt;
    out.t_end_tdb_s = m.p.t_hi;
    out.body_count = m.p.n;
    out.position0_m = m.p.poly_x0;  // affectations : les tampons de `out` sont reutilises
    out.velocity0_m_per_s = m.p.poly_v0;
    out.acceleration0_m_per_s2 = m.p.poly_a0;
    out.b = m.p.poly_b;
}

int Ias15::effective_threads() const {
    const Impl& m = *impl_;
    return m.per_target ? m.per_target->effective_threads(m.p.n) : 1;
}

double Ias15::time_tdb_s() const {
    impl_->require_init();
    return impl_->p.t_hi;
}
std::uint64_t Ias15::step_count() const {
    return impl_->p.step_count;
}
std::uint64_t Ias15::iteration_count() const {
    return impl_->p.iteration_count;
}
std::uint64_t Ias15::rejection_count() const {
    return impl_->p.rejection_count;
}
std::uint64_t Ias15::force_eval_count() const {
    return impl_->p.force_eval_count;
}

// ----------------------------------------------------------------------------------------------
// echantillonnage

State natural_dense_state(const Ias15& integrator, double t_target_tdb_s) {
    const std::vector<double>& gm = integrator.state().gm_m3_per_s2;
    State out{t_target_tdb_s, std::vector<glm::dvec3>(gm.size()),
              std::vector<glm::dvec3>(gm.size()), gm};
    integrator.dense_output_into(t_target_tdb_s, out.position_m, out.velocity_m_per_s);
    return out;
}

State advance_to_natural_sample(Ias15& integrator, double t_target_tdb_s) {
    if (integrator.step_count() == 0 && integrator.time_tdb_s() == t_target_tdb_s) {
        return integrator.state();
    }
    while (integrator.time_tdb_s() < t_target_tdb_s) {
        integrator.step();
    }
    return natural_dense_state(integrator, t_target_tdb_s);
}

}  // namespace pandora::sim
