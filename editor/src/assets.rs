//! Asset browser: scene files on disk, material presets and primitive prefabs.

use bevy::prelude::*;
use std::path::PathBuf;

use crate::persistence;

/// Categories shown as tabs in the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Scenes,
    Materials,
    Primitives,
    Lights,
}

impl AssetKind {
    pub fn all() -> &'static [AssetKind] {
        &[
            AssetKind::Scenes,
            AssetKind::Materials,
            AssetKind::Primitives,
            AssetKind::Lights,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            AssetKind::Scenes => "Scenes",
            AssetKind::Materials => "Materials",
            AssetKind::Primitives => "Meshes",
            AssetKind::Lights => "Lights",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            AssetKind::Scenes => "blossom",
            AssetKind::Materials => "material",
            AssetKind::Primitives => "mesh",
            AssetKind::Lights => "light",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SceneAsset {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct MaterialAsset {
    pub name: String,
    pub color: Color,
}

/// State for the asset browser panel.
#[derive(Resource, Default)]
pub struct AssetBrowserState {
    pub kind: Option<AssetKind>,
    pub scenes: Vec<SceneAsset>,
    pub materials: Vec<MaterialAsset>,
    pub search: String,
    /// Path typed into the "save as" box.
    pub new_scene_name: String,
    /// Recently spawned prefab, for the double-click hint.
    pub last_used: Option<String>,
}

impl AssetBrowserState {
    pub fn active_kind(&self) -> AssetKind {
        self.kind.unwrap_or(AssetKind::Scenes)
    }

    /// Re-scans disk + presets. Called when the panel is first drawn and on refresh.
    pub fn refresh(&mut self) {
        self.scenes = persistence::list_scenes()
            .into_iter()
            .map(|(name, path)| SceneAsset { name, path })
            .collect();
        self.materials = crate::entities::MATERIAL_PRESETS
            .iter()
            .map(|(name, color)| MaterialAsset {
                name: (*name).to_string(),
                color: *color,
            })
            .collect();
    }

    pub fn matches(&self, name: &str) -> bool {
        if self.search.is_empty() {
            return true;
        }
        name.to_lowercase()
            .contains(&self.search.to_lowercase())
    }
}
