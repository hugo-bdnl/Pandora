//! Fil `pandora-sampler` (ADR-0028 amendement 1, option 4a, D95) : l'image N+1 est échantillonnée pendant l'attente de
//! synchronisation de l'image N, puis récupérée par échange de tampons.
//!
//! Protocole (créneau `Slot`, un `Mutex` et deux `Condvar`) :
//!
//! - `request_frame` range la demande (la plus récente gagne) et réveille le fil ; elle ne bloque jamais ;
//! - le fil prend la VUE COURANTE au moment du calcul (pas à celui de la demande : une commande publiée entre les deux
//!   est visible), échantillonne avec `sample` (même fonction que `latest_into` : mêmes bits) dans son tampon de travail,
//!   puis l'échange avec le tampon du créneau ;
//! - `take_frame` attend la fin d'un calcul en cours (image « en retard », signalée), puis échange le tampon du créneau
//!   avec celui de l'appelant. Sans demande ni vue, elle échantillonne en synchrone (`latest_into`).
//!
//! Aucune allocation par image en régime établi : trois tampons circulent (appelant, créneau, fil), de même capacité.
//!
//! Une demande identique à ce que l'appelant tient déjà (mêmes bits d'instant, même vue : pause, image fixe) n'est pas
//! recalculée : le fil répond `Unchanged` et `take_frame` laisse le tampon de l'appelant tel quel, après avoir vérifié
//! qu'il est bien celui qu'elle lui avait remis (`Identity`) ; sinon elle échantillonne en synchrone. L'appelant ne doit
//! donc pas modifier la `FrameState` rendue entre deux récupérations.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::Instant;

use super::{HostHandle, HostNotice, Shared, lock, notice_key, push_shared, sample};
use crate::error::WorldError;
use crate::frame_state::FrameState;
use crate::publish_view::PublishView;

/// Résultat de `HostHandle::take_frame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakenFrame {
    /// Instant demandé (TDB, s) : celui de `request_frame`, ou l'instant présent lu par `take_frame` sans demande.
    pub wanted_tdb_s: f64,
    /// L'instant demandé a été borné à la plage (`HostHandle::present_tdb_s`).
    pub clamped: bool,
    /// L'image est à l'instant demandé (même sens que `HostHandle::latest_into`) ; sinon c'est celle du monde courant.
    pub exact: bool,
    /// Le fil de rendu a dû attendre le fil d'échantillonnage, ou échantillonner lui-même (sans demande, sans vue) :
    /// ce temps est du CPU actif pour l'application.
    pub late: bool,
}

#[derive(Clone, Copy)]
struct Request {
    t_tdb_s: f64,
    clamped: bool,
}

/// Ce qui fait qu'un calcul est identique à un autre : bits de l'instant et vue. `Weak` retient l'allocation de la vue
/// (pas ses données) : l'adresse ne peut pas être réutilisée par une autre vue tant que la clé existe.
#[derive(Clone)]
struct Key {
    t_bits: u64,
    view: Weak<PublishView>,
}

impl Key {
    fn same(&self, other: &Key) -> bool {
        self.t_bits == other.t_bits && Weak::ptr_eq(&self.view, &other.view)
    }
}

/// Empreinte d'adresse d'une `FrameState` : reconnaît le tampon que `take_frame` a remis, sans comparer son contenu.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    t_bits: u64,
    parts: [(usize, usize); 3],
}

impl Identity {
    fn of(f: &FrameState) -> Self {
        Self {
            t_bits: f.t_tdb_s.to_bits(),
            parts: [
                (f.objects.as_ptr() as usize, f.objects.len()),
                (
                    f.test_mass_positions.as_ptr() as usize,
                    f.test_mass_positions.len(),
                ),
                (
                    f.fidelity_by_region.as_ptr() as usize,
                    f.fidelity_by_region.len(),
                ),
            ],
        }
    }
}

enum Outcome {
    /// Échantillonné dans le tampon du créneau.
    /// `view` : la vue sur laquelle l'image a été échantillonnée (lot 2e : les positions retardées se lisent sur CETTE vue).
    Sampled {
        exact: bool,
        key: Key,
        view: Arc<PublishView>,
    },
    /// Identique à ce que l'appelant tient (`Held`) : rien à échanger.
    Unchanged { exact: bool },
    /// Pas de vue de publication (doublure de test) : l'appelant échantillonne par `latest_into`.
    NoView,
}

struct Done {
    request: Request,
    outcome: Outcome,
}

/// Dernière image remise à l'appelant par échange.
struct Held {
    key: Key,
    exact: bool,
    identity: Identity,
}

pub(super) struct SlotState {
    pending: Option<Request>,
    computing: bool,
    done: Option<Done>,
    /// Tampon échangé avec le fil (résultat) puis avec l'appelant.
    ready: FrameState,
    held: Option<Held>,
    /// Vue de l'image que `take_frame` a remise en dernier (`frame_view`) : un `Arc` porté avec l'image, jamais retrouvé par un
    /// `Weak` (une vue retirée ne gagne ainsi aucun compte : invariant de `Worker::free_retired`). `None` : image sans vue.
    frame_view: Option<Arc<PublishView>>,
    stop: bool,
    /// Durée du dernier calcul, µs (diagnostic).
    last_compute_us: u64,
    /// Nombre d'images réellement échantillonnées (hors `Unchanged`), diagnostic et tests.
    computed: u64,
}

/// Créneau partagé entre l'appelant (fil de rendu), le fil d'échantillonnage et l'arrêt de l'hôte.
pub(super) struct Slot {
    state: Mutex<SlotState>,
    /// Réveille le fil : une demande est arrivée, ou l'arrêt.
    request_cv: Condvar,
    /// Réveille l'appelant : un calcul est fini, ou l'arrêt.
    done_cv: Condvar,
}

fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

impl Slot {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(SlotState {
                pending: None,
                computing: false,
                done: None,
                ready: empty_frame(),
                held: None,
                frame_view: None,
                stop: false,
                last_compute_us: 0,
                computed: 0,
            }),
            request_cv: Condvar::new(),
            done_cv: Condvar::new(),
        }
    }

    /// Arrête le fil d'échantillonnage : il finit son calcul en cours puis sort ; les récupérations suivantes
    /// échantillonnent en synchrone.
    pub(super) fn stop(&self) {
        lock(&self.state).stop = true;
        self.request_cv.notify_all();
        self.done_cv.notify_all();
    }
}

fn wait<'a>(cv: &Condvar, g: MutexGuard<'a, SlotState>) -> MutexGuard<'a, SlotState> {
    cv.wait(g)
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Arrête le créneau quand le fil sort, même sur panique : un appelant en attente ne reste jamais bloqué.
struct ExitGuard(Arc<Shared>);

impl Drop for ExitGuard {
    fn drop(&mut self) {
        self.0.sampler.stop();
        // Une panique du fil ne doit pas laisser les images retomber en silence au synchrone : notice fatale (clé
        // `world-channel`, déjà au catalogue : le canal de l'image préparée est rompu).
        if std::thread::panicking() {
            let e = WorldError::Channel;
            let (key, args) = notice_key(&e);
            push_shared(&self.0, HostNotice::Fatal { key, args });
        }
    }
}

/// Démarre le fil `pandora-sampler` (nommé pour Tracy, ADR-0017).
pub(super) fn spawn_sampler(
    shared: &Arc<Shared>,
) -> Result<std::thread::JoinHandle<()>, WorldError> {
    let shared = Arc::clone(shared);
    std::thread::Builder::new()
        .name("pandora-sampler".into())
        .spawn(move || run(shared))
        .map_err(|_| WorldError::Channel)
}

fn run(shared: Arc<Shared>) {
    let _exit = ExitGuard(Arc::clone(&shared));
    // D6 : l'environnement flottant de CE fil doit être celui du contrat, comme pour le fil de simulation.
    if let Err(e) = pandora_sim::fp_env::check() {
        let (key, args) = notice_key(&WorldError::Sim(e));
        push_shared(&shared, HostNotice::Fatal { key, args });
        return;
    }
    let slot = &shared.sampler;
    // Tampon de travail : change de place avec celui du créneau à chaque image publiée.
    let mut work = empty_frame();
    loop {
        let request = {
            let mut g = lock(&slot.state);
            loop {
                if g.stop {
                    return;
                }
                if let Some(r) = g.pending.take() {
                    g.computing = true;
                    break r;
                }
                g = wait(&slot.request_cv, g);
            }
        };
        let begun = Instant::now();
        let outcome = compute(&shared, request, &mut work);
        let us = u64::try_from(begun.elapsed().as_micros()).unwrap_or(u64::MAX);
        let mut g = lock(&slot.state);
        g.last_compute_us = us;
        if g.pending.is_some() {
            // Une demande plus récente est arrivée pendant le calcul : celle-ci est périmée. `computing` reste vrai
            // jusqu'à la prise de la suivante (l'appelant attend `pending` ou `computing`).
            continue;
        }
        if let Outcome::Sampled { .. } = outcome {
            std::mem::swap(&mut g.ready, &mut work);
            g.computed += 1;
        }
        g.done = Some(Done { request, outcome });
        g.computing = false;
        drop(g);
        slot.done_cv.notify_all();
    }
}

/// Un calcul : vue courante, puis `Unchanged` si l'appelant tient déjà cette image, sinon `sample` dans `work`.
fn compute(shared: &Shared, request: Request, work: &mut FrameState) -> Outcome {
    let Some(view) = lock(&shared.view).clone() else {
        return Outcome::NoView;
    };
    let key = Key {
        t_bits: request.t_tdb_s.to_bits(),
        view: Arc::downgrade(&view),
    };
    let held_exact = lock(&shared.sampler.state)
        .held
        .as_ref()
        .filter(|h| h.key.same(&key))
        .map(|h| h.exact);
    if let Some(exact) = held_exact {
        return Outcome::Unchanged { exact };
    }
    let (now_tdb_s, _) =
        lock(&shared.clock).bounded_target_tdb_s(shared.started.elapsed().as_secs_f64());
    let t_tdb_s =
        super::pacing::sampled_tdb_s(request.t_tdb_s, now_tdb_s, view.earliest_readable_tdb_s());
    // Exacte : à l'instant DEMANDÉ.
    let exact = sample(shared, view.as_ref(), t_tdb_s, work) && t_tdb_s == request.t_tdb_s;
    Outcome::Sampled { exact, key, view }
}

impl HostHandle {
    /// Demande l'image de l'instant `t_wanted_tdb_s` (`clamped` : l'instant a été borné à la plage) ; ne bloque pas.
    /// Le fil `pandora-sampler` l'échantillonne sur la vue courante pendant que l'appelant attend la synchronisation ;
    /// `take_frame` la récupère. Une demande non récupérée est remplacée par la suivante. Met à jour l'instant que
    /// l'image de secours utilise (comme `latest_into`).
    pub fn request_frame(&self, t_wanted_tdb_s: f64, clamped: bool) {
        self.shared.present_bits.store(
            t_wanted_tdb_s.to_bits(),
            std::sync::atomic::Ordering::Release,
        );
        let slot = &self.shared.sampler;
        let mut g = lock(&slot.state);
        if g.stop {
            return;
        }
        g.pending = Some(Request {
            t_tdb_s: t_wanted_tdb_s,
            clamped,
        });
        g.done = None;
        drop(g);
        slot.request_cv.notify_one();
    }

    /// Récupère l'image demandée par `request_frame` : échange de tampons O(1) avec `out` (la `FrameState` de l'appelant,
    /// que l'appelant garde d'une image à l'autre et ne modifie pas). Si le calcul n'est pas fini, attend sa fin :
    /// `TakenFrame::late`. Sans demande en cours (premier appel, doublure de test, fil arrêté) : échantillonne en
    /// synchrone à `present_tdb_s()` par `latest_into`, `late` vrai. Mêmes bits que `latest_into` au même instant, sur
    /// la même vue.
    pub fn take_frame(&self, out: &mut FrameState) -> TakenFrame {
        let slot = &self.shared.sampler;
        let mut g = lock(&slot.state);
        let late = (g.pending.is_some() || g.computing) && !g.stop;
        while (g.pending.is_some() || g.computing) && !g.stop {
            g = wait(&slot.done_cv, g);
        }
        let Some(done) = g.done.take() else {
            drop(g);
            return self.take_sync(out, None);
        };
        let request = done.request;
        match done.outcome {
            Outcome::Sampled { exact, key, view } => {
                std::mem::swap(out, &mut g.ready);
                g.frame_view = Some(view);
                g.held = Some(Held {
                    key,
                    exact,
                    identity: Identity::of(out),
                });
                TakenFrame {
                    wanted_tdb_s: request.t_tdb_s,
                    clamped: request.clamped,
                    exact,
                    late,
                }
            }
            Outcome::Unchanged { exact } => {
                if g.held
                    .as_ref()
                    .is_some_and(|h| h.identity == Identity::of(out))
                {
                    return TakenFrame {
                        wanted_tdb_s: request.t_tdb_s,
                        clamped: request.clamped,
                        exact,
                        late,
                    };
                }
                drop(g);
                self.take_sync(out, Some(request))
            }
            Outcome::NoView => {
                drop(g);
                self.take_sync(out, Some(request))
            }
        }
    }

    /// Vue de publication de l'image que `take_frame` vient de remettre : celle sur laquelle elle a été échantillonnée (fil
    /// d'échantillonnage ou repli synchrone), pour lire les positions retardées de CETTE image (lot 2e d'E1.2). `None` : image
    /// tirée du monde ou du cache (pas de vue) ; l'appelant n'a alors pas de temps de lumière, jamais une autre vue.
    pub fn frame_view(&self) -> Option<Arc<PublishView>> {
        lock(&self.shared.sampler.state).frame_view.clone()
    }

    /// Repli synchrone de `take_frame` : `latest_into` sur le fil appelant. L'image tenue n'est plus connue.
    fn take_sync(&self, out: &mut FrameState, request: Option<Request>) -> TakenFrame {
        let (wanted_tdb_s, clamped) = match request {
            Some(r) => (r.t_tdb_s, r.clamped),
            None => self.present_tdb_s(),
        };
        let (exact, view) = self.latest_into_with_view(wanted_tdb_s, out);
        {
            let mut g = lock(&self.shared.sampler.state);
            g.held = None;
            g.frame_view = view;
        }
        TakenFrame {
            wanted_tdb_s,
            clamped,
            exact,
            late: true,
        }
    }

    /// Nombre d'images échantillonnées par le fil depuis le démarrage (une demande identique n'en ajoute pas).
    pub fn sampler_computations(&self) -> u64 {
        lock(&self.shared.sampler.state).computed
    }

    /// Durée du dernier calcul du fil d'échantillonnage (µs, diagnostic et bancs).
    pub fn sampler_last_compute_us(&self) -> u64 {
        lock(&self.shared.sampler.state).last_compute_us
    }
}
