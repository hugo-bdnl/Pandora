//! Zones Tracy « notre code » / « wgpu » / « pilote » (ADR-0017, CA-11). Posées vides par R0 autour de
//! l'enregistrement, de la soumission et de la présentation (`submit.rs`) ; T-E1 les remplit depuis ses fichiers.
//!
//! Sans la fonctionnalité `profiling`, une zone ne coûte rien (type vide). La fonctionnalité n'est jamais activée
//! par un `Cargo.toml` (seulement `--features profiling` en ligne de commande).

/// Les trois zones d'attribution du coût CPU d'une frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Code de Pandora (préparation, enregistrement).
    Ours,
    /// Code de wgpu (validation, suivi d'états, traduction).
    Wgpu,
    /// Pilote Vulkan (soumission, présentation).
    Driver,
}

impl Zone {
    pub const ALL: [Self; 3] = [Self::Ours, Self::Wgpu, Self::Driver];

    /// Nom affiché dans Tracy.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ours => "notre code",
            Self::Wgpu => "wgpu",
            Self::Driver => "pilote",
        }
    }
}

/// Zone ouverte ; se ferme à la destruction.
pub struct ZoneGuard {
    #[cfg(feature = "profiling")]
    _span: Option<tracy_client::Span>,
}

/// Ouvre la zone `zone` (sans effet hors fonctionnalité `profiling`, ou si le client Tracy n'est pas démarré).
#[cfg(feature = "profiling")]
pub fn zone(zone: Zone) -> ZoneGuard {
    ZoneGuard {
        _span: tracy_client::Client::running()
            .map(|client| client.span_alloc(Some(zone.name()), "render", file!(), line!(), 0)),
    }
}

/// Ouvre la zone `zone` (sans effet hors fonctionnalité `profiling`, ou si le client Tracy n'est pas démarré).
#[cfg(not(feature = "profiling"))]
pub fn zone(_zone: Zone) -> ZoneGuard {
    ZoneGuard {}
}

/// Démarre le client Tracy (une fois, au début du processus) ; sans effet hors fonctionnalité `profiling`.
pub fn start() {
    #[cfg(feature = "profiling")]
    {
        let _ = tracy_client::Client::start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_zones_have_the_names_of_the_spec() {
        let names: Vec<&str> = Zone::ALL.iter().map(|z| z.name()).collect();
        assert_eq!(names, ["notre code", "wgpu", "pilote"]);
    }

    #[test]
    fn opening_a_zone_without_a_client_is_harmless() {
        for z in Zone::ALL {
            let _guard = zone(z);
        }
    }
}
