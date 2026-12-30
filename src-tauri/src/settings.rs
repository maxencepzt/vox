//! Réglages de l'utilisateur, enregistrés en un seul bloc.

use serde::{Deserialize, Serialize};

pub const KEY: &str = "settings";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    /// Modèle utilisé pour dicter.
    pub model: Option<String>,
    /// Bloque toute connexion, y compris le téléchargement de modèles.
    pub offline: bool,
}
