//! Paires d'ombre du lot 2c d'E1.2 (CA-121) : scènes construites (positions choisies pour qu'une ombre tombe sur le récepteur, pas des
//! éphémérides), modèle EXACT en f64 (aucune liste d'exclusion : tous les corps de la scène sauf le récepteur sont occultants), noyau de
//! calcul qui évalue `shadow_sun_fraction` du shader sur l'adaptateur réel, et mesure de bout en bout sur le graphe complet.
//!
//! Repère : la planète est à l'origine, son pôle est +Y (orientation identité), le Soleil est sur +X à `sun_distance_m`, les lunes sont
//! du côté du Soleil (ou à l'opposé, pour l'ombre de la planète). Les décalages latéraux sont pris le long du pôle (+Y), où l'aplatissement
//! déplace le bord de l'ombre : un occultant sphérique de rayon moyen donnerait une autre ombre.

#![allow(dead_code, clippy::disallowed_methods)]

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::device::GpuContext;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry::{AU_M, SUN_RADIUS_M};
use pandora_render::shadows::disc::{SphereM, sphere_fraction};
use pandora_render::shadows::ellipsoid::{EllipsoidM, ellipsoid_fraction};
use pandora_render::shadows::{
    ShadowPlan, ShadowSources, cpu_sun_fraction, shadow_radius_enlargement,
};
use pandora_render::shape::BodyShape;

use super::eclipse_scene::pixel_ray;
use super::shadow_kernel::gpu_fractions;
use super::{Harness, camera, pos};

/// Un corps de test : clé de matériau, rayon de la simulation et demi-axes pck00011 `(a, c)` si aplati.
#[derive(Clone, Copy)]
pub struct Spec {
    pub material: &'static str,
    pub radius_m: f64,
    pub pck: Option<(f64, f64)>,
}

impl Spec {
    pub fn equatorial_m(&self) -> f64 {
        self.pck.map_or(self.radius_m, |p| p.0)
    }

    pub fn polar_m(&self) -> f64 {
        self.pck.map_or(self.radius_m, |p| p.1)
    }

    pub fn draw(&self, key: u64, center: DVec3) -> BodyDraw {
        BodyDraw {
            key,
            position: pos(center),
            radius_m: self.radius_m,
            orientation: DQuat::IDENTITY,
            material: MaterialKey(self.material.to_owned()),
            shape: self
                .pck
                .and_then(|(a, c)| BodyShape::from_pck(a, c, self.radius_m, self.radius_m)),
            emission: None,
            tint: None,
        }
    }
}

// Rayons : `data/bodies/*.json` (JPL SSD, pck00011 pour a et c, constantes.md « Formes et rayons »).
pub const JUPITER: Spec = Spec {
    material: "jupiter",
    radius_m: 69_911.0e3,
    pck: Some((71_492.0e3, 66_854.0e3)),
};
pub const IO: Spec = Spec {
    material: "io",
    radius_m: 1_821_490.0,
    pck: None,
};
pub const GANYMEDE: Spec = Spec {
    material: "ganymede",
    radius_m: 2_631_200.0,
    pck: None,
};
pub const CALLISTO: Spec = Spec {
    material: "callisto",
    radius_m: 2_410_300.0,
    pck: None,
};
pub const EUROPA: Spec = Spec {
    material: "europa",
    radius_m: 1_560_800.0,
    pck: None,
};
/// Terre sans atmosphère (clé inconnue de la table des atmosphères) : le sol est éclairé par le seul Soleil.
pub const EARTH_GROUND: Spec = Spec {
    material: "earth_shape_test",
    radius_m: 6_371_008.4,
    pck: Some((6_378_136.6, 6_356_751.9)),
};
/// Terre avec atmosphère (clé « earth » : règle de Danjon pour son ombre).
pub const EARTH: Spec = Spec {
    material: "earth",
    radius_m: 6_371_008.4,
    pck: Some((6_378_136.6, 6_356_751.9)),
};
pub const MOON: Spec = Spec {
    material: "moon",
    radius_m: 1_737_400.0,
    pck: None,
};
pub const URANUS: Spec = Spec {
    material: "uranus",
    radius_m: 25_362.0e3,
    pck: Some((25_559.0e3, 24_973.0e3)),
};
pub const MIRANDA: Spec = Spec {
    material: "miranda",
    radius_m: 235_800.0,
    pck: None,
};
pub const ARIEL: Spec = Spec {
    material: "ariel",
    radius_m: 578_900.0,
    pck: None,
};
pub const NEPTUNE: Spec = Spec {
    material: "neptune",
    radius_m: 24_622.0e3,
    pck: Some((24_764.0e3, 24_341.0e3)),
};
pub const TRITON: Spec = Spec {
    material: "triton",
    radius_m: 1_352_600.0,
    pck: None,
};
pub const PLUTO: Spec = Spec {
    material: "pluto",
    radius_m: 1_188_300.0,
    pck: None,
};
pub const CHARON: Spec = Spec {
    material: "charon",
    radius_m: 606_000.0,
    pck: None,
};

/// Occultant du modèle exact.
#[derive(Clone, Copy)]
pub enum Occ {
    Sphere(SphereM),
    Ellipsoid(EllipsoidM),
}

/// L'occultant exact d'un corps dessiné : ellipsoïde si `shape`, sphère sinon ; rayon agrandi par `shadow_radius_enlargement`
/// (Danjon pour la Terre à atmosphère), comme le plan d'ombres de la production.
pub fn occluder_of(body: &BodyDraw) -> Occ {
    let k = 1.0 + shadow_radius_enlargement(&body.material.0);
    let center = pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), body.position);
    match body.shape {
        Some(s) => Occ::Ellipsoid(EllipsoidM {
            center,
            pole: body.orientation * DVec3::Y,
            equatorial_m: s.equatorial_m * k,
            polar_m: s.polar_m() * k,
        }),
        None => Occ::Sphere(SphereM {
            center,
            radius: body.radius_m * k,
        }),
    }
}

/// Fraction exacte du flux solaire en `x` : `F = max(0, 1 - sum (1 - F_i))` (même règle que la production).
pub fn exact_fraction(x: DVec3, sun: SphereM, occluders: &[Occ]) -> f64 {
    let hidden: f64 = occluders
        .iter()
        .map(|o| {
            1.0 - match *o {
                Occ::Sphere(s) => sphere_fraction(x, sun, s),
                Occ::Ellipsoid(e) => ellipsoid_fraction(x, sun, e),
            }
        })
        .sum();
    (1.0 - hidden).max(0.0)
}

/// Premier point où le rayon coupe l'ellipsoïde de révolution (centre, pôle unitaire, a, c).
pub fn ray_ellipsoid(
    origin: DVec3,
    dir: DVec3,
    center: DVec3,
    pole: DVec3,
    a: f64,
    c: f64,
) -> Option<DVec3> {
    let stretch = |v: DVec3| v + (a / c - 1.0) * v.dot(pole) * pole;
    let (oc, d) = (stretch(center - origin), stretch(dir));
    let dd = d.dot(d);
    let along = oc.dot(d) / dd;
    let h2 = (a * a - (oc - d * along).length_squared()) / dd;
    if h2 < 0.0 {
        return None;
    }
    let t = along - h2.sqrt();
    (t > 0.0).then(|| origin + dir * t)
}

pub struct Scenario {
    pub name: String,
    pub sun: DVec3,
    pub bodies: Vec<BodyDraw>,
    /// Indice du récepteur dans `bodies`.
    pub receiver: usize,
    /// Centre de l'ombre sur le récepteur et normale sortante en ce point.
    pub spot: DVec3,
    pub normal: DVec3,
    /// Demi-largeur de la région d'ombre (m), distance de l'occultant au récepteur (m).
    pub half_width_m: f64,
    pub occluder_distance_m: f64,
    pub eye: DVec3,
    pub fov_y_rad: f64,
}

impl Scenario {
    pub fn sun_sphere(&self) -> SphereM {
        SphereM {
            center: self.sun,
            radius: SUN_RADIUS_M,
        }
    }

    pub fn sun_distance_m(&self) -> f64 {
        (self.sun - self.receiver_center()).length()
    }

    pub fn receiver_center(&self) -> DVec3 {
        pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), self.bodies[self.receiver].position)
    }

    /// Tous les autres corps : aucune exclusion par nom.
    pub fn occluders(&self) -> Vec<Occ> {
        self.bodies
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.receiver)
            .map(|(_, b)| occluder_of(b))
            .collect()
    }

    pub fn fraction_at(&self, x: DVec3) -> f64 {
        exact_fraction(x, self.sun_sphere(), &self.occluders())
    }

    pub fn camera(&self) -> CameraView {
        camera(self.eye, self.spot, self.fov_y_rad)
    }

    pub fn frame<'a>(&'a self, camera: CameraView) -> RenderFrame<'a> {
        RenderFrame {
            camera,
            // Fuite bornée et assumée (outil de test) : la frame emprunte ses sources.
            lights: vec![pandora_render::LightSource::sun(pos(self.sun))].leak(),
            bodies: &self.bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        }
    }

    /// Point de la surface du récepteur touché par le rayon `origin + t dir` (premier point).
    pub fn hit_receiver(&self, origin: DVec3, dir: DVec3) -> Option<DVec3> {
        let r = &self.bodies[self.receiver];
        let (a, c) = r
            .shape
            .map_or((r.radius_m, r.radius_m), |s| (s.equatorial_m, s.polar_m()));
        ray_ellipsoid(
            origin,
            dir,
            self.receiver_center(),
            r.orientation * DVec3::Y,
            a,
            c,
        )
    }

    /// Normale sortante de la surface du récepteur en `p`.
    fn surface_normal(&self, p: DVec3) -> DVec3 {
        let r = &self.bodies[self.receiver];
        let (a, c) = r
            .shape
            .map_or((r.radius_m, r.radius_m), |s| (s.equatorial_m, s.polar_m()));
        let k = r.orientation * DVec3::Y;
        let v = p - self.receiver_center();
        (v + (a * a / (c * c) - 1.0) * v.dot(k) * k).normalize()
    }

    /// Point de la surface sous le point `lateral` du plan tangent au spot : rayon de la hauteur `H` le long de la normale.
    fn surface_below(&self, offset: DVec3) -> Option<DVec3> {
        let h = 0.5 * self.occluder_distance_m.max(1.0e6);
        self.hit_receiver(self.spot + offset + self.normal * h, -self.normal)
    }
}

fn theta_sun(sun_distance_m: f64) -> f64 {
    SUN_RADIUS_M / sun_distance_m
}

fn lateral_scale(spot_radius_m: f64, distance_m: f64, sun_distance_m: f64) -> f64 {
    1.6 * (spot_radius_m + distance_m * theta_sun(sun_distance_m))
}

/// Vue de dessus du spot : `eye = spot + n H`, champ pour `half_width_m`.
fn top_view(spot: DVec3, normal: DVec3, half_width_m: f64) -> (DVec3, f64) {
    let h = 20.0 * half_width_m;
    (spot + normal * h, 2.0 * (half_width_m / h).atan())
}

fn normal_of(planet: &BodyDraw, p: DVec3) -> DVec3 {
    let (a, c) = planet
        .shape
        .map_or((planet.radius_m, planet.radius_m), |s| {
            (s.equatorial_m, s.polar_m())
        });
    let k = planet.orientation * DVec3::Y;
    (p + (a * a / (c * c) - 1.0) * p.dot(k) * k).normalize()
}

/// (1) Lune sur planète : la lune est du côté du Soleil à `moon_distance_m`, décalée de `lateral_fraction` x c le long du pôle ; son
/// ombre tombe sur la planète (récepteur). (4) pour la Terre et la Lune.
pub fn moon_on_planet(
    planet: Spec,
    moon: Spec,
    sun_distance_m: f64,
    moon_distance_m: f64,
    lateral_fraction: f64,
) -> Scenario {
    let p = planet.draw(1, DVec3::ZERO);
    let lat = lateral_fraction * planet.polar_m();
    let m_center = DVec3::new(moon_distance_m, lat, 0.0);
    let m = moon.draw(2, m_center);
    let (a, c) = (planet.equatorial_m(), planet.polar_m());
    let spot = ray_ellipsoid(m_center, -DVec3::X, DVec3::ZERO, DVec3::Y, a, c)
        .expect("l'ombre de la lune touche la planète");
    let distance = (m_center - spot).length();
    let half_width = lateral_scale(moon.radius_m, distance, sun_distance_m);
    let normal = normal_of(&p, spot);
    let (eye, fov) = top_view(spot, normal, half_width);
    Scenario {
        name: format!("{} sur {}", moon.material, planet.material),
        sun: DVec3::X * sun_distance_m,
        bodies: vec![p, m],
        receiver: 0,
        spot,
        normal,
        half_width_m: half_width,
        occluder_distance_m: distance,
        eye,
        fov_y_rad: fov,
    }
}

/// Décalage `y` de l'occultant le long du pôle pour lequel `F = 0.5` au centre du récepteur (le bord de l'ombre le traverse).
fn edge_offset(
    sun: SphereM,
    receiver_center: DVec3,
    occluder: impl Fn(f64) -> Occ,
    y_max: f64,
) -> f64 {
    let f = |y: f64| exact_fraction(receiver_center, sun, &[occluder(y)]);
    let (mut lo, mut hi) = (0.0, y_max);
    assert!(
        f(lo) < 0.5 && f(hi) > 0.5,
        "le bord de l'ombre n'est pas dans [0, y_max]"
    );
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < 0.5 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Vue du récepteur sphérique depuis le Soleil (légèrement de côté) : le disque entier, le bord de l'ombre le traverse.
fn disc_view(center: DVec3, radius_m: f64) -> (DVec3, DVec3, f64) {
    let h = 12.0 * radius_m;
    let dir = DVec3::new(1.0, 0.0, 0.15).normalize();
    (center + dir * h, dir, 2.0 * (1.35 * radius_m / h).atan())
}

/// (2) Planète sur lune : la lune est derrière la planète (du côté opposé au Soleil), décalée le long du pôle pour que le bord de
/// l'ombre de la planète la traverse. (5) pour la Lune dans l'ombre de la Terre.
pub fn planet_on_moon(
    planet: Spec,
    moon: Spec,
    sun_distance_m: f64,
    moon_distance_m: f64,
) -> Scenario {
    let p = planet.draw(2, DVec3::ZERO);
    let sun_sphere = SphereM {
        center: DVec3::X * sun_distance_m,
        radius: SUN_RADIUS_M,
    };
    let y = edge_offset(
        sun_sphere,
        // Le récepteur est décalé, pas l'occultant : même géométrie relative.
        DVec3::ZERO,
        |y| {
            // Position relative du récepteur à (-d, y, 0) : on déplace l'occultant en (d, -y, 0) autour du récepteur à l'origine.
            let mut shifted = occluder_of(&p);
            match &mut shifted {
                Occ::Sphere(s) => s.center = DVec3::new(moon_distance_m, -y, 0.0),
                Occ::Ellipsoid(e) => e.center = DVec3::new(moon_distance_m, -y, 0.0),
            }
            shifted
        },
        1.4 * planet.equatorial_m(),
    );
    let m_center = DVec3::new(-moon_distance_m, y, 0.0);
    let m = moon.draw(1, m_center);
    let (eye, normal, fov) = disc_view(m_center, moon.radius_m);
    // Spot : le point du récepteur au centre de l'image (centre du disque, côté caméra).
    let spot = m_center + normal * moon.radius_m;
    Scenario {
        name: format!("{} sur {}", planet.material, moon.material),
        sun: DVec3::X * sun_distance_m,
        bodies: vec![m, p],
        receiver: 0,
        spot,
        normal,
        half_width_m: moon.radius_m,
        occluder_distance_m: moon_distance_m,
        eye,
        fov_y_rad: fov,
    }
}

/// (3) Lune sur lune : `outer` (plus près du Soleil) projette son ombre sur `inner` ; la planète est dans la scène (côté opposé au
/// Soleil de la lune intérieure : elle n'éclipse pas) ; le bord de l'ombre de `outer` traverse `inner`.
pub fn moon_on_moon(
    planet: Spec,
    inner: Spec,
    outer: Spec,
    sun_distance_m: f64,
    inner_distance_m: f64,
    outer_distance_m: f64,
) -> Scenario {
    let i_center = DVec3::new(inner_distance_m, 0.0, 0.0);
    let sun_sphere = SphereM {
        center: DVec3::X * sun_distance_m,
        radius: SUN_RADIUS_M,
    };
    let y = edge_offset(
        sun_sphere,
        i_center,
        |y| {
            Occ::Sphere(SphereM {
                center: DVec3::new(outer_distance_m, y, 0.0),
                radius: outer.radius_m,
            })
        },
        3.0 * (inner.radius_m + outer.radius_m),
    );
    let bodies = vec![
        inner.draw(1, i_center),
        outer.draw(2, DVec3::new(outer_distance_m, y, 0.0)),
        planet.draw(3, DVec3::ZERO),
    ];
    let (eye, normal, fov) = disc_view(i_center, inner.radius_m);
    Scenario {
        name: format!("{} sur {}", outer.material, inner.material),
        sun: DVec3::X * sun_distance_m,
        bodies,
        receiver: 0,
        spot: i_center + normal * inner.radius_m,
        normal,
        half_width_m: inner.radius_m,
        occluder_distance_m: outer_distance_m - inner_distance_m,
        eye,
        fov_y_rad: fov,
    }
}

pub fn au(n: f64) -> f64 {
    n * AU_M
}

// ---- Rapports ----------------------------------------------------------------------------------------------------------------

/// Seuil de `TOL-70` (b) à la distance `sun_distance_m` du Soleil (D122) : 1e-4 jusqu'à 9,5 au, puis proportionnel à `1 / theta_sun`,
/// soit `1e-4 x (theta_sun(9,5 au) / theta_sun(local))`.
pub fn tol_70_b(sun_distance_m: f64) -> f64 {
    1.0e-4 * (theta_sun(au(9.5)) / theta_sun(sun_distance_m)).max(1.0)
}

#[derive(Debug)]
pub struct KernelReport {
    pub points: usize,
    pub in_umbra: usize,
    pub in_penumbra: usize,
    pub kept_occluders: usize,
    pub worst_gpu_cpu: f64,
    pub worst_cpu_exact: f64,
    pub tol: f64,
}

/// Points de la surface du récepteur : une grille de pixels de la vue (rayons de la caméra du scénario) et une transversale à travers
/// le bord de l'ombre, résolue à 1 / 40 de la largeur de la pénombre (`D theta_sun`).
pub fn surface_samples(s: &Scenario) -> Vec<DVec3> {
    let mut out = Vec::new();
    let cam = s.camera();
    let eye = pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), cam.position);
    let size = [1024, 1024];
    for y in (0..size[1]).step_by(8) {
        for x in (0..size[0]).step_by(8) {
            let dir = pixel_ray(&cam, size, x, y);
            if let Some(p) = s.hit_receiver(eye, dir)
                && s.surface_normal(p).dot((s.sun - p).normalize()) > 0.05
            {
                out.push(p);
            }
        }
    }
    // Transversale le long du pôle (+Y) à travers le bord de l'ombre.
    let steps = 4000;
    let reach = 3.0 * s.half_width_m;
    let f_at = |lam: f64| {
        s.surface_below(DVec3::Y * lam)
            .map(|p| (p, s.fraction_at(p)))
    };
    // Bord le plus proche du spot : premier franchissement de 0,5 en s'éloignant du spot (dans les deux sens).
    let f0 = f_at(0.0).expect("spot sur le récepteur").1;
    let mut edge = None;
    'search: for i in 0..=steps {
        for sign in [1.0, -1.0] {
            let lam = sign * reach * f64::from(i) / f64::from(steps);
            let Some((_, f)) = f_at(lam) else { continue };
            if (f - 0.5) * (f0 - 0.5) <= 0.0 {
                edge = Some(lam);
                break 'search;
            }
        }
    }
    let lam0 = edge.expect("bord de l'ombre sur le récepteur");
    let wp = (s.occluder_distance_m * theta_sun(s.sun_distance_m())).max(1.0);
    for i in 0..=2000 {
        let lam = lam0 + wp * 2.5 * (f64::from(i) / 1000.0 - 1.0);
        if let Some((p, _)) = f_at(lam) {
            out.push(p);
        }
    }
    out
}

/// `TOL-70` (b) et chaîne CPU : le `ShadowSet` est construit par le `ShadowPlan` de la production (choix générique des occultants), la
/// fraction du shader est lue sur l'adaptateur réel, comparée au modèle CPU sur les mêmes données f32 (`cpu_sun_fraction`) et au modèle
/// exact f64 de la géométrie.
pub fn kernel_report(gpu: &GpuContext, s: &Scenario) -> KernelReport {
    let frame = s.frame(s.camera());
    let sources = ShadowSources { frame: &frame };
    let mut plan = ShadowPlan::default();
    plan.build(&sources);
    // Repère vue : l'identité (le repère monde est un repère vue légitime pour ce calcul).
    let (set, _) = plan.set_for(&sources, s.receiver, DQuat::IDENTITY, None);
    let center = s.receiver_center();
    let samples = surface_samples(s);
    let points: Vec<[f32; 4]> = samples
        .iter()
        .map(|p| {
            let v = *p - center;
            [v.x as f32, v.y as f32, v.z as f32, 0.0]
        })
        .collect();
    let gpu_values = gpu_fractions(gpu, &vec![set; points.len()], &points);
    let sun = s.sun_sphere();
    let occluders = s.occluders();
    let (mut worst_gc, mut worst_ce) = (0.0_f64, 0.0_f64);
    let (mut in_umbra, mut in_penumbra) = (0, 0);
    for ((p, g), x) in samples.iter().zip(&gpu_values).zip(&points) {
        let xr = DVec3::new(f64::from(x[0]), f64::from(x[1]), f64::from(x[2]));
        let cpu = cpu_sun_fraction(&set, xr);
        let exact = exact_fraction(*p, sun, &occluders);
        worst_gc = worst_gc.max((f64::from(*g) - cpu).abs());
        worst_ce = worst_ce.max((cpu - exact).abs());
        if exact < 0.05 {
            in_umbra += 1;
        } else if exact < 0.95 {
            in_penumbra += 1;
        }
    }
    KernelReport {
        points: points.len(),
        in_umbra,
        in_penumbra,
        kept_occluders: set.count(),
        worst_gpu_cpu: worst_gc,
        worst_cpu_exact: worst_ce,
        tol: tol_70_b(s.sun_distance_m()),
    }
}

#[derive(Debug)]
pub struct ImageReport {
    pub compared: usize,
    pub in_shadow: usize,
    pub in_penumbra: usize,
    pub min_fraction: f64,
    pub max_fraction: f64,
    pub worst: f64,
}

fn luminance(p: [f32; 4]) -> f64 {
    0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2])
}

/// De bout en bout : graphe complet, ombres coupées puis actives ; le rapport de luminance de chaque pixel du récepteur est comparé à la
/// fraction exacte `F` au point de surface vu par ce pixel (rayon en f64).
pub fn image_report(h: &mut Harness, s: &Scenario) -> ImageReport {
    let albedo = pandora_render::planet::texture::rgba8_with_mips(
        2,
        1,
        &[180, 180, 180, 255, 180, 180, 180, 255],
        true,
    )
    .expect("albédo");
    for body in &s.bodies {
        h.graph
            .register_material(&h.gpu, &body.material.0, Some(&albedo), None);
    }
    let cam = s.camera();
    let frame = s.frame(cam);
    h.graph.settings().set_shadows_enabled(false);
    let off = h.render(&frame);
    h.graph.settings().set_shadows_enabled(true);
    let on = h.render(&frame);
    let eye = pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), cam.position);
    let size = h.size;
    let max_lit = (0..size[1])
        .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
        .map(|(x, y)| luminance(off.hdr_at(x, y)))
        .fold(0.0_f64, f64::max);
    let sun = s.sun_sphere();
    let occluders = s.occluders();
    let mut r = ImageReport {
        compared: 0,
        in_shadow: 0,
        in_penumbra: 0,
        min_fraction: 1.0,
        max_fraction: 0.0,
        worst: 0.0,
    };
    // Un pixel sur 3 dans chaque direction : le modèle exact de l'ellipsoïde (intégrale par cordes) coûte ~40 µs par point.
    for y in (0..size[1]).step_by(3) {
        for x in (0..size[0]).step_by(3) {
            let lit = luminance(off.hdr_at(x, y));
            if lit < 0.02 * max_lit {
                continue;
            }
            let dir = pixel_ray(&cam, size, x, y);
            let Some(p) = s.hit_receiver(eye, dir) else {
                continue;
            };
            if s.surface_normal(p).dot(-dir) < 0.15 {
                continue; // limbe : couverture partielle du pixel
            }
            let expected = exact_fraction(p, sun, &occluders);
            let measured = luminance(on.hdr_at(x, y)) / lit;
            r.compared += 1;
            if expected < 0.05 {
                r.in_shadow += 1;
            } else if expected < 0.95 {
                r.in_penumbra += 1;
            }
            r.min_fraction = r.min_fraction.min(measured);
            r.max_fraction = r.max_fraction.max(measured);
            r.worst = r.worst.max((measured - expected).abs());
        }
    }
    r
}
