//! Guardado en disco: ajustes, marcadores, historial y sesión.
//! Son archivos JSON en %APPDATA%/Utortment (la carpeta `profile` es del motor web).

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Utortment")
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Ajustes que el usuario puede cambiar a su gusto.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// "dark" o "light"
    pub theme: String,
    /// Color de acento, formato #rrggbb
    pub accent: String,
    /// Buscador: duckduckgo, google, bing o brave
    pub search: String,
    /// Página de inicio (vacío = página de nueva pestaña)
    pub homepage: String,
    /// Minutos sin usar para dormir una pestaña y liberar memoria (0 = nunca)
    pub sleep_minutes: u32,
    /// Reabrir las pestañas de la última vez
    pub restore_session: bool,
    /// Mostrar la barra de marcadores
    pub bookmarks_bar: bool,
    /// Mostrar el indicador compacto de descargas en la barra del navegador
    pub show_download_indicator: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            accent: "#7c6cff".to_string(),
            search: "duckduckgo".to_string(),
            homepage: String::new(),
            sleep_minutes: 30,
            restore_session: true,
            bookmarks_bar: true,
            show_download_indicator: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItem {
    pub title: String,
    pub url: String,
    pub time: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<String>,
    pub active: usize,
}

/// Lee un archivo JSON; si no existe o está dañado, devuelve el valor por defecto.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read_to_string(data_dir().join(name))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Guarda un archivo JSON (primero a un temporal, para no dañarlo si se va la luz).
pub fn save<T: Serialize>(name: &str, value: &T) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string(value) {
        let tmp = dir.join(format!("{name}.tmp"));
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(name));
        }
    }
}

/// Comprueba que sea un color #rrggbb.
pub fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
