//! Ombres et éclipses (lot 2a de la spec 004 : EF-04b, D101, D114, D116). Dossier du lot ; shader dans `shaders/shadows/`.
//!
//! Le rendu LIT l'état (positions, rayons de `RenderFrame`) et n'écrit rien dans la simulation. Pour chaque récepteur
//! (sphère de la passe `planets`, atmosphère de la passe `atmosphere`), le CPU construit en f64 un `ShadowSet` : le Soleil et
//! au plus `MAX_OCCLUDERS` occultants sphériques, relatifs au récepteur et en repère vue, que les shaders lisent. Le
//! calcul de la fraction du flux solaire (Soleil étendu, assombrissement centre-bord) est dans `disc` (modèle CPU,
//! références) et `shaders/shadows/shadow.part.wgsl` (même formule en f32).
//!
//! Trois effets (D101) :
//! - la fraction `F` multiplie l'éclairement direct de chaque sphère (pénombre, ombre, éclipses de Soleil et de Lune) ;
//! - la Lune cuivrée : dans l'ombre agrandie de la Terre, la lumière réfractée par l'atmosphère (`umbra`) s'ajoute à
//!   `F E_soleil` ;
//! - l'ombre de la Lune dans l'atmosphère de la Terre : la diffusion simple de la passe `atmosphere` est pondérée par `F`
//!   au point de diffusion.
//!
//! Tous les corps à rayon sont occultants, sans liste d'exclusion (EF-04b (2)), SAUF le Soleil et les clés de test
//! (`test:`, bancs R0 / T-E1 qui comparent des images sans ombre). **D116 : aucune ombre ni éclipse en mode d'affichage
//! agrandi** (`radius_scale > 1`) : `ShadowPlan::set_for` rend alors un ensemble vide (`F = 1` partout, Lune cuivrée
//! comprise), l'image est celle d'un rendu sans ombres, et AUCUN temps de lumière n'est lu.
//!
//! Temps de lumière (lot 2e, `light_time`) : si `RenderFrame::light_time` est fourni, le Soleil et chaque occultant sont lus à
//! leur position retardée pour CE récepteur (centre) ; le récepteur, la caméra et les corps dessinés restent géométriques. Sans
//! source, les positions de la frame sont prises telles quelles (comportement du lot 2a).
//!
//! Travail CPU : `ShadowPlan` est construit UNE fois par frame et par passe (`O(n)`), en repère « centré sur le Soleil » ;
//! chaque récepteur visible parcourt ensuite les candidats avec un pré-filtrage par cône de pénombre (quelques flottants par
//! paire, sans allocation) et ne garde que `MAX_OCCLUDERS` occultants, les plus proches de l'axe. Il n'y a PLUS de plafond sur
//! le nombre de corps (coût mesuré : `measurements/2a/README.md`).
//!
//! Limites et erreurs : `measurements/2a/README.md`, section « Limites et erreurs ».

pub mod disc;
pub mod ellipsoid;
pub mod light_time;
pub mod umbra;

pub use light_time::{LightTimeSource, V_OVER_C_MAX, prefilter_margin_m};

use bytemuck::{Pod, Zeroable};
use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;

use crate::atmosphere::def_for;
use crate::frame::{BodyDraw, RenderFrame};
use crate::light::{LightSource, dominant};

/// Source WGSL de la fonction d'ombre (sans liaison), à concaténer aux shaders des passes.
pub const SHADER_PART: &str = include_str!("../../shaders/shadows/shadow.part.wgsl");

/// Source WGSL de l'ombre des anneaux sur la planète (lot 2b), à concaténer APRÈS [`SHADER_PART`] ; l'inclusion déclare
/// `ring_strip` et `ring_sampler` (voir l'en-tête du fichier).
pub const RING_SHADER_PART: &str = include_str!("../../shaders/shadows/ring_shadow.part.wgsl");

/// Nombre maximal d'occultants par récepteur (miroir de `SHADOW_MAX_OCCLUDERS`).
pub const MAX_OCCLUDERS: usize = 4;

/// Domaine de validité du profil de la Lune cuivrée, en distance axiale derrière la Terre (m) : le profil est calculé à la
/// distance moyenne de la Lune (`umbra::MOON_DISTANCE_M`), de 0,25 à 2 fois cette distance.
pub const COPPER_T_MIN_M: f64 = 0.25 * umbra::MOON_DISTANCE_M;
pub const COPPER_T_MAX_M: f64 = 2.0 * umbra::MOON_DISTANCE_M;

/// Occultants et Soleil d'un récepteur, en mètres, repère vue, relatifs au centre du récepteur (240 octets, miroir de
/// `ShadowSet` dans `shadow.part.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ShadowSet {
    /// xyz : Soleil ; w : rayon du Soleil affiché.
    pub sun: [f32; 4],
    /// x : nombre d'occultants ; y : 1 = pondère aussi la diffusion multiple par `F` (essai) ; z : réservé ; w : espacement des
    /// points de contrôle de `F` dans l'atmosphère (bits d'un f32, m ; `march_spacing_m`).
    pub info: [u32; 4],
    /// xyz : centre ; w : rayon de l'ombre.
    pub occ: [[f32; 4]; MAX_OCCLUDERS],
    /// x : 1 si l'occultant réfracte la lumière dans son ombre (Lune cuivrée).
    pub aux: [[f32; 4]; MAX_OCCLUDERS],
    /// Forme (lot 2b) : xyz = pôle unitaire (repère vue), w = rapport polaire / équatorial `c / a` ; 1 : sphère de rayon `occ.w`,
    /// `< 1` : ellipsoïde de révolution de demi-axe équatorial `occ.w` (`ellipsoid`).
    pub pole: [[f32; 4]; MAX_OCCLUDERS],
    /// Soleil en direction et distance (lot 2b, occultants ellipsoïdaux) : xyz = direction unitaire vers le Soleil, w = distance (m).
    /// `sun.xyz - x` perd la direction à 9e-8 rad près (pas f32 de 1,3e5 m à 1,4e12 m) ; le shader forme `dir - x / D`.
    pub sun_dir: [f32; 4],
}

impl ShadowSet {
    /// Aucun occultant : fraction 1 partout.
    pub const EMPTY: Self = Self {
        sun: [0.0; 4],
        info: [0; 4],
        occ: [[0.0; 4]; MAX_OCCLUDERS],
        aux: [[0.0; 4]; MAX_OCCLUDERS],
        pole: [[0.0, 0.0, 1.0, 1.0]; MAX_OCCLUDERS],
        sun_dir: [0.0, 0.0, 1.0, 1.0],
    };

    pub fn count(&self) -> usize {
        (self.info[0] as usize).min(MAX_OCCLUDERS)
    }
}

/// Bilan d'une construction (tests et journal).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShadowStats {
    /// Occultants pertinents écartés faute de place (`MAX_OCCLUDERS`).
    pub dropped_occluders: u32,
    /// Lectures retardées impossibles (`LightTimeSource` a rendu `None`) : la position géométrique à `t` a servi pour la paire
    /// (lot 2e, jamais muet).
    pub light_time_fallbacks: u32,
}

/// La clé de matériau participe-t-elle aux ombres (récepteur ET occultant) ? Pas les clés de test (cubes, quadrilatères,
/// sphères de test des bancs sans ombre). Un corps émissif (une étoile) n'y est pas non plus (`ShadowPlan::build`,
/// ADR-0031 point 6) : cela vient de `BodyDraw::emission`, pas de sa clé.
pub fn takes_part(material: &str) -> bool {
    !material.starts_with("test:")
}

/// Le corps est-il un récepteur et un occultant ? Ni une étoile, ni une clé de test, ni un corps sans rayon.
fn casts_and_receives(body: &BodyDraw) -> bool {
    body.emission.is_none() && takes_part(&body.material.0) && body.radius_m > 0.0
}

/// Nombre de participants aux ombres de `frame` (compteur de diagnostic), sans construire de plan : 0 sans source ou en
/// mode agrandi (D116).
pub fn participant_count(frame: &RenderFrame<'_>) -> usize {
    if frame.radius_scale > 1.0 || frame.lights.is_empty() {
        return 0;
    }
    frame
        .bodies
        .iter()
        .filter(|b| casts_and_receives(b))
        .count()
}

/// Agrandissement du rayon de l'ombre d'un occultant à atmosphère : règle de Danjon pour la Terre (§ 1.3), rien pour les
/// autres atmosphères (non sourcé).
pub fn shadow_radius_enlargement(material: &str) -> f64 {
    if def_for(material).is_some() {
        umbra::DANJON_ENLARGEMENT
    } else {
        0.0
    }
}

/// Positions des sources de lumière et des occultants d'une frame : celles de la frame, ou, si `frame.light_time` est fourni,
/// leurs positions retardées lues pour chaque récepteur (lot 2e).
#[derive(Debug, Clone, Copy)]
pub struct ShadowSources<'a> {
    pub frame: &'a RenderFrame<'a>,
}

/// Le récepteur (sphère de rayon `receiver_radius`) peut-il être touché par la pénombre de l'occultant ? Test conservateur du
/// cône de pénombre externe : demi-angle `asin((R_s + R_o) / D)`, sommet côté Soleil. `sun_rel` : Soleil relatif à l'occultant ;
/// `receiver_rel` : récepteur relatif à l'occultant. Retourne le score de pertinence (distance à l'axe sur rayon de pénombre,
/// < 1 : touché), ou `None`. Forme générale, de référence de `ShadowPlan` (qui l'évalue avec des quantités précalculées).
pub fn penumbra_reach(
    sun_rel: DVec3,
    sun_radius: f64,
    occluder_radius: f64,
    receiver_rel: DVec3,
    receiver_radius: f64,
) -> Option<f64> {
    let distance = sun_rel.length();
    if distance <= sun_radius + occluder_radius || distance <= 0.0 {
        return None;
    }
    let axis = -sun_rel / distance; // du Soleil vers l'occultant, prolongé derrière lui
    let behind = receiver_rel.dot(axis);
    if behind + receiver_radius <= 0.0 {
        return None; // récepteur entièrement du côté du Soleil
    }
    let lateral = (receiver_rel - axis * behind).length();
    let tan_gamma = {
        let s = (sun_radius + occluder_radius) / distance;
        s / (1.0 - s * s).sqrt()
    };
    let reach = occluder_radius + (behind + receiver_radius).max(0.0) * tan_gamma + receiver_radius;
    (lateral < reach).then(|| lateral / reach)
}

/// Un corps participant, en repère « centré sur le Soleil » (position du corps moins position du Soleil, monde, m).
#[derive(Debug, Clone, Copy)]
struct PlanBody {
    /// Indice dans `RenderFrame::bodies`.
    index: usize,
    position: DVec3,
    /// Rayon de l'ombre (agrandi pour la Terre) et rayon du corps comme récepteur.
    shadow_radius: f64,
    radius: f64,
    /// Précalculs d'occultant : distance au Soleil, axe Soleil -> corps, tangente du demi-angle de la pénombre.
    sun_distance: f64,
    axis: DVec3,
    tan_gamma: f64,
    refracts: bool,
    /// Pôle (monde, unitaire) et rapport polaire / équatorial (1 : sphère) ; `radius` et `shadow_radius` sont alors équatoriaux.
    pole: DVec3,
    polar_ratio: f64,
}

/// Candidats d'ombre d'une frame : construit une fois (`ShadowPlan::build`), lu par chaque récepteur (`set_for`).
#[derive(Debug, Default)]
pub struct ShadowPlan {
    enabled: bool,
    /// Source du plan (ADR-0031 point 6) : un plan par source dominante distincte.
    source: Option<LightSource>,
    sun_radius: f64,
    bodies: Vec<PlanBody>,
    /// Pour chaque indice de `RenderFrame::bodies` : position dans `bodies`, `u32::MAX` si le corps ne participe pas.
    slot_of: Vec<u32>,
}

impl ShadowPlan {
    /// (Re)construit le plan de `sources` pour sa première source de lumière (scène à une étoile : tests et mesures).
    pub fn build(&mut self, sources: &ShadowSources<'_>) {
        self.build_for(sources, sources.frame.lights.first());
    }

    /// (Re)construit le plan pour la source `light`, en réutilisant les tampons. D116 : `radius_scale > 1` : plan vide ;
    /// sans source : plan vide.
    pub fn build_for(&mut self, sources: &ShadowSources<'_>, light: Option<&LightSource>) {
        let frame = sources.frame;
        self.bodies.clear();
        self.slot_of.clear();
        self.source = light.copied();
        self.enabled = frame.radius_scale <= 1.0 && light.is_some();
        self.sun_radius = light.map_or(0.0, |l| l.radius_m);
        self.slot_of.resize(frame.bodies.len(), u32::MAX);
        if !self.enabled {
            return;
        }
        for (index, body) in frame.bodies.iter().enumerate() {
            if !casts_and_receives(body) {
                continue;
            }
            let Some(light) = self.source else { return };
            let position = UniversePos::delta_m(light.position, body.position);
            let sun_distance = position.length();
            // Corps aplati (lots 2b et 2c, `BodyDraw::shape`) : le rayon du plan est le rayon équatorial (sphère englobante, test conservateur).
            let radius = body.shape.map_or(body.radius_m, |s| s.equatorial_m);
            let shadow_radius = radius * (1.0 + shadow_radius_enlargement(&body.material.0));
            let (axis, tan_gamma) = if sun_distance > 0.0 {
                let s = ((self.sun_radius + shadow_radius) / sun_distance).min(0.999_999);
                (position / sun_distance, s / (1.0 - s * s).sqrt())
            } else {
                (DVec3::X, 0.0)
            };
            self.slot_of[index] = self.bodies.len() as u32;
            self.bodies.push(PlanBody {
                index,
                position,
                shadow_radius,
                radius,
                sun_distance,
                axis,
                tan_gamma,
                refracts: def_for(&body.material.0).is_some(),
                pole: body.orientation * DVec3::Y,
                polar_ratio: body.shape.map_or(1.0, |s| s.polar_ratio),
            });
        }
    }

    /// Nombre de corps participants du plan.
    pub fn participants(&self) -> usize {
        self.bodies.len()
    }

    /// Ensemble d'occultants du récepteur `receiver` (indice dans `RenderFrame::bodies`), en repère vue. `receiver_radius_m` :
    /// rayon de la sphère à protéger (rayon du corps, ou sommet de l'atmosphère pour la passe `atmosphere`) ; `None` : rayon du
    /// corps.
    pub fn set_for(
        &self,
        sources: &ShadowSources<'_>,
        receiver: usize,
        to_view: DQuat,
        receiver_radius_m: Option<f64>,
    ) -> (ShadowSet, ShadowStats) {
        let mut stats = ShadowStats::default();
        let Some(source) = self.source else {
            return (ShadowSet::EMPTY, stats);
        };
        let slot = match self.slot_of.get(receiver) {
            Some(&s) if self.enabled && s != u32::MAX => s as usize,
            _ => return (ShadowSet::EMPTY, stats),
        };
        let recv = &self.bodies[slot];
        let recv_radius = receiver_radius_m.unwrap_or(recv.radius);
        let frame = sources.frame;
        let recv_body = &frame.bodies[recv.index];
        let t = frame.t_tdb_s;
        // Temps de lumière (lot 2e) : la source est lue à sa position retardée pour ce récepteur ; repli géométrique compté.
        let sun_pos = frame.light_time.map_or(source.position, |light| {
            light
                .light(recv_body.position, t, source.key)
                .unwrap_or_else(|| {
                    stats.light_time_fallbacks += 1;
                    source.position
                })
        });
        // Les `MAX_OCCLUDERS` meilleurs (score le plus petit), par insertion ; `hits` compte tous les occultants pertinents.
        let mut best = [(f64::INFINITY, usize::MAX, None::<UniversePos>); MAX_OCCLUDERS];
        let mut hits = 0usize;
        for (j, occ) in self.bodies.iter().enumerate() {
            if j == slot {
                continue;
            }
            let rel = recv.position - occ.position;
            let behind = rel.dot(occ.axis);
            // Avec un temps de lumière, ce test sur les positions GÉOMÉTRIQUES n'est qu'un pré-filtre : sa portée est élargie du
            // décalage maximal du retard (`prefilter_margin_m`) ; le test exact suit sur les positions lues.
            let margin = if let Some(light) = frame.light_time {
                prefilter_margin_m(
                    rel.length(),
                    recv.sun_distance,
                    behind + recv_radius,
                    occ.sun_distance,
                    light.max_speed_over_c(),
                )
            } else {
                0.0
            };
            if behind + recv_radius + margin <= 0.0 {
                continue; // récepteur entièrement du côté du Soleil
            }
            let reach =
                occ.shadow_radius + (behind + recv_radius) * occ.tan_gamma + recv_radius + margin;
            let lateral2 = rel.length_squared() - behind * behind;
            if lateral2 >= reach * reach || occ.sun_distance <= self.sun_radius + occ.shadow_radius
            {
                continue;
            }
            let (score, retarded) = match frame.light_time {
                None => (lateral2.max(0.0).sqrt() / reach, None),
                Some(light) => {
                    let geometric = frame.bodies[occ.index].position;
                    let at = light.body(recv_body.position, t, frame.bodies[occ.index].key);
                    if at.is_none() {
                        stats.light_time_fallbacks += 1;
                    }
                    let at = at.unwrap_or(geometric);
                    let Some(score) = penumbra_reach(
                        UniversePos::delta_m(at, sun_pos),
                        self.sun_radius,
                        occ.shadow_radius,
                        UniversePos::delta_m(at, recv_body.position),
                        recv_radius,
                    ) else {
                        continue;
                    };
                    (score, Some(at))
                }
            };
            hits += 1;
            let mut k = MAX_OCCLUDERS;
            while k > 0 && score < best[k - 1].0 {
                k -= 1;
            }
            if k < MAX_OCCLUDERS {
                best.copy_within(k..MAX_OCCLUDERS - 1, k + 1);
                best[k] = (score, j, retarded);
            }
        }
        let kept = hits.min(MAX_OCCLUDERS);
        stats.dropped_occluders = (hits - kept) as u32;
        let to_f32 = |v: DVec3| (to_view * v).as_vec3();
        let sun = to_f32(UniversePos::delta_m(recv_body.position, sun_pos));
        let mut set = ShadowSet::EMPTY;
        set.sun = [sun.x, sun.y, sun.z, self.sun_radius as f32];
        let to_sun = UniversePos::delta_m(recv_body.position, sun_pos);
        let distance = to_sun.length();
        if distance > 0.0 {
            let dir = to_f32(to_sun / distance);
            set.sun_dir = [dir.x, dir.y, dir.z, distance as f32];
        }
        set.info[0] = kept as u32;
        for (out, &(_, j, retarded)) in best.iter().take(kept).enumerate() {
            let occ = &self.bodies[j];
            let at = retarded.unwrap_or(frame.bodies[occ.index].position);
            let c = to_f32(UniversePos::delta_m(recv_body.position, at));
            set.occ[out] = [c.x, c.y, c.z, occ.shadow_radius as f32];
            set.aux[out][0] = f32::from(u8::from(occ.refracts));
            let pole = to_f32(occ.pole);
            set.pole[out] = [pole.x, pole.y, pole.z, occ.polar_ratio as f32];
        }
        (set, stats)
    }
}

/// Plans d'une image, un par source dominante distincte (une seule dans le système solaire). Les tampons sont réutilisés
/// d'une image à l'autre.
#[derive(Debug, Default)]
pub struct ShadowPlans {
    plans: Vec<ShadowPlan>,
    used: usize,
}

impl ShadowPlans {
    /// Clés des sources des plans construits depuis le début de l'image, dans l'ordre de leur première demande.
    pub fn source_keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.plans[..self.used]
            .iter()
            .filter_map(|p| p.source.map(|s| s.key))
    }

    /// Oublie les plans de l'image précédente.
    pub fn begin_frame(&mut self) {
        self.used = 0;
    }

    /// Plan de la source `light`, construit à sa première demande de l'image.
    pub fn plan_for(&mut self, sources: &ShadowSources<'_>, light: &LightSource) -> &ShadowPlan {
        let found = self.plans[..self.used]
            .iter()
            .position(|p| p.source.is_some_and(|s| s.key == light.key));
        let index = found.unwrap_or_else(|| {
            if self.used == self.plans.len() {
                self.plans.push(ShadowPlan::default());
            }
            self.plans[self.used].build_for(sources, Some(light));
            self.used += 1;
            self.used - 1
        });
        &self.plans[index]
    }
}

/// Espacement (m le long du rayon) des points de contrôle de `F` dans la passe `atmosphere` : `factor` fois l'échelle de la
/// pénombre `D_occ x alpha_s` du plus proche occultant (largeur, au niveau du récepteur, sur laquelle `F` passe de 0 à 1),
/// `D_occ` étant la distance du centre du récepteur à l'occultant. L'erreur d'une interpolation linéaire de `F` varie comme
/// `(spacing / echelle)^2 / 8 x F''` avec `F''` de l'ordre de quelques unités : 0,015 donne ~1e-4 (mesuré : `tests/shadows_eclipse.rs`).
/// 0 sans occultant ou `factor` = 0 : évaluation à chaque pas.
pub fn march_spacing_m(set: &ShadowSet, factor: f32) -> f32 {
    let length = |a: [f32; 4]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let sun_distance = length(set.sun);
    if set.count() == 0 || sun_distance <= 0.0 {
        return 0.0;
    }
    let alpha_s = set.sun[3] / sun_distance;
    let nearest = (0..set.count())
        .map(|i| length(set.occ[i]))
        .fold(f32::INFINITY, f32::min);
    factor.max(0.0) * nearest * alpha_s
}

/// Commodité (tests, outils) : plan construit pour une seule requête. Les passes gardent leur `ShadowPlan` d'une frame à l'autre.
pub fn shadow_set_for(
    sources: &ShadowSources<'_>,
    receiver: usize,
    to_view: DQuat,
) -> (ShadowSet, ShadowStats) {
    let frame = sources.frame;
    let light = frame
        .bodies
        .get(receiver)
        .and_then(|b| dominant(frame.lights, b.position))
        .map(|i| &frame.lights[i]);
    let mut plan = ShadowPlan::default();
    plan.build_for(sources, light);
    plan.set_for(sources, receiver, to_view, None)
}

/// Fraction du flux solaire reçue en `x` (relatif au récepteur, repère vue, m), à partir des données EXACTES du GPU (f32
/// du `ShadowSet`) évaluées en f64 : référence CPU des tests GPU (CA-120 b, CA-125).
pub fn cpu_sun_fraction(set: &ShadowSet, x: DVec3) -> f64 {
    let v = |a: [f32; 4]| DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
    let sun = disc::SphereM {
        center: v(set.sun),
        radius: f64::from(set.sun[3]),
    };
    let hidden: f64 = (0..set.count())
        .map(|i| {
            let radius = f64::from(set.occ[i][3]);
            let ratio = f64::from(set.pole[i][3]);
            1.0 - if ratio < 1.0 {
                // Soleil des données du GPU : direction f32 x distance f32 (le shader forme `dir - x / D`).
                let sun_dd = disc::SphereM {
                    center: v(set.sun_dir) * f64::from(set.sun_dir[3]),
                    radius: sun.radius,
                };
                ellipsoid::ellipsoid_fraction(
                    x,
                    sun_dd,
                    ellipsoid::EllipsoidM {
                        center: v(set.occ[i]),
                        pole: v(set.pole[i]),
                        equatorial_m: radius,
                        polar_m: radius * ratio,
                    },
                )
            } else {
                disc::sphere_fraction(
                    x,
                    sun,
                    disc::SphereM {
                        center: v(set.occ[i]),
                        radius,
                    },
                )
            }
        })
        .sum();
    (1.0 - hidden).max(0.0)
}

/// Position de `x` dans l'ombre de l'occultant `i` pour la Lune cuivrée : `q` = distance à l'axe / rayon de l'ombre au
/// niveau de `x`. `None` hors du domaine (devant l'occultant, au-delà du sommet du cône, hors de 0,25 à 2 distances lunaires,
/// ou occultant sans atmosphère réfractante). Miroir CPU de `umbra_light` du shader des sphères.
pub fn copper_q(set: &ShadowSet, i: usize, x: DVec3) -> Option<f64> {
    if i >= set.count() || set.aux[i][0] < 0.5 {
        return None;
    }
    let v = |a: [f32; 4]| DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
    let (sun, occ) = (v(set.sun), v(set.occ[i]));
    let (sun_radius, occ_radius) = (f64::from(set.sun[3]), f64::from(set.occ[i][3]));
    let to_occ = occ - sun;
    let distance = to_occ.length();
    let axis = to_occ / distance;
    let rel = x - occ;
    let t = rel.dot(axis);
    let lateral = (rel - axis * t).length();
    let radius = umbra::umbra_radius(occ_radius, t, sun_radius, distance);
    ((COPPER_T_MIN_M..COPPER_T_MAX_M).contains(&t) && radius > 0.0).then(|| lateral / radius)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod light_time_tests;

#[cfg(test)]
mod gpu_tests;

#[cfg(test)]
mod ellipsoid_gpu_tests;

#[cfg(test)]
mod ring_gpu_tests;
