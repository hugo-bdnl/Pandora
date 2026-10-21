//! Instance, adaptateur, device, mode de présentation (lots R0, T-E4 ; porté).
#![expect(unused_variables)]

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    NoCompatibleAdapter { reason: String },
    DriverTooOld { found: String, required: String },
    Surface(String),
    Device(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for RenderError {}

impl RenderError {
    /// Clé i18n du message (lot R0).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot R0")
    }

    /// Arguments du message (lot R0).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot R0")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentModeRequest {
    Immediate,
    Mailbox,
    Fifo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererConfig {
    pub present_mode: PresentModeRequest,
    pub validation: bool,
    pub force_no_adapter: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub driver: String,
    pub backend: String,
}

/// Instance, adaptateur, device, file, surface et mode de présentation obtenu (lots R0, T-E4).
pub struct DeviceState {
    _private: (),
}

/// EF-34b : appelé AVANT toute fenêtre et tout `Renderer` ; aucun crash si aucun adaptateur Vulkan (ou forcé par
/// l'option de test).
pub fn probe_adapter(cfg: &RendererConfig) -> Result<AdapterInfo, RenderError> {
    unimplemented!("lot R0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
