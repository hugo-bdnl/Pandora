//! Trappe Vulkan (F12, lot GT) : lecture de fonctionnalités brutes et *dispatch* compute en ash via `as_hal`.
//! Seul fichier de la variante autorisé à contenir `unsafe`.

/// Fonctionnalités Vulkan lues en brut (comparées à `vulkaninfo` par CA-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VulkanFeatureReport {
    pub mesh_shader: bool,
    pub sparse_binding: bool,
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
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
