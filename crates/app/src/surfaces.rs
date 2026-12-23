//! Surfaces générées des planètes créées (ADR-0032 point 5, lot 4 d'E2.1) : quoi calculer, à quelle finesse, sur quel
//! fil, sous quel budget de mémoire vidéo. Le fil de rendu ne fait que des comparaisons et des envois de messages.
//!
//! - La finesse (côté d'une face du cube) suit le diamètre apparent ; la première surface d'un corps est calculée à
//!   [`FIRST_FACE`] sur un fil dédié, pour paraître vite, puis affinée. En attendant : la teinte unie.
//! - La somme des surfaces tient dans [`MEMORY_BUDGET_BYTES`] : les plus grandes à l'écran sont servies d'abord. Quand
//!   une montée n'a pas la place, les corps au-dessus de leur finesse prévue la rendent.
//! - Une finesse refusée (mémoire vidéo) n'est plus retentée pour ce corps, qui garde sa carte et peut encore descendre.
//! - Une version inconnue de ce programme (partie enregistrée par une version plus récente) garde la teinte unie, avec
//!   un message au journal : l'aspect ne change rien à la simulation, refuser la partie serait disproportionné.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use pandora_coords::{CameraView, UniversePos};
use pandora_model::{CompositionClass, RenderHint, UniformTint};
use pandora_procgen::surface as generator;
use pandora_render::markers::apparent_diameter_px;
use pandora_render::planet::surface::{SurfaceHub, SurfaceImage};
use pandora_world::ObjectSample;

/// Côté de face de la première surface d'un corps.
pub const FIRST_FACE: u32 = 128;
/// Côté de face le plus fin : environ 9 pixels d'écran par texel à 0,1 rayon d'altitude en 1080p (D39), l'ordre de
/// grandeur des textures 8K des corps réels.
pub const MAX_FACE: u32 = 2048;
/// Palier d'affinage entre la première surface et la finesse visée.
const MIDDLE_FACE: u32 = 512;
/// Plus grande finesse calculée par le fil rapide.
const FAST_LANE_MAX: u32 = 256;
/// Mémoire vidéo des surfaces en service au plus (une remplaçante en cours de copie en plus).
pub const MEMORY_BUDGET_BYTES: u64 = 384 * 1024 * 1024;
/// Sous ce diamètre apparent (pixels), aucune surface n'est calculée.
const MIN_DIAMETER_PX: f64 = 4.0;
/// Avantage de rang (au plus 10 %, à la finesse maximale) du corps déjà servi finement : deux corps de tailles voisines
/// ne s'échangent pas leur carte à chaque image.
const KEEP_PRIORITY: f64 = 0.1;

/// Ce qu'il faut savoir d'un corps à surface générée.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceBody {
    pub key: u64,
    pub position: UniversePos,
    pub radius_m: f64,
    pub generator: String,
    pub version: u32,
    pub seed: u64,
    pub class: generator::SurfaceClass,
    pub ice_fraction: f64,
    pub gas_fraction: f64,
    /// Température figée à la création (K).
    pub temperature_k: f64,
}

impl SurfaceBody {
    /// Corps de l'image à surface générée ; `None` : autre indice de rendu, ou composition ou albédo absents.
    pub fn of(object: &ObjectSample) -> Option<Self> {
        let RenderHint::GeneratedSurface {
            generator: name,
            version,
            seed,
            temperature_k,
        } = &object.hint
        else {
            return None;
        };
        let tint: UniformTint = object.tint?;
        let class = match tint.composition.class() {
            CompositionClass::Rock => generator::SurfaceClass::Rock,
            CompositionClass::Ice => generator::SurfaceClass::Ice,
            CompositionClass::Gas => generator::SurfaceClass::Gas,
        };
        Some(Self {
            key: object.id.0,
            position: object.position,
            radius_m: object.radius_m,
            generator: name.clone(),
            version: *version,
            seed: *seed,
            class,
            ice_fraction: tint.composition.ice_fraction(),
            gas_fraction: tint.composition.gas_fraction(),
            temperature_k: *temperature_k,
        })
    }

    pub fn params(&self) -> generator::SurfaceParams {
        generator::SurfaceParams {
            version: self.version,
            seed: self.seed,
            class: self.class,
            ice_fraction: self.ice_fraction,
            gas_fraction: self.gas_fraction,
            temperature_k: self.temperature_k,
        }
    }

    /// Ce qui oblige à recalculer quand cela change (ni l'albédo, ni la position, ni le rayon).
    fn identity(&self) -> [u64; 6] {
        [
            u64::from(self.version),
            self.seed,
            self.class as u64,
            self.ice_fraction.to_bits(),
            self.gas_fraction.to_bits(),
            self.temperature_k.to_bits(),
        ]
    }

    fn has_relief(&self) -> bool {
        self.class != generator::SurfaceClass::Gas
    }
}

/// Cartes du générateur vers la forme du rendu.
pub fn image_of(maps: generator::SurfaceMaps) -> SurfaceImage {
    SurfaceImage {
        face_size: maps.face_size,
        albedo: maps.albedo,
        relief: maps.relief,
        encoding_max: generator::ENCODING_MAX as f32,
        reflectance_scale: maps.reflectance_scale as f32,
        reflectance_peak: maps.reflectance_peak as f32,
    }
}

/// Mémoire vidéo (octets) d'une surface de côté `face` : six faces RGBA8 avec leurs mips, albédo et relief.
pub fn memory_bytes(face: u32, relief: bool) -> u64 {
    if face == 0 {
        return 0;
    }
    let texels: u64 = (0..=face.ilog2())
        .map(|l| u64::from(face >> l).pow(2))
        .sum();
    texels * 6 * 4 * if relief { 2 } else { 1 }
}

/// Finesse souhaitée pour un diamètre apparent, bornée.
fn wanted_face(diameter_px: f64) -> u32 {
    if diameter_px < MIN_DIAMETER_PX {
        return 0;
    }
    // Une face couvre 90 degrés : à 0,75 texel par pixel du diamètre, le détail reste au pixel près sur le disque, et un
    // corps plein écran en 1080p tient dans 1024 ; au-delà (approche) vient la finesse maximale.
    let side = (0.75 * diameter_px).min(f64::from(MAX_FACE)).ceil() as u32;
    side.next_power_of_two().clamp(FIRST_FACE, MAX_FACE)
}

/// Ce que le plan sait d'un corps.
#[derive(Debug, Clone, Copy)]
struct PlanBody {
    diameter_px: f64,
    relief: bool,
    /// Finesse au plus (une plus grande a été refusée).
    cap: u32,
    /// Rang au partage du budget (le plus grand d'abord).
    priority: f64,
}

/// Finesses sous le budget, pour des corps `(diamètre en pixels, relief)` : chacun a au moins [`FIRST_FACE`] s'il est
/// visible, puis les plus grands à l'écran montent aussi haut que le reste du budget le permet.
pub fn plan_faces(bodies: &[(f64, bool)], budget: u64) -> Vec<u32> {
    let bodies: Vec<PlanBody> = bodies
        .iter()
        .map(|&(diameter_px, relief)| PlanBody {
            diameter_px,
            relief,
            cap: MAX_FACE,
            priority: diameter_px,
        })
        .collect();
    plan(&bodies, budget)
}

fn plan(bodies: &[PlanBody], budget: u64) -> Vec<u32> {
    let wanted: Vec<u32> = bodies
        .iter()
        .map(|b| wanted_face(b.diameter_px).min(b.cap))
        .collect();
    let mut faces: Vec<u32> = wanted.iter().map(|&w| w.min(FIRST_FACE)).collect();
    let mut used: u64 = faces
        .iter()
        .zip(bodies)
        .map(|(&f, b)| memory_bytes(f, b.relief))
        .sum();
    let mut order: Vec<usize> = (0..bodies.len()).collect();
    order.sort_by(|&a, &b| bodies[b].priority.total_cmp(&bodies[a].priority));
    for i in order {
        let relief = bodies[i].relief;
        let mut face = wanted[i];
        while face > faces[i] {
            let total = used - memory_bytes(faces[i], relief) + memory_bytes(face, relief);
            if total <= budget {
                used = total;
                faces[i] = face;
                break;
            }
            face /= 2;
        }
    }
    faces
}

/// Finesse à calculer pour monter de `ready` vers `target` : un palier intermédiaire d'abord, pour un détail correct
/// bien avant la carte la plus fine. `None` : ce n'est pas une montée.
fn next_rise(ready: u32, target: u32) -> Option<u32> {
    (ready > 0 && target > ready).then(|| {
        if ready < MIDDLE_FACE {
            target.min(MIDDLE_FACE)
        } else {
            target
        }
    })
}

/// Fils de génération `(rapide, fin)` : à eux deux, la moitié des cœurs au plus (au moins un chacun), la simulation et
/// le rendu gardant les leurs.
fn lane_threads(cores: usize) -> (usize, usize) {
    let total = (cores / 2).clamp(1, 6);
    let fast = (total / 2).max(1);
    (fast, total.saturating_sub(fast).max(1))
}

/// Destination des surfaces calculées (le rendu ; les tests en ont une factice).
pub trait SurfaceSink: Send + Sync + 'static {
    /// # Errors
    /// Surface refusée (mémoire) : le corps garde son aspect.
    fn stage(&self, key: u64, image: &SurfaceImage) -> Result<(), String>;
    fn remove(&self, key: u64);
}

impl SurfaceSink for SurfaceHub {
    fn stage(&self, key: u64, image: &SurfaceImage) -> Result<(), String> {
        SurfaceHub::stage(self, key, image)
    }

    fn remove(&self, key: u64) {
        SurfaceHub::remove(self, key);
    }
}

struct Job {
    key: u64,
    identity: [u64; 6],
    params: generator::SurfaceParams,
    face: u32,
}

struct Done {
    key: u64,
    identity: [u64; 6],
    face: u32,
    result: Result<(), String>,
}

/// Un fil de génération, un travail à la fois : la priorité est rechoisie à chaque fin de travail.
struct Lane {
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    /// Corps en cours de calcul.
    current: Option<u64>,
}

impl Lane {
    fn spawn<S: SurfaceSink>(name: &str, sink: Arc<S>, threads: usize) -> Self {
        let (jobs, incoming) = channel::<Job>();
        let (outgoing, done) = channel();
        let worker = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                for job in incoming {
                    let result = generator::generate_surface(&job.params, job.face, threads)
                        .map_err(|e| e.to_string())
                        .and_then(|maps| sink.stage(job.key, &image_of(maps)));
                    let done = Done {
                        key: job.key,
                        identity: job.identity,
                        face: job.face,
                        result,
                    };
                    if outgoing.send(done).is_err() {
                        break;
                    }
                }
            });
        let jobs = match worker {
            Ok(_) => Some(jobs),
            Err(e) => {
                log::warn!("surfaces générées indisponibles (teinte unie) : {e}");
                None
            }
        };
        Self {
            jobs,
            done,
            current: None,
        }
    }

    fn send(&mut self, job: Job) {
        let key = job.key;
        let sent = self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok());
        self.current = sent.then_some(key);
    }
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    identity: [u64; 6],
    /// Côté de face en service pour cette identité ; 0 : aucune.
    ready: u32,
    relief: bool,
    /// Plus petite finesse refusée pour cette identité ; 0 : aucune.
    failed_face: u32,
}

impl Entry {
    /// Finesse au plus qu'il reste utile de viser.
    fn cap(&self) -> u32 {
        match self.failed_face {
            0 => MAX_FACE,
            face => face / 2,
        }
    }
}

/// Gestionnaire des surfaces, appelé à chaque image.
pub struct SurfaceManager<S: SurfaceSink = SurfaceHub> {
    sink: Arc<S>,
    fast: Lane,
    slow: Lane,
    entries: BTreeMap<u64, Entry>,
    budget: u64,
    warned: BTreeSet<u64>,
}

impl<S: SurfaceSink> SurfaceManager<S> {
    pub fn new(sink: S, budget: u64) -> Self {
        let sink = Arc::new(sink);
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        let (fast, slow) = lane_threads(cores);
        Self {
            fast: Lane::spawn("surface-fast", Arc::clone(&sink), fast),
            slow: Lane::spawn("surface-fine", Arc::clone(&sink), slow),
            sink,
            entries: BTreeMap::new(),
            budget,
            warned: BTreeSet::new(),
        }
    }

    /// Côté de face en service du corps `key` ; 0 : teinte unie.
    pub fn ready_face(&self, key: u64) -> u32 {
        self.entries.get(&key).map_or(0, |e| e.ready)
    }

    /// Mémoire vidéo des surfaces en service (octets).
    pub fn memory_bytes(&self) -> u64 {
        self.entries
            .values()
            .map(|e| memory_bytes(e.ready, e.relief))
            .sum()
    }

    /// Vrai tant qu'un calcul est en cours.
    pub fn busy(&self) -> bool {
        self.fast.current.is_some() || self.slow.current.is_some()
    }

    fn collect(&mut self) {
        for lane in [&mut self.fast, &mut self.slow] {
            while let Ok(done) = lane.done.try_recv() {
                lane.current = None;
                match self.entries.get_mut(&done.key) {
                    Some(entry) if entry.identity == done.identity => match done.result {
                        Ok(()) => entry.ready = done.face,
                        Err(e) => {
                            entry.failed_face = match entry.failed_face {
                                0 => done.face,
                                face => face.min(done.face),
                            };
                            let shown = match entry.ready {
                                0 => "teinte unie".to_owned(),
                                ready => format!("carte de {ready} conservée"),
                            };
                            log::warn!(
                                "surface de {} du corps {} refusée ({shown}) : {e}",
                                done.face,
                                done.key
                            );
                        }
                    },
                    // Corps disparu ou changé pendant le calcul : la surface envoyée ne vaut plus.
                    _ => {
                        self.sink.remove(done.key);
                        if let Some(entry) = self.entries.get_mut(&done.key) {
                            entry.ready = 0;
                        }
                    }
                }
            }
        }
    }

    /// Corps de l'image que ce programme sait dessiner ; libère les autres.
    fn follow<'a>(&mut self, bodies: &'a [SurfaceBody]) -> Vec<&'a SurfaceBody> {
        let known: Vec<&SurfaceBody> = bodies
            .iter()
            .filter(|b| {
                let supported = generator::is_supported(&b.generator, b.version);
                if !supported && self.warned.insert(b.key) {
                    log::warn!(
                        "surface « {} » version {} inconnue de ce programme : teinte unie (corps {})",
                        b.generator,
                        b.version,
                        b.key
                    );
                }
                supported
            })
            .collect();
        let present: BTreeSet<u64> = known.iter().map(|b| b.key).collect();
        let sink = &self.sink;
        self.entries.retain(|key, _| {
            let keep = present.contains(key);
            if !keep {
                sink.remove(*key);
            }
            keep
        });
        for body in &known {
            let fresh = Entry {
                identity: body.identity(),
                ready: 0,
                relief: body.has_relief(),
                failed_face: 0,
            };
            let entry = self.entries.entry(body.key).or_insert(fresh);
            if entry.identity != fresh.identity {
                *entry = fresh;
            }
        }
        known
    }

    /// Suit les corps de l'image : libère, lance les calculs utiles. `radius_scale` : agrandissement des rayons
    /// affichés (EF-12). Ne bloque jamais.
    pub fn update(
        &mut self,
        bodies: &[SurfaceBody],
        camera: &CameraView,
        viewport_height_px: u32,
        radius_scale: f64,
    ) {
        self.collect();
        let known = self.follow(bodies);
        let entries: Vec<Entry> = known
            .iter()
            .filter_map(|b| self.entries.get(&b.key).copied())
            .collect();
        let sizes: Vec<PlanBody> = known
            .iter()
            .zip(&entries)
            .map(|(b, entry)| {
                let diameter_px = apparent_diameter_px(
                    camera,
                    b.position,
                    b.radius_m * radius_scale,
                    viewport_height_px,
                );
                let held = f64::from(entry.ready) / f64::from(MAX_FACE);
                PlanBody {
                    diameter_px,
                    relief: entry.relief,
                    cap: entry.cap(),
                    priority: diameter_px * (1.0 + KEEP_PRIORITY * held),
                }
            })
            .collect();
        let planned = plan(&sizes, self.budget);
        let used = self.memory_bytes();
        let fits = |entry: &Entry, face: u32| {
            used - memory_bytes(entry.ready, entry.relief) + memory_bytes(face, entry.relief)
                <= self.budget
        };
        // Une montée prévue n'a pas la place : les corps au-dessus de leur plan la rendent, sans hystérésis.
        let starved = entries
            .iter()
            .zip(&planned)
            .any(|(e, &target)| next_rise(e.ready, target).is_some_and(|f| !fits(e, f)));
        let over = used > self.budget;
        let mut order: Vec<usize> = (0..known.len()).collect();
        // Les corps encore sans surface d'abord, puis les plus grands à l'écran.
        order.sort_by(|&a, &b| {
            let new = |i: usize| entries[i].ready == 0;
            new(b)
                .cmp(&new(a))
                .then(sizes[b].diameter_px.total_cmp(&sizes[a].diameter_px))
        });
        // Choix d'abord, envois ensuite : `fits` lit le gestionnaire.
        let mut wanted = Vec::new();
        for i in order {
            let (entry, target) = (entries[i], planned[i]);
            let face = if target == 0 && entry.ready <= FIRST_FACE {
                continue;
            } else if entry.ready == 0 {
                FIRST_FACE
            } else if let Some(face) = next_rise(entry.ready, target) {
                // Monter seulement si la place est libre ; sinon les réductions passent d'abord.
                if !fits(&entry, face) {
                    continue;
                }
                face
            } else if target < entry.ready && (target * 4 <= entry.ready || over || starved) {
                // Hystérésis quand rien n'est refusé : un recul d'un seul cran ne recalcule rien.
                target.max(FIRST_FACE)
            } else {
                continue;
            };
            if entry.failed_face != 0 && face >= entry.failed_face {
                continue;
            }
            wanted.push((i, face));
        }
        for (i, face) in wanted {
            let (body, entry) = (known[i], entries[i]);
            let key = Some(body.key);
            if self.fast.current == key || self.slow.current == key {
                continue;
            }
            let lane = if face <= FAST_LANE_MAX {
                &mut self.fast
            } else {
                &mut self.slow
            };
            if lane.current.is_none() {
                lane.send(Job {
                    key: body.key,
                    identity: entry.identity,
                    params: body.params(),
                    face,
                });
            }
        }
    }
}
