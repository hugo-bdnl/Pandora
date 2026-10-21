//! Accès Vulkan brut via `as_hal` : seul fichier de `render` autorisé à contenir `unsafe` (ADR-0010 règles 5 et 6).
//! Porté du prototype. `Renderer::new` (`submit.rs`) l'appelle sous `--validation` seulement : détection de la couche
//! (`validation_layer_loaded`) puis sonde `provoke_vulkan_validation_error`, un `vkCreateBuffer` de taille 0
//! volontairement invalide (héritée du prototype, usage de débogage) dont l'erreur doit atteindre le compteur de
//! validation, preuve que CA-67 compte les vraies erreurs de la couche. Le reste (GT) ne sert qu'aux tests ;
//! preuve : `tests/hal_trap_ca29.rs`.
//!
//! G1 : détection de la couche de validation et sonde VUID (preuve que le compteur voit les vraies erreurs de la
//! couche). GT (F12) : lecture de fonctionnalités brutes (`read_features`) et *dispatch* compute enregistré en ash
//! sur le device de wgpu (`raw_dispatch`). Preuve : `tests/hal_trap_ca29.rs` (CA-29).

use std::ffi::CStr;

use ash::vk;

use crate::device::{GPU_WAIT_TIMEOUT, GpuError};

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
const MESH_EXTENSION: &CStr = c"VK_EXT_mesh_shader";
/// Nombre de mots écrits par le noyau `hal_trap/probe.comp` (4 groupes de 64 invocations).
pub const DISPATCH_LEN: u32 = 256;
/// Octet de pré-remplissage du tampon : prouve que le noyau brut a réellement écrit.
const SENTINEL: u8 = 0xFF;
/// SPIR-V de `hal_trap/probe.comp` (`glslc --target-env=vulkan1.1 -O`).
const PROBE_SPV: &[u8] = include_bytes!("../hal_trap/probe.spv");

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

/// Valeurs que le noyau doit écrire : `i * 2654435761 + 12345` modulo 2^32.
pub fn expected_dispatch_values() -> Vec<u32> {
    (0..DISPATCH_LEN)
        .map(|i| i.wrapping_mul(2_654_435_761).wrapping_add(12_345))
        .collect()
}

/// Lit `meshShader` (`VkPhysicalDeviceMeshShaderFeaturesEXT`) et `sparseBinding` (`VkPhysicalDeviceFeatures`) du
/// périphérique physique de l'adaptateur wgpu. `None` si l'adaptateur n'est pas Vulkan ou ne répond pas.
///
/// Ce sont les fonctionnalités du matériel, pas celles activées par wgpu sur le device (il n'active ni l'une ni l'autre).
pub fn read_features(adapter: &wgpu::Adapter) -> Option<VulkanFeatureReport> {
    // SAFETY: lecture seule de l'adaptateur Vulkan de wgpu-hal ; le garde n'est pas conservé.
    let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let instance = hal.shared_instance().raw_instance();
    let physical = hal.raw_physical_device();
    // SAFETY: `physical` appartient à `instance`, tous deux vivants tant que `hal` est emprunté.
    let extensions = unsafe { instance.enumerate_device_extension_properties(physical) }.ok()?;
    let mesh_supported = extensions.iter().any(|e| {
        e.extension_name_as_c_str()
            .is_ok_and(|n| n == MESH_EXTENSION)
    });
    let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
    let mut features = vk::PhysicalDeviceFeatures2::default();
    if mesh_supported {
        // Chaîner la structure d'une extension que le périphérique ne gère pas serait invalide : on la saute.
        features = features.push_next(&mut mesh);
    }
    // SAFETY: `features` (et `mesh` chaînée) vivent jusqu'à la fin de l'appel ; `physical` est valide (voir ci-dessus).
    unsafe { instance.get_physical_device_features2(physical, &mut features) };
    let sparse_binding = features.features.sparse_binding == vk::TRUE;
    Some(VulkanFeatureReport {
        mesh_shader: mesh_supported && mesh.mesh_shader == vk::TRUE,
        sparse_binding,
    })
}

/// *Dispatch* compute enregistré et soumis en Vulkan brut (ash) sur le device et la file de wgpu. Le noyau écrit
/// [`DISPATCH_LEN`] mots dans un tampon wgpu (rempli d'abord de `0xFF`), que wgpu copie ensuite vers un tampon lisible
/// et relit. Retourne les mots relus.
///
/// La file est utilisée sans le verrou interne de wgpu (la soumission brute est suivie d'une attente de fence, la file
/// est donc au repos au retour).
///
/// # Safety
/// Aucun autre fil ne doit utiliser la file Vulkan de `queue` (ni via wgpu, ni en brut) pendant l'appel.
unsafe fn raw_dispatch(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Vec<u32>, GpuError> {
    let bytes = u64::from(DISPATCH_LEN) * 4;
    let storage = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hal_trap_storage"),
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    // Le remplissage initial marque aussi le tampon comme initialisé pour wgpu (sinon il l'effacerait avant la copie).
    storage
        .slice(..)
        .get_mapped_range_mut()
        .map_err(|e| GpuError(format!("plage de création : {e}")))?
        .copy_from_slice(&vec![SENTINEL; bytes as usize]);
    storage.unmap();
    // `unmap` ne fait qu'enfiler la copie de la mémoire de création : la vider maintenant, sinon elle s'exécuterait à la
    // prochaine soumission wgpu et écraserait le résultat du noyau brut.
    queue.submit([]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(GPU_WAIT_TIMEOUT),
        })
        .map_err(|e| GpuError(format!("attente GPU : {e}")))?;

    if let Err(e) = submit_raw_compute(device, &storage) {
        // Le GPU peut encore écrire dans le tampon : le fuir plutôt que le détruire.
        std::mem::forget(storage);
        return Err(GpuError(e));
    }

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hal_trap_readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_buffer_to_buffer(&storage, 0, &readback, 0, bytes);
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(GPU_WAIT_TIMEOUT),
        })
        .map_err(|e| GpuError(format!("attente GPU : {e}")))?;
    rx.recv()
        .map_err(|e| GpuError(format!("canal : {e}")))?
        .map_err(|e| GpuError(format!("mappage : {e}")))?;
    let mapped = readback
        .slice(..)
        .get_mapped_range()
        .map_err(|e| GpuError(format!("plage : {e}")))?;
    let words = mapped
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    drop(mapped);
    readback.unmap();
    Ok(words)
}

/// [`raw_dispatch`] sur un device et une file PRIVÉS créés ici sur `adapter` : personne d'autre ne peut soumettre à
/// cette file, ce qui garantit l'exclusivité requise. Voir `raw_dispatch` pour le déroulement.
pub fn raw_dispatch_on_private_device(adapter: &wgpu::Adapter) -> Result<Vec<u32>, GpuError> {
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("hal_trap-private"),
        ..Default::default()
    }))
    .map_err(|e| GpuError(format!("création du device privé : {e}")))?;
    device.on_uncaptured_error(crate::validation::uncaptured_error_handler());
    // SAFETY: `queue` vient d'être créée et n'est ni clonée ni partagée : ce fil est le seul à y soumettre.
    let result = unsafe { raw_dispatch(&device, &queue) };
    if result.is_err() {
        // Le GPU peut encore travailler (timeout de fence) : ne pas détruire le device.
        std::mem::forget(queue);
        std::mem::forget(device);
    }
    result
}

/// Objets Vulkan bruts d'un *dispatch* ; détruits à la chute (les handles nuls sont ignorés par Vulkan).
struct RawCompute {
    device: ash::Device,
    module: vk::ShaderModule,
    set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    command_pool: vk::CommandPool,
    fence: vk::Fence,
}

impl Drop for RawCompute {
    fn drop(&mut self) {
        // SAFETY: tous les objets ont été créés sur `self.device` (vivant, cloné de wgpu-hal) et ne sont plus utilisés
        // par le GPU (fence attendue, ou `submit_raw_compute` oublie la structure si l'attente échoue). La destruction
        // des pools libère les buffers de commandes et les sets de descripteurs.
        unsafe {
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_shader_module(self.module, None);
        }
    }
}

fn vk_err(what: &'static str) -> impl Fn(vk::Result) -> String {
    move |e| format!("{what} : {e}")
}

/// Crée le pipeline, enregistre le *dispatch* et le soumet sur la file de wgpu, puis attend la fin (fence).
fn submit_raw_compute(device: &wgpu::Device, storage: &wgpu::Buffer) -> Result<(), String> {
    // SAFETY: accès en lecture au device Vulkan de wgpu-hal ; le garde vit jusqu'à la fin de la fonction.
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("device non Vulkan")?;
    // SAFETY: idem pour le tampon ; seul son handle brut est lu, le tampon wgpu reste propriétaire de la mémoire.
    let hal_buffer =
        unsafe { storage.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("tampon non Vulkan")?;
    // SAFETY: handle lu seulement, utilisé tant que `storage` (emprunté) est vivant.
    let buffer = unsafe { hal_buffer.raw_handle() };
    let code = ash::util::read_spv(&mut std::io::Cursor::new(PROBE_SPV))
        .map_err(|e| format!("SPIR-V : {e}"))?;
    let dev = hal.raw_device();
    let mut raw = RawCompute {
        device: dev.clone(),
        module: vk::ShaderModule::null(),
        set_layout: vk::DescriptorSetLayout::null(),
        pipeline_layout: vk::PipelineLayout::null(),
        pipeline: vk::Pipeline::null(),
        pool: vk::DescriptorPool::null(),
        command_pool: vk::CommandPool::null(),
        fence: vk::Fence::null(),
    };
    let range = u64::from(DISPATCH_LEN) * 4;

    // SAFETY (tout le bloc) : `dev` est le device vivant de wgpu ; chaque structure d'information est valide et vit
    // pendant son appel ; les handles passés ont été créés plus haut sur ce même device ; la file n'est utilisée que
    // par ce fil (précondition `# Safety` de `raw_dispatch`) ; la fence est attendue avant toute destruction.
    unsafe {
        let module_info = vk::ShaderModuleCreateInfo::default().code(&code);
        raw.module = dev
            .create_shader_module(&module_info, None)
            .map_err(vk_err("shader"))?;
        let binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)];
        let set_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding);
        raw.set_layout = dev
            .create_descriptor_set_layout(&set_info, None)
            .map_err(vk_err("set layout"))?;
        let layouts = [raw.set_layout];
        let layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        raw.pipeline_layout = dev
            .create_pipeline_layout(&layout_info, None)
            .map_err(vk_err("pipeline layout"))?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(raw.module)
            .name(c"main");
        let pipeline_info = [vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(raw.pipeline_layout)];
        raw.pipeline = dev
            .create_compute_pipelines(vk::PipelineCache::null(), &pipeline_info, None)
            .map_err(|(_, e)| format!("pipeline : {e}"))?[0];
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        raw.pool = dev
            .create_descriptor_pool(&pool_info, None)
            .map_err(vk_err("pool"))?;
        let alloc = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(raw.pool)
            .set_layouts(&layouts);
        let set = dev
            .allocate_descriptor_sets(&alloc)
            .map_err(vk_err("set"))?[0];
        let buffer_info = [vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .range(range)];
        let write = vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&buffer_info);
        dev.update_descriptor_sets(&[write], &[]);

        let cp_info =
            vk::CommandPoolCreateInfo::default().queue_family_index(hal.queue_family_index());
        raw.command_pool = dev
            .create_command_pool(&cp_info, None)
            .map_err(vk_err("command pool"))?;
        let cb_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(raw.command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let cb = dev
            .allocate_command_buffers(&cb_info)
            .map_err(vk_err("command buffer"))?[0];
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        dev.begin_command_buffer(cb, &begin)
            .map_err(vk_err("begin"))?;
        dev.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, raw.pipeline);
        dev.cmd_bind_descriptor_sets(
            cb,
            vk::PipelineBindPoint::COMPUTE,
            raw.pipeline_layout,
            0,
            &[set],
            &[],
        );
        dev.cmd_dispatch(cb, DISPATCH_LEN / 64, 1, 1);
        let barrier = [vk::BufferMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(buffer)
            .size(vk::WHOLE_SIZE)];
        dev.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &barrier,
            &[],
        );
        dev.end_command_buffer(cb).map_err(vk_err("end"))?;
        raw.fence = dev
            .create_fence(&vk::FenceCreateInfo::default(), None)
            .map_err(vk_err("fence"))?;
        let cbs = [cb];
        let submit = [vk::SubmitInfo::default().command_buffers(&cbs)];
        dev.queue_submit(hal.raw_queue(), &submit, raw.fence)
            .map_err(vk_err("submit"))?;
        let timeout_ns = u64::try_from(GPU_WAIT_TIMEOUT.as_nanos()).unwrap_or(u64::MAX);
        if let Err(e) = dev.wait_for_fences(&[raw.fence], true, timeout_ns) {
            // Le GPU peut encore utiliser les objets : les fuir plutôt que les détruire.
            std::mem::forget(raw);
            return Err(format!("attente de la fence : {e}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn expected_values_follow_the_kernel_formula() {
        let v = super::expected_dispatch_values();
        assert_eq!(v.len(), super::DISPATCH_LEN as usize);
        assert_eq!((v[0], v[1], v[2]), (12_345, 2_654_448_106, 1_013_916_571));
    }

    #[test]
    fn embedded_spirv_has_the_magic_number() {
        assert_eq!(&super::PROBE_SPV[..4], &0x0723_0203u32.to_le_bytes());
    }
}
