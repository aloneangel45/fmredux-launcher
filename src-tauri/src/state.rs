use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::manifest::{ModCategory, ModManifest, TrustLevel};

pub fn generate_install_id() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("inst_{}", hex::encode(bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LinkMethod {
    Hardlink,
    Symlink,
    CopyFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModVersion {
    pub version: String,
    pub package_dir: String,
    pub manifest: ModManifest,
    pub trust: TrustLevel,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FmTarget {
    pub id: String,
    pub label: String,
    pub docs_dir: String,
    pub detected: bool,
}

fn default_fm27_targets() -> Vec<String> {
    vec!["fm27".into()]
}

pub fn is_multi_fm_graphics_mod(id: &str, category: &ModCategory) -> bool {
    let lower = id.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "fmredux.kits-3d-full"
            | "fmredux.turkce-spiker"
            | "fmredux.broadcast-ui"
            | "fmredux.real-name-fix"
            | "fmredux.fm24-skin"
    ) || lower.contains("kits-3d")
        || lower.contains("3d-kit")
    {
        return false;
    }
    if matches!(
        lower.as_str(),
        "fmredux.logos-full"
            | "fmredux.kits-2d-full"
            | "fmredux.faces-full"
            | "fmredux.faces-cutout-full"
            | "fmredux.world-trophy-pack"
    ) {
        return true;
    }
    matches!(category, ModCategory::Logopack | ModCategory::Facepack | ModCategory::Kitpack)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub author: String,
    pub category: ModCategory,
    pub active_version: String,
    pub versions: Vec<InstalledModVersion>,
    pub auto_update: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_url: Option<String>,
    #[serde(default)]
    pub multi_fm_graphics: bool,
    #[serde(default = "default_fm27_targets")]
    pub enabled_targets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModProfile {
    pub id: String,
    pub name: String,
    pub enabled_mods: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployedLink {
    pub mod_id: String,
    pub version: String,
    pub target_rel: String,
    pub source_abs: String,
    pub method: LinkMethod,
    pub backed_up_original: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRecord {
    pub id: String,
    pub created_at: String,
    pub reason: String,
    pub active_profile_id: String,
    pub enabled_mods_before: Vec<String>,
    pub links_before: Vec<DeployedLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAction {
    pub action: String, // "enable" | "disable" | "switch_profile" | "switch_version"
    pub mod_id: String,
    pub version: Option<String>,
    pub profile_id: Option<String>,
    pub created_at: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub language: String,
    pub theme: String,
    pub download_limit_mbps: u32,
    pub telemetry_enabled: bool,
    pub crash_reports_enabled: bool,
    pub onboarding_completed: bool,
    pub api_base_url: String,
    #[serde(default = "default_true")]
    pub hide_bepinex_console: bool,
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default = "default_true")]
    pub beta_channel_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_save_backup_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_showcase_id: Option<String>,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            language: "tr".into(),
            theme: "dark".into(),
            download_limit_mbps: 0,
            telemetry_enabled: false,
            crash_reports_enabled: false,
            onboarding_completed: false,
            api_base_url: "https://fmredux.com".into(),
            hide_bepinex_console: true,
            discord_rpc_enabled: true,
            beta_channel_enabled: true,
            auto_save_backup_enabled: true,
            last_seen_version: None,
            last_seen_showcase_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherState {
    pub schema: u32,
    #[serde(default = "generate_install_id")]
    pub install_id: String,
    pub game_dir: String,
    pub library_dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_docs_dir: Option<String>,
    #[serde(default)]
    pub fm_targets: Vec<FmTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_launch_game_id: Option<String>,
    pub active_profile_id: String,
    #[serde(default)]
    pub last_synced_profile_id: String,
    #[serde(default)]
    pub last_synced_enabled_mods: Vec<String>,
    pub profiles: Vec<ModProfile>,
    pub installed_mods: Vec<InstalledMod>,
    pub active_links: Vec<DeployedLink>,
    pub snapshots: Vec<SnapshotRecord>,
    pub pending_queue: Vec<PendingAction>,
    pub settings: LauncherSettings,
}

impl LauncherState {
    pub fn new_default(game_dir: &Path, library_dir: &Path) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            schema: 1,
            install_id: generate_install_id(),
            game_dir: game_dir.to_string_lossy().to_string(),
            library_dir: library_dir.to_string_lossy().to_string(),
            user_docs_dir: None,
            fm_targets: crate::game_detect::detect_fm_targets(None),
            active_launch_game_id: Some("fm27".into()),
            active_profile_id: "default-superlig".into(),
            last_synced_profile_id: "default-superlig".into(),
            last_synced_enabled_mods: vec![],
            profiles: vec![
                ModProfile {
                    id: "default-superlig".into(),
                    name: "Süper Lig Yayın".into(),
                    enabled_mods: vec![],
                    created_at: now.clone(),
                },
                ModProfile {
                    id: "vanilla".into(),
                    name: "Temiz / Vanilla".into(),
                    enabled_mods: vec![],
                    created_at: now,
                },
            ],
            installed_mods: vec![],
            active_links: vec![],
            snapshots: vec![],
            pending_queue: vec![],
            settings: LauncherSettings::default(),
        }
    }

    pub fn refresh_fm_targets(&mut self) {
        let fm27_override = self
            .user_docs_dir
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let detected = crate::game_detect::detect_fm_targets(fm27_override.as_deref());
        // Preserve custom targets added manually by user
        let custom: Vec<FmTarget> = self
            .fm_targets
            .iter()
            .filter(|t| !matches!(t.id.as_str(), "fm27" | "fm26" | "fm24" | "fm23" | "fm22"))
            .cloned()
            .collect();
        let mut merged = detected;
        for c in custom {
            if !merged.iter().any(|t| t.id == c.id) {
                merged.push(c);
            }
        }
        // If fm27 wasn't found (e.g., isolated test), synthesize fallback entry
        if !merged.iter().any(|t| t.id == "fm27") {
            merged.insert(
                0,
                FmTarget {
                    id: "fm27".into(),
                    label: "FM27".into(),
                    docs_dir: self.effective_fm_docs_dir().to_string_lossy().to_string(),
                    detected: true,
                },
            );
        }
        self.fm_targets = merged;
    }

    pub fn effective_fm_docs_dir(&self) -> PathBuf {
        if let Some(custom) = &self.user_docs_dir {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        if crate::game_detect::infer_fm_version(&self.game_dir) == "26" {
            let fm27_dir = crate::game_detect::default_fm_user_data_dir("27");
            let fm26_dir = crate::game_detect::default_fm_user_data_dir("26");
            if let Some(d26) = fm26_dir {
                if d26.is_dir() && !fm27_dir.as_ref().is_some_and(|d| d.is_dir()) {
                    return d26;
                }
            }
        }
        crate::game_detect::default_fm_user_data_dir("27")
            .unwrap_or_else(|| PathBuf::from(&self.library_dir).join("fm_user_docs"))
    }

    pub fn resolve_validated_target_path(&self, target_rel: &str) -> Result<PathBuf, String> {
        let clean = crate::manifest::validate_target_rel_path(target_rel)?;
        let norm = crate::manifest::normalize_rel_slashes(target_rel);
        let lower = norm.to_ascii_lowercase();
        if let Some(sub) = lower.strip_prefix("$docs/") {
            let orig_sub = &norm["$docs/".len()..];
            if sub.is_empty() || orig_sub.is_empty() {
                return Err("Boş $docs hedef yolu.".into());
            }
            return Ok(self.effective_fm_docs_dir().join(orig_sub));
        }
        if self.game_dir.trim().is_empty() {
            return Err("FM27 oyun klasörü henüz seçilmedi.".into());
        }
        Ok(PathBuf::from(&self.game_dir).join(clean))
    }

    pub fn active_profile(&self) -> Option<&ModProfile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
    }

    pub fn active_profile_mut(&mut self) -> Option<&mut ModProfile> {
        let id = self.active_profile_id.clone();
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn save(&self) -> Result<(), String> {
        let lib = PathBuf::from(&self.library_dir);
        fs::create_dir_all(&lib).map_err(|e| format!("Kütüphane klasörü oluşturulamadı: {e}"))?;
        let state_path = lib.join("state.json");
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("State serialize hatası: {e}"))?;
        crate::security::atomic_write_bytes(&state_path, data.as_bytes())
    }

    pub fn load_or_create(game_dir: &Path, library_dir: &Path) -> Result<Self, String> {
        let state_path = library_dir.join("state.json");
        if state_path.exists() {
            match fs::read_to_string(&state_path) {
                Ok(text) => match serde_json::from_str::<LauncherState>(&text) {
                    Ok(mut st) => {
                        let mut dirty = !text.contains("\"installId\"");
                        if st.install_id.trim().is_empty() {
                            st.install_id = generate_install_id();
                            dirty = true;
                        }
                        if st.game_dir.is_empty() && !game_dir.as_os_str().is_empty() {
                            st.game_dir = game_dir.to_string_lossy().to_string();
                            dirty = true;
                        }
                        if st.library_dir.trim().is_empty() && !library_dir.as_os_str().is_empty() {
                            st.library_dir = library_dir.to_string_lossy().to_string();
                            dirty = true;
                        }
                        match crate::security::validate_trusted_api_base_url(&st.settings.api_base_url) {
                            Ok(norm) => {
                                if st.settings.api_base_url != norm {
                                    st.settings.api_base_url = norm;
                                    dirty = true;
                                }
                            }
                            Err(_) => {
                                st.settings.api_base_url = "https://fmredux.com".into();
                                dirty = true;
                            }
                        }
                        for m in &mut st.installed_mods {
                            let expected_multi = is_multi_fm_graphics_mod(&m.id, &m.category);
                            if m.multi_fm_graphics != expected_multi {
                                m.multi_fm_graphics = expected_multi;
                                dirty = true;
                            }
                            if m.enabled_targets.is_empty() {
                                m.enabled_targets = default_fm27_targets();
                                dirty = true;
                            }
                        }
                        st.refresh_fm_targets();
                        if dirty && !st.library_dir.trim().is_empty() {
                            let _ = st.save();
                        }
                        return Ok(st);
                    }
                    Err(_) => {
                        let bak = library_dir.join(format!(
                            "state.json.corrupt-{}.bak",
                            Utc::now().timestamp()
                        ));
                        let _ = fs::rename(&state_path, bak);
                    }
                },
                Err(_) => {
                    let bak = library_dir.join(format!(
                        "state.json.unreadable-{}.bak",
                        Utc::now().timestamp()
                    ));
                    let _ = fs::rename(&state_path, bak);
                }
            }
        }
        let st = Self::new_default(game_dir, library_dir);
        if !library_dir.as_os_str().is_empty() {
            let _ = st.save();
        }
        Ok(st)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPointer {
    pub game_dir: String,
    pub library_dir: String,
}

pub fn bootstrap_file_path() -> PathBuf {
    if let Ok(over) = std::env::var("FMREDUX_BOOTSTRAP_DIR") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("bootstrap.json");
        }
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("FMReduxLauncher")
            .join("bootstrap.json");
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home
            .join("Library/Application Support/FMReduxLauncher")
            .join("bootstrap.json");
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home
            .join(".local/share/FMReduxLauncher")
            .join("bootstrap.json");
    }
    PathBuf::from("bootstrap.json")
}

pub fn load_bootstrap() -> Option<BootstrapPointer> {
    let p = bootstrap_file_path();
    let text = fs::read_to_string(p).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_bootstrap(ptr: &BootstrapPointer) -> Result<(), String> {
    let p = bootstrap_file_path();
    let json = serde_json::to_string_pretty(ptr).map_err(|e| e.to_string())?;
    crate::security::atomic_write_bytes(&p, json.as_bytes())
}

pub fn clear_bootstrap() {
    let p = bootstrap_file_path();
    let _ = fs::remove_file(&p);
    if let Some(parent) = p.parent() {
        let _ = fs::remove_dir(parent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn generates_and_persists_anonymous_install_id() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();

        let created = LauncherState::load_or_create(&game, &lib).unwrap();
        assert!(created.install_id.starts_with("inst_"));
        assert_eq!(created.install_id.len(), 5 + 32);

        let reloaded = LauncherState::load_or_create(&game, &lib).unwrap();
        assert_eq!(reloaded.install_id, created.install_id);
    }

    #[test]
    fn backfills_install_id_when_loading_legacy_state_json() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&lib).unwrap();

        let mut legacy = serde_json::to_value(LauncherState::new_default(&game, &lib)).unwrap();
        legacy.as_object_mut().unwrap().remove("installId");
        fs::write(
            lib.join("state.json"),
            serde_json::to_string_pretty(&legacy).unwrap(),
        )
        .unwrap();

        let loaded = LauncherState::load_or_create(&game, &lib).unwrap();
        assert!(loaded.install_id.starts_with("inst_"));
        assert_eq!(loaded.install_id.len(), 5 + 32);

        let loaded_again = LauncherState::load_or_create(&game, &lib).unwrap();
        assert_eq!(loaded_again.install_id, loaded.install_id);
    }
}
