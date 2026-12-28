//! Rapport d'un événement (EF-19, EF-66), lot P5.

use std::sync::Arc;

use pandora_model::{MessageKey, Quantity};

use crate::system::SystemReport;

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub title: MessageKey,
    pub items: Vec<(MessageKey, Quantity)>,
    pub warnings: Vec<MessageKey>,
    /// Tableau avant / après (EF-66) : écrit par le monde, jamais par un type d'événement.
    pub system: Option<Arc<SystemReport>>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
