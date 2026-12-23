//! Lot 2d d'E1.2 : textures des 12 lunes et de Pluton (CA-136 volet texels côté KTX2, CA-137), captures de contrôle, coût.
//!
//! - `e12_2d_textures_conform` : chaque texture PRÉSENTE de `body_textures::MOON_TEXTURES` passe `check_file` : lisible, format
//!   attendu, largeur minimale de la table (règle de CA-61, exceptions listées), chaîne de mips complète, et pour une carte
//!   partielle au moins un alpha à 0 au niveau 0 (le masque existe : une ancienne texture d'E1.1 échoue). La teinte neutre des
//!   texels n'est PAS lue ici : CA-136 côté KTX2 est dans `tools/textures/test_coverage.py`. Texture absente : message, et échec
//!   si `PANDORA_REQUIRE_TEXTURES` est défini (CA-137, une texture absente d'un clone est signalée).
//! - `e12_2d_captures` (`#[ignore]`) : deux captures par lune (vue depuis le nord, vue depuis le sud), caméra à 3,2 rayons (champ de 42 degrés), dans
//!   `PANDORA_2D_SHOTS`.
//! - `e12_2d_cost` (`#[ignore]`) : mémoire GPU ajoutée par les textures (rapport de l'allocateur) et temps GPU d'une frame de
//!   chaque lune plein écran, textures chargées ou non. `PANDORA_2D_PERF=<dossier>` écrit le CSV.

#![allow(clippy::disallowed_methods)]

mod support;

use std::path::{Path, PathBuf};

use glam::DVec3;
use pandora_render::frame::{BodyDraw, RenderFrame};
use pandora_render::planet::body_textures::{MOON_TEXTURES, check_file, missing};
use support::pairs::{
    ARIEL, CALLISTO, CHARON, EUROPA, GANYMEDE, IO, MIRANDA, MOON, PLUTO, Spec, TRITON, au,
};
use support::{Harness, Rendered, camera, pos};

const TITAN: Spec = Spec {
    material: "titan",
    radius_m: 2_574_760.0,
    pck: None,
};
const UMBRIEL: Spec = Spec {
    material: "umbriel",
    radius_m: 584_700.0,
    pck: None,
};
const TITANIA: Spec = Spec {
    material: "titania",
    radius_m: 788_900.0,
    pck: None,
};
const OBERON: Spec = Spec {
    material: "oberon",
    radius_m: 761_400.0,
    pck: None,
};

const MOONS: [Spec; 13] = [
    IO, EUROPA, GANYMEDE, CALLISTO, TITAN, TRITON, CHARON, MIRANDA, ARIEL, UMBRIEL, TITANIA,
    OBERON, PLUTO,
];

fn assets() -> PathBuf {
    std::env::var_os("PANDORA_2B_ASSETS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        PathBuf::from,
    )
}

fn write_png(dir: &Path, name: &str, size: [u32; 2], rgba: &[u8]) {
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("pixels");
}

/// Le corps à l'origine (pôle +Y), le Soleil sur +X ; caméra à `3,2` rayons, latitude `lat_deg`, à 40 degrés du Soleil en longitude.
fn view(spec: Spec, lat_deg: f64) -> (Vec<BodyDraw>, DVec3, pandora_render::CameraView) {
    let sun = DVec3::X * au(5.2);
    let (lat, az) = (lat_deg.to_radians(), 40f64.to_radians());
    let from =
        DVec3::new(lat.cos() * az.cos(), lat.sin(), lat.cos() * az.sin()) * 3.2 * spec.radius_m;
    let cam = camera(from, DVec3::ZERO, 42f64.to_radians());
    (vec![spec.draw(1, DVec3::ZERO)], sun, cam)
}

fn shoot(
    h: &mut Harness,
    bodies: &[BodyDraw],
    sun: DVec3,
    cam: pandora_render::CameraView,
) -> Rendered {
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(pos(sun))],
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let _ = h.render(&frame);
    h.render(&frame)
}

#[test]
fn e12_2d_textures_conform() {
    let dir = assets().join("textures");
    let absent = missing(&dir, &MOON_TEXTURES);
    // Toute texture PRÉSENTE est contrôlée, même quand d'autres manquent.
    let mut failures = Vec::new();
    for entry in MOON_TEXTURES.iter().filter(|t| !absent.contains(&t.key)) {
        match check_file(&dir, entry) {
            Ok((w, h)) => eprintln!(
                "{:9} {w} x {h}{}{}",
                entry.key,
                if entry.partial { " partielle" } else { "" },
                entry.exception.map_or("", |_| " (exception CA-61)")
            ),
            Err(e) => failures.push(e),
        }
    }
    assert!(
        failures.is_empty(),
        "textures non conformes :
{}",
        failures.join(
            "
"
        )
    );
    if !absent.is_empty() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "textures absentes de {} et PANDORA_REQUIRE_TEXTURES défini : {}",
            dir.display(),
            absent.join(", ")
        );
        eprintln!(
            "e12_2d_textures_conform : textures absentes, non contrôlées ({})",
            absent.join(", ")
        );
    }
}

#[test]
#[ignore = "captures du lot 2d ; PANDORA_2D_SHOTS = dossier de sortie"]
fn e12_2d_captures() {
    let dir = PathBuf::from(
        std::env::var_os("PANDORA_2D_SHOTS").expect("PANDORA_2D_SHOTS : dossier de sortie requis"),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let size = [1280, 720];
    let mut h = Harness::new(size, Some(&assets()));
    for spec in MOONS {
        for (name, lat) in [("nord", 40.0), ("sud", -40.0)] {
            let (bodies, sun, cam) = view(spec, lat);
            let image = shoot(&mut h, &bodies, sun, cam);
            write_png(
                &dir,
                &format!("{}_{name}", spec.material),
                size,
                &image.rgba,
            );
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[(v.len() - 1) / 2]
}

fn allocated(h: &Harness) -> Option<u64> {
    h.gpu
        .device
        .generate_allocator_report()
        .map(|r| r.total_allocated_bytes)
}

#[test]
#[ignore = "mesure du lot 2d ; PANDORA_2D_PERF = dossier de sortie"]
fn e12_2d_cost() {
    use std::fmt::Write as _;
    let size = [1920, 1080];
    let bare = Harness::new(size, None);
    let before = allocated(&bare);
    drop(bare);
    let mut h = Harness::new(size, Some(&assets()));
    let after = allocated(&h);
    let info = h.gpu.adapter.get_info();
    let mut out = format!(
        "adaptateur : {} ({:?}), profil {}\n",
        info.name,
        info.backend,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    if let (Some(a), Some(b)) = (before, after) {
        let _ = writeln!(
            out,
            "mémoire GPU allouée : sans textures {:.1} Mo, avec le dossier assets/textures {:.1} Mo, écart {:.1} Mo",
            a as f64 / 1.0e6,
            b as f64 / 1.0e6,
            b.saturating_sub(a) as f64 / 1.0e6
        );
    }
    let mut csv = String::from("corps,frames,gpu_total_median_ms,gpu_total_p99_ms\n");
    // MOON : témoin (texture d'E1.1 de même taille), pour attribuer les pics à la scène et non aux textures du lot.
    for spec in MOONS.into_iter().chain([MOON]) {
        let (bodies, sun, cam) = view(spec, 40.0);
        let frame = RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(pos(sun))],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let mut samples = Vec::new();
        let started = std::time::Instant::now();
        let mut n = 0u64;
        while started.elapsed().as_secs_f64() < 3.0 {
            samples.extend(
                h.submit_only(&frame, started.elapsed().as_secs_f64())
                    .gpu_samples,
            );
            n += 1;
        }
        samples.extend(h.graph.drain_gpu_samples(&h.gpu));
        let mut t: Vec<f64> = samples.iter().skip(30).map(|s| s.total_ms).collect();
        assert!(
            t.len() > 50,
            "trop peu d'échantillons : {} sur {n} frames",
            t.len()
        );
        let med = median(&mut t);
        let p99 = t[((t.len() - 1) as f64 * 0.99).round() as usize];
        let _ = writeln!(csv, "{},{},{med:.4},{p99:.4}", spec.material, t.len());
    }
    out.push_str(&csv);
    eprintln!("{out}");
    if let Some(dir) = std::env::var_os("PANDORA_2D_PERF").map(PathBuf::from) {
        std::fs::create_dir_all(&dir).expect("dossier");
        std::fs::write(dir.join("e12_2d_cost.txt"), out).expect("écriture");
    }
}
