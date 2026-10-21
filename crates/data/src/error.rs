//! Erreur des données (lot P2). Fichier interne ajouté par L0.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum DataError {
    RootNotFound,
    Io { path: String, message: String },
    Schema { path: String, message: String },
    OutOfRange { t_tdb_s: f64 },
    MissingSource { path: String },
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DataError {}

impl DataError {
    /// Clé i18n du message (lot P2).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P2")
    }

    /// Arguments du message (lot P2).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P2")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
