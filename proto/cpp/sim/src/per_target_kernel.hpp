// Parallelisme `per-target` (spec 002, 2.4 D4 ; 4.1 ; P3). Le parallelisme partitionne les corps
// CIBLES : chaque somme suit l'ordre des indices j, donc le resultat est bit a bit le meme pour 1,
// 2, 3, 6 fils ou plus. Les autres boucles de l'integrateur (prediction des positions, mise a jour
// des differences divisees) sont independantes d'un corps a l'autre et partagees de la meme facon ;
// les seules reductions sont des max/min, exacts quel que soit l'ordre. Fils : oneTBB (task_arena
// de k fils, partitionneur statique).
//
// En dessous de kParallelMinBodies corps, le travail par evaluation est trop petit pour amortir la
// synchronisation : tout tourne alors sur le fil appelant, avec exactement les memes operations
// (donc les memes bits). effective_threads() le dit.
//
// Mutation sur place (regle 5) : les espaces de travail sont des membres, reutilises a chaque
// evaluation ; la classe n'est pas utilisable depuis deux fils a la fois.
#pragma once

#include <cstddef>
#include <memory>
#include <type_traits>
#include <vector>

#include "force_kernel.hpp"

namespace pandora::sim::forces {

// Nombre minimal de corps pour utiliser plusieurs fils (documente : r1 = 14 corps reste serie).
inline constexpr std::size_t kParallelMinBodies = 128;

// Reference non proprietaire vers un appelable f(begin, end, slot) : evite un std::function (pas
// d'allocation dans la boucle chaude).
class BlockFn {
public:
    template <class F>
    BlockFn(F& f)  // NOLINT(google-explicit-constructor) : conversion voulue depuis un lambda
        : ctx_(const_cast<void*>(static_cast<const void*>(&f))),
          call_([](void* c, std::size_t b, std::size_t e, std::size_t s) {
              (*static_cast<F*>(c))(b, e, s);
          }) {}
    void operator()(std::size_t begin, std::size_t end, std::size_t slot) const {
        call_(ctx_, begin, end, slot);
    }

private:
    void* ctx_;
    void (*call_)(void*, std::size_t, std::size_t, std::size_t);
};

class PerTargetKernel {
public:
    explicit PerTargetKernel(int threads);  // threads >= 1
    ~PerTargetKernel();
    PerTargetKernel(const PerTargetKernel&) = delete;
    PerTargetKernel& operator=(const PerTargetKernel&) = delete;

    [[nodiscard]] int requested_threads() const { return threads_; }
    // Fils effectivement utilises pour n corps (1 si n < kParallelMinBodies) :
    // min(threads, max_concurrency de l'arene, concurrence par defaut de TBB).
    [[nodiscard]] int effective_threads(std::size_t n) const;

    void resize(std::size_t n);

    // Test de D6 : chaque bloc execute par un fil de travail TBB (index d'arene > 0, jamais le fil
    // appelant) pose FTZ juste avant le controle, qui doit alors lever std::runtime_error. (Un
    // observateur TBB ne convient pas : TBB remet l'environnement flottant du fil a chaque tache.)
    void poison_workers_with_ftz_for_testing();

    // Execute fn() dans l'arene de k fils (une seule entree pour tout un pas : les regions
    // paralleles internes n'ont pas a la re-entrer).
    template <class F>
    void run(F&& fn) {
        using Fn = std::remove_reference_t<F>;
        struct Thunk {
            Fn* f;
            static void call(void* c) { (*static_cast<Thunk*>(c)->f)(); }
        } thunk{&fn};
        run_in_arena(&Thunk::call, &thunk);
    }

    // Execute fn(begin, end, slot) sur une partition statique de [0, items) ; slot < threads,
    // distinct entre fils simultanes (pour des max/min par fil, combines ensuite : exacts).
    void for_blocks(std::size_t items, BlockFn fn);

    // Newton (+ 1PN solaire avec reaction si pn) en une seule region parallele ; meme resultat que
    // newton() suivi de post_newtonian().
    void accelerations(const double* position_m, const double* velocity_m_per_s,
                       const double* gm_m3_per_s2, std::size_t n, bool pn,
                       std::size_t primary_index, double* acc_out);

    // Accelerations newtoniennes de tous les corps (acc_out : 3 n valeurs).
    void newton(const double* position_m, const double* gm_m3_per_s2, std::size_t n,
                double* acc_out);
    // 1PN solaire avec reaction (meme resultat que add_solar_post_newtonian).
    void post_newtonian(const double* position_m, const double* velocity_m_per_s,
                        const double* gm_m3_per_s2, std::size_t n, std::size_t primary_index,
                        double* acc_in_out);

private:
    struct Arena;
    void run_in_arena(void (*call)(void*), void* ctx);

    int threads_;
    int effective_threads_ = 1;  // min(threads_, arene, concurrence materielle de TBB)
    std::size_t n_ = 0;
    bool in_arena_ = false;
    bool poison_workers_ = false;
    std::unique_ptr<Arena> arena_;
    ForceWorkspace ws_;
    std::vector<double> da_;
};

}  // namespace pandora::sim::forces
