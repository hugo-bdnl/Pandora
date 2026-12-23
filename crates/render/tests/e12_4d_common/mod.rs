//! Lot 4d d'E1.2 (CA-123, D106) : scènes et cadrages des cinq captures de référence, partagés par `e12_4d_captures` (images,
//! `framing.txt`), `e12_4d_image_diff` (test de différence d'image), `e12_4d_framing` (géométrie sans GPU) et `e12_4d_ca60_head`
//! (images E1.1 de CA-60 rendues avec les corps du produit).
//!
//! Les SCÈNES (positions, orientations, rayons, formes, temps de lumière) sont l'état publié par le monde du produit, avancé par sa
//! physique jusqu'à l'instant de la capture : `measurements/4d/scenes/*.scene`, écrites par `measurements/4d/gen` (voir son en-tête).
//! Ce module ne contient ni orbite ni position codée en dur : les CADRAGES sont calculés depuis la scène (direction du Soleil,
//! point d'impact de l'ombre...) avec les constantes de ce fichier, qui sont les grandeurs consignées dans `framing.txt`.

#![allow(dead_code, clippy::disallowed_methods)]

pub mod ca60;
pub mod framings;
pub mod measures;

use std::collections::HashMap;
use std::path::PathBuf;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame, StarDraw};
use pandora_render::shadows::LightTimeSource;
use pandora_render::shape::BodyShape;

use crate::support::scene::{SIZE, catalogue_stars};
use crate::support::{Harness, Rendered, pos};

/// Clés d'objet (`data/bodies`, `ObjectId`) des corps cités par les cadrages.
pub const SUN: u64 = 0;
pub const EARTH: u64 = 3;
pub const MOON: u64 = 4;
pub const JUPITER: u64 = 6;
pub const SATURN: u64 = 7;
pub const PLUTO: u64 = 10;
pub const IO: u64 = 14;
pub const CHARON: u64 = 25;

pub fn assets() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

pub fn scenes_dir() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../measurements/4d/scenes")
}

/// Un corps de la scène, tel que le pont du produit le donne au rendu.
#[derive(Debug, Clone)]
pub struct SceneBody {
    pub key: u64,
    pub material: String,
    pub horizons: String,
    pub radius_m: f64,
    pub orientation: DQuat,
    pub position: DVec3,
    pub shape: Option<BodyShape>,
}

/// Scène lue : instant, Soleil, corps, temps de lumière.
#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    pub start_tdb_s: f64,
    pub t_tdb_s: f64,
    pub utc: String,
    pub sun: DVec3,
    pub bodies: Vec<SceneBody>,
    /// (récepteur) -> position retardée du Soleil.
    lt_sun: HashMap<u64, DVec3>,
    /// (récepteur, occultant) -> position retardée.
    lt_body: HashMap<(u64, u64), DVec3>,
}

fn nums<const N: usize>(parts: &[&str]) -> [f64; N] {
    let mut out = [0.0; N];
    for (slot, text) in out.iter_mut().zip(parts) {
        *slot = text
            .parse()
            .unwrap_or_else(|e| panic!("nombre `{text}` : {e}"));
    }
    out
}

impl Scene {
    pub fn load(name: &str) -> Self {
        let path = scenes_dir().join(format!("{name}.scene"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} illisible : {e}", path.display()));
        let mut scene = Self {
            name: name.to_owned(),
            start_tdb_s: 0.0,
            t_tdb_s: 0.0,
            utc: String::new(),
            sun: DVec3::ZERO,
            bodies: Vec::new(),
            lt_sun: HashMap::new(),
            lt_body: HashMap::new(),
        };
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts[0] {
                "scene" => assert_eq!(parts[1], name, "scène inattendue"),
                "start_tdb_s" => scene.start_tdb_s = nums::<1>(&parts[1..])[0],
                "t_tdb_s" => scene.t_tdb_s = nums::<1>(&parts[1..])[0],
                "utc" => scene.utc = parts[1].to_owned(),
                "sun" => scene.sun = DVec3::from(nums::<3>(&parts[1..])),
                "body" => {
                    let key: u64 = parts[1].parse().expect("clé");
                    let n = nums::<8>(&parts[4..]);
                    let shape = (parts[12] != "-").then(|| BodyShape {
                        equatorial_m: parts[12].parse().expect("a"),
                        polar_ratio: parts[13].parse().expect("c/a"),
                    });
                    scene.bodies.push(SceneBody {
                        key,
                        material: parts[2].to_owned(),
                        horizons: parts[3].to_owned(),
                        radius_m: n[0],
                        orientation: DQuat::from_xyzw(n[1], n[2], n[3], n[4]),
                        position: DVec3::new(n[5], n[6], n[7]),
                        shape,
                    });
                }
                "lt_sun" => {
                    let n = nums::<4>(&parts[2..]);
                    scene
                        .lt_sun
                        .insert(parts[1].parse().expect("clé"), DVec3::new(n[0], n[1], n[2]));
                }
                "lt_body" => {
                    let n = nums::<3>(&parts[3..]);
                    scene.lt_body.insert(
                        (
                            parts[1].parse().expect("clé"),
                            parts[2].parse().expect("clé"),
                        ),
                        DVec3::new(n[0], n[1], n[2]),
                    );
                }
                other => panic!("ligne inconnue `{other}`"),
            }
        }
        assert!(
            !scene.bodies.is_empty() && scene.t_tdb_s != 0.0,
            "scène vide : {name}"
        );
        scene
    }

    pub fn body(&self, key: u64) -> &SceneBody {
        self.bodies
            .iter()
            .find(|b| b.key == key)
            .unwrap_or_else(|| panic!("corps {key} absent"))
    }

    pub fn position(&self, key: u64) -> DVec3 {
        self.body(key).position
    }

    pub fn draws(&self) -> Vec<BodyDraw> {
        self.bodies
            .iter()
            .map(|b| BodyDraw {
                key: b.key,
                position: pos(b.position),
                radius_m: b.radius_m,
                orientation: b.orientation,
                material: MaterialKey(b.material.clone()),
                shape: b.shape,
                emission: (b.material == "sun").then(pandora_render::Emission::sun),
                tint: None,
            })
            .collect()
    }

    /// Soleil et occultant `occ` retardés pour le récepteur `recv` (Soleil si `occ` est le Soleil).
    pub fn retarded_sun(&self, recv: u64) -> DVec3 {
        self.lt_sun.get(&recv).copied().unwrap_or(self.sun)
    }

    pub fn retarded(&self, recv: u64, occ: u64) -> DVec3 {
        self.lt_body
            .get(&(recv, occ))
            .copied()
            .unwrap_or_else(|| self.position(occ))
    }

    pub fn light(&self) -> SceneLight<'_> {
        SceneLight {
            scene: self,
            receivers: self
                .bodies
                .iter()
                .map(|b| (pos(b.position), b.key))
                .collect(),
        }
    }
}

/// Temps de lumière des ombres : table de la scène, lue par la position du récepteur (le rendu passe le centre du corps dessiné).
#[derive(Debug)]
pub struct SceneLight<'a> {
    scene: &'a Scene,
    receivers: Vec<(UniversePos, u64)>,
}

impl SceneLight<'_> {
    fn receiver(&self, p: UniversePos) -> Option<u64> {
        self.receivers
            .iter()
            .find(|(q, _)| *q == p)
            .map(|(_, k)| *k)
    }
}

impl LightTimeSource for SceneLight<'_> {
    fn light(&self, receiver: UniversePos, _t: f64, _key: u64) -> Option<UniversePos> {
        let key = self.receiver(receiver)?;
        self.scene.lt_sun.get(&key).map(|p| pos(*p))
    }

    fn body(&self, receiver: UniversePos, _t: f64, key: u64) -> Option<UniversePos> {
        let recv = self.receiver(receiver)?;
        self.scene.lt_body.get(&(recv, key)).map(|p| pos(*p))
    }
}

/// Un cadrage : position de la caméra, point visé, haut, champ vertical (degrés), description, grandeurs calculées.
#[derive(Debug, Clone)]
pub struct Framing {
    pub id: &'static str,
    pub scene: &'static str,
    pub eye: DVec3,
    pub target: DVec3,
    pub up: DVec3,
    pub fov_deg: f64,
    pub note: String,
    pub computed: Vec<String>,
}

impl Framing {
    pub fn camera(&self) -> CameraView {
        CameraView::looking_along(
            pos(self.eye),
            self.target - self.eye,
            self.up,
            self.fov_deg.to_radians(),
        )
    }
}

/// Rend `framing` avec le graphe complet : corps de la scène, Soleil, temps de lumière, étoiles du catalogue, sans interface ni
/// marqueur (les marqueurs EF-11 sont des glyphes d'interface).
pub fn render(h: &mut Harness, scene: &Scene, framing: &Framing, _stars: &[StarDraw]) -> Rendered {
    let bodies = scene.draws();
    let light = scene.light();
    h.render(&RenderFrame {
        camera: framing.camera(),
        lights: &[pandora_render::LightSource::sun(pos(scene.sun))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: scene.t_tdb_s,
        light_time: Some(&light),
    })
}

/// Harnais avec catalogue d'étoiles : le produit dessine toujours le ciel réel (origine des étoiles = origine des tests, comme CA-60).
pub fn harness_with_stars() -> (Harness, Vec<StarDraw>) {
    let mut h = Harness::new(SIZE, Some(&assets()));
    let stars = catalogue_stars();
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &stars);
    (h, stars)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Géométrie

pub fn unit(v: DVec3) -> DVec3 {
    v.normalize()
}

/// Composante de `v` perpendiculaire à `axis` (unitaire), normalisée.
pub fn perp(axis: DVec3, v: DVec3) -> DVec3 {
    (v - axis * axis.dot(v)).normalize()
}

/// Rotation de `v` d'un angle `angle_deg` autour de l'axe unitaire `axis`.
pub fn rotate(v: DVec3, axis: DVec3, angle_deg: f64) -> DVec3 {
    DQuat::from_axis_angle(axis, angle_deg.to_radians()) * v
}

pub fn angle_deg(a: DVec3, b: DVec3) -> f64 {
    a.normalize()
        .dot(b.normalize())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Premier point où le rayon `origin + t dir` (dir unitaire) coupe l'ellipsoïde de révolution du corps `b` (axe polaire = +Y du corps,
/// puis `orientation`), ou la sphère de rayon `radius_m` s'il n'a pas de forme.
pub fn ray_body(b: &SceneBody, origin: DVec3, dir: DVec3) -> Option<DVec3> {
    let (a, c) = b.shape.map_or((b.radius_m, b.radius_m), |s| {
        (s.equatorial_m, s.equatorial_m * s.polar_ratio)
    });
    let inv = b.orientation.conjugate();
    let o = inv * (origin - b.position);
    let d = inv * dir;
    // Ellipsoïde x²/a² + y²/c² + z²/a² = 1 (pôle = Y).
    let s = DVec3::new(1.0 / a, 1.0 / c, 1.0 / a);
    let (os, ds) = (o * s, d * s);
    let (qa, qb, qc) = (
        ds.length_squared(),
        2.0 * os.dot(ds),
        os.length_squared() - 1.0,
    );
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let t = (-qb - disc.sqrt()) / (2.0 * qa);
    (t > 0.0).then(|| origin + dir * t)
}

/// Latitude planétographique-géocentrique et longitude (degrés, est positive) d'un point `p` de la surface du corps `b`, dans le
/// repère du corps de `BodyDraw::orientation` (pôle +Y ; longitude 0 = +X, croissante vers -Z comme la texture : `support/scene.rs`).
pub fn lat_lon_deg(b: &SceneBody, p: DVec3) -> [f64; 2] {
    let n = (b.orientation.conjugate() * (p - b.position)).normalize();
    [n.y.asin().to_degrees(), (-n.z).atan2(n.x).to_degrees()]
}
