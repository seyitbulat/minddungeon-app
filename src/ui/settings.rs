use crate::core::camera::Camera;
use crate::core::lang::Lang;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The name the user sees.
pub const NAME: &str = "Mind Dungeon";
/// Windows keeps the settings in a folder with this name. It is the name from before, because with
/// another one everybody would lose their settings.
pub const SETTINGS_ID: &str = "Dungeon";

/// Persisted application settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub vault: Option<PathBuf>,
    pub last_open: Option<String>,
    pub cameras: BTreeMap<String, Camera>,
    /// The folder tree of the sidebar is unfolded.
    pub folders_open: bool,
    /// The map whose notes the sidebar lists.
    pub map: Option<String>,
    pub lang: Lang,
}
