//! Rapport d'impact (EF-19), lot P5.

use pandora_model::{MessageKey, Quantity};

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub title: MessageKey,
    pub items: Vec<(MessageKey, Quantity)>,
    pub warnings: Vec<MessageKey>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
