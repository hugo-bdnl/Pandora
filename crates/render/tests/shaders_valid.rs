//! Tous les shaders WGSL de `shaders/` sont analysés et validés par naga (spec § 3.2).

use std::fs;
use std::path::{Path, PathBuf};

/// Capacités vides : le device est demandé sans fonctionnalité optionnelle (wgpu::Features::empty()).
fn validate(source: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map(|_| ())
    .map_err(|e| format!("{e:?}"))
}

/// Les fichiers `*.part.wgsl` sont des fragments assemblés par le code (préambule généré + fonctions communes) :
/// ils sont validés après assemblage par les tests unitaires de `atmosphere::shaders`.
fn is_part(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".part.wgsl"))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("dossier de shaders lisible") {
        let path = entry.expect("entrée lisible").path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "wgsl") && !is_part(&path) {
            out.push(path);
        }
    }
}

#[test]
fn validator_accepts_a_valid_shader_and_rejects_an_invalid_one() {
    let ok = "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i), 0.0, 0.0, 1.0); }";
    assert!(validate(ok).is_ok());
    assert!(validate("fn broken( {").is_err());
}

#[test]
fn every_wgsl_file_is_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let mut files = Vec::new();
    collect(&dir, &mut files);
    files.sort();
    for file in files {
        let mut source = fs::read_to_string(&file).expect("shader lisible");
        // `sphere.wgsl` (lot 2a) et `rings.wgsl` (lot 2b) sont assemblés avec la fonction d'ombre, comme `planet::shader_source`
        // et `rings::shader_source`.
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name == "sphere.wgsl" {
            source = format!(
                "{}
{}
{source}",
                pandora_render::shadows::SHADER_PART,
                pandora_render::shadows::RING_SHADER_PART
            );
        } else if name == "rings.wgsl" {
            source = format!(
                "{}
{source}",
                pandora_render::shadows::SHADER_PART
            );
        }
        if let Err(message) = validate(&source) {
            panic!("shader invalide {}: {message}", file.display());
        }
    }
}
