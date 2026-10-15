//! Accès Vulkan brut via `as_hal` : seul fichier de la variante autorisé à contenir `unsafe`.
//!
//! G1 : détection de la couche de validation et sonde VUID (preuve que le compteur voit les vraies erreurs de la
//! couche). GT : lecture de fonctionnalités brutes et *dispatch* compute en ash (F12), à venir.

use std::ffi::CStr;

use ash::vk;

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";

/// Fonctionnalités Vulkan lues en brut (comparées à `vulkaninfo` par CA-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VulkanFeatureReport {
    pub mesh_shader: bool,
    pub sparse_binding: bool,
}

/// Vrai si la couche `VK_LAYER_KHRONOS_validation` est listée par le chargeur Vulkan de cette instance.
///
/// wgpu-hal active la couche dès qu'elle est trouvée quand `InstanceFlags::VALIDATION` est demandé, et ignore
/// silencieusement le drapeau sinon : cette fonction rend l'absence observable.
pub fn validation_layer_loaded(instance: &wgpu::Instance) -> bool {
    // SAFETY: lecture seule de l'instance Vulkan de wgpu-hal ; le résultat n'est pas conservé.
    let Some(hal) = (unsafe { instance.as_hal::<wgpu::hal::api::Vulkan>() }) else {
        return false;
    };
    // SAFETY: `entry` est le chargeur ash vivant de l'instance ; l'appel n'a pas de pré-condition de handle.
    let layers = unsafe {
        hal.shared_instance()
            .entry()
            .enumerate_instance_layer_properties()
    };
    layers.is_ok_and(|layers| {
        layers.iter().any(|l| {
            l.layer_name_as_c_str()
                .is_ok_and(|name| name == VALIDATION_LAYER)
        })
    })
}

/// Sonde : provoque une VRAIE erreur de la couche de validation (`VUID-VkBufferCreateInfo-size-00912`) par un
/// `vkCreateBuffer` de taille nulle, hors de wgpu. Retourne `false` si le device n'est pas Vulkan.
pub fn provoke_vulkan_validation_error(device: &wgpu::Device) -> bool {
    // SAFETY: accès en lecture au device Vulkan sous-jacent, valable pendant l'emprunt.
    let Some(hal) = (unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }) else {
        return false;
    };
    let info = vk::BufferCreateInfo::default(); // size = 0 : invalide
    // SAFETY: le device est vivant ; l'appel est volontairement invalide, la couche l'intercepte et le signale.
    unsafe {
        if let Ok(buffer) = hal.raw_device().create_buffer(&info, None) {
            hal.raw_device().destroy_buffer(buffer, None);
        }
    }
    true
}

/// Lit les fonctionnalités brutes du device wgpu. À implémenter en GT.
pub fn read_features(_device: &wgpu::Device) -> VulkanFeatureReport {
    todo!("GT")
}

/// *Dispatch* compute brut écrivant un tampon relu par wgpu. À implémenter en GT.
pub fn raw_dispatch(_device: &wgpu::Device, _queue: &wgpu::Queue) -> Vec<u32> {
    todo!("GT")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}
}
