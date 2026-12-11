use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::core::downloader::{verify_and_download_all, DownloadArtifact, DownloadProgress};
use crate::core::instance::validate_profile_id;
use crate::core::paths::LauncherPaths;
use crate::error::{AppError, AppResult};

const MAX_CONTENT_ICON_BYTES: usize = 256 * 1024;
const MAX_FABRIC_MOD_JSON_BYTES: u64 = 1024 * 1024;
const MAX_PACK_MCMETA_BYTES: usize = 512 * 1024;
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MODRINTH_CDN_PREFIX: &str = "https://cdn.modrinth.com/";

pub const FPS_PURE_STACK_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("moreculling", "MoreCulling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("scalablelux", "ScalableLux"),
];

pub const FPS_FABRIC_116_117_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("phosphor", "Phosphor"),
    ("lazydfu", "LazyDFU"),
    ("krypton", "Krypton"),
];

pub const FPS_FABRIC_118_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("moreculling", "MoreCulling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("starlight", "Starlight"),
    ("krypton", "Krypton"),
];

pub const FPS_FABRIC_119_120_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("moreculling", "MoreCulling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("starlight", "Starlight"),
];

pub const FPS_FORGE_116_117_MODS: &[(&str, &str)] = &[
    ("embeddium", "Embeddium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("saturn", "Saturn"),
    ("memoryleakfix", "MemoryLeakFix"),
    ("ai-improvements", "AI Improvements"),
];

pub const FPS_FORGE_118_MODS: &[(&str, &str)] = &[
    ("embeddium", "Embeddium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("canary", "Canary"),
    ("starlight-forge", "Starlight (Forge)"),
    ("saturn", "Saturn"),
    ("memoryleakfix", "MemoryLeakFix"),
];

pub const FPS_FORGE_119_MODS: &[(&str, &str)] = &[
    ("embeddium", "Embeddium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("canary", "Canary"),
    ("starlight-forge", "Starlight (Forge)"),
    ("saturn", "Saturn"),
];

pub const FPS_FORGE_120_PLUS_MODS: &[(&str, &str)] = &[
    ("embeddium", "Embeddium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("radium", "Radium Reforged"),
    ("starlight-forge", "Starlight (Forge)"),
    ("saturn", "Saturn"),
];

pub const FPS_NEOFORGE_120_MODS: &[(&str, &str)] = &[
    ("embeddium", "Embeddium"),
    ("ferrite-core", "FerriteCore"),
    ("modernfix", "ModernFix"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("entityculling", "Entity Culling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("noisium", "Noisium"),
];

pub const FPS_NEOFORGE_121_1_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("moreculling", "MoreCulling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("scalablelux", "ScalableLux"),
];

pub const FPS_NEOFORGE_121_2_PLUS_MODS: &[(&str, &str)] = &[
    ("sodium", "Sodium"),
    ("lithium", "Lithium"),
    ("ferrite-core", "FerriteCore"),
    ("immediatelyfast", "ImmediatelyFast"),
    ("modernfix", "ModernFix"),
    ("entityculling", "Entity Culling"),
    ("moreculling", "MoreCulling"),
    ("dynamic-fps", "Dynamic FPS"),
    ("badoptimizations", "BadOptimizations"),
    ("noisium", "Noisium"),
];

pub const DISTANT_HORIZONS_MOD: &[(&str, &str)] = &[("distanthorizons", "Distant Horizons")];
pub const C2ME_CHUNK_ACCEL_MOD: &[(&str, &str)] = &[("c2me-fabric", "C2ME")];
pub const BOBBY_MULTIPLAYER_MOD: &[(&str, &str)] = &[("bobby", "Bobby")];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationStackMod {
    pub slug: String,
    pub name: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationStackInfo {
    pub mods: Vec<OptimizationStackMod>,
    pub installed_count: usize,
    pub total_count: usize,
    pub supports_c2me: bool,
    pub supports_bobby: bool,
    pub supports_distant_horizons: bool,
}

#[must_use]
pub fn parse_mc_version_triple(mc_version: &str) -> (u32, u32, u32) {
    let clean = mc_version.split('-').next().unwrap_or(mc_version);
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(21);
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

#[must_use]
pub fn parse_mc_version_pair(mc_version: &str) -> (u32, u32) {
    let (major, minor, _) = parse_mc_version_triple(mc_version);
    (major, minor)
}

#[must_use]
pub fn fps_stack_for(loader: &str, mc_version: &str) -> &'static [(&'static str, &'static str)] {
    let (major, minor, patch) = parse_mc_version_triple(mc_version);
    match loader {
        "fabric" => {
            if major == 1 && minor <= 17 {
                FPS_FABRIC_116_117_MODS
            } else if major == 1 && minor == 18 {
                FPS_FABRIC_118_MODS
            } else if major == 1 && minor <= 20 {
                FPS_FABRIC_119_120_MODS
            } else {
                FPS_PURE_STACK_MODS
            }
        }
        "forge" => {
            if major == 1 && minor <= 17 {
                FPS_FORGE_116_117_MODS
            } else if major == 1 && minor == 18 {
                FPS_FORGE_118_MODS
            } else if major == 1 && minor == 19 {
                FPS_FORGE_119_MODS
            } else {
                FPS_FORGE_120_PLUS_MODS
            }
        }
        "neoforge" | "neo_forge" => {
            if major == 1 && minor <= 20 {
                FPS_NEOFORGE_120_MODS
            } else if major == 1 && minor == 21 && patch <= 1 {
                FPS_NEOFORGE_121_1_MODS
            } else {
                FPS_NEOFORGE_121_2_PLUS_MODS
            }
        }
        _ => &[],
    }
}

pub async fn get_optimization_stack_info(
    paths: &LauncherPaths,
    profile_id: &str,
    loader: &str,
    mc_version: &str,
) -> AppResult<OptimizationStackInfo> {
    let installed_items =
        list_instance_content_internal(paths, profile_id, ContentKind::Mod, false, None).await?;
    let stack = fps_stack_for(loader, mc_version);
    let (major, minor) = parse_mc_version_pair(mc_version);

    let mut mods = Vec::with_capacity(stack.len());
    let mut installed_count = 0_usize;

    for (slug, name) in stack {
        let installed = is_project_installed(None, slug, &installed_items);
        if installed {
            installed_count += 1;
        }
        mods.push(OptimizationStackMod {
            slug: (*slug).to_string(),
            name: (*name).to_string(),
            installed,
        });
    }

    let is_neoforge = loader == "neoforge" || loader == "neo_forge";
    let supports_distant_horizons = loader == "fabric"
        || loader == "forge"
        || (is_neoforge && (major > 1 || minor >= 21));

    Ok(OptimizationStackInfo {
        total_count: mods.len(),
        installed_count,
        mods,
        supports_c2me: loader == "fabric" && (major > 1 || minor >= 18),
        supports_bobby: loader == "fabric",
        supports_distant_horizons,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformancePreset {
    FpsPure,
    DistantHorizons,
    C2meChunkAccel,
    BobbyMultiplayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Mod,
    ResourcePack,
    Shader,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentItem {
    pub file_name: String,
    pub display_name: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub kind: ContentKind,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub mod_id: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub metadata_warning: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub required_by: Vec<String>,
    #[serde(default)]
    pub pack_compat_warning: Option<String>,
    #[serde(default)]
    pub pack_can_adapt: bool,
    #[serde(default)]
    pub optifine_warning: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstanceContentIndex {
    #[serde(default)]
    pub entries: Vec<ContentIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentIndexEntry {
    pub kind: ContentKind,
    pub file_name: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub mod_id: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub cached_size: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub icon_cache_file: Option<String>,
    #[serde(default)]
    pub icon_checked: bool,
    #[serde(default)]
    pub metadata_warning: Option<String>,
    #[serde(default)]
    pub metadata_checked: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub required_by_projects: Vec<String>,
    #[serde(default)]
    pub optifine_features: Vec<String>,
    #[serde(default)]
    pub pack_min_format: Option<u32>,
    #[serde(default)]
    pub pack_max_format: Option<u32>,
    #[serde(default)]
    pub details_checked: bool,
}

#[must_use]
pub fn strip_mc_formatting_codes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            let _ = chars.next();
            continue;
        }
        out.push(ch);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[must_use]
pub fn normalize_mod_dep_id(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    match lower.as_str() {
        "fabric" | "fabric_api" | "fabricapi" | "fabric-api" => "fabric-api".to_string(),
        _ => lower,
    }
}

#[must_use]
fn is_internal_launcher_file(kind: ContentKind, file_name: &str) -> bool {
    kind == ContentKind::ResourcePack
        && (file_name.eq_ignore_ascii_case("_launcher_skin.zip")
            || file_name.eq_ignore_ascii_case("_launcher_skin.zip.disabled"))
}

#[must_use]
pub fn mc_version_to_resource_pack_format(mc_version: &str) -> Option<u32> {
    let (major, minor, patch) = parse_mc_version_triple(mc_version);
    if major >= 26 {
        return Some(84);
    }
    if major != 1 {
        return None;
    }
    match (minor, patch) {
        (16, 0..=1) => Some(5),
        (16, _) => Some(6),
        (17, _) => Some(7),
        (18, _) => Some(8),
        (19, 0..=2) => Some(9),
        (19, 3) => Some(12),
        (19, _) => Some(13),
        (20, 0..=1) => Some(15),
        (20, 2) => Some(18),
        (20, 3..=4) => Some(22),
        (20, _) => Some(32),
        (21, 0..=1) => Some(34),
        (21, 2..=3) => Some(42),
        (21, 4) => Some(46),
        (21, 5) => Some(55),
        (21, 6) => Some(63),
        (21, 7..=8) => Some(64),
        (21, 9..=10) => Some(69),
        (21, 11) => Some(75),
        (21, _) => Some(75),
        _ => None,
    }
}

#[must_use]
fn pack_format_to_mc_hint(fmt: u32) -> &'static str {
    match fmt {
        0..=5 => "1.15–1.16.1",
        6 => "1.16.5",
        7 => "1.17.1",
        8 => "1.18.2",
        9..=11 => "1.19.2",
        12 => "1.19.3",
        13..=14 => "1.19.4",
        15..=17 => "1.20.1",
        18..=21 => "1.20.2",
        22..=31 => "1.20.4",
        32..=33 => "1.20.6",
        34..=41 => "1.21.1",
        42..=45 => "1.21.3",
        46..=54 => "1.21.4",
        55..=62 => "1.21.5",
        63 => "1.21.6",
        64..=68 => "1.21.8",
        69..=74 => "1.21.10",
        75..=83 => "1.21.11",
        _ => "26.x",
    }
}

#[must_use]
fn build_optifine_warning(features: &[String]) -> Option<String> {
    if features.is_empty() {
        return None;
    }
    if features.iter().any(|f| f == "lightmap") {
        return Some(
            "Requiere OptiFine (lightmap/Fullbright): en Fabric/Sodium no tendrá efecto. Instala el mod Gamma Utils o Polytone."
                .to_string(),
        );
    }
    if features.iter().any(|f| f == "cem") {
        return Some(
            "Requiere OptiFine (modelos CEM): en Fabric/NeoForge instala Entity Model Features (EMF) + Entity Texture Features (ETF)."
                .to_string(),
        );
    }
    if features.iter().any(|f| f == "ctm") {
        return Some(
            "Requiere OptiFine (texturas conectadas CTM): en Fabric/NeoForge instala el mod Continuity."
                .to_string(),
        );
    }
    Some(
        "Requiere OptiFine o mods equivalentes (Polytone / FabricSkyBoxes) para mostrar todos sus efectos."
            .to_string(),
    )
}

#[must_use]
fn sanitize_modrinth_icon_url(raw: Option<String>) -> Option<String> {
    raw.and_then(|u| {
        let trimmed = u.trim();
        if trimmed.starts_with(MODRINTH_CDN_PREFIX) {
            Some(trimmed.to_string())
        } else {
            None
        }
    })
}

#[must_use]
fn icon_cache_filename(kind: ContentKind, file_name: &str) -> String {
    let kind_tag = match kind {
        ContentKind::Mod => "mod",
        ContentKind::ResourcePack => "rp",
        ContentKind::Shader => "shader",
    };
    let base = file_name.strip_suffix(".disabled").unwrap_or(file_name);
    let mut hasher = Sha1::new();
    hasher.update(format!("{kind_tag}:{base}").as_bytes());
    format!("{}.png", hex::encode(hasher.finalize()))
}

#[must_use]
fn encode_png_data_url(bytes: &[u8]) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:image/png;base64,{encoded}")
}

fn is_valid_png_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 8
        && bytes.len() <= MAX_CONTENT_ICON_BYTES
        && bytes.get(..8) == Some(PNG_MAGIC.as_slice())
}

fn read_cached_icon_data_url_blocking(icons_dir: &Path, cache_file: &str) -> Option<String> {
    if cache_file.is_empty()
        || cache_file.contains("..")
        || cache_file.contains('/')
        || cache_file.contains('\\')
    {
        return None;
    }
    let path = icons_dir.join(cache_file);
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() < 8 || meta.len() as usize > MAX_CONTENT_ICON_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take((MAX_CONTENT_ICON_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if !is_valid_png_bytes(&bytes) {
        return None;
    }
    Some(encode_png_data_url(&bytes))
}

fn write_cached_icon_blocking(icons_dir: &Path, cache_file: &str, bytes: &[u8]) -> Option<String> {
    if !is_valid_png_bytes(bytes) {
        return None;
    }
    std::fs::create_dir_all(icons_dir).ok()?;
    let target = icons_dir.join(cache_file);
    let tmp = icons_dir.join(format!("{cache_file}.tmp"));
    std::fs::write(&tmp, bytes).ok()?;
    if std::fs::rename(&tmp, &target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&target, bytes).ok()?;
    }
    Some(cache_file.to_string())
}

impl InstanceContentIndex {
    pub async fn load(path: &Path) -> Self {
        let Ok(raw) = tokio::fs::read_to_string(path).await else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub async fn save_atomic(&self, path: &Path) -> AppResult<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp_path = path.with_extension("json.tmp");
        let serialized = serde_json::to_vec_pretty(self)?;
        tokio::fs::write(&tmp_path, serialized).await?;
        tokio::fs::rename(&tmp_path, path).await?;
        Ok(())
    }

    pub fn find_by_file(&self, kind: ContentKind, file_name: &str) -> Option<&ContentIndexEntry> {
        self.entries
            .iter()
            .find(|e| e.kind == kind && e.file_name == file_name)
    }

    pub fn upsert(&mut self, mut entry: ContentIndexEntry) {
        entry.icon_url = sanitize_modrinth_icon_url(entry.icon_url);
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.kind == entry.kind && e.file_name == entry.file_name)
        {
            let size_changed = entry.cached_size > 0
                && existing.cached_size > 0
                && existing.cached_size != entry.cached_size;

            if entry.project_id.is_some() {
                existing.project_id = entry.project_id;
            }
            if entry.slug.is_some() {
                existing.slug = entry.slug;
            }
            if entry.mod_id.is_some() {
                existing.mod_id = entry.mod_id;
            }
            if entry.display_name.is_some() {
                existing.display_name = entry.display_name;
            }
            if entry.version.is_some() {
                existing.version = entry.version;
            }
            if entry.cached_size > 0 {
                existing.cached_size = entry.cached_size;
            }
            if entry.icon_url.is_some() {
                existing.icon_url = entry.icon_url;
            }
            if entry.icon_cache_file.is_some() {
                existing.icon_cache_file = entry.icon_cache_file;
            } else if size_changed && entry.icon_checked {
                existing.icon_cache_file = None;
            }
            if entry.icon_checked {
                existing.icon_checked = true;
            } else if size_changed {
                existing.icon_checked = false;
            }
            if entry.metadata_checked {
                existing.metadata_warning = entry.metadata_warning;
                existing.metadata_checked = true;
            } else if size_changed {
                existing.metadata_warning = None;
                existing.metadata_checked = false;
            }
            if entry.description.is_some() {
                existing.description = entry.description;
            }
            if !entry.required_by_projects.is_empty() {
                for req in entry.required_by_projects {
                    if !existing.required_by_projects.contains(&req) {
                        existing.required_by_projects.push(req);
                    }
                }
            }
            if entry.details_checked {
                existing.depends_on = entry.depends_on;
                existing.optifine_features = entry.optifine_features;
                existing.pack_min_format = entry.pack_min_format;
                existing.pack_max_format = entry.pack_max_format;
                existing.details_checked = true;
            } else if size_changed {
                existing.depends_on.clear();
                existing.optifine_features.clear();
                existing.pack_min_format = None;
                existing.pack_max_format = None;
                existing.details_checked = false;
            }
        } else {
            self.entries.push(entry);
        }
    }

    pub fn is_icon_cache_referenced(&self, cache_file: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.icon_cache_file.as_deref() == Some(cache_file))
    }

    pub fn rename_file(&mut self, kind: ContentKind, old_name: &str, new_name: &str) -> bool {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.kind == kind && e.file_name == old_name)
        {
            existing.file_name = new_name.to_string();
            return true;
        }
        false
    }

    pub fn remove_file(&mut self, kind: ContentKind, file_name: &str) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.kind == kind && e.file_name == file_name));
        self.entries.len() != before
    }

    #[must_use]
    pub fn find_existing_files_for_project(
        &self,
        kind: ContentKind,
        project_id: Option<&str>,
        slug: Option<&str>,
    ) -> Vec<String> {
        let norm_slug = slug.map(normalize_identifier);
        self.entries
            .iter()
            .filter(|e| {
                if e.kind != kind {
                    return false;
                }
                let by_pid = project_id
                    .filter(|p| !p.is_empty())
                    .is_some_and(|p| e.project_id.as_deref() == Some(p));
                let by_slug = norm_slug.as_deref().filter(|s| !s.is_empty()).is_some_and(
                    |s| {
                        e.slug
                            .as_deref()
                            .is_some_and(|es| normalize_identifier(es) == s)
                    },
                );
                by_pid || by_slug
            })
            .map(|e| e.file_name.clone())
            .collect()
    }

    #[must_use]
    pub fn active_project_map(&self, kind: ContentKind) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for entry in &self.entries {
            if entry.kind != kind || entry.file_name.ends_with(".disabled") {
                continue;
            }
            if let Some(pid) = entry.project_id.as_deref().filter(|s| !s.is_empty()) {
                let label = entry
                    .display_name
                    .clone()
                    .or_else(|| entry.slug.clone())
                    .unwrap_or_else(|| entry.file_name.clone());
                map.insert(pid.to_string(), label);
            }
        }
        map
    }
}

#[derive(Debug, Deserialize)]
struct FabricModJson {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    icon: Option<serde_json::Value>,
    #[serde(default)]
    depends: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Default)]
struct ArchiveInspection {
    mod_id: Option<String>,
    display_name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    depends_on: Vec<String>,
    icon_png: Option<Vec<u8>>,
    metadata_warning: Option<String>,
    optifine_features: Vec<String>,
    pack_min_format: Option<u32>,
    pack_max_format: Option<u32>,
}

fn normalize_zip_entry_path(raw: &str) -> Option<String> {
    let normalized = raw.trim().replace('\\', "/");
    let stripped = normalized.trim_start_matches('/');
    if stripped.is_empty() || stripped.split('/').any(|seg| seg == "..") {
        return None;
    }
    Some(stripped.to_string())
}

#[must_use]
fn select_fabric_icon_path(icon: &serde_json::Value) -> Option<String> {
    match icon {
        serde_json::Value::String(path) => normalize_zip_entry_path(path),
        serde_json::Value::Object(map) => {
            let mut best: Option<((u32, u32), String)> = None;
            for (size_key, val) in map {
                let Some(path_str) = val.as_str() else {
                    continue;
                };
                let Some(clean_path) = normalize_zip_entry_path(path_str) else {
                    continue;
                };
                let rank = match size_key.trim().parse::<u32>() {
                    Ok(sz) if (64..=128).contains(&sz) => (0_u32, sz.abs_diff(96)),
                    Ok(sz) => (1_u32, sz.abs_diff(64).min(sz.abs_diff(128))),
                    Err(_) => (2_u32, u32::MAX),
                };
                if best.as_ref().is_none_or(|(prev_rank, _)| rank < *prev_rank) {
                    best = Some((rank, clean_path));
                }
            }
            best.map(|(_, p)| p)
        }
        _ => None,
    }
}

fn extract_valid_png_from_zip(archive: &mut zip::ZipArchive<File>, entry_path: &str) -> Option<Vec<u8>> {
    let entry = archive.by_name(entry_path).ok()?;
    let mut bytes = Vec::new();
    entry
        .take((MAX_CONTENT_ICON_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if !is_valid_png_bytes(&bytes) {
        return None;
    }
    Some(bytes)
}

fn extract_json_text_component(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(arr) => arr
            .iter()
            .map(extract_json_text_component)
            .collect::<Vec<_>>()
            .join(""),
        serde_json::Value::Object(map) => {
            let mut out = map
                .get("text")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            if let Some(extra) = map.get("extra") {
                out.push_str(&extract_json_text_component(extra));
            }
            out
        }
        _ => String::new(),
    }
}

fn parse_mc_format_number(val: &serde_json::Value) -> Option<u32> {
    if let Some(n) = val.as_u64() {
        return u32::try_from(n).ok();
    }
    if let Some(arr) = val.as_array() {
        return arr.first().and_then(serde_json::Value::as_u64).and_then(|n| u32::try_from(n).ok());
    }
    None
}

fn parse_pack_format_range(pack_obj: &serde_json::Map<String, serde_json::Value>) -> (Option<u32>, Option<u32>) {
    let mut min_f: Option<u32> = None;
    let mut max_f: Option<u32> = None;

    if let Some(pf) = pack_obj.get("pack_format").and_then(parse_mc_format_number) {
        min_f = Some(pf);
        max_f = Some(pf);
    }

    if let Some(sf) = pack_obj.get("supported_formats") {
        match sf {
            serde_json::Value::Number(n) => {
                if let Some(v) = n.as_u64().and_then(|x| u32::try_from(x).ok()) {
                    min_f = Some(min_f.map_or(v, |prev| prev.min(v)));
                    max_f = Some(max_f.map_or(v, |prev| prev.max(v)));
                }
            }
            serde_json::Value::Array(arr) => {
                let lo = arr.first().and_then(serde_json::Value::as_u64).and_then(|x| u32::try_from(x).ok());
                let hi = arr.get(1).and_then(serde_json::Value::as_u64).and_then(|x| u32::try_from(x).ok()).or(lo);
                if let Some(v) = lo {
                    min_f = Some(min_f.map_or(v, |prev| prev.min(v)));
                }
                if let Some(v) = hi {
                    max_f = Some(max_f.map_or(v, |prev| prev.max(v)));
                }
            }
            serde_json::Value::Object(obj) => {
                let lo = obj.get("min_inclusive").and_then(serde_json::Value::as_u64).and_then(|x| u32::try_from(x).ok());
                let hi = obj.get("max_inclusive").and_then(serde_json::Value::as_u64).and_then(|x| u32::try_from(x).ok());
                if let Some(v) = lo {
                    min_f = Some(min_f.map_or(v, |prev| prev.min(v)));
                }
                if let Some(v) = hi {
                    max_f = Some(max_f.map_or(v, |prev| prev.max(v)));
                }
            }
            _ => {}
        }
    }

    if let Some(lo) = pack_obj.get("min_format").and_then(parse_mc_format_number) {
        min_f = Some(min_f.map_or(lo, |prev| prev.min(lo)));
    }
    if let Some(hi) = pack_obj.get("max_format").and_then(parse_mc_format_number) {
        max_f = Some(max_f.map_or(hi, |prev| prev.max(hi)));
    }

    (min_f, max_f)
}

#[derive(Debug, Default)]
struct ResourcePackScan {
    metadata_warning: Option<String>,
    description: Option<String>,
    pack_min_format: Option<u32>,
    pack_max_format: Option<u32>,
    optifine_features: Vec<String>,
}

fn scan_resource_pack_archive(archive: &mut zip::ZipArchive<File>) -> ResourcePackScan {
    let mut scan = ResourcePackScan::default();

    // Detect OptiFine-dependent asset paths before opening pack.mcmeta
    let mut has_lightmap = false;
    let mut has_cem = false;
    let mut has_ctm = false;
    let mut has_sky = false;
    for raw_name in archive.file_names() {
        let lower = raw_name.replace('\\', "/").to_lowercase();
        let trimmed = lower.trim_start_matches('/');
        if trimmed.contains("assets/minecraft/optifine/lightmap/") {
            has_lightmap = true;
        } else if trimmed.contains("assets/minecraft/optifine/cem/") {
            has_cem = true;
        } else if trimmed.contains("assets/minecraft/optifine/ctm/") {
            has_ctm = true;
        } else if trimmed.contains("assets/minecraft/optifine/sky/") {
            has_sky = true;
        }
    }
    if has_lightmap {
        scan.optifine_features.push("lightmap".to_string());
    }
    if has_cem {
        scan.optifine_features.push("cem".to_string());
    }
    if has_ctm {
        scan.optifine_features.push("ctm".to_string());
    }
    if has_sky {
        scan.optifine_features.push("sky".to_string());
    }

    let Ok(entry) = archive.by_name("pack.mcmeta") else {
        scan.metadata_warning = Some("Falta pack.mcmeta en la raíz del archivo ZIP.".to_string());
        return scan;
    };
    let mut bytes = Vec::new();
    if entry
        .take((MAX_PACK_MCMETA_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .is_err()
    {
        scan.metadata_warning =
            Some("No se pudo leer pack.mcmeta dentro del archivo ZIP.".to_string());
        return scan;
    }
    if bytes.len() > MAX_PACK_MCMETA_BYTES {
        scan.metadata_warning = Some("pack.mcmeta supera el tamaño máximo permitido.".to_string());
        return scan;
    }

    let clean_bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    match serde_json::from_slice::<serde_json::Value>(clean_bytes) {
        Err(err) => {
            scan.metadata_warning = Some(format!(
                "pack.mcmeta tiene errores de sintaxis JSON (línea {}, columna {}): Minecraft podría ignorarlo.",
                err.line(),
                err.column()
            ));
        }
        Ok(val) => {
            if let Some(pack_obj) = val.as_object().and_then(|o| o.get("pack")).and_then(serde_json::Value::as_object) {
                let (min_f, max_f) = parse_pack_format_range(pack_obj);
                scan.pack_min_format = min_f;
                scan.pack_max_format = max_f;
                if let Some(desc_val) = pack_obj.get("description") {
                    let clean_desc = strip_mc_formatting_codes(&extract_json_text_component(desc_val));
                    if !clean_desc.is_empty() {
                        scan.description = Some(clean_desc);
                    }
                }
            } else {
                scan.metadata_warning =
                    Some("pack.mcmeta no contiene un bloque \"pack\" válido.".to_string());
            }
        }
    }

    scan
}

fn strip_toml_inline_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if ch == '"' {
            in_double = true;
        } else if ch == '\'' {
            in_single = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_toml_string_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"));
    }
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        return Some(trimmed[1..trimmed.len() - 1].to_string());
    }
    None
}

#[derive(Debug, Default)]
struct ForgeModsTomlMeta {
    mod_id: Option<String>,
    display_name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    logo_file: Option<String>,
    depends_on: Vec<String>,
}

fn is_ignored_mod_dependency(dep_id: &str) -> bool {
    matches!(
        dep_id,
        "minecraft" | "java" | "fabricloader" | "fabric-loader" | "forge" | "neoforge" | "mixinextras" | "*"
    )
}

fn parse_forge_mods_toml(raw: &str) -> ForgeModsTomlMeta {
    let mut out = ForgeModsTomlMeta::default();
    let mut top_level_logo: Option<String> = None;
    let mut mods_block_count = 0_usize;
    let mut in_first_mods_block = false;
    let mut in_dep_block = false;
    let mut in_top_level = true;
    let mut cur_dep_id: Option<String> = None;
    let mut cur_dep_required = false;

    let flush_dep = |out: &mut ForgeModsTomlMeta, dep_id: &mut Option<String>, req: &mut bool| {
        if *req {
            if let Some(id) = dep_id.take() {
                let norm = normalize_mod_dep_id(&id);
                if !norm.is_empty() && !is_ignored_mod_dependency(&norm) && !out.depends_on.contains(&norm) {
                    out.depends_on.push(norm);
                }
            }
        } else {
            *dep_id = None;
        }
        *req = false;
    };

    for raw_line in raw.lines() {
        let line = strip_toml_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            flush_dep(&mut out, &mut cur_dep_id, &mut cur_dep_required);
            in_top_level = false;
            let header = line.trim_matches(|c| c == '[' || c == ']').trim();
            if line.starts_with("[[") && header == "mods" {
                mods_block_count += 1;
                in_first_mods_block = mods_block_count == 1;
                in_dep_block = false;
            } else if line.starts_with("[[") && header.starts_with("dependencies.") {
                in_first_mods_block = false;
                in_dep_block = true;
            } else {
                in_first_mods_block = false;
                in_dep_block = false;
            }
            continue;
        }

        let Some((key_raw, val_raw)) = line.split_once('=') else {
            continue;
        };
        let key = key_raw.trim();

        if in_dep_block {
            if key == "modId" {
                cur_dep_id = parse_toml_string_value(val_raw);
            } else if key == "mandatory" {
                cur_dep_required = val_raw.trim().eq_ignore_ascii_case("true");
            } else if key == "type" {
                if let Some(t) = parse_toml_string_value(val_raw) {
                    cur_dep_required = t.eq_ignore_ascii_case("required");
                }
            }
            continue;
        }

        let Some(val) = parse_toml_string_value(val_raw).filter(|s| !s.trim().is_empty()) else {
            continue;
        };

        if in_first_mods_block {
            match key {
                "modId" if out.mod_id.is_none() => out.mod_id = Some(val),
                "displayName" if out.display_name.is_none() => out.display_name = Some(val),
                "version" if out.version.is_none() => out.version = Some(val),
                "description" if out.description.is_none() => {
                    let clean = strip_mc_formatting_codes(&val);
                    if !clean.is_empty() {
                        out.description = Some(clean);
                    }
                }
                "logoFile" if out.logo_file.is_none() => out.logo_file = Some(val),
                _ => {}
            }
        } else if in_top_level && key == "logoFile" && top_level_logo.is_none() {
            top_level_logo = Some(val);
        }
    }

    flush_dep(&mut out, &mut cur_dep_id, &mut cur_dep_required);

    if out.logo_file.is_none() {
        out.logo_file = top_level_logo;
    }
    out
}

fn extract_manifest_impl_version(archive: &mut zip::ZipArchive<File>) -> Option<String> {
    let entry = archive.by_name("META-INF/MANIFEST.MF").ok()?;
    let mut raw = String::new();
    entry
        .take(64 * 1024)
        .read_to_string(&mut raw)
        .ok()?;
    let mut unfolded: Vec<String> = Vec::new();
    for line in raw.lines() {
        let clean = line.trim_end_matches('\r');
        if let Some(cont) = clean.strip_prefix(' ') {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(cont);
            }
        } else {
            unfolded.push(clean.to_string());
        }
    }
    for line in unfolded {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Implementation-Version") {
                let ver = v.trim();
                if !ver.is_empty() {
                    return Some(ver.to_string());
                }
            }
        }
    }
    None
}

fn inspect_archive_blocking(archive_path: &Path, kind: ContentKind) -> ArchiveInspection {
    let Ok(file) = File::open(archive_path) else {
        return ArchiveInspection::default();
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        let metadata_warning = if kind == ContentKind::ResourcePack {
            Some("El archivo ZIP está dañado o no se puede abrir.".to_string())
        } else {
            None
        };
        return ArchiveInspection {
            metadata_warning,
            ..ArchiveInspection::default()
        };
    };

    match kind {
        ContentKind::Mod => {
            let mut out = ArchiveInspection::default();

            // 1. Try Fabric metadata (fabric.mod.json)
            let fabric_icon_path: Option<String> = {
                if let Ok(entry) = archive.by_name("fabric.mod.json") {
                    let mut raw = String::new();
                    if entry
                        .take(MAX_FABRIC_MOD_JSON_BYTES)
                        .read_to_string(&mut raw)
                        .is_ok()
                    {
                        if let Ok(parsed) = serde_json::from_str::<FabricModJson>(&raw) {
                            out.mod_id = parsed.id.filter(|s| !s.trim().is_empty());
                            out.display_name = parsed
                                .name
                                .map(|s| strip_mc_formatting_codes(&s))
                                .filter(|s| !s.is_empty());
                            out.version = parsed.version.filter(|s| !s.trim().is_empty());
                            out.description = parsed
                                .description
                                .map(|s| strip_mc_formatting_codes(&s))
                                .filter(|s| !s.is_empty());
                            if let Some(depends_map) = parsed.depends {
                                let mut deps = Vec::new();
                                for dep_key in depends_map.keys() {
                                    let norm = normalize_mod_dep_id(dep_key);
                                    if !norm.is_empty()
                                        && !is_ignored_mod_dependency(&norm)
                                        && !deps.contains(&norm)
                                    {
                                        deps.push(norm);
                                    }
                                }
                                deps.sort();
                                out.depends_on = deps;
                            }
                            parsed.icon.as_ref().and_then(select_fabric_icon_path)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            if out.mod_id.is_some() || out.display_name.is_some() {
                if let Some(ref rel_icon) = fabric_icon_path {
                    out.icon_png = extract_valid_png_from_zip(&mut archive, rel_icon);
                }
                return out;
            }

            // 2. Fallback to NeoForge (META-INF/neoforge.mods.toml) then Forge (META-INF/mods.toml)
            let forge_raw: Option<String> = ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"]
                .iter()
                .find_map(|entry_name| {
                    let entry = archive.by_name(entry_name).ok()?;
                    let mut raw = String::new();
                    entry
                        .take(MAX_FABRIC_MOD_JSON_BYTES)
                        .read_to_string(&mut raw)
                        .ok()?;
                    Some(raw)
                });

            if let Some(raw_toml) = forge_raw {
                let parsed = parse_forge_mods_toml(&raw_toml);
                out.mod_id = parsed.mod_id;
                out.display_name = parsed
                    .display_name
                    .map(|s| strip_mc_formatting_codes(&s))
                    .filter(|s| !s.is_empty());
                out.description = parsed.description;
                out.depends_on = parsed.depends_on;
                out.version = match parsed.version {
                    Some(v) if v.contains("${file.jarVersion}") => {
                        extract_manifest_impl_version(&mut archive)
                    }
                    other => other,
                };
                if let Some(logo) = parsed.logo_file.as_deref().and_then(normalize_zip_entry_path) {
                    out.icon_png = extract_valid_png_from_zip(&mut archive, &logo);
                }
            }

            out
        }
        ContentKind::ResourcePack => {
            let icon_png = extract_valid_png_from_zip(&mut archive, "pack.png");
            let rp_scan = scan_resource_pack_archive(&mut archive);
            ArchiveInspection {
                icon_png,
                description: rp_scan.description,
                metadata_warning: rp_scan.metadata_warning,
                optifine_features: rp_scan.optifine_features,
                pack_min_format: rp_scan.pack_min_format,
                pack_max_format: rp_scan.pack_max_format,
                ..ArchiveInspection::default()
            }
        }
        ContentKind::Shader => ArchiveInspection {
            icon_png: extract_valid_png_from_zip(&mut archive, "pack.png"),
            ..ArchiveInspection::default()
        },
    }
}

struct CuratedLabelEntry {
    slug: &'static str,
    name: &'static str,
}

const CURATED_LABELS: &[CuratedLabelEntry] = &[
    CuratedLabelEntry { slug: "sodium", name: "Sodium" },
    CuratedLabelEntry { slug: "lithium", name: "Lithium" },
    CuratedLabelEntry { slug: "ferrite-core", name: "FerriteCore" },
    CuratedLabelEntry { slug: "immediatelyfast", name: "ImmediatelyFast" },
    CuratedLabelEntry { slug: "modernfix", name: "ModernFix" },
    CuratedLabelEntry { slug: "entityculling", name: "Entity Culling" },
    CuratedLabelEntry { slug: "moreculling", name: "MoreCulling" },
    CuratedLabelEntry { slug: "dynamic-fps", name: "Dynamic FPS" },
    CuratedLabelEntry { slug: "badoptimizations", name: "BadOptimizations" },
    CuratedLabelEntry { slug: "scalablelux", name: "ScalableLux" },
    CuratedLabelEntry { slug: "phosphor", name: "Phosphor" },
    CuratedLabelEntry { slug: "lazydfu", name: "LazyDFU" },
    CuratedLabelEntry { slug: "krypton", name: "Krypton" },
    CuratedLabelEntry { slug: "starlight", name: "Starlight" },
    CuratedLabelEntry { slug: "embeddium", name: "Embeddium" },
    CuratedLabelEntry { slug: "radium", name: "Radium Reforged" },
    CuratedLabelEntry { slug: "canary", name: "Canary" },
    CuratedLabelEntry { slug: "starlight-forge", name: "Starlight (Forge)" },
    CuratedLabelEntry { slug: "saturn", name: "Saturn" },
    CuratedLabelEntry { slug: "memoryleakfix", name: "MemoryLeakFix" },
    CuratedLabelEntry { slug: "ai-improvements", name: "AI Improvements" },
    CuratedLabelEntry { slug: "noisium", name: "Noisium" },
    CuratedLabelEntry { slug: "c2me-fabric", name: "C2ME" },
    CuratedLabelEntry { slug: "bobby", name: "Bobby" },
    CuratedLabelEntry { slug: "distanthorizons", name: "Distant Horizons" },
    CuratedLabelEntry { slug: "iris", name: "Iris Shaders" },
    CuratedLabelEntry { slug: "fresh-animations", name: "Fresh Animations" },
    CuratedLabelEntry { slug: "bare-bones", name: "Bare Bones" },
];

#[derive(Debug, Clone, Deserialize)]
struct ModrinthVersion {
    #[serde(default)]
    project_id: String,
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    version_type: String,
    files: Vec<ModrinthFile>,
    #[serde(default)]
    dependencies: Vec<ModrinthDependency>,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthDependency {
    project_id: Option<String>,
    version_id: Option<String>,
    dependency_type: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthFile {
    hashes: ModrinthHashes,
    url: String,
    filename: String,
    primary: bool,
    size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthHashes {
    sha1: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingModrinthTarget {
    Project {
        slug_or_id: String,
        display_label: String,
        known_slug: Option<String>,
    },
    Version(String),
}

#[must_use]
pub fn preset_mod_list(preset: PerformancePreset) -> &'static [(&'static str, &'static str)] {
    match preset {
        PerformancePreset::FpsPure => FPS_PURE_STACK_MODS,
        PerformancePreset::DistantHorizons => DISTANT_HORIZONS_MOD,
        PerformancePreset::C2meChunkAccel => C2ME_CHUNK_ACCEL_MOD,
        PerformancePreset::BobbyMultiplayer => BOBBY_MULTIPLAYER_MOD,
    }
}

#[must_use]
fn normalize_identifier(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

#[must_use]
fn strip_loader_suffix(slug: &str) -> &str {
    let lower_trimmed = slug.trim();
    for suffix in ["-fabric", "-forge", "-neoforge", "_fabric", "_forge"] {
        if let Some(stripped) = lower_trimmed.strip_suffix(suffix) {
            return stripped;
        }
    }
    lower_trimmed
}

#[must_use]
fn filename_matches_slug_strict(file_name: &str, slug: &str) -> bool {
    let lower = file_name.to_lowercase();
    let stem = lower
        .strip_suffix(".jar.disabled")
        .or_else(|| lower.strip_suffix(".jar"))
        .or_else(|| lower.strip_suffix(".zip.disabled"))
        .or_else(|| lower.strip_suffix(".zip"))
        .unwrap_or(&lower);

    let slug_low = slug.trim().to_lowercase();
    let slug_base = strip_loader_suffix(&slug_low).to_string();

    for candidate in [&slug_low, &slug_base] {
        if candidate.is_empty() {
            continue;
        }
        if stem == candidate {
            return true;
        }
        if let Some(rest) = stem.strip_prefix(candidate.as_str()) {
            // Accept only version/loader delimiters like "-fabric-0.6", "-mc1.21", "-1.2", "_v2", "+1.21"
            // Reject companion mods like "sodium-extra" where the next segment is an unrelated word.
            if let Some(after_sep) = rest
                .strip_prefix('-')
                .or_else(|| rest.strip_prefix('_'))
                .or_else(|| rest.strip_prefix('+'))
                .or_else(|| rest.strip_prefix('.'))
            {
                let starts_with_version_or_loader = after_sep
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit())
                    || after_sep.starts_with("mc")
                    || after_sep.starts_with("fabric")
                    || after_sep.starts_with("forge")
                    || after_sep.starts_with("neoforge")
                    || after_sep.starts_with('v')
                        && after_sep.chars().nth(1).is_some_and(|c| c.is_ascii_digit());
                if starts_with_version_or_loader {
                    return true;
                }
            }
        }
    }

    false
}

#[must_use]
pub fn is_project_installed(
    project_id: Option<&str>,
    slug: &str,
    items: &[ContentItem],
) -> bool {
    let norm_slug = normalize_identifier(slug);
    let norm_base = normalize_identifier(strip_loader_suffix(&slug.to_lowercase()));

    items.iter().any(|item| {
        if let Some(pid) = project_id.filter(|p| !p.is_empty()) {
            if item.project_id.as_deref() == Some(pid) {
                return true;
            }
        }

        if let Some(item_slug) = item.slug.as_deref().filter(|s| !s.is_empty()) {
            let n = normalize_identifier(item_slug);
            if n == norm_slug || (!norm_base.is_empty() && n == norm_base) {
                return true;
            }
        }

        if let Some(mod_id) = item.mod_id.as_deref().filter(|s| !s.is_empty()) {
            let n = normalize_identifier(mod_id);
            if n == norm_slug || (!norm_base.is_empty() && n == norm_base) {
                return true;
            }
            // Item has an authoritative mod_id from fabric.mod.json and it did NOT match:
            // never fall back to filename substring heuristics (prevents sodium vs sodium-extra).
            return false;
        }

        if item.project_id.is_some() || item.slug.is_some() {
            return false;
        }

        filename_matches_slug_strict(&item.file_name, slug)
    })
}

#[must_use]
fn select_preferred_version(versions: Vec<ModrinthVersion>) -> Option<ModrinthVersion> {
    if versions.is_empty() {
        return None;
    }
    if let Some(pos) = versions
        .iter()
        .position(|v| v.version_type.eq_ignore_ascii_case("release"))
    {
        return versions.into_iter().nth(pos);
    }
    if let Some(pos) = versions
        .iter()
        .position(|v| v.version_type.eq_ignore_ascii_case("beta"))
    {
        return versions.into_iter().nth(pos);
    }
    versions.into_iter().next()
}

fn find_incompatible_conflict(
    deps: &[ModrinthDependency],
    active_installed: &HashMap<String, String>,
) -> Option<String> {
    for dep in deps {
        if dep.dependency_type != "incompatible" {
            continue;
        }
        if let Some(pid) = dep.project_id.as_deref().filter(|s| !s.is_empty()) {
            if let Some(conflict_name) = active_installed.get(pid) {
                return Some(conflict_name.clone());
            }
        }
    }
    None
}

fn extract_required_dependencies(deps: &[ModrinthDependency]) -> Vec<PendingModrinthTarget> {
    let mut out = Vec::new();
    for dep in deps {
        if dep.dependency_type != "required" {
            continue;
        }
        if let Some(ver_id) = dep.version_id.as_deref().filter(|s| !s.is_empty()) {
            out.push(PendingModrinthTarget::Version(ver_id.to_string()));
        } else if let Some(proj_id) = dep.project_id.as_deref().filter(|s| !s.is_empty()) {
            out.push(PendingModrinthTarget::Project {
                slug_or_id: proj_id.to_string(),
                display_label: format!("Dependency ({proj_id})"),
                known_slug: None,
            });
        }
    }
    out
}

fn validate_file_name(file_name: &str) -> AppResult<()> {
    if file_name.is_empty()
        || file_name.contains("..")
        || file_name.contains('/')
        || file_name.contains('\\')
    {
        return Err(AppError::ContentError(format!(
            "Invalid content filename: '{file_name}'"
        )));
    }
    Ok(())
}

fn content_dir(paths: &LauncherPaths, profile_id: &str, kind: ContentKind) -> PathBuf {
    match kind {
        ContentKind::Mod => paths.instance_mods_dir(profile_id),
        ContentKind::ResourcePack => paths.instance_resourcepacks_dir(profile_id),
        ContentKind::Shader => paths.instance_shaderpacks_dir(profile_id),
    }
}

fn is_valid_extension_for_kind(file_name: &str, kind: ContentKind) -> bool {
    let lower = file_name.to_lowercase();
    match kind {
        ContentKind::Mod => lower.ends_with(".jar") || lower.ends_with(".jar.disabled"),
        ContentKind::ResourcePack | ContentKind::Shader => {
            lower.ends_with(".zip") || lower.ends_with(".zip.disabled")
        }
    }
}

fn parse_content_entry(
    file_name: &str,
    kind: ContentKind,
    size_bytes: u64,
    indexed: Option<&ContentIndexEntry>,
    resolved_icon_url: Option<String>,
    mc_version: Option<&str>,
) -> Option<ContentItem> {
    let active_ext = match kind {
        ContentKind::Mod => ".jar",
        ContentKind::ResourcePack | ContentKind::Shader => ".zip",
    };
    let disabled_ext = match kind {
        ContentKind::Mod => ".jar.disabled",
        ContentKind::ResourcePack | ContentKind::Shader => ".zip.disabled",
    };

    let (stem, enabled) = if let Some(stem) = file_name.strip_suffix(active_ext) {
        (stem, true)
    } else if let Some(stem) = file_name.strip_suffix(disabled_ext) {
        (stem, false)
    } else {
        return None;
    };

    let raw_display = indexed
        .and_then(|e| e.display_name.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| stem.to_string());
    let cleaned_display = strip_mc_formatting_codes(&raw_display);
    let display_name = if cleaned_display.is_empty() {
        stem.to_string()
    } else {
        cleaned_display
    };

    let fallback_modrinth = indexed.and_then(|e| sanitize_modrinth_icon_url(e.icon_url.clone()));
    let metadata_warning = indexed.and_then(|e| e.metadata_warning.clone());
    let optifine_warning = if kind == ContentKind::ResourcePack {
        indexed.and_then(|e| build_optifine_warning(&e.optifine_features))
    } else {
        None
    };

    let mut pack_compat_warning = None;
    let mut pack_can_adapt = false;
    if kind == ContentKind::ResourcePack && metadata_warning.is_none() {
        if let (Some(ver), Some(entry)) = (mc_version, indexed) {
            if let (Some(expected_fmt), Some(min_f), Some(max_f)) = (
                mc_version_to_resource_pack_format(ver),
                entry.pack_min_format,
                entry.pack_max_format,
            ) {
                if expected_fmt < min_f || expected_fmt > max_f {
                    let hint = if min_f == max_f {
                        pack_format_to_mc_hint(max_f).to_string()
                    } else {
                        format!(
                            "{}–{}",
                            pack_format_to_mc_hint(min_f),
                            pack_format_to_mc_hint(max_f)
                        )
                    };
                    pack_compat_warning = Some(format!("Formato MC {hint} (instancia {ver})"));
                    pack_can_adapt = true;
                }
            }
        }
    }

    Some(ContentItem {
        file_name: file_name.to_string(),
        display_name,
        enabled,
        size_bytes,
        kind,
        version: indexed.and_then(|e| e.version.clone()),
        mod_id: indexed.and_then(|e| e.mod_id.clone()),
        slug: indexed.and_then(|e| e.slug.clone()),
        project_id: indexed.and_then(|e| e.project_id.clone()),
        icon_url: resolved_icon_url.or(fallback_modrinth),
        metadata_warning,
        description: indexed.and_then(|e| e.description.clone()),
        required_by: Vec::new(),
        pack_compat_warning,
        pack_can_adapt,
        optifine_warning,
    })
}

fn populate_mod_required_by(items: &mut [ContentItem], index: &InstanceContentIndex) {
    // Build a lookup of active (enabled) mods and the normalized IDs they depend on
    let mut active_deps: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut active_by_project_id: HashMap<String, String> = HashMap::new();

    for item in items.iter() {
        if !item.enabled {
            continue;
        }
        if let Some(pid) = item.project_id.as_deref().filter(|s| !s.is_empty()) {
            active_by_project_id.insert(pid.to_string(), item.display_name.clone());
        }
        let deps = index
            .find_by_file(ContentKind::Mod, &item.file_name)
            .map(|e| e.depends_on.clone())
            .unwrap_or_default();
        if !deps.is_empty() {
            active_deps.push((item.file_name.clone(), item.display_name.clone(), deps));
        }
    }

    for item in items.iter_mut() {
        let mut target_keys: HashSet<String> = HashSet::new();
        if let Some(mid) = item.mod_id.as_deref().filter(|s| !s.is_empty()) {
            target_keys.insert(normalize_mod_dep_id(mid));
        }
        if let Some(slug) = item.slug.as_deref().filter(|s| !s.is_empty()) {
            target_keys.insert(normalize_mod_dep_id(slug));
            target_keys.insert(normalize_mod_dep_id(strip_loader_suffix(&slug.to_lowercase())));
        }

        let mut req_names: Vec<String> = Vec::new();
        if !target_keys.is_empty() {
            for (dep_file, dep_name, deps) in &active_deps {
                if dep_file == &item.file_name {
                    continue;
                }
                if deps.iter().any(|d| target_keys.contains(d)) && !req_names.contains(dep_name) {
                    req_names.push(dep_name.clone());
                }
            }
        }

        // Also include Modrinth-tracked reverse dependencies when the parent mod is still active
        if let Some(entry) = index.find_by_file(ContentKind::Mod, &item.file_name) {
            for parent_pid in &entry.required_by_projects {
                if let Some(parent_name) = active_by_project_id.get(parent_pid) {
                    if parent_name != &item.display_name && !req_names.contains(parent_name) {
                        req_names.push(parent_name.clone());
                    }
                }
            }
        }

        req_names.sort_by_key(|a| a.to_lowercase());
        item.required_by = req_names;
    }
}

async fn remove_orphan_icon_file(icons_dir: &Path, index: &InstanceContentIndex, cache_file: &str) {
    if cache_file.is_empty()
        || cache_file.contains("..")
        || cache_file.contains('/')
        || cache_file.contains('\\')
        || index.is_icon_cache_referenced(cache_file)
    {
        return;
    }
    let path = icons_dir.join(cache_file);
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&path).await;
    }
}

async fn list_instance_content_internal(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    include_icons: bool,
    mc_version: Option<&str>,
) -> AppResult<Vec<ContentItem>> {
    validate_profile_id(profile_id)?;
    paths.ensure_instance_dirs(profile_id).await?;
    let dir = content_dir(paths, profile_id, kind);
    let icons_dir = paths.instance_content_icons_dir(profile_id);
    let index_path = paths.instance_content_index_path(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;
    let mut index_dirty = false;

    let mut entries = tokio::fs::read_dir(&dir).await?;
    let mut raw_files: Vec<(String, u64)> = Vec::new();
    let mut present_names: HashSet<String> = HashSet::new();

    while let Some(entry) = entries.next_entry().await? {
        let meta = entry.metadata().await?;
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_internal_launcher_file(kind, &name) {
            continue;
        }
        if is_valid_extension_for_kind(&name, kind) {
            present_names.insert(name.clone());
            raw_files.push((name, meta.len()));
        }
    }

    // Prune stale index entries for files deleted externally on disk and clean orphan icons
    let removed_cache_files: Vec<String> = index
        .entries
        .iter()
        .filter(|e| e.kind == kind && !present_names.contains(&e.file_name))
        .filter_map(|e| e.icon_cache_file.clone())
        .collect();

    let before_len = index.entries.len();
    index
        .entries
        .retain(|e| e.kind != kind || present_names.contains(&e.file_name));
    if index.entries.len() != before_len {
        index_dirty = true;
        for cache_file in removed_cache_files {
            remove_orphan_icon_file(&icons_dir, &index, &cache_file).await;
        }
    }

    // Batch-inspect new, resized, or un-checked archives inside a single spawn_blocking call
    let mut to_inspect: Vec<(String, PathBuf, u64)> = Vec::new();
    for (name, size) in &raw_files {
        let needs_inspect = match index.find_by_file(kind, name) {
            None => true,
            Some(entry) => {
                let size_mismatch = entry.cached_size != *size;
                let missing_mod_meta = kind == ContentKind::Mod
                    && entry.mod_id.is_none()
                    && entry.display_name.is_none()
                    && !entry.icon_checked;
                let missing_cached_png = if let Some(ref cache_file) = entry.icon_cache_file {
                    !tokio::fs::try_exists(icons_dir.join(cache_file))
                        .await
                        .unwrap_or(false)
                } else {
                    false
                };
                let missing_pack_meta =
                    kind == ContentKind::ResourcePack && !entry.metadata_checked;
                size_mismatch
                    || !entry.icon_checked
                    || !entry.details_checked
                    || missing_mod_meta
                    || missing_cached_png
                    || missing_pack_meta
            }
        };
        if needs_inspect {
            to_inspect.push((name.clone(), dir.join(name), *size));
        }
    }

    let mut resolved_icon_urls: HashMap<String, String> = HashMap::new();

    if !to_inspect.is_empty() {
        let icons_dir_clone = icons_dir.clone();
        let scanned = tokio::task::spawn_blocking(move || {
            to_inspect
                .into_iter()
                .map(|(name, path, size)| {
                    let info = inspect_archive_blocking(&path, kind);
                    let (cache_file, data_url) = if let Some(ref png_bytes) = info.icon_png {
                        let target_name = icon_cache_filename(kind, &name);
                        let saved =
                            write_cached_icon_blocking(&icons_dir_clone, &target_name, png_bytes);
                        let encoded = if include_icons {
                            Some(encode_png_data_url(png_bytes))
                        } else {
                            None
                        };
                        (saved, encoded)
                    } else {
                        (None, None)
                    };
                    (name, size, info, cache_file, data_url)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|err| AppError::ContentError(format!("Archive metadata/icon scan failed: {err}")))?;

        for (name, size, info, cache_file, data_url) in scanned {
            if let Some(url) = data_url {
                resolved_icon_urls.insert(name.clone(), url);
            }
            index.upsert(ContentIndexEntry {
                kind,
                file_name: name,
                project_id: None,
                slug: None,
                mod_id: info.mod_id,
                display_name: info.display_name,
                version: info.version,
                cached_size: size,
                icon_url: None,
                icon_cache_file: cache_file,
                icon_checked: true,
                metadata_warning: info.metadata_warning,
                metadata_checked: true,
                description: info.description,
                depends_on: info.depends_on,
                required_by_projects: Vec::new(),
                optifine_features: info.optifine_features,
                pack_min_format: info.pack_min_format,
                pack_max_format: info.pack_max_format,
                details_checked: true,
            });
            index_dirty = true;
        }
    }

    if index_dirty {
        let _ = index.save_atomic(&index_path).await;
    }

    // Batch-load already cached local PNG thumbnails for UI rendering
    if include_icons {
        let pending_icon_reads: Vec<(String, String)> = raw_files
            .iter()
            .filter(|(name, _)| !resolved_icon_urls.contains_key(name))
            .filter_map(|(name, _)| {
                let cache_file = index
                    .find_by_file(kind, name)
                    .and_then(|e| e.icon_cache_file.clone())?;
                Some((name.clone(), cache_file))
            })
            .collect();

        if !pending_icon_reads.is_empty() {
            let icons_dir_clone = icons_dir.clone();
            let loaded = tokio::task::spawn_blocking(move || {
                pending_icon_reads
                    .into_iter()
                    .filter_map(|(name, cache_file)| {
                        let url =
                            read_cached_icon_data_url_blocking(&icons_dir_clone, &cache_file)?;
                        Some((name, url))
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .map_err(|err| AppError::ContentError(format!("Icon cache read failed: {err}")))?;

            for (name, url) in loaded {
                resolved_icon_urls.insert(name, url);
            }
        }
    }

    let mut items: Vec<ContentItem> = raw_files
        .into_iter()
        .filter_map(|(name, size)| {
            let indexed = index.find_by_file(kind, &name);
            let local_icon = resolved_icon_urls.remove(&name);
            parse_content_entry(&name, kind, size, indexed, local_icon, mc_version)
        })
        .collect();

    if kind == ContentKind::Mod {
        populate_mod_required_by(&mut items, &index);
    }

    items.sort_by_key(|a| a.display_name.to_lowercase());
    Ok(items)
}

pub async fn list_instance_content_for_version(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    mc_version: Option<&str>,
) -> AppResult<Vec<ContentItem>> {
    list_instance_content_internal(paths, profile_id, kind, true, mc_version).await
}

pub async fn list_instance_content(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
) -> AppResult<Vec<ContentItem>> {
    list_instance_content_internal(paths, profile_id, kind, true, None).await
}

pub async fn toggle_content_item(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    file_name: &str,
    enable: bool,
) -> AppResult<ContentItem> {
    validate_profile_id(profile_id)?;
    validate_file_name(file_name)?;
    let dir = content_dir(paths, profile_id, kind);
    let src_path = dir.join(file_name);

    if !tokio::fs::try_exists(&src_path).await? {
        return Err(AppError::ContentError(format!(
            "Content file '{file_name}' not found"
        )));
    }

    let target_name = if enable {
        file_name
            .strip_suffix(".disabled")
            .unwrap_or(file_name)
            .to_string()
    } else if file_name.ends_with(".disabled") {
        file_name.to_string()
    } else {
        format!("{file_name}.disabled")
    };

    let dst_path = dir.join(&target_name);
    if src_path != dst_path {
        tokio::fs::rename(&src_path, &dst_path).await?;
    }

    // Keep .content_index.json synchronized across .disabled renames (preserves icon_url, icon_cache_file & icon_checked)
    let index_path = paths.instance_content_index_path(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;
    if src_path != dst_path && index.rename_file(kind, file_name, &target_name) {
        let _ = index.save_atomic(&index_path).await;
    }

    let meta = tokio::fs::metadata(&dst_path).await?;
    let indexed = index.find_by_file(kind, &target_name);
    let local_icon = if let Some(cache_file) = indexed.and_then(|e| e.icon_cache_file.clone()) {
        let icons_dir = paths.instance_content_icons_dir(profile_id);
        tokio::task::spawn_blocking(move || {
            read_cached_icon_data_url_blocking(&icons_dir, &cache_file)
        })
        .await
        .ok()
        .flatten()
    } else {
        None
    };

    parse_content_entry(&target_name, kind, meta.len(), indexed, local_icon, None).ok_or_else(|| {
        AppError::ContentError(format!("Unsupported content extension for '{target_name}'"))
    })
}

pub async fn delete_content_item(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    file_name: &str,
) -> AppResult<()> {
    validate_profile_id(profile_id)?;
    validate_file_name(file_name)?;
    let dir = content_dir(paths, profile_id, kind);
    let target_path = dir.join(file_name);

    if !tokio::fs::try_exists(&target_path).await? {
        return Err(AppError::ContentError(format!(
            "Content file '{file_name}' not found"
        )));
    }

    tokio::fs::remove_file(&target_path).await?;

    let index_path = paths.instance_content_index_path(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;
    let cached_icon = index
        .find_by_file(kind, file_name)
        .and_then(|e| e.icon_cache_file.clone());

    if index.remove_file(kind, file_name) {
        let _ = index.save_atomic(&index_path).await;
    }
    if let Some(cache_file) = cached_icon {
        let icons_dir = paths.instance_content_icons_dir(profile_id);
        remove_orphan_icon_file(&icons_dir, &index, &cache_file).await;
    }

    Ok(())
}

async fn finalize_imported_item(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    file_name: &str,
    dst_path: &Path,
) -> AppResult<ContentItem> {
    let meta = tokio::fs::metadata(dst_path).await?;
    let size = meta.len();
    let index_path = paths.instance_content_index_path(profile_id);
    let icons_dir = paths.instance_content_icons_dir(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;

    let p_clone = dst_path.to_path_buf();
    let icons_dir_clone = icons_dir.clone();
    let file_name_owned = file_name.to_string();
    let scanned = tokio::task::spawn_blocking(move || {
        let info = inspect_archive_blocking(&p_clone, kind);
        let (cache_file, data_url) = if let Some(ref png_bytes) = info.icon_png {
            let target_name = icon_cache_filename(kind, &file_name_owned);
            let saved = write_cached_icon_blocking(&icons_dir_clone, &target_name, png_bytes);
            (saved, Some(encode_png_data_url(png_bytes)))
        } else {
            (None, None)
        };
        (info, cache_file, data_url)
    })
    .await
    .ok();

    let mut local_icon = None;
    if let Some((info, cache_file, data_url)) = scanned {
        local_icon = data_url;
        index.upsert(ContentIndexEntry {
            kind,
            file_name: file_name.to_string(),
            project_id: None,
            slug: None,
            mod_id: info.mod_id,
            display_name: info.display_name,
            version: info.version,
            cached_size: size,
            icon_url: None,
            icon_cache_file: cache_file,
            icon_checked: true,
            metadata_warning: info.metadata_warning,
            metadata_checked: true,
            description: info.description,
            depends_on: info.depends_on,
            required_by_projects: Vec::new(),
            optifine_features: info.optifine_features,
            pack_min_format: info.pack_min_format,
            pack_max_format: info.pack_max_format,
            details_checked: true,
        });
        let _ = index.save_atomic(&index_path).await;
    }

    let indexed = index.find_by_file(kind, file_name);
    parse_content_entry(file_name, kind, size, indexed, local_icon, None).ok_or_else(|| {
        AppError::ContentError(format!("Failed to parse imported item '{file_name}'"))
    })
}

fn is_zip_filename(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    lower.ends_with(".zip") || lower.ends_with(".zip.disabled")
}

#[must_use]
fn classify_zip_archive<R: Read + std::io::Seek>(
    archive: &zip::ZipArchive<R>,
    fallback: ContentKind,
) -> ContentKind {
    let mut has_pack_mcmeta = false;
    for raw_name in archive.file_names() {
        let norm = raw_name.replace('\\', "/").to_lowercase();
        let trimmed = norm.trim_start_matches('/');
        if trimmed == "shaders"
            || trimmed.starts_with("shaders/")
            || trimmed.contains("/shaders/")
        {
            return ContentKind::Shader;
        }
        if trimmed == "pack.mcmeta" || trimmed.ends_with("/pack.mcmeta") {
            has_pack_mcmeta = true;
        }
    }
    if has_pack_mcmeta {
        ContentKind::ResourcePack
    } else {
        fallback
    }
}

#[must_use]
pub fn classify_zip_file_blocking(path: &Path) -> ContentKind {
    let Ok(file) = File::open(path) else {
        return ContentKind::ResourcePack;
    };
    let Ok(archive) = zip::ZipArchive::new(file) else {
        return ContentKind::ResourcePack;
    };
    classify_zip_archive(&archive, ContentKind::ResourcePack)
}

#[must_use]
pub fn classify_zip_bytes_blocking(bytes: &[u8]) -> ContentKind {
    let cursor = std::io::Cursor::new(bytes);
    let Ok(archive) = zip::ZipArchive::new(cursor) else {
        return ContentKind::ResourcePack;
    };
    classify_zip_archive(&archive, ContentKind::ResourcePack)
}

pub async fn import_content_file_with_options(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    source_path: &Path,
    auto_classify_zip: bool,
) -> AppResult<ContentItem> {
    validate_profile_id(profile_id)?;
    paths.ensure_instance_dirs(profile_id).await?;

    let file_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::ContentError("Nombre de archivo no válido".to_string()))?;
    validate_file_name(file_name)?;

    let effective_kind = if auto_classify_zip && is_zip_filename(file_name) {
        let src_clone = source_path.to_path_buf();
        tokio::task::spawn_blocking(move || classify_zip_file_blocking(&src_clone))
            .await
            .unwrap_or(ContentKind::ResourcePack)
    } else {
        kind
    };

    if !is_valid_extension_for_kind(file_name, effective_kind) {
        return Err(AppError::ContentError(format!(
            "El archivo '{file_name}' no tiene una extensión compatible"
        )));
    }

    let dst_path = content_dir(paths, profile_id, effective_kind).join(file_name);
    tokio::fs::copy(source_path, &dst_path).await?;
    finalize_imported_item(paths, profile_id, effective_kind, file_name, &dst_path).await
}

pub async fn import_content_file(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    source_path: &Path,
) -> AppResult<ContentItem> {
    import_content_file_with_options(paths, profile_id, kind, source_path, false).await
}

pub async fn import_content_bytes_with_options(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    file_name: &str,
    bytes: Vec<u8>,
    auto_classify_zip: bool,
) -> AppResult<ContentItem> {
    validate_profile_id(profile_id)?;
    validate_file_name(file_name)?;
    paths.ensure_instance_dirs(profile_id).await?;

    let (effective_kind, bytes) = if auto_classify_zip && is_zip_filename(file_name) {
        tokio::task::spawn_blocking(move || {
            let detected = classify_zip_bytes_blocking(&bytes);
            (detected, bytes)
        })
        .await
        .map_err(|err| AppError::ContentError(format!("No se pudo inspeccionar el archivo ZIP: {err}")))?
    } else {
        (kind, bytes)
    };

    if !is_valid_extension_for_kind(file_name, effective_kind) {
        return Err(AppError::ContentError(format!(
            "El archivo '{file_name}' no tiene una extensión compatible"
        )));
    }

    let dst_path = content_dir(paths, profile_id, effective_kind).join(file_name);
    tokio::fs::write(&dst_path, &bytes).await?;
    finalize_imported_item(paths, profile_id, effective_kind, file_name, &dst_path).await
}

pub async fn import_content_bytes(
    paths: &LauncherPaths,
    profile_id: &str,
    kind: ContentKind,
    file_name: &str,
    bytes: &[u8],
) -> AppResult<ContentItem> {
    import_content_bytes_with_options(paths, profile_id, kind, file_name, bytes.to_vec(), false)
        .await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthSearchResult {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub compatible: bool,
    pub compatibility_note: Option<String>,
    pub installed: bool,
    pub kind: ContentKind,
    #[serde(default)]
    pub performance_warning: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ModrinthSearchResponse {
    hits: Vec<ModrinthSearchHit>,
}

#[derive(Debug, Deserialize)]
struct ModrinthSearchHit {
    #[serde(default)]
    project_id: String,
    slug: String,
    title: String,
    description: String,
    icon_url: Option<String>,
    downloads: u64,
    #[serde(default)]
    categories: Vec<String>,
}

#[must_use]
pub fn normalize_modrinth_query(raw: &str) -> String {
    raw.replace('&', " and ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
fn normalize_modrinth_sort(sort: Option<&str>, default_sort: &'static str) -> &'static str {
    match sort.unwrap_or(default_sort) {
        "downloads" => "downloads",
        "relevance" => "relevance",
        "newest" => "newest",
        "updated" => "updated",
        _ => default_sort,
    }
}

#[must_use]
pub fn compute_performance_warning(
    kind: ContentKind,
    slug: &str,
    title: &str,
    categories: &[String],
) -> Option<String> {
    if kind == ContentKind::Shader || slug.eq_ignore_ascii_case("iris") {
        return Some("Puede reducir los FPS (Shaders)".to_string());
    }

    if kind == ContentKind::ResourcePack {
        let high_res_tokens = ["128x", "256x", "512x", "1024x"];
        let title_low = title.to_lowercase();
        let slug_low = slug.to_lowercase();
        let has_high_res = high_res_tokens.iter().any(|tok| {
            title_low.contains(tok)
                || slug_low.contains(tok)
                || categories
                    .iter()
                    .any(|c| c.to_lowercase().contains(tok))
        });
        if has_high_res {
            return Some("Alta resolución (≥128x): requiere más memoria gráfica".to_string());
        }
    }

    None
}

fn hit_to_result(
    hit: ModrinthSearchHit,
    kind: ContentKind,
    installed_items: &[ContentItem],
    compatible: bool,
    compatibility_note: Option<String>,
) -> ModrinthSearchResult {
    let pid_opt = (!hit.project_id.is_empty()).then_some(hit.project_id.as_str());
    let installed = is_project_installed(pid_opt, &hit.slug, installed_items);
    let performance_warning =
        compute_performance_warning(kind, &hit.slug, &hit.title, &hit.categories);
    ModrinthSearchResult {
        slug: hit.slug,
        title: hit.title,
        description: hit.description,
        icon_url: hit.icon_url.filter(|u| !u.trim().is_empty()),
        downloads: hit.downloads,
        categories: hit.categories,
        compatible,
        compatibility_note,
        installed,
        kind,
        performance_warning,
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn search_modrinth_catalog(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    profile_id: &str,
    query: &str,
    mc_version: &str,
    loader: &str,
    kind: ContentKind,
    offset: u32,
    sort: Option<&str>,
) -> AppResult<Vec<ModrinthSearchResult>> {
    let installed_items = list_instance_content_internal(paths, profile_id, kind, false, None).await?;
    let clean_query = normalize_modrinth_query(query);
    let sort_index = normalize_modrinth_sort(sort, "relevance");
    let offset_str = offset.to_string();

    let project_type = match kind {
        ContentKind::Mod => "mod",
        ContentKind::ResourcePack => "resourcepack",
        ContentKind::Shader => "shader",
    };

    let loader_norm = if loader == "neo_forge" {
        "neoforge"
    } else {
        loader
    };

    let mut strict_facets = vec![vec![format!("project_type:{project_type}")]];
    match kind {
        ContentKind::Mod => {
            strict_facets.push(vec![format!("versions:{mc_version}")]);
            if !loader_norm.is_empty() && loader_norm != "vanilla" {
                strict_facets.push(vec![format!("categories:{loader_norm}")]);
            }
        }
        ContentKind::ResourcePack => {
            strict_facets.push(vec![format!("versions:{mc_version}")]);
        }
        ContentKind::Shader => {
            strict_facets.push(vec!["categories:iris".to_string()]);
            strict_facets.push(vec![format!("versions:{mc_version}")]);
        }
    }

    let strict_facets_json = serde_json::to_string(&strict_facets)?;
    let strict_resp: ModrinthSearchResponse = client
        .get("https://api.modrinth.com/v2/search")
        .query(&[
            ("query", clean_query.as_str()),
            ("facets", strict_facets_json.as_str()),
            ("index", sort_index),
            ("limit", "12"),
            ("offset", offset_str.as_str()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut seen_slugs: HashSet<String> = HashSet::new();
    let mut results: Vec<ModrinthSearchResult> = strict_resp
        .hits
        .into_iter()
        .filter(|h| seen_slugs.insert(h.slug.clone()))
        .map(|h| hit_to_result(h, kind, &installed_items, true, None))
        .collect();

    // Intelligent fallback on first page if strict search returns < 3 hits
    if offset == 0 && results.len() < 3 && !clean_query.is_empty() {
        let relaxed_facets_vec = if kind == ContentKind::Shader {
            vec![
                vec!["project_type:shader".to_string()],
                vec!["categories:iris".to_string()],
            ]
        } else {
            vec![vec![format!("project_type:{project_type}")]]
        };
        let relaxed_facets = serde_json::to_string(&relaxed_facets_vec)?;
        let relaxed_resp: ModrinthSearchResponse = client
            .get("https://api.modrinth.com/v2/search")
            .query(&[
                ("query", clean_query.as_str()),
                ("facets", relaxed_facets.as_str()),
                ("index", sort_index),
                ("limit", "12"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let loader_display = match loader_norm {
            "fabric" => "Fabric",
            "forge" => "Forge",
            "neoforge" => "NeoForge",
            _ => "Vanilla",
        };
        let (fallback_compat, note) = match kind {
            ContentKind::Mod => (
                false,
                Some(format!("Incompatible con {loader_display} {mc_version}")),
            ),
            ContentKind::ResourcePack => (
                false,
                Some(format!("Sin versión oficial para MC {mc_version}")),
            ),
            // Iris shaders are generally version-agnostic across MC releases
            ContentKind::Shader => (true, None),
        };

        for hit in relaxed_resp.hits {
            if seen_slugs.insert(hit.slug.clone()) {
                results.push(hit_to_result(
                    hit,
                    kind,
                    &installed_items,
                    fallback_compat,
                    note.clone(),
                ));
            }
            if results.len() >= 12 {
                break;
            }
        }
    }

    Ok(results)
}

#[allow(clippy::too_many_arguments)]
pub async fn get_dynamic_recommendations(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    profile_id: &str,
    mc_version: &str,
    loader: &str,
    category: &str,
    kind: ContentKind,
    offset: u32,
    sort: Option<&str>,
) -> AppResult<Vec<ModrinthSearchResult>> {
    let installed_items = list_instance_content_internal(paths, profile_id, kind, false, None).await?;
    let sort_index = normalize_modrinth_sort(sort, "downloads");
    let offset_str = offset.to_string();

    let project_type = match kind {
        ContentKind::Mod => "mod",
        ContentKind::ResourcePack => "resourcepack",
        ContentKind::Shader => "shader",
    };

    let loader_norm = if loader == "neo_forge" {
        "neoforge"
    } else {
        loader
    };

    let mut facets = vec![vec![format!("project_type:{project_type}")]];
    match kind {
        ContentKind::Mod => {
            facets.push(vec![format!("versions:{mc_version}")]);
            if !loader_norm.is_empty() && loader_norm != "vanilla" {
                facets.push(vec![format!("categories:{loader_norm}")]);
            }
        }
        ContentKind::ResourcePack => {
            facets.push(vec![format!("versions:{mc_version}")]);
        }
        ContentKind::Shader => {
            facets.push(vec!["categories:iris".to_string()]);
        }
    }

    let category_facets: Option<Vec<String>> = match category {
        "performance" => Some(vec!["categories:optimization".to_string()]),
        "visual" => Some(vec![
            "categories:decoration".to_string(),
            "categories:atmosphere".to_string(),
        ]),
        "qol" => Some(vec!["categories:utility".to_string()]),
        "world" => Some(vec![
            "categories:worldgen".to_string(),
            "categories:adventure".to_string(),
        ]),
        _ => None,
    };

    if kind == ContentKind::Mod {
        if let Some(cat_facet) = category_facets {
            facets.push(cat_facet);
        }
    }

    let facets_json = serde_json::to_string(&facets)?;
    let resp: ModrinthSearchResponse = client
        .get("https://api.modrinth.com/v2/search")
        .query(&[
            ("facets", facets_json.as_str()),
            ("index", sort_index),
            ("limit", "20"),
            ("offset", offset_str.as_str()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let filtered: Vec<ModrinthSearchResult> = resp
        .hits
        .into_iter()
        .filter(|hit| {
            let pid_opt = (!hit.project_id.is_empty()).then_some(hit.project_id.as_str());
            !is_project_installed(pid_opt, &hit.slug, &installed_items)
        })
        .take(10)
        .map(|hit| hit_to_result(hit, kind, &installed_items, true, None))
        .collect();

    Ok(filtered)
}

async fn fetch_modrinth_project_versions(
    client: &reqwest::Client,
    slug_or_id: &str,
    mc_version: &str,
    loader_norm: &str,
    kind: ContentKind,
) -> AppResult<Vec<ModrinthVersion>> {
    let urls: Vec<String> = match kind {
        ContentKind::Mod => {
            if !loader_norm.is_empty() && loader_norm != "vanilla" {
                vec![format!(
                    "https://api.modrinth.com/v2/project/{slug_or_id}/version?loaders=%5B%22{loader_norm}%22%5D&game_versions=%5B%22{mc_version}%22%5D"
                )]
            } else {
                vec![format!(
                    "https://api.modrinth.com/v2/project/{slug_or_id}/version?game_versions=%5B%22{mc_version}%22%5D"
                )]
            }
        }
        ContentKind::ResourcePack => vec![format!(
            "https://api.modrinth.com/v2/project/{slug_or_id}/version?game_versions=%5B%22{mc_version}%22%5D"
        )],
        ContentKind::Shader => vec![
            format!(
                "https://api.modrinth.com/v2/project/{slug_or_id}/version?loaders=%5B%22iris%22%5D&game_versions=%5B%22{mc_version}%22%5D"
            ),
            format!(
                "https://api.modrinth.com/v2/project/{slug_or_id}/version?loaders=%5B%22iris%22%5D"
            ),
            format!("https://api.modrinth.com/v2/project/{slug_or_id}/version"),
        ],
    };

    for url in urls {
        let resp = client.get(&url).send().await?;
        if !resp.status().is_success() {
            continue;
        }
        let versions: Vec<ModrinthVersion> = resp.json().await?;
        if !versions.is_empty() {
            return Ok(versions);
        }
    }

    Ok(Vec::new())
}

#[derive(Debug, Deserialize)]
struct ModrinthBatchProject {
    #[serde(default)]
    id: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    icon_url: Option<String>,
}

#[derive(Debug, Clone)]
struct ModrinthBatchProjectMeta {
    slug: Option<String>,
    title: Option<String>,
    description: Option<String>,
    icon_url: Option<String>,
}

/// Best-effort single batch lookup for Modrinth project metadata & icons (`https://cdn.modrinth.com/` only).
/// Skips the network call entirely when `project_ids` is empty and never fails the installation.
async fn fetch_modrinth_projects_meta_batch(
    client: &reqwest::Client,
    project_ids: &[String],
) -> HashMap<String, ModrinthBatchProjectMeta> {
    if project_ids.is_empty() {
        return HashMap::new();
    }
    let Ok(ids_json) = serde_json::to_string(project_ids) else {
        return HashMap::new();
    };
    let Ok(resp) = client
        .get("https://api.modrinth.com/v2/projects")
        .query(&[("ids", ids_json.as_str())])
        .send()
        .await
    else {
        return HashMap::new();
    };
    if !resp.status().is_success() {
        return HashMap::new();
    }
    let Ok(projects) = resp.json::<Vec<ModrinthBatchProject>>().await else {
        return HashMap::new();
    };

    let mut map = HashMap::new();
    for proj in projects {
        if proj.id.is_empty() {
            continue;
        }
        map.insert(
            proj.id,
            ModrinthBatchProjectMeta {
                slug: (!proj.slug.trim().is_empty()).then_some(proj.slug),
                title: (!proj.title.trim().is_empty())
                    .then_some(strip_mc_formatting_codes(&proj.title)),
                description: (!proj.description.trim().is_empty())
                    .then_some(strip_mc_formatting_codes(&proj.description)),
                icon_url: sanitize_modrinth_icon_url(proj.icon_url),
            },
        );
    }
    map
}

#[allow(clippy::too_many_arguments)]
async fn install_modrinth_targets<F>(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    profile_id: &str,
    mc_version: &str,
    loader: &str,
    kind: ContentKind,
    initial_targets: Vec<(String, String)>,
    on_progress: F,
) -> AppResult<Vec<String>>
where
    F: Fn(DownloadProgress) + Send + Sync + 'static,
{
    validate_profile_id(profile_id)?;
    paths.ensure_instance_dirs(profile_id).await?;

    let loader_norm = if loader == "neo_forge" {
        "neoforge"
    } else {
        loader
    };

    let target_dir = content_dir(paths, profile_id, kind);
    let rel_prefix = match kind {
        ContentKind::Mod => format!("instances/{profile_id}/mods"),
        ContentKind::ResourcePack => format!("instances/{profile_id}/resourcepacks"),
        ContentKind::Shader => format!("instances/{profile_id}/shaderpacks"),
    };

    let index_path = paths.instance_content_index_path(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;
    let active_installed_projects = index.active_project_map(kind);

    let mut artifacts = Vec::new();
    let mut installed_names = Vec::new();
    let mut pending_updates: Vec<(ContentIndexEntry, Vec<String>)> = Vec::new();
    let mut queue: VecDeque<PendingModrinthTarget> = initial_targets
        .into_iter()
        .map(|(slug, label)| PendingModrinthTarget::Project {
            slug_or_id: slug.clone(),
            display_label: label,
            known_slug: Some(slug),
        })
        .collect();

    let mut visited_projects: HashSet<String> = HashSet::new();
    let mut visited_versions: HashSet<String> = HashSet::new();
    let mut seen_filenames: HashSet<String> = HashSet::new();
    let mut dep_parents: HashMap<String, Vec<String>> = HashMap::new();
    let mut resolved_count = 0_usize;

    while let Some(target) = queue.pop_front() {
        let (label, known_slug, version_opt) = match target {
            PendingModrinthTarget::Project {
                slug_or_id,
                display_label,
                known_slug,
            } => {
                if !visited_projects.insert(slug_or_id.clone()) {
                    continue;
                }
                on_progress(DownloadProgress {
                    phase: "Preparando descarga...".to_string(),
                    completed_files: resolved_count,
                    total_files: resolved_count + queue.len() + 1,
                    bytes_downloaded: 0,
                    current_file: display_label.clone(),
                    fast_path_hits: 0,
                });

                let versions = fetch_modrinth_project_versions(
                    client,
                    &slug_or_id,
                    mc_version,
                    loader_norm,
                    kind,
                )
                .await?;
                (display_label, known_slug, select_preferred_version(versions))
            }
            PendingModrinthTarget::Version(ver_id) => {
                if !visited_versions.insert(ver_id.clone()) {
                    continue;
                }
                on_progress(DownloadProgress {
                    phase: "Buscando complementos necesarios...".to_string(),
                    completed_files: resolved_count,
                    total_files: resolved_count + queue.len() + 1,
                    bytes_downloaded: 0,
                    current_file: "Comprobando requisitos...".to_string(),
                    fast_path_hits: 0,
                });

                let url = format!("https://api.modrinth.com/v2/version/{ver_id}");
                let resp = client.get(&url).send().await?;
                if !resp.status().is_success() {
                    continue;
                }
                let ver: ModrinthVersion = resp.json().await?;
                (format!("Required ({})", ver.project_id), None, Some(ver))
            }
        };

        let Some(version) = version_opt else {
            continue;
        };

        if !version.project_id.is_empty() {
            visited_projects.insert(version.project_id.clone());
        }

        if kind == ContentKind::Mod {
            if let Some(conflict_name) =
                find_incompatible_conflict(&version.dependencies, &active_installed_projects)
            {
                return Err(AppError::ContentError(format!(
                    "Conflicto de incompatibilidad: '{label}' es incompatible con el mod activo '{conflict_name}'."
                )));
            }
            for req_dep in extract_required_dependencies(&version.dependencies) {
                if !version.project_id.is_empty() {
                    if let PendingModrinthTarget::Project { ref slug_or_id, .. } = req_dep {
                        let parents = dep_parents.entry(slug_or_id.clone()).or_default();
                        if !parents.contains(&version.project_id) {
                            parents.push(version.project_id.clone());
                        }
                    }
                }
                queue.push_back(req_dep);
            }
        }

        let selected_file = version
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| version.files.first());

        let Some(file) = selected_file else {
            continue;
        };

        if !seen_filenames.insert(file.filename.clone()) {
            continue;
        }

        let pid_opt = (!version.project_id.is_empty()).then_some(version.project_id.as_str());
        let old_files = index.find_existing_files_for_project(kind, pid_opt, known_slug.as_deref());
        let required_by_projects = pid_opt
            .and_then(|pid| dep_parents.get(pid).cloned())
            .unwrap_or_default();

        pending_updates.push((
            ContentIndexEntry {
                kind,
                file_name: file.filename.clone(),
                project_id: pid_opt.map(str::to_string),
                slug: known_slug,
                mod_id: None,
                display_name: Some(label.clone()),
                version: (!version.version_number.is_empty())
                    .then_some(version.version_number.clone()),
                cached_size: file.size,
                icon_url: None,
                icon_cache_file: None,
                icon_checked: false,
                metadata_warning: None,
                metadata_checked: false,
                description: None,
                depends_on: Vec::new(),
                required_by_projects,
                optifine_features: Vec::new(),
                pack_min_format: None,
                pack_max_format: None,
                details_checked: false,
            },
            old_files,
        ));

        resolved_count += 1;
        installed_names.push(format!("{label} ({})", file.filename));
        artifacts.push(DownloadArtifact {
            relative_key: format!("{rel_prefix}/{}", file.filename),
            url: file.url.clone(),
            destination: target_dir.join(&file.filename),
            expected_sha1: Some(file.hashes.sha1.clone()),
            expected_size: Some(file.size),
        });
    }

    if artifacts.is_empty() {
        return Err(AppError::ContentError(format!(
            "No se encontraron archivos compatibles en Modrinth para Minecraft {mc_version}"
        )));
    }

    // Download & verify first — only delete older versions AFTER download succeeds
    verify_and_download_all(client, artifacts, &paths.integrity_index_path(), on_progress).await?;

    // Single best-effort batch lookup for Modrinth project metadata, real dependency titles & icons
    let mut batch_ids: Vec<String> = Vec::new();
    let mut seen_batch_ids: HashSet<String> = HashSet::new();
    for (entry, _) in &pending_updates {
        if let Some(pid) = entry.project_id.as_deref().filter(|s| !s.is_empty()) {
            let needs_label = entry
                .display_name
                .as_deref()
                .is_some_and(|n| n.starts_with("Dependency (") || n.starts_with("Required ("));
            let already_has_icon = index
                .find_by_file(kind, &entry.file_name)
                .and_then(|e| e.icon_url.as_deref())
                .is_some_and(|u| u.starts_with(MODRINTH_CDN_PREFIX));
            if (needs_label || !already_has_icon) && seen_batch_ids.insert(pid.to_string()) {
                batch_ids.push(pid.to_string());
            }
        }
    }
    let project_meta = fetch_modrinth_projects_meta_batch(client, &batch_ids).await;
    let icons_dir = paths.instance_content_icons_dir(profile_id);

    for (mut entry, old_files) in pending_updates {
        if let Some(pid) = entry.project_id.as_deref() {
            if let Some(meta) = project_meta.get(pid) {
                if let Some(ref url) = meta.icon_url {
                    entry.icon_url = Some(url.clone());
                }
                if entry.slug.is_none() {
                    entry.slug = meta.slug.clone();
                }
                if entry.description.is_none() {
                    entry.description = meta.description.clone();
                }
                let is_generic_dep_label = entry
                    .display_name
                    .as_deref()
                    .is_some_and(|n| n.starts_with("Dependency (") || n.starts_with("Required ("));
                if is_generic_dep_label {
                    if let Some(ref real_title) = meta.title {
                        entry.display_name = Some(real_title.clone());
                    }
                }
            }
        }
        for old_name in old_files {
            if old_name != entry.file_name {
                let old_path = target_dir.join(&old_name);
                if tokio::fs::try_exists(&old_path).await.unwrap_or(false) {
                    let _ = tokio::fs::remove_file(&old_path).await;
                }
                let old_icon = index
                    .find_by_file(kind, &old_name)
                    .and_then(|e| e.icon_cache_file.clone());
                index.remove_file(kind, &old_name);
                if let Some(cache_file) = old_icon {
                    remove_orphan_icon_file(&icons_dir, &index, &cache_file).await;
                }
            }
        }
        index.upsert(entry);
    }

    let _ = index.save_atomic(&index_path).await;
    Ok(installed_names)
}

pub async fn inject_modrinth_preset<F>(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    profile_id: &str,
    mc_version: &str,
    loader: &str,
    preset: PerformancePreset,
    on_progress: F,
) -> AppResult<Vec<String>>
where
    F: Fn(DownloadProgress) + Send + Sync + 'static,
{
    let preset_list = match preset {
        PerformancePreset::FpsPure => fps_stack_for(loader, mc_version),
        _ => preset_mod_list(preset),
    };
    if preset_list.is_empty() {
        return Err(AppError::ContentError(format!(
            "No hay un pack de optimización disponible para {loader} en Minecraft {mc_version}"
        )));
    }
    let targets = preset_list
        .iter()
        .map(|(slug, label)| ((*slug).to_string(), (*label).to_string()))
        .collect();
    install_modrinth_targets(
        client,
        paths,
        profile_id,
        mc_version,
        loader,
        ContentKind::Mod,
        targets,
        on_progress,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn install_single_modrinth_item<F>(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    profile_id: &str,
    mc_version: &str,
    loader: &str,
    slug: &str,
    kind: ContentKind,
    on_progress: F,
) -> AppResult<Vec<String>>
where
    F: Fn(DownloadProgress) + Send + Sync + 'static,
{
    let label = CURATED_LABELS
        .iter()
        .find(|e| e.slug == slug)
        .map_or_else(|| slug.to_string(), |e| e.name.to_string());

    install_modrinth_targets(
        client,
        paths,
        profile_id,
        mc_version,
        loader,
        kind,
        vec![(slug.to_string(), label)],
        on_progress,
    )
    .await
}

/// Strips raw HTML blocks (`<script>`, `<style>`) and HTML tags from Modrinth project body text,
/// preserving readable Markdown/plain text and disallowing non-HTTPS links.
#[must_use]
pub fn sanitize_modrinth_body_html(raw: &str) -> String {
    let mut cleaned = raw.to_string();
    for tag in ["script", "style", "iframe"] {
        loop {
            let lower = cleaned.to_lowercase();
            let open_pat = format!("<{tag}");
            let close_pat = format!("</{tag}>");
            let Some(start) = lower.find(&open_pat) else {
                break;
            };
            let end = lower[start..]
                .find(&close_pat)
                .map_or(cleaned.len(), |rel| start + rel + close_pat.len());
            cleaned.replace_range(start..end, " ");
        }
    }

    let mut out = String::with_capacity(cleaned.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in cleaned.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag_low = tag_buf.trim().to_lowercase();
                if tag_low.starts_with("br")
                    || tag_low.starts_with("/p")
                    || tag_low.starts_with("/div")
                    || tag_low.starts_with("/li")
                    || tag_low.starts_with("/h")
                {
                    out.push('\n');
                }
            } else {
                tag_buf.push(ch);
            }
            continue;
        }
        out.push(ch);
    }

    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");

    // Collapse excessive blank lines
    let mut lines_out: Vec<String> = Vec::new();
    let mut blank_run = 0_usize;
    for line in decoded.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines_out.is_empty() {
                lines_out.push(String::new());
            }
        } else {
            blank_run = 0;
            lines_out.push(trimmed.to_string());
        }
    }
    lines_out.join("\n").trim().to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthProjectDetails {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub body: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub license: Option<String>,
    pub project_url: String,
    pub categories: Vec<String>,
    pub client_side: String,
    pub server_side: String,
}

#[derive(Debug, Deserialize)]
struct ModrinthProjectDetailApi {
    #[serde(default)]
    id: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    license: Option<ModrinthLicenseApi>,
    #[serde(default)]
    project_type: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    client_side: String,
    #[serde(default)]
    server_side: String,
}

#[derive(Debug, Deserialize)]
struct ModrinthLicenseApi {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

pub async fn get_modrinth_project_details(
    client: &reqwest::Client,
    slug_or_id: &str,
) -> AppResult<ModrinthProjectDetails> {
    let trimmed = slug_or_id.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::ContentError(
            "Identificador de proyecto Modrinth no válido.".to_string(),
        ));
    }

    let url = format!("https://api.modrinth.com/v2/project/{trimmed}");
    let api: ModrinthProjectDetailApi = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let type_seg = match api.project_type.as_str() {
        "resourcepack" => "resourcepack",
        "shader" => "shader",
        _ => "mod",
    };
    let project_url = format!("https://modrinth.com/{type_seg}/{}", api.slug);
    let license = api.license.and_then(|l| {
        if !l.name.trim().is_empty() {
            Some(l.name)
        } else if !l.id.trim().is_empty() {
            Some(l.id)
        } else {
            None
        }
    });

    Ok(ModrinthProjectDetails {
        id: api.id,
        slug: api.slug,
        title: strip_mc_formatting_codes(&api.title),
        description: strip_mc_formatting_codes(&api.description),
        body: sanitize_modrinth_body_html(&api.body),
        icon_url: sanitize_modrinth_icon_url(api.icon_url),
        downloads: api.downloads,
        license,
        project_url,
        categories: api.categories,
        client_side: api.client_side,
        server_side: api.server_side,
    })
}

/// Adapts a Resource Pack's `pack.mcmeta` format range to include `target_mc_version`,
/// creating a `.bak` backup of the original `.zip` before rewriting atomically.
pub async fn adapt_resource_pack_format(
    paths: &LauncherPaths,
    profile_id: &str,
    file_name: &str,
    target_mc_version: &str,
) -> AppResult<String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    validate_profile_id(profile_id)?;
    validate_file_name(file_name)?;
    if is_internal_launcher_file(ContentKind::ResourcePack, file_name) {
        return Err(AppError::ContentError(
            "No se puede modificar el paquete interno de skin.".to_string(),
        ));
    }

    let target_fmt = mc_version_to_resource_pack_format(target_mc_version).ok_or_else(|| {
        AppError::ContentError(format!(
            "No se conoce el pack_format para Minecraft {target_mc_version}."
        ))
    })?;

    let dir = paths.instance_resourcepacks_dir(profile_id);
    let zip_path = dir.join(file_name);
    if !tokio::fs::try_exists(&zip_path).await? {
        return Err(AppError::ContentError(format!(
            "No se encontró el archivo '{file_name}'."
        )));
    }

    let backup_name = {
        let simple_bak = format!("{file_name}.bak");
        if tokio::fs::try_exists(dir.join(&simple_bak)).await.unwrap_or(false) {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            format!("{file_name}.{ts}.bak")
        } else {
            simple_bak
        }
    };
    let backup_path = dir.join(&backup_name);
    tokio::fs::copy(&zip_path, &backup_path).await?;

    let zip_path_clone = zip_path.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let src_file = File::open(&zip_path_clone)?;
        let mut archive = zip::ZipArchive::new(src_file)
            .map_err(|err| AppError::ContentError(format!("ZIP inválido: {err}")))?;

        let tmp_path = zip_path_clone.with_extension("zip.tmp");
        let dst_file = File::create(&tmp_path)?;
        let mut writer = zip::ZipWriter::new(dst_file);
        let mut patched_mcmeta = false;

        for idx in 0..archive.len() {
            let entry = archive.by_index(idx).map_err(|err| {
                AppError::ContentError(format!("Error leyendo entrada ZIP: {err}"))
            })?;
            let entry_name = entry.name().to_string();

            if entry_name == "pack.mcmeta" {
                let mut bytes = Vec::new();
                entry
                    .take((MAX_PACK_MCMETA_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)?;
                let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
                let mut json_val: serde_json::Value = serde_json::from_slice(clean).map_err(|err| {
                    AppError::ContentError(format!("pack.mcmeta tiene JSON corrupto: {err}"))
                })?;

                let Some(pack_obj) = json_val
                    .as_object_mut()
                    .and_then(|o| o.get_mut("pack"))
                    .and_then(serde_json::Value::as_object_mut)
                else {
                    return Err(AppError::ContentError(
                        "pack.mcmeta no contiene un objeto \"pack\" válido.".to_string(),
                    ));
                };

                let (existing_min, existing_max) = parse_pack_format_range(pack_obj);
                let new_min = existing_min.map_or(target_fmt, |m| m.min(target_fmt));
                let new_max = existing_max.map_or(target_fmt, |m| m.max(target_fmt));

                pack_obj.insert("pack_format".to_string(), serde_json::json!(target_fmt));
                pack_obj.insert(
                    "supported_formats".to_string(),
                    serde_json::json!([new_min, new_max]),
                );
                pack_obj.insert("min_format".to_string(), serde_json::json!(new_min));
                pack_obj.insert("max_format".to_string(), serde_json::json!(new_max));

                let serialized = serde_json::to_vec_pretty(&json_val)?;
                let opts = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                writer.start_file("pack.mcmeta", opts)?;
                writer.write_all(&serialized)?;
                patched_mcmeta = true;
            } else {
                writer.raw_copy_file(entry).map_err(|err| {
                    AppError::ContentError(format!("Error copiando entrada ZIP '{entry_name}': {err}"))
                })?;
            }
        }

        writer.finish()?;

        if !patched_mcmeta {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(AppError::ContentError(
                "El archivo ZIP no contiene pack.mcmeta en la raíz.".to_string(),
            ));
        }

        if std::fs::rename(&tmp_path, &zip_path_clone).is_err() {
            let _ = std::fs::remove_file(&zip_path_clone);
            std::fs::rename(&tmp_path, &zip_path_clone)?;
        }
        Ok(())
    })
    .await
    .map_err(|err| AppError::ContentError(format!("Error adaptando pack.mcmeta: {err}")))??;

    // Force re-inspection on next list
    let index_path = paths.instance_content_index_path(profile_id);
    let mut index = InstanceContentIndex::load(&index_path).await;
    if let Some(entry) = index
        .entries
        .iter_mut()
        .find(|e| e.kind == ContentKind::ResourcePack && e.file_name == file_name)
    {
        entry.details_checked = false;
        entry.cached_size = 0;
        let _ = index.save_atomic(&index_path).await;
    }

    Ok(backup_name)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossInstanceItem {
    pub kind: ContentKind,
    pub file_name: String,
    pub display_name: String,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    pub slug: Option<String>,
    pub project_id: Option<String>,
    pub icon_url: Option<String>,
    pub already_installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossInstanceImportSelection {
    pub kind: ContentKind,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossInstanceImportResult {
    pub installed: Vec<String>,
    pub copied_local: Vec<String>,
    pub incompatible: Vec<String>,
    pub skipped_existing: usize,
}

pub async fn preview_cross_instance_content(
    paths: &LauncherPaths,
    source_profile_id: &str,
    target_profile_id: &str,
) -> AppResult<Vec<CrossInstanceItem>> {
    validate_profile_id(source_profile_id)?;
    validate_profile_id(target_profile_id)?;

    let mut out = Vec::new();
    for kind in [ContentKind::Mod, ContentKind::ResourcePack, ContentKind::Shader] {
        let src_items =
            list_instance_content_internal(paths, source_profile_id, kind, true, None).await?;
        let dst_items =
            list_instance_content_internal(paths, target_profile_id, kind, false, None).await?;

        for item in src_items {
            let slug_or_name = item
                .slug
                .as_deref()
                .or(item.mod_id.as_deref())
                .unwrap_or(&item.file_name);
            let already_installed = dst_items.iter().any(|d| d.file_name == item.file_name)
                || is_project_installed(item.project_id.as_deref(), slug_or_name, &dst_items);

            out.push(CrossInstanceItem {
                kind,
                file_name: item.file_name,
                display_name: item.display_name,
                version: item.version,
                mod_id: item.mod_id,
                slug: item.slug,
                project_id: item.project_id,
                icon_url: item.icon_url,
                already_installed,
            });
        }
    }

    Ok(out)
}

#[derive(Debug, Deserialize)]
struct ModrinthVersionFileLookup {
    #[serde(default)]
    project_id: String,
}

async fn lookup_modrinth_projects_by_sha1(
    client: &reqwest::Client,
    hashes: &[String],
) -> HashMap<String, String> {
    if hashes.is_empty() {
        return HashMap::new();
    }
    let body = serde_json::json!({
        "hashes": hashes,
        "algorithm": "sha1"
    });
    let Ok(resp) = client
        .post("https://api.modrinth.com/v2/version_files")
        .json(&body)
        .send()
        .await
    else {
        return HashMap::new();
    };
    if !resp.status().is_success() {
        return HashMap::new();
    }
    let Ok(map) = resp
        .json::<HashMap<String, ModrinthVersionFileLookup>>()
        .await
    else {
        return HashMap::new();
    };
    map.into_iter()
        .filter(|(_, v)| !v.project_id.is_empty())
        .map(|(h, v)| (h.to_lowercase(), v.project_id))
        .collect()
}

fn sha1_file_blocking(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

#[allow(clippy::too_many_arguments)]
pub async fn import_from_instance_smart<F>(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    source_profile_id: &str,
    target_profile_id: &str,
    target_mc_version: &str,
    target_loader: &str,
    selections: Vec<CrossInstanceImportSelection>,
    on_progress: F,
) -> AppResult<CrossInstanceImportResult>
where
    F: Fn(DownloadProgress) + Send + Sync + Clone + 'static,
{
    validate_profile_id(source_profile_id)?;
    validate_profile_id(target_profile_id)?;

    let src_index =
        InstanceContentIndex::load(&paths.instance_content_index_path(source_profile_id)).await;
    let mut result = CrossInstanceImportResult {
        installed: Vec::new(),
        copied_local: Vec::new(),
        incompatible: Vec::new(),
        skipped_existing: 0,
    };

    // Group existing items in target by kind
    let mut dst_by_kind: HashMap<ContentKind, Vec<ContentItem>> = HashMap::new();
    for kind in [ContentKind::Mod, ContentKind::ResourcePack, ContentKind::Shader] {
        let items =
            list_instance_content_internal(paths, target_profile_id, kind, false, None).await?;
        dst_by_kind.insert(kind, items);
    }

    // Collect items needing SHA-1 resolution (no project_id and no slug)
    let mut need_sha1: Vec<(usize, PathBuf)> = Vec::new();
    struct ResolvedSelection {
        kind: ContentKind,
        display_name: String,
        source_path: PathBuf,
        project_id: Option<String>,
        slug: Option<String>,
    }

    let mut items_to_process: Vec<ResolvedSelection> = Vec::new();
    for sel in selections {
        validate_file_name(&sel.file_name)?;
        if is_internal_launcher_file(sel.kind, &sel.file_name) {
            continue;
        }
        let source_path = content_dir(paths, source_profile_id, sel.kind).join(&sel.file_name);
        if !tokio::fs::try_exists(&source_path).await.unwrap_or(false) {
            continue;
        }
        let indexed = src_index.find_by_file(sel.kind, &sel.file_name);
        let display_name = indexed
            .and_then(|e| e.display_name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| sel.file_name.clone());
        let project_id = indexed.and_then(|e| e.project_id.clone());
        let slug = indexed.and_then(|e| e.slug.clone());
        let mod_id = indexed.and_then(|e| e.mod_id.clone());

        if let Some(dst_list) = dst_by_kind.get(&sel.kind) {
            let slug_or_name = slug
                .as_deref()
                .or(mod_id.as_deref())
                .unwrap_or(&sel.file_name);
            if dst_list.iter().any(|d| d.file_name == sel.file_name)
                || is_project_installed(project_id.as_deref(), slug_or_name, dst_list)
            {
                result.skipped_existing += 1;
                continue;
            }
        }

        let idx = items_to_process.len();
        if project_id.is_none() && slug.is_none() {
            need_sha1.push((idx, source_path.clone()));
        }
        items_to_process.push(ResolvedSelection {
            kind: sel.kind,
            display_name,
            source_path,
            project_id,
            slug,
        });
    }

    // Step B: Batch SHA-1 lookup on Modrinth for manually imported files
    if !need_sha1.is_empty() {
        on_progress(DownloadProgress {
            phase: "Identificando archivos en Modrinth...".to_string(),
            completed_files: 0,
            total_files: need_sha1.len(),
            bytes_downloaded: 0,
            current_file: "Calculando firmas...".to_string(),
            fast_path_hits: 0,
        });
        let hashed: Vec<(usize, String)> = tokio::task::spawn_blocking(move || {
            need_sha1
                .into_iter()
                .filter_map(|(idx, p)| Some((idx, sha1_file_blocking(&p)?)))
                .collect()
        })
        .await
        .unwrap_or_default();

        let hash_list: Vec<String> = hashed.iter().map(|(_, h)| h.clone()).collect();
        let pid_map = lookup_modrinth_projects_by_sha1(client, &hash_list).await;
        for (idx, h) in hashed {
            if let Some(pid) = pid_map.get(&h) {
                if let Some(item) = items_to_process.get_mut(idx) {
                    item.project_id = Some(pid.clone());
                }
            }
        }
    }

    let loader_norm = if target_loader == "neo_forge" {
        "neoforge"
    } else {
        target_loader
    };

    // Resolve each item: Modrinth compatible version first, then safe fallback by ContentKind
    let mut modrinth_targets_by_kind: HashMap<ContentKind, Vec<(String, String)>> = HashMap::new();
    let mut local_fallbacks: Vec<(ContentKind, String, PathBuf)> = Vec::new();

    for item in items_to_process {
        if item.kind == ContentKind::Mod && loader_norm == "vanilla" {
            result.incompatible.push(format!(
                "{} (instancia Vanilla no soporta mods)",
                item.display_name
            ));
            continue;
        }

        let target_key = item
            .project_id
            .clone()
            .or_else(|| item.slug.clone());

        if let Some(slug_or_id) = target_key {
            let versions = fetch_modrinth_project_versions(
                client,
                &slug_or_id,
                target_mc_version,
                loader_norm,
                item.kind,
            )
            .await
            .unwrap_or_default();

            if !versions.is_empty() {
                modrinth_targets_by_kind
                    .entry(item.kind)
                    .or_default()
                    .push((slug_or_id, item.display_name));
                continue;
            }
        }

        // Step C: Safe fallback
        match item.kind {
            ContentKind::Shader | ContentKind::ResourcePack => {
                local_fallbacks.push((item.kind, item.display_name, item.source_path));
            }
            ContentKind::Mod => {
                result.incompatible.push(item.display_name);
            }
        }
    }

    for (kind, targets) in modrinth_targets_by_kind {
        if targets.is_empty() {
            continue;
        }
        let installed = install_modrinth_targets(
            client,
            paths,
            target_profile_id,
            target_mc_version,
            target_loader,
            kind,
            targets,
            on_progress.clone(),
        )
        .await?;
        result.installed.extend(installed);
    }

    for (kind, display_name, src_path) in local_fallbacks {
        if import_content_file_with_options(paths, target_profile_id, kind, &src_path, false)
            .await
            .is_ok()
        {
            result.copied_local.push(display_name);
        }
    }

    Ok(result)
}

/// Collects unique Modrinth projects installed in OTHER instances that are not yet installed
/// in `target_profile_id`, ready for 1-click install in the Recommendations tab.
pub async fn get_other_instances_recommendations(
    client: &reqwest::Client,
    paths: &LauncherPaths,
    target_profile_id: &str,
    other_profile_ids: &[String],
    kind: ContentKind,
) -> AppResult<Vec<ModrinthSearchResult>> {
    let target_installed =
        list_instance_content_internal(paths, target_profile_id, kind, false, None).await?;
    let mut candidate_ids: Vec<String> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for other_id in other_profile_ids {
        if other_id == target_profile_id || validate_profile_id(other_id).is_err() {
            continue;
        }
        let idx = InstanceContentIndex::load(&paths.instance_content_index_path(other_id)).await;
        for entry in idx.entries {
            if entry.kind != kind {
                continue;
            }
            let Some(pid) = entry.project_id.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let slug_or_name = entry
                .slug
                .as_deref()
                .or(entry.mod_id.as_deref())
                .unwrap_or(&entry.file_name);
            if is_project_installed(Some(pid), slug_or_name, &target_installed) {
                continue;
            }
            if seen_ids.insert(pid.to_string()) {
                candidate_ids.push(pid.to_string());
            }
            if candidate_ids.len() >= 20 {
                break;
            }
        }
    }

    if candidate_ids.is_empty() {
        return Ok(Vec::new());
    }

    let Ok(ids_json) = serde_json::to_string(&candidate_ids) else {
        return Ok(Vec::new());
    };
    let resp = client
        .get("https://api.modrinth.com/v2/projects")
        .query(&[("ids", ids_json.as_str())])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    #[derive(Debug, Deserialize)]
    struct BatchFullProject {
        #[serde(default)]
        id: String,
        #[serde(default)]
        slug: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        icon_url: Option<String>,
        #[serde(default)]
        downloads: u64,
        #[serde(default)]
        categories: Vec<String>,
    }

    let projects: Vec<BatchFullProject> = resp.json().await.unwrap_or_default();
    let mut results = Vec::new();
    for p in projects {
        if p.slug.is_empty() {
            continue;
        }
        let pid_opt = (!p.id.is_empty()).then_some(p.id.as_str());
        let installed = is_project_installed(pid_opt, &p.slug, &target_installed);
        let perf_warn = compute_performance_warning(kind, &p.slug, &p.title, &p.categories);
        results.push(ModrinthSearchResult {
            slug: p.slug,
            title: strip_mc_formatting_codes(&p.title),
            description: strip_mc_formatting_codes(&p.description),
            icon_url: sanitize_modrinth_icon_url(p.icon_url),
            downloads: p.downloads,
            categories: p.categories,
            compatible: true,
            compatibility_note: None,
            installed,
            kind,
            performance_warning: perf_warn,
        });
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        compute_performance_warning, delete_content_item, extract_required_dependencies,
        find_incompatible_conflict, is_project_installed, normalize_modrinth_query,
        preset_mod_list, select_preferred_version, toggle_content_item, ContentIndexEntry,
        ContentItem, ContentKind, InstanceContentIndex, ModrinthDependency, ModrinthVersion,
        PendingModrinthTarget, PerformancePreset,
    };
    use crate::core::paths::LauncherPaths;

    #[test]
    fn test_normalize_modrinth_query() {
        assert_eq!(
            normalize_modrinth_query("  Farmers & Delight   Plus  "),
            "Farmers and Delight Plus"
        );
        assert_eq!(normalize_modrinth_query("sodium"), "sodium");
    }

    #[test]
    fn test_extract_required_modrinth_dependencies_filters_optional() {
        let deps = vec![
            ModrinthDependency {
                project_id: Some("P7dR8mSH".to_string()),
                version_id: None,
                dependency_type: "required".to_string(),
            },
            ModrinthDependency {
                project_id: Some("optional-mod".to_string()),
                version_id: None,
                dependency_type: "optional".to_string(),
            },
            ModrinthDependency {
                project_id: Some("pinned-dep".to_string()),
                version_id: Some("v12345".to_string()),
                dependency_type: "required".to_string(),
            },
            ModrinthDependency {
                project_id: Some("incompatible-mod".to_string()),
                version_id: None,
                dependency_type: "incompatible".to_string(),
            },
        ];

        let extracted = extract_required_dependencies(&deps);
        assert_eq!(extracted.len(), 2);
        assert_eq!(
            extracted[0],
            PendingModrinthTarget::Project {
                slug_or_id: "P7dR8mSH".to_string(),
                display_label: "Dependency (P7dR8mSH)".to_string(),
                known_slug: None,
            }
        );
        assert_eq!(
            extracted[1],
            PendingModrinthTarget::Version("v12345".to_string())
        );
    }

    #[test]
    fn test_performance_presets_split_fps_pure_and_distant_horizons() {
        let fps = preset_mod_list(PerformancePreset::FpsPure);
        assert_eq!(fps.len(), 10);
        assert!(fps.iter().any(|(slug, _)| *slug == "sodium"));
        assert!(fps.iter().any(|(slug, _)| *slug == "modernfix"));
        assert!(fps.iter().any(|(slug, _)| *slug == "entityculling"));
        assert!(fps.iter().any(|(slug, _)| *slug == "moreculling"));
        assert!(fps.iter().any(|(slug, _)| *slug == "dynamic-fps"));
        assert!(fps.iter().any(|(slug, _)| *slug == "badoptimizations"));
        assert!(fps.iter().any(|(slug, _)| *slug == "scalablelux"));
        assert!(!fps.iter().any(|(slug, _)| *slug == "c2me-fabric"));
        assert!(!fps.iter().any(|(slug, _)| *slug == "distanthorizons"));

        let dh = preset_mod_list(PerformancePreset::DistantHorizons);
        assert_eq!(dh.len(), 1);
        assert_eq!(dh[0].0, "distanthorizons");

        let c2me = preset_mod_list(PerformancePreset::C2meChunkAccel);
        assert_eq!(c2me.len(), 1);
        assert_eq!(c2me[0].0, "c2me-fabric");

        let bobby = preset_mod_list(PerformancePreset::BobbyMultiplayer);
        assert_eq!(bobby.len(), 1);
        assert_eq!(bobby[0].0, "bobby");
    }

    #[test]
    fn test_exact_installation_detection_prevents_sodium_extra_false_positive() {
        let items = vec![
            ContentItem {
                file_name: "sodium-extra-0.6.0+mc1.21.4.jar".to_string(),
                display_name: "Sodium Extra".to_string(),
                enabled: true,
                size_bytes: 1000,
                kind: ContentKind::Mod,
                version: Some("0.6.0".to_string()),
                mod_id: Some("sodium-extra".to_string()),
                slug: Some("sodium-extra".to_string()),
                project_id: Some("PtjYWJkn".to_string()),
                icon_url: None,
                metadata_warning: None,
                description: None,
                required_by: Vec::new(),
                pack_compat_warning: None,
                pack_can_adapt: false,
                optifine_warning: None,
            },
            ContentItem {
                file_name: "c2me-0.3.0-alpha.jar".to_string(),
                display_name: "C2ME".to_string(),
                enabled: true,
                size_bytes: 2000,
                kind: ContentKind::Mod,
                version: Some("0.3.0".to_string()),
                mod_id: Some("c2me".to_string()),
                slug: None,
                project_id: None,
                icon_url: None,
                metadata_warning: None,
                description: None,
                required_by: Vec::new(),
                pack_compat_warning: None,
                pack_can_adapt: false,
                optifine_warning: None,
            },
        ];

        assert!(!is_project_installed(Some("AANobbMI"), "sodium", &items));
        assert!(is_project_installed(
            Some("PtjYWJkn"),
            "sodium-extra",
            &items
        ));
        assert!(is_project_installed(None, "c2me-fabric", &items));
    }

    #[test]
    fn test_select_preferred_version_prioritizes_release_over_beta_and_alpha() {
        let versions = vec![
            ModrinthVersion {
                project_id: "p1".to_string(),
                version_number: "2.0.0-alpha.1".to_string(),
                version_type: "alpha".to_string(),
                files: Vec::new(),
                dependencies: Vec::new(),
            },
            ModrinthVersion {
                project_id: "p1".to_string(),
                version_number: "1.9.0-beta.2".to_string(),
                version_type: "beta".to_string(),
                files: Vec::new(),
                dependencies: Vec::new(),
            },
            ModrinthVersion {
                project_id: "p1".to_string(),
                version_number: "1.8.4".to_string(),
                version_type: "release".to_string(),
                files: Vec::new(),
                dependencies: Vec::new(),
            },
        ];

        let chosen = select_preferred_version(versions);
        assert_eq!(chosen.map(|v| v.version_number).as_deref(), Some("1.8.4"));
    }

    #[test]
    fn test_incompatible_dependency_ignores_disabled_mods() {
        let mut idx = InstanceContentIndex::default();
        idx.upsert(ContentIndexEntry {
            kind: ContentKind::Mod,
            file_name: "optifine.jar.disabled".to_string(),
            project_id: Some("proj-disabled".to_string()),
            slug: Some("optifine".to_string()),
            mod_id: None,
            display_name: Some("OptiFine".to_string()),
            version: None,
            cached_size: 100,
            icon_url: None,
            icon_cache_file: None,
            icon_checked: false,
            metadata_warning: None,
            metadata_checked: false,
            description: None,
            depends_on: Vec::new(),
            required_by_projects: Vec::new(),
            optifine_features: Vec::new(),
            pack_min_format: None,
            pack_max_format: None,
            details_checked: false,
        });
        idx.upsert(ContentIndexEntry {
            kind: ContentKind::Mod,
            file_name: "active-conflict.jar".to_string(),
            project_id: Some("proj-active".to_string()),
            slug: Some("active-conflict".to_string()),
            mod_id: None,
            display_name: Some("Active Conflict".to_string()),
            version: None,
            cached_size: 100,
            icon_url: None,
            icon_cache_file: None,
            icon_checked: false,
            metadata_warning: None,
            metadata_checked: false,
            description: None,
            depends_on: Vec::new(),
            required_by_projects: Vec::new(),
            optifine_features: Vec::new(),
            pack_min_format: None,
            pack_max_format: None,
            details_checked: false,
        });

        let active_map: HashMap<String, String> = idx.active_project_map(ContentKind::Mod);
        assert!(!active_map.contains_key("proj-disabled"));
        assert!(active_map.contains_key("proj-active"));

        let deps_disabled = vec![ModrinthDependency {
            project_id: Some("proj-disabled".to_string()),
            version_id: None,
            dependency_type: "incompatible".to_string(),
        }];
        assert!(find_incompatible_conflict(&deps_disabled, &active_map).is_none());

        let deps_active = vec![ModrinthDependency {
            project_id: Some("proj-active".to_string()),
            version_id: None,
            dependency_type: "incompatible".to_string(),
        }];
        assert_eq!(
            find_incompatible_conflict(&deps_active, &active_map).as_deref(),
            Some("Active Conflict")
        );
    }

    #[test]
    fn test_performance_warnings_for_shaders_and_high_res_packs() {
        assert!(compute_performance_warning(ContentKind::Shader, "bsl", "BSL Shaders", &[]).is_some());
        assert!(compute_performance_warning(ContentKind::Mod, "iris", "Iris Shaders", &[]).is_some());
        assert!(compute_performance_warning(ContentKind::Mod, "sodium", "Sodium", &[]).is_none());
        assert!(compute_performance_warning(
            ContentKind::ResourcePack,
            "patrix",
            "Patrix 256x",
            &[]
        )
        .is_some());
        assert!(compute_performance_warning(
            ContentKind::ResourcePack,
            "faithful",
            "Faithful 32x",
            &["32x".to_string()]
        )
        .is_none());
    }

    #[tokio::test]
    async fn test_toggle_and_delete_preserve_and_clean_content_index() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!(
            "mc-launcher-content-idx-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("test-prof").await?;

        let shader_file = paths.instance_shaderpacks_dir("test-prof").join("bsl.zip");
        tokio::fs::write(&shader_file, b"zipbytes").await?;

        let index_path = paths.instance_content_index_path("test-prof");
        let mut idx = InstanceContentIndex::default();
        idx.upsert(ContentIndexEntry {
            kind: ContentKind::Shader,
            file_name: "bsl.zip".to_string(),
            project_id: Some("Q1vvjJYV".to_string()),
            slug: Some("bsl-shaders".to_string()),
            mod_id: None,
            display_name: Some("BSL Shaders".to_string()),
            version: Some("8.2".to_string()),
            cached_size: 8,
            icon_url: Some("https://cdn.modrinth.com/data/Q1vvjJYV/icon.png".to_string()),
            icon_cache_file: None,
            icon_checked: true,
            metadata_warning: None,
            metadata_checked: true,
            description: None,
            depends_on: Vec::new(),
            required_by_projects: Vec::new(),
            optifine_features: Vec::new(),
            pack_min_format: None,
            pack_max_format: None,
            details_checked: true,
        });
        idx.save_atomic(&index_path).await?;

        let disabled = toggle_content_item(&paths, "test-prof", ContentKind::Shader, "bsl.zip", false).await?;
        assert!(!disabled.enabled);
        assert_eq!(disabled.file_name, "bsl.zip.disabled");
        assert_eq!(disabled.project_id.as_deref(), Some("Q1vvjJYV"));
        assert_eq!(disabled.slug.as_deref(), Some("bsl-shaders"));
        assert_eq!(
            disabled.icon_url.as_deref(),
            Some("https://cdn.modrinth.com/data/Q1vvjJYV/icon.png")
        );

        delete_content_item(&paths, "test-prof", ContentKind::Shader, "bsl.zip.disabled").await?;
        let reloaded = InstanceContentIndex::load(&index_path).await;
        assert!(reloaded.entries.is_empty());

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_list_instance_content_reads_and_caches_fabric_mod_json() -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "mc-launcher-jar-meta-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("fabric-test").await?;

        let jar_path = paths
            .instance_mods_dir("fabric-test")
            .join("sodium-fabric-0.6.5.jar");
        {
            let file = std::fs::File::create(&jar_path)?;
            let mut writer = zip::ZipWriter::new(file);
            writer.start_file("fabric.mod.json", SimpleFileOptions::default())?;
            writer.write_all(
                br#"{"schemaVersion":1,"id":"sodium","version":"0.6.5+mc1.21.4","name":"Sodium"}"#,
            )?;
            writer.finish()?;
        }

        let items = super::list_instance_content(&paths, "fabric-test", ContentKind::Mod).await?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].display_name, "Sodium");
        assert_eq!(items[0].mod_id.as_deref(), Some("sodium"));
        assert_eq!(items[0].version.as_deref(), Some("0.6.5+mc1.21.4"));
        assert_eq!(items[0].icon_url, None);

        let cached_idx =
            InstanceContentIndex::load(&paths.instance_content_index_path("fabric-test")).await;
        assert_eq!(cached_idx.entries.len(), 1);
        assert_eq!(cached_idx.entries[0].mod_id.as_deref(), Some("sodium"));
        assert!(cached_idx.entries[0].icon_checked);

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_extract_fabric_icons_string_and_map_and_resource_pack_png()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "mc-launcher-icons-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("icons-prof").await?;

        let png_a: &[u8] = b"\x89PNG\r\n\x1a\nICON_STRING_BYTES";
        let png_b64: &[u8] = b"\x89PNG\r\n\x1a\nICON_MAP_64_BYTES";
        let png_b16: &[u8] = b"\x89PNG\r\n\x1a\nICON_MAP_16_BYTES";
        let png_rp: &[u8] = b"\x89PNG\r\n\x1a\nRESOURCE_PACK_PNG";

        // 1. Mod with string icon (including leading slash)
        let mod_str_jar = paths.instance_mods_dir("icons-prof").join("mod-str.jar");
        {
            let file = std::fs::File::create(&mod_str_jar)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("fabric.mod.json", SimpleFileOptions::default())?;
            w.write_all(
                br#"{"schemaVersion":1,"id":"modstr","name":"Mod String","version":"1.0","icon":"/assets/modstr/icon.png"}"#,
            )?;
            w.start_file("assets/modstr/icon.png", SimpleFileOptions::default())?;
            w.write_all(png_a)?;
            w.finish()?;
        }

        // 2. Mod with map icon ({"16": ..., "64": ..., "512": ...}) — must choose 64 (closest to 64..128)
        let mod_map_jar = paths.instance_mods_dir("icons-prof").join("mod-map.jar");
        {
            let file = std::fs::File::create(&mod_map_jar)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("fabric.mod.json", SimpleFileOptions::default())?;
            w.write_all(
                br#"{"schemaVersion":1,"id":"modmap","name":"Mod Map","version":"2.0","icon":{"16":"assets/modmap/16.png","64":"assets/modmap/64.png","512":"assets/modmap/512.png"}}"#,
            )?;
            w.start_file("assets/modmap/16.png", SimpleFileOptions::default())?;
            w.write_all(png_b16)?;
            w.start_file("assets/modmap/64.png", SimpleFileOptions::default())?;
            w.write_all(png_b64)?;
            w.finish()?;
        }

        // 3. Resource pack with pack.png at ZIP root
        let rp_zip = paths
            .instance_resourcepacks_dir("icons-prof")
            .join("faithful.zip");
        {
            let file = std::fs::File::create(&rp_zip)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.png", SimpleFileOptions::default())?;
            w.write_all(png_rp)?;
            w.finish()?;
        }

        let mods = super::list_instance_content(&paths, "icons-prof", ContentKind::Mod).await?;
        assert_eq!(mods.len(), 2);

        let mod_map = mods
            .iter()
            .find(|m| m.mod_id.as_deref() == Some("modmap"))
            .ok_or("modmap missing")?;
        let mod_str = mods
            .iter()
            .find(|m| m.mod_id.as_deref() == Some("modstr"))
            .ok_or("modstr missing")?;

        assert_eq!(
            mod_str.icon_url.as_deref(),
            Some(super::encode_png_data_url(png_a).as_str())
        );
        assert_eq!(
            mod_map.icon_url.as_deref(),
            Some(super::encode_png_data_url(png_b64).as_str())
        );

        let packs =
            super::list_instance_content(&paths, "icons-prof", ContentKind::ResourcePack).await?;
        assert_eq!(packs.len(), 1);
        assert_eq!(
            packs[0].icon_url.as_deref(),
            Some(super::encode_png_data_url(png_rp).as_str())
        );

        // Verify .content_index.json NEVER stores base64 and preserves cache on toggle & deletes PNG on remove
        let raw_idx =
            tokio::fs::read_to_string(paths.instance_content_index_path("icons-prof")).await?;
        assert!(!raw_idx.contains("data:image/png;base64,"));

        let idx =
            InstanceContentIndex::load(&paths.instance_content_index_path("icons-prof")).await;
        let rp_cache_file = idx
            .find_by_file(ContentKind::ResourcePack, "faithful.zip")
            .and_then(|e| e.icon_cache_file.clone())
            .ok_or("expected cached rp icon")?;
        let rp_cache_path = paths.instance_content_icons_dir("icons-prof").join(&rp_cache_file);
        assert!(rp_cache_path.exists());

        let toggled = toggle_content_item(
            &paths,
            "icons-prof",
            ContentKind::ResourcePack,
            "faithful.zip",
            false,
        )
        .await?;
        assert_eq!(
            toggled.icon_url.as_deref(),
            Some(super::encode_png_data_url(png_rp).as_str())
        );
        assert!(rp_cache_path.exists());

        delete_content_item(
            &paths,
            "icons-prof",
            ContentKind::ResourcePack,
            "faithful.zip.disabled",
        )
        .await?;
        assert!(!rp_cache_path.exists());

        // Verify Modrinth URL allowlist aligns strictly with CSP
        assert!(super::sanitize_modrinth_icon_url(Some(
            "https://cdn.modrinth.com/data/abc/icon.png".to_string()
        ))
        .is_some());
        assert!(super::sanitize_modrinth_icon_url(Some(
            "https://evil.example/icon.png".to_string()
        ))
        .is_none());
        assert!(super::sanitize_modrinth_icon_url(Some(
            "data:image/png;base64,AAAA".to_string()
        ))
        .is_none());

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_zip_auto_classification_shader_vs_resource_pack()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-zip-classify-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("zip-prof").await?;
        let staging = tmp.join("staging");
        tokio::fs::create_dir_all(&staging).await?;

        // 1. Shader ZIP with shaders/ folder at root
        let shader_src = staging.join("complementary.zip");
        {
            let file = std::fs::File::create(&shader_src)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("shaders/composite.fsh", SimpleFileOptions::default())?;
            w.write_all(b"// shader fragment")?;
            w.finish()?;
        }

        // 2. Shader ZIP with nested wrapper directory containing shaders/
        let nested_shader_bytes = {
            let mut cursor = std::io::Cursor::new(Vec::new());
            {
                let mut w = zip::ZipWriter::new(&mut cursor);
                w.start_file(
                    "BSL_v8/shaders/gbuffers_terrain.vsh",
                    SimpleFileOptions::default(),
                )?;
                w.write_all(b"// nested shader")?;
                w.finish()?;
            }
            cursor.into_inner()
        };

        // 3. Resource Pack ZIP with pack.mcmeta
        let rp_src = staging.join("bare-bones.zip");
        {
            let file = std::fs::File::create(&rp_src)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(br#"{"pack":{"pack_format":34,"description":"Bare Bones"}}"#)?;
            w.finish()?;
        }

        assert_eq!(
            super::classify_zip_file_blocking(&shader_src),
            ContentKind::Shader
        );
        assert_eq!(
            super::classify_zip_bytes_blocking(&nested_shader_bytes),
            ContentKind::Shader
        );
        assert_eq!(
            super::classify_zip_file_blocking(&rp_src),
            ContentKind::ResourcePack
        );

        // Full auto-classified imports route each ZIP to its exact folder
        let imported_shader = super::import_content_file_with_options(
            &paths,
            "zip-prof",
            ContentKind::ResourcePack,
            &shader_src,
            true,
        )
        .await?;
        assert_eq!(imported_shader.kind, ContentKind::Shader);
        assert!(paths
            .instance_shaderpacks_dir("zip-prof")
            .join("complementary.zip")
            .exists());

        let imported_nested = super::import_content_bytes_with_options(
            &paths,
            "zip-prof",
            ContentKind::ResourcePack,
            "bsl-nested.zip",
            nested_shader_bytes,
            true,
        )
        .await?;
        assert_eq!(imported_nested.kind, ContentKind::Shader);
        assert!(paths
            .instance_shaderpacks_dir("zip-prof")
            .join("bsl-nested.zip")
            .exists());

        let imported_rp = super::import_content_file_with_options(
            &paths,
            "zip-prof",
            ContentKind::Shader,
            &rp_src,
            true,
        )
        .await?;
        assert_eq!(imported_rp.kind, ContentKind::ResourcePack);
        assert!(paths
            .instance_resourcepacks_dir("zip-prof")
            .join("bare-bones.zip")
            .exists());

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_resource_pack_corrupt_pack_mcmeta_detection_and_toggle_preservation()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-mcmeta-check-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("rp-check").await?;
        let rp_dir = paths.instance_resourcepacks_dir("rp-check");

        // 1. Valid pack.mcmeta with UTF-8 BOM must NOT trigger a warning
        let valid_bom = rp_dir.join("valid-bom.zip");
        {
            let file = std::fs::File::create(&valid_bom)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(b"\xEF\xBB\xBF{\"pack\":{\"pack_format\":34,\"description\":\"OK\"}}")?;
            w.finish()?;
        }

        // 2. Malformed pack.mcmeta JSON (trailing comma / broken syntax)
        let broken_json = rp_dir.join("OutlinedOresCreateMod1-5-1.zip");
        {
            let file = std::fs::File::create(&broken_json)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(br#"{"pack":{"pack_format":34, "description": "Broken",}}"#)?;
            w.finish()?;
        }

        // 3. Missing pack.mcmeta completely
        let missing_meta = rp_dir.join("no-mcmeta.zip");
        {
            let file = std::fs::File::create(&missing_meta)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("assets/minecraft/textures/stone.png", SimpleFileOptions::default())?;
            w.write_all(b"fake")?;
            w.finish()?;
        }

        let items =
            super::list_instance_content(&paths, "rp-check", ContentKind::ResourcePack).await?;
        assert_eq!(items.len(), 3);

        let ok_item = items
            .iter()
            .find(|i| i.file_name == "valid-bom.zip")
            .ok_or("valid-bom.zip missing")?;
        assert!(ok_item.metadata_warning.is_none());

        let broken_item = items
            .iter()
            .find(|i| i.file_name == "OutlinedOresCreateMod1-5-1.zip")
            .ok_or("broken pack missing")?;
        let broken_warn = broken_item
            .metadata_warning
            .as_deref()
            .ok_or("expected warning for broken pack.mcmeta")?;
        assert!(broken_warn.contains("JSON"));

        let missing_item = items
            .iter()
            .find(|i| i.file_name == "no-mcmeta.zip")
            .ok_or("missing pack missing")?;
        assert!(missing_item
            .metadata_warning
            .as_deref()
            .is_some_and(|w| w.contains("Falta pack.mcmeta")));

        // Verify toggle .zip -> .zip.disabled -> .zip preserves metadata_warning & metadata_checked
        let disabled = toggle_content_item(
            &paths,
            "rp-check",
            ContentKind::ResourcePack,
            "OutlinedOresCreateMod1-5-1.zip",
            false,
        )
        .await?;
        assert_eq!(disabled.metadata_warning.as_deref(), Some(broken_warn));

        let idx_after_disable =
            InstanceContentIndex::load(&paths.instance_content_index_path("rp-check")).await;
        let idx_entry = idx_after_disable
            .find_by_file(
                ContentKind::ResourcePack,
                "OutlinedOresCreateMod1-5-1.zip.disabled",
            )
            .ok_or("index entry missing after disable")?;
        assert!(idx_entry.metadata_checked);
        assert_eq!(idx_entry.metadata_warning.as_deref(), Some(broken_warn));

        let reenabled = toggle_content_item(
            &paths,
            "rp-check",
            ContentKind::ResourcePack,
            "OutlinedOresCreateMod1-5-1.zip.disabled",
            true,
        )
        .await?;
        assert_eq!(reenabled.metadata_warning.as_deref(), Some(broken_warn));

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[test]
    fn test_fps_stack_for_loader_and_version_matrix() {
        let fabric_116 = super::fps_stack_for("fabric", "1.16.5");
        assert_eq!(fabric_116.len(), 9);
        assert!(fabric_116.iter().any(|(s, _)| *s == "phosphor"));
        assert!(!fabric_116.iter().any(|(s, _)| *s == "scalablelux"));

        let fabric_118 = super::fps_stack_for("fabric", "1.18.2");
        assert_eq!(fabric_118.len(), 10);
        assert!(fabric_118.iter().any(|(s, _)| *s == "starlight"));
        assert!(fabric_118.iter().any(|(s, _)| *s == "krypton"));

        let fabric_120 = super::fps_stack_for("fabric", "1.20.1");
        assert_eq!(fabric_120.len(), 10);
        assert!(fabric_120.iter().any(|(s, _)| *s == "badoptimizations"));
        assert!(fabric_120.iter().any(|(s, _)| *s == "starlight"));

        let fabric_121 = super::fps_stack_for("fabric", "1.21.4");
        assert_eq!(fabric_121.len(), 10);
        assert!(fabric_121.iter().any(|(s, _)| *s == "scalablelux"));

        let forge_116 = super::fps_stack_for("forge", "1.16.5");
        assert_eq!(forge_116.len(), 8);
        assert!(forge_116.iter().any(|(s, _)| *s == "embeddium"));
        assert!(forge_116.iter().any(|(s, _)| *s == "ai-improvements"));

        let forge_118 = super::fps_stack_for("forge", "1.18.2");
        assert_eq!(forge_118.len(), 9);
        assert!(forge_118.iter().any(|(s, _)| *s == "canary"));
        assert!(forge_118.iter().any(|(s, _)| *s == "starlight-forge"));

        let forge_119 = super::fps_stack_for("forge", "1.19.2");
        assert_eq!(forge_119.len(), 10);
        assert!(forge_119.iter().any(|(s, _)| *s == "immediatelyfast"));
        assert!(forge_119.iter().any(|(s, _)| *s == "canary"));

        let forge_120 = super::fps_stack_for("forge", "1.20.1");
        assert_eq!(forge_120.len(), 10);
        assert!(forge_120.iter().any(|(s, _)| *s == "embeddium"));
        assert!(forge_120.iter().any(|(s, _)| *s == "radium"));
        assert!(!forge_120.iter().any(|(s, _)| *s == "sodium"));

        let nf_1204 = super::fps_stack_for("neoforge", "1.20.4");
        assert_eq!(nf_1204.len(), 8);
        assert!(nf_1204.iter().any(|(s, _)| *s == "embeddium"));
        assert!(nf_1204.iter().any(|(s, _)| *s == "noisium"));

        let nf_1211 = super::fps_stack_for("neoforge", "1.21.1");
        assert_eq!(nf_1211.len(), 10);
        assert!(nf_1211.iter().any(|(s, _)| *s == "sodium"));
        assert!(nf_1211.iter().any(|(s, _)| *s == "scalablelux"));

        let nf_1214 = super::fps_stack_for("neoforge", "1.21.4");
        assert_eq!(nf_1214.len(), 10);
        assert!(nf_1214.iter().any(|(s, _)| *s == "sodium"));
        assert!(nf_1214.iter().any(|(s, _)| *s == "noisium"));
        assert!(!nf_1214.iter().any(|(s, _)| *s == "scalablelux"));

        assert!(super::fps_stack_for("vanilla", "1.21.4").is_empty());
    }

    #[tokio::test]
    async fn test_inspect_neoforge_mods_toml_and_logo_extraction()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-neoforge-mod-toml-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("nf-prof").await?;

        let logo_png: &[u8] = b"\x89PNG\r\n\x1a\nSODIUM_NF_LOGO_PNG";
        let jar_path = paths
            .instance_mods_dir("nf-prof")
            .join("sodium-neoforge-0.6.5+mc1.21.1.jar");
        {
            let file = std::fs::File::create(&jar_path)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("META-INF/neoforge.mods.toml", SimpleFileOptions::default())?;
            w.write_all(
                br#"
modLoader="javafml"
loaderVersion="[4,)"

[[mods]]
modId="sodium"
version="${file.jarVersion}"
displayName="Sodium"
logoFile="assets/sodium/icon.png"
"#,
            )?;
            // Also include an older mods.toml to verify neoforge.mods.toml takes precedence
            w.start_file("META-INF/mods.toml", SimpleFileOptions::default())?;
            w.write_all(b"[[mods]]\nmodId=\"legacy\"\ndisplayName=\"Legacy\"\n")?;
            w.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default())?;
            w.write_all(b"Manifest-Version: 1.0\r\nImplementation-Version: 0.6.5+mc1.21.1\r\n")?;
            w.start_file("assets/sodium/icon.png", SimpleFileOptions::default())?;
            w.write_all(logo_png)?;
            w.finish()?;
        }

        let items = super::list_instance_content(&paths, "nf-prof", ContentKind::Mod).await?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].mod_id.as_deref(), Some("sodium"));
        assert_eq!(items[0].display_name, "Sodium");
        assert_eq!(items[0].version.as_deref(), Some("0.6.5+mc1.21.1"));
        assert_eq!(
            items[0].icon_url.as_deref(),
            Some(super::encode_png_data_url(logo_png).as_str())
        );

        let stack_1211 =
            super::get_optimization_stack_info(&paths, "nf-prof", "neoforge", "1.21.1").await?;
        assert_eq!(stack_1211.total_count, 10);
        assert_eq!(stack_1211.installed_count, 1);
        assert!(stack_1211.supports_distant_horizons);
        assert!(!stack_1211.supports_c2me);

        let stack_1204 =
            super::get_optimization_stack_info(&paths, "nf-prof", "neoforge", "1.20.4").await?;
        assert_eq!(stack_1204.total_count, 8);
        assert!(!stack_1204.supports_distant_horizons);

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_inspect_forge_mods_toml_and_logo_extraction()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-forge-mod-toml-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("forge-prof").await?;

        let logo_png: &[u8] = b"\x89PNG\r\n\x1a\nEMBEDDIUM_LOGO_PNG";
        let jar_path = paths
            .instance_mods_dir("forge-prof")
            .join("embeddium-0.3.31+mc1.20.1.jar");
        {
            let file = std::fs::File::create(&jar_path)?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("META-INF/mods.toml", SimpleFileOptions::default())?;
            w.write_all(
                br#"
modLoader="javafml"
loaderVersion="[47,)"

[[mods]]
modId="embeddium"
version="${file.jarVersion}"
displayName="Embeddium" # Render engine
logoFile="embeddium_icon.png"

[[dependencies.embeddium]]
modId="forge"
mandatory=true
"#,
            )?;
            w.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default())?;
            w.write_all(b"Manifest-Version: 1.0\r\nImplementation-Version: 0.3.31+mc1.20.1\r\n")?;
            w.start_file("embeddium_icon.png", SimpleFileOptions::default())?;
            w.write_all(logo_png)?;
            w.finish()?;
        }

        let items = super::list_instance_content(&paths, "forge-prof", ContentKind::Mod).await?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].mod_id.as_deref(), Some("embeddium"));
        assert_eq!(items[0].display_name, "Embeddium");
        assert_eq!(items[0].version.as_deref(), Some("0.3.31+mc1.20.1"));
        assert_eq!(
            items[0].icon_url.as_deref(),
            Some(super::encode_png_data_url(logo_png).as_str())
        );

        let stack = super::get_optimization_stack_info(&paths, "forge-prof", "forge", "1.20.1").await?;
        assert_eq!(stack.total_count, 10);
        assert_eq!(stack.installed_count, 1);
        assert!(!stack.supports_c2me);
        assert!(!stack.supports_bobby);
        assert!(stack.supports_distant_horizons);

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_mod_required_by_with_fabric_alias_and_forge_dependencies()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-req-by-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("dep-prof").await?;
        let mods_dir = paths.instance_mods_dir("dep-prof");

        // Fabric API mod
        {
            let file = std::fs::File::create(mods_dir.join("fabric-api-0.110.jar"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("fabric.mod.json", SimpleFileOptions::default())?;
            w.write_all(
                br#"{"schemaVersion":1,"id":"fabric-api","name":"Fabric API","version":"0.110","description":"Core hooks for Fabric"}"#,
            )?;
            w.finish()?;
        }

        // Bobby depends on "fabric" alias (must normalize to fabric-api)
        {
            let file = std::fs::File::create(mods_dir.join("bobby-5.2.jar"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("fabric.mod.json", SimpleFileOptions::default())?;
            w.write_all(
                br#"{"schemaVersion":1,"id":"bobby","name":"Bobby","version":"5.2","description":"View distance beyond server limit","depends":{"fabric":"*","minecraft":"1.21.11"}}"#,
            )?;
            w.finish()?;
        }

        // Forge-style mod depending on another mod via [[dependencies.*]]
        {
            let file = std::fs::File::create(mods_dir.join("oculus-1.7.jar"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("META-INF/mods.toml", SimpleFileOptions::default())?;
            w.write_all(
                br#"
[[mods]]
modId="oculus"
displayName="Oculus"
version="1.7"
description="Shader loader"

[[dependencies.oculus]]
modId="fabric-api"
mandatory=true
"#,
            )?;
            w.finish()?;
        }

        let mods = super::list_instance_content(&paths, "dep-prof", ContentKind::Mod).await?;
        let fabric_api = mods
            .iter()
            .find(|m| m.mod_id.as_deref() == Some("fabric-api"))
            .ok_or("fabric-api missing")?;
        assert_eq!(fabric_api.description.as_deref(), Some("Core hooks for Fabric"));
        assert!(fabric_api.required_by.contains(&"Bobby".to_string()));
        assert!(fabric_api.required_by.contains(&"Oculus".to_string()));

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_resource_pack_scanner_optifine_format_adapt_and_skin_exclusion()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let tmp = std::env::temp_dir().join(format!(
            "vexel-rp-scan-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let paths = LauncherPaths::with_root(tmp.clone());
        paths.ensure_instance_dirs("rp-prof").await?;
        let rp_dir = paths.instance_resourcepacks_dir("rp-prof");

        // 1. Internal _launcher_skin.zip must be excluded from listing
        {
            let file = std::fs::File::create(rp_dir.join("_launcher_skin.zip"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(br#"{"pack":{"pack_format":34,"description":"Internal"}}"#)?;
            w.finish()?;
        }

        // 2. OptiFine fullbright pack + §8 formatting codes
        {
            let file = std::fs::File::create(rp_dir.join("FullBright §8v2.zip"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(r#"{"pack":{"pack_format":15,"description":"§aFullbright §7Pack"}}"#.as_bytes())?;
            w.start_file("assets/minecraft/optifine/lightmap/world0.png", SimpleFileOptions::default())?;
            w.write_all(b"dummy")?;
            w.finish()?;
        }

        // 3. Outdated simple texture pack (format 22 = 1.20.4)
        {
            let file = std::fs::File::create(rp_dir.join("lower_shield.zip"))?;
            let mut w = zip::ZipWriter::new(file);
            w.start_file("pack.mcmeta", SimpleFileOptions::default())?;
            w.write_all(br#"{"pack":{"pack_format":22,"description":"Lower Shield"}}"#)?;
            w.start_file("assets/minecraft/models/item/shield.json", SimpleFileOptions::default())?;
            w.write_all(b"{}")?;
            w.finish()?;
        }

        let packs = super::list_instance_content_for_version(
            &paths,
            "rp-prof",
            ContentKind::ResourcePack,
            Some("1.21.11"),
        )
        .await?;
        assert_eq!(packs.len(), 2);
        assert!(packs.iter().all(|p| p.file_name != "_launcher_skin.zip"));

        let fb = packs
            .iter()
            .find(|p| p.file_name.starts_with("FullBright"))
            .ok_or("FullBright missing")?;
        assert_eq!(fb.display_name, "FullBright v2");
        assert_eq!(fb.description.as_deref(), Some("Fullbright Pack"));
        assert!(fb.optifine_warning.is_some());
        assert!(fb.pack_compat_warning.is_some());

        let ls = packs
            .iter()
            .find(|p| p.file_name == "lower_shield.zip")
            .ok_or("lower_shield missing")?;
        assert!(ls.pack_compat_warning.is_some());
        assert!(ls.pack_can_adapt);

        // Adapt lower_shield.zip to 1.21.11 and verify .bak is created and warning clears
        let bak_name = super::adapt_resource_pack_format(
            &paths,
            "rp-prof",
            "lower_shield.zip",
            "1.21.11",
        )
        .await?;
        assert_eq!(bak_name, "lower_shield.zip.bak");
        assert!(rp_dir.join("lower_shield.zip.bak").exists());

        let after = super::list_instance_content_for_version(
            &paths,
            "rp-prof",
            ContentKind::ResourcePack,
            Some("1.21.11"),
        )
        .await?;
        let ls_after = after
            .iter()
            .find(|p| p.file_name == "lower_shield.zip")
            .ok_or("lower_shield missing after adapt")?;
        assert!(ls_after.pack_compat_warning.is_none());
        assert!(!ls_after.pack_can_adapt);

        let _ = tokio::fs::remove_dir_all(&tmp).await;
        Ok(())
    }

    #[test]
    fn test_sanitize_modrinth_body_html_strips_raw_tags_and_scripts() {
        let raw = "<p>Hola <b>mundo</b></p><script>alert(1)</script><br/><a href=\"https://modrinth.com\">Modrinth</a>";
        let clean = super::sanitize_modrinth_body_html(raw);
        assert!(!clean.contains("<script"));
        assert!(!clean.contains("alert(1)"));
        assert!(!clean.contains("<b>"));
        assert!(clean.contains("Hola mundo"));
        assert!(clean.contains("Modrinth"));
    }
}
