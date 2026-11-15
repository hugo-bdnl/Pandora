//! CA-29 (F12) : fonctionnalités Vulkan brutes lues via `as_hal` égales à `vulkaninfo`, et tampon écrit par un
//! *dispatch* compute ash relu par wgpu. Couches de validation actives, 0 message attendu.
//!
//! Relance, depuis la racine du dépôt :
//! `cargo nextest run --locked -p pandora-render --test hal_trap_ca29`
//! Prérequis : Vulkan SDK (couche de validation, `vulkaninfo`). `vulkaninfo` est cherché dans `%VULKAN_SDK%\Bin`
//! (`vulkaninfoSDK.exe` puis `vulkaninfo`), sinon dans le `PATH`.

use std::path::PathBuf;
use std::process::Command;

use pandora_render::device::{GpuContext, create_instance};
use pandora_render::hal_trap::{self, VulkanFeatureReport};
use pandora_render::validation;

fn context() -> GpuContext {
    validation::install();
    let instance = create_instance(true);
    assert!(
        hal_trap::validation_layer_loaded(&instance),
        "couche VK_LAYER_KHRONOS_validation absente : installer le SDK Vulkan"
    );
    GpuContext::new(instance, None).expect("adaptateur Vulkan requis")
}

fn assert_no_validation_message() {
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

/// Sortie `--text` de vulkaninfo.
fn vulkaninfo_text() -> String {
    let mut candidates = Vec::new();
    if let Some(sdk) = std::env::var_os("VULKAN_SDK") {
        let bin = PathBuf::from(sdk).join("Bin");
        candidates.push(bin.join("vulkaninfoSDK.exe"));
        candidates.push(bin.join("vulkaninfo.exe"));
        candidates.push(bin.join("vulkaninfo"));
    }
    candidates.push(PathBuf::from("vulkaninfo"));
    for exe in &candidates {
        if let Ok(out) = Command::new(exe).arg("--text").output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        }
    }
    panic!("vulkaninfo introuvable ou en échec : {candidates:?}");
}

/// Valeur hexadécimale (`0x...`) du champ `field` de la section.
fn hex_field(section: &str, field: &str) -> Option<u32> {
    section.lines().find_map(|l| {
        let (n, v) = l.split_once('=')?;
        (n.trim() == field)
            .then(|| u32::from_str_radix(v.trim().strip_prefix("0x")?, 16).ok())
            .flatten()
    })
}

/// Section « GPU<n>: » de vulkaninfo dont `deviceName`, `vendorID` et `deviceID` valent ceux de l'adaptateur.
fn gpu_section<'a>(text: &'a str, name: &str, vendor: u32, device: u32) -> &'a str {
    let mut starts: Vec<usize> = text
        .match_indices("\nGPU")
        .filter(|(i, _)| {
            let rest = &text[i + 4..];
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && rest[digits..].starts_with(":\n")
        })
        .map(|(i, _)| i + 1)
        .collect();
    starts.push(text.len());
    starts
        .windows(2)
        .map(|w| &text[w[0]..w[1]])
        .find(|s| {
            hex_field(s, "vendorID") == Some(vendor)
                && hex_field(s, "deviceID") == Some(device)
                && s.lines().any(|l| {
                    l.trim()
                        .strip_prefix("deviceName")
                        .is_some_and(|r| r.trim_start_matches([' ', '=']).trim() == name.trim())
                })
        })
        .unwrap_or_else(|| {
            panic!(
                "GPU « {name} » absent de vulkaninfo ({} sections, {} octets, début {:?})",
                starts.len(),
                text.len(),
                &text[..200.min(text.len())]
            )
        })
}

/// Valeur booléenne du champ `field` dans la structure `header` (ligne `header:`), `None` si l'un des deux manque.
fn bool_field(section: &str, header: &str, field: &str) -> Option<bool> {
    let body = section.split_once(&format!("\n{header}:\n"))?.1;
    for line in body.lines().skip(1) {
        // La structure se termine à la première ligne non indentée.
        if !line.starts_with('\t') {
            break;
        }
        if let Some((name, value)) = line.split_once('=')
            && name.trim() == field
        {
            return Some(value.trim() == "true");
        }
    }
    None
}

#[test]
fn vulkaninfo_parser_reads_sections_and_fields() {
    let text = "x\nGPU0:\nVkPhysicalDeviceProperties:\n---\n\tvendorID = 0x1002\n\tdeviceID = 0x73df\n\tdeviceName = A B \n\nVkPhysicalDeviceFeatures:\n---\n\tsparseBinding = true\n\tfoo = false\n\nVkPhysicalDeviceMeshShaderFeaturesEXT:\n---\n\tmeshShader = false\nGPU1:\n\tdeviceName = C\n";
    let s = gpu_section(text, "A B", 0x1002, 0x73df);
    assert_eq!(
        bool_field(s, "VkPhysicalDeviceFeatures", "sparseBinding"),
        Some(true)
    );
    assert_eq!(
        bool_field(s, "VkPhysicalDeviceFeatures", "foo"),
        Some(false)
    );
    assert_eq!(
        bool_field(s, "VkPhysicalDeviceMeshShaderFeaturesEXT", "meshShader"),
        Some(false)
    );
    assert_eq!(
        bool_field(s, "VkPhysicalDeviceFeatures", "meshShader"),
        None
    );
}

#[test]
fn raw_features_equal_vulkaninfo() {
    let gpu = context();
    let read = hal_trap::read_features(&gpu.adapter).expect("adaptateur Vulkan");
    let text = vulkaninfo_text();
    let section = gpu_section(&text, &gpu.info.name, gpu.info.vendor, gpu.info.device);
    let expected = VulkanFeatureReport {
        mesh_shader: bool_field(
            section,
            "VkPhysicalDeviceMeshShaderFeaturesEXT",
            "meshShader",
        )
        .unwrap_or(false),
        sparse_binding: bool_field(section, "VkPhysicalDeviceFeatures", "sparseBinding")
            .expect("sparseBinding absent de vulkaninfo"),
    };
    eprintln!(
        "GPU {} : lu {read:?} ; vulkaninfo {expected:?}",
        gpu.info.name
    );
    assert_eq!(read, expected);
    assert_no_validation_message();
}

#[test]
fn raw_vulkan_dispatch_is_read_back_by_wgpu() {
    let gpu = context();
    let words = hal_trap::raw_dispatch_on_private_device(&gpu.adapter).expect("dispatch brut");
    let expected = hal_trap::expected_dispatch_values();
    eprintln!(
        "tampon : {} mots, [0..4] = {:?}, [252..256] = {:?}",
        words.len(),
        &words[..4],
        &words[words.len() - 4..]
    );
    assert_eq!(words, expected);
    assert_no_validation_message();
}
