use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModCategory {
    Plugin,
    Ui,
    Skin,
    Facepack,
    Logopack,
    Kitpack,
    Stadium,
    Camera,
    Tactic,
    Data,
    Tool,
    Modpack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AccessTier {
    Public,
    EarlyAccess,
    Plus,
    Paid,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum OverwriteMode {
    #[default]
    Always,
    IfMissing,
    Never,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TrustLevel {
    Verified,
    Community,
    LocalUnsigned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCompat {
    pub fm: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_max: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDep {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModRequires {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bepinex: Option<String>,
    #[serde(default)]
    pub mods: Vec<ModDep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRule {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub overwrite: OverwriteMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ConfigFieldType {
    Boolean,
    Slider,
    Number,
    Select,
    Text,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFieldSchema {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub field_type: ConfigFieldType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSectionSchema {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_en: Option<String>,
    pub fields: Vec<ConfigFieldSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSchema {
    #[serde(default)]
    pub sections: Vec<ConfigSectionSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModManifest {
    pub schema: u32,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub version: String,
    pub author: String,
    pub category: ModCategory,
    pub game: GameCompat,
    #[serde(default)]
    pub requires: ModRequires,
    #[serde(default)]
    pub conflicts: Vec<String>,
    pub install: Vec<InstallRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_schema: Option<ConfigSchema>,
    pub license: String,
    pub access: AccessTier,
    #[serde(default)]
    pub contains_licensed_assets: bool,
    pub executes_code: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    pub files: Vec<ManifestFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

const WHITELIST_PREFIXES: &[&str] = &[
    "BepInEx/plugins/",
    "BepInEx/config/",
    "BepInEx/patchers/",
    "fm_Data/StreamingAssets/aa/StandaloneWindows64/",
    "fm.app/Contents/Resources/Data/StreamingAssets/aa/StandaloneOSX/",
    "data/",
    "skins/",
    "graphics/",
    "editor data/",
    "tactics/",
];

const DOCS_WHITELIST_PREFIXES: &[&str] = &[
    "$docs/skins/",
    "$docs/graphics/",
    "$docs/editor data/",
    "$docs/tactics/",
    "$docs/filters/",
    "$docs/views/",
];

const FORBIDDEN_TARGET_NAMES: &[&str] = &[
    "fm.exe",
    "fm26.exe",
    "fm27.exe",
    "unityplayer.dll",
    "gameassembly.dll",
    "gameassembly.dylib",
    "unityplayer.dylib",
    "libdoorstop.dylib",
    "run_bepinex.sh",
    "winhttp.dll",
    "version.dll",
    "doorstop_config.ini",
];

pub fn normalize_rel_slashes(raw: &str) -> String {
    raw.replace('\\', "/").trim_start_matches("./").to_string()
}

pub fn validate_mod_id(id: &str) -> Result<(), String> {
    let s = id.trim();
    if s.len() < 3 || s.len() > 64 {
        return Err(format!("Mod ID uzunluğu geçersiz (3-64): {id}"));
    }
    if !s.contains('.') || s.contains("..") || s.contains('/') || s.contains('\\') {
        return Err(format!("Geçersiz Mod ID biçimi: {id}"));
    }
    let bytes = s.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return Err(format!("Mod ID harf veya rakamla başlamalı: {id}"));
    }
    if !bytes[bytes.len() - 1].is_ascii_lowercase() && !bytes[bytes.len() - 1].is_ascii_digit() {
        return Err(format!("Mod ID harf veya rakamla bitmeli: {id}"));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-' || c == '_')
    {
        return Err(format!("Mod ID izin verilmeyen karakter içeriyor: {id}"));
    }
    Ok(())
}

pub fn validate_mod_version(ver: &str) -> Result<(), String> {
    let s = ver.trim();
    if s.is_empty() || s.len() > 32 {
        return Err(format!("Sürüm uzunluğu geçersiz (1-32): {ver}"));
    }
    if s.contains("..") || s.contains('/') || s.contains('\\') {
        return Err(format!("Geçersiz sürüm dizgisi: {ver}"));
    }
    let first = s.as_bytes()[0];
    if !first.is_ascii_alphanumeric() {
        return Err(format!("Sürüm harf veya rakamla başlamalı: {ver}"));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '_' | '-'))
    {
        return Err(format!("Sürüm geçersiz karakter içeriyor: {ver}"));
    }
    Ok(())
}

pub fn validate_config_rel_path(cfg: &str) -> Result<PathBuf, String> {
    let pb = validate_rel_no_traversal(cfg)?;
    let norm = normalize_rel_slashes(cfg);
    let lower = norm.to_ascii_lowercase();
    if !lower.starts_with("bepinex/config/")
        || !lower.ends_with(".cfg")
        || norm.len() <= "BepInEx/config/.cfg".len()
    {
        return Err(format!("Geçersiz configFile yolu: {cfg}"));
    }
    Ok(pb)
}

pub fn validate_rel_no_traversal(raw: &str) -> Result<PathBuf, String> {
    if raw.contains('\0') {
        return Err("Path contains null byte".to_string());
    }
    let norm = normalize_rel_slashes(raw);
    if norm.is_empty() {
        return Err("Empty path".to_string());
    }
    if norm.starts_with('/') || norm.starts_with('\\') {
        return Err(format!("Absolute path rejected: {raw}"));
    }
    if norm.len() >= 2 && norm.as_bytes()[1] == b':' {
        return Err(format!("Drive prefix rejected: {raw}"));
    }
    let p = Path::new(&norm);
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(format!("Unsafe path component in: {raw}")),
        }
    }
    Ok(p.to_path_buf())
}

pub fn validate_target_rel_path(rel_path: &str) -> Result<PathBuf, String> {
    let norm = normalize_rel_slashes(rel_path);
    let pb = validate_rel_no_traversal(&norm)?;
    let norm_lower = norm.to_ascii_lowercase();

    if let Some(fname) = Path::new(&norm_lower).file_name().and_then(|n| n.to_str()) {
        if FORBIDDEN_TARGET_NAMES.contains(&fname) {
            // Allow harmless bundled reference copies of doorstop_config.ini nested inside BepInEx/plugins/<mod>/...
            let is_nested_plugin_ini =
                fname == "doorstop_config.ini" && norm_lower.starts_with("bepinex/plugins/");
            if !is_nested_plugin_ini {
                return Err(format!(
                    "Protected core game/proxy file cannot be overwritten by a mod: {rel_path}"
                ));
            }
        }
    }

    if let Some(after_docs) = norm_lower.strip_prefix("$docs/") {
        if after_docs.is_empty() || after_docs.starts_with('$') {
            return Err(format!("Invalid $docs target path: {rel_path}"));
        }
        let allowed_docs = DOCS_WHITELIST_PREFIXES
            .iter()
            .any(|prefix| norm_lower.starts_with(prefix));
        if !allowed_docs {
            return Err(format!(
                "Target path '{rel_path}' is outside allowed FM27 Documents folders"
            ));
        }
        return Ok(pb);
    }

    let allowed = WHITELIST_PREFIXES
        .iter()
        .any(|prefix| norm_lower.starts_with(&prefix.to_ascii_lowercase()));
    if !allowed {
        return Err(format!(
            "Target path '{rel_path}' is outside allowed FMRedux whitelist directories"
        ));
    }
    Ok(pb)
}

pub fn detect_executes_code(files: &[ManifestFile]) -> bool {
    files.iter().any(|f| {
        let lower = f.path.to_ascii_lowercase();
        lower.ends_with(".dll") || lower.ends_with(".exe")
    })
}

pub fn validate_manifest(m: &ModManifest) -> Result<(), String> {
    if m.schema != 1 {
        return Err(format!("Unsupported manifest schema: {}", m.schema));
    }
    validate_mod_id(&m.id)?;
    validate_mod_version(&m.version)?;
    if m.name.trim().len() < 2 {
        return Err("Mod name too short".to_string());
    }
    if m.install.is_empty() {
        return Err("Manifest install rules cannot be empty".to_string());
    }
    if m.files.is_empty() {
        return Err("Manifest files cannot be empty".to_string());
    }
    if m.contains_licensed_assets && m.access != AccessTier::Public {
        return Err("Mods containing licensed assets must always be public/free".to_string());
    }
    for rule in &m.install {
        if !rule.from.is_empty() && rule.from != "." && rule.from != "./" {
            validate_rel_no_traversal(&rule.from)?;
        }
        let mut to_check = normalize_rel_slashes(&rule.to);
        if !to_check.ends_with('/') {
            to_check.push('/');
        }
        validate_target_rel_path(&format!("{to_check}probe.dat"))?;
    }
    for file in &m.files {
        validate_rel_no_traversal(&file.path)?;
        if file.sha256.len() != 64 || !file.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("Invalid sha256 for file {}", file.path));
        }
    }
    if let Some(cfg) = &m.config_file {
        validate_config_rel_path(cfg)?;
    }
    if let Some(url) = &m.support_url {
        crate::security::validate_https_url(url, false)?;
    }
    if let Some(url) = &m.homepage_url {
        crate::security::validate_https_url(url, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_system_dirs() {
        assert!(validate_target_rel_path("../winhttp.dll").is_err());
        assert!(validate_target_rel_path("BepInEx/plugins/../../fm.exe").is_err());
        assert!(validate_target_rel_path("BepInEx/core/BepInEx.Core.dll").is_err());
        assert!(validate_target_rel_path("BepInEx/plugins/fm.exe").is_err());
        assert!(validate_target_rel_path("C:\\Windows\\System32\\evil.dll").is_err());
        assert!(validate_target_rel_path("/etc/passwd").is_err());
        assert!(validate_target_rel_path("fm_Data/Managed/Assembly.dll").is_err());
        assert!(validate_target_rel_path("BepInEx/plugins/MyMod/Mod.dll").is_ok());
        assert!(validate_target_rel_path("graphics/faces/pack/config.xml").is_ok());
        assert!(
            validate_target_rel_path("fm_Data/StreamingAssets/aa/StandaloneWindows64/ui.bundle")
                .is_ok()
        );
        assert!(validate_target_rel_path("$docs/skins/fmredux-crimson/skin_config.xml").is_ok());
        assert!(validate_target_rel_path("$docs/../evil.dll").is_err());
    }

    #[test]
    fn rejects_malicious_mod_ids_versions_and_urls() {
        assert!(validate_mod_id("../evil.mod").is_err());
        assert!(validate_mod_id("FMRedux.Upper").is_err());
        assert!(validate_mod_id("fmredux/mod").is_err());
        assert!(validate_mod_id("fmredux.fm24-skin").is_ok());

        assert!(validate_mod_version("../../1.0").is_err());
        assert!(validate_mod_version("1.0.0-beta.1").is_ok());

        assert!(validate_config_rel_path("BepInEx/config/../../boot.ini").is_err());
        assert!(validate_config_rel_path("BepInEx/config/tr.fm27.test.cfg").is_ok());
    }

    #[test]
    fn enforces_licensed_assets_free_rule() {
        let m = ModManifest {
            schema: 1,
            id: "test.faces".into(),
            name: "Faces".into(),
            summary: None,
            version: "1.0.0".into(),
            author: "tester".into(),
            category: ModCategory::Facepack,
            game: GameCompat {
                fm: "27".into(),
                build_min: None,
                build_max: None,
            },
            requires: ModRequires::default(),
            conflicts: vec![],
            install: vec![InstallRule {
                from: "faces/".into(),
                to: "graphics/faces/".into(),
                overwrite: OverwriteMode::Always,
            }],
            config_file: None,
            config_schema: None,
            license: "free".into(),
            access: AccessTier::Paid,
            contains_licensed_assets: true,
            executes_code: false,
            support_url: None,
            homepage_url: None,
            changelog: None,
            files: vec![ManifestFile {
                path: "faces/1.png".into(),
                sha256: "a".repeat(64),
                size: 100,
            }],
            signature: None,
        };
        assert!(validate_manifest(&m).is_err());
    }
}
