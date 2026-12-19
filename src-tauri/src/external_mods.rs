use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::manifest::normalize_rel_slashes;
use crate::state::LauncherState;
use crate::vfs::compute_mod_file_mappings;

const MAX_DIR_SIZE_FILES: usize = 400;
const GRAPHICS_CATEGORIES: &[&str] = &[
    "faces",
    "kits",
    "logos",
    "trophies",
    "stadiums",
    "backgrounds",
    "icons",
    "pitch",
    "ads",
    "flags",
    "media",
];
const WORLD_CONFEDERATIONS: &[&str] = &["AFC ", "CAF ", "CONCACAF ", "CONMEBOL ", "OFC ", "UEFA "];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ExternalModKind {
    PluginDir,
    PluginDll,
    Skin,
    EditorData,
    Graphics,
}

impl ExternalModKind {
    fn key(self) -> &'static str {
        match self {
            Self::PluginDir => "pluginDir",
            Self::PluginDll => "pluginDll",
            Self::Skin => "skin",
            Self::EditorData => "editorData",
            Self::Graphics => "graphics",
        }
    }

    fn location_label(self) -> &'static str {
        match self {
            Self::PluginDir | Self::PluginDll => "BepInEx/plugins",
            Self::Skin => "Belgeler/skins",
            Self::EditorData => "Belgeler/editor data",
            Self::Graphics => "Belgeler/graphics",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSubItem {
    pub target: String,
    pub display_name: String,
    pub enabled: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalModItem {
    pub id: String,
    pub kind: ExternalModKind,
    pub targets: Vec<String>,
    pub display_name: String,
    pub enabled: bool,
    pub active_count: usize,
    pub total_count: usize,
    pub size_bytes: u64,
    pub location_label: String,
    pub parent_dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_items: Vec<ExternalSubItem>,
}

pub fn validate_single_segment(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 180 {
        return Err("Mod adı boş veya çok uzun.".into());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("Geçersiz mod dosya adı.".into());
    }
    let forbidden = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if trimmed
        .chars()
        .any(|c| c.is_control() || forbidden.contains(&c))
    {
        return Err("Mod adında izin verilmeyen karakter var.".into());
    }
    Ok(trimmed.to_string())
}

pub fn validate_rel_target(kind: ExternalModKind, target: &str) -> Result<String, String> {
    let norm = target.trim().replace('\\', "/");
    if norm.is_empty() || norm.starts_with('/') || norm.ends_with('/') {
        return Err("Geçersiz mod hedef yolu.".into());
    }
    let parts: Vec<&str> = norm.split('/').collect();
    match kind {
        ExternalModKind::Graphics => {
            if parts.is_empty() || parts.len() > 2 {
                return Err("Grafik modu yolu en fazla 2 klasör derinliğinde olabilir.".into());
            }
        }
        _ => {
            if parts.len() != 1 {
                return Err("Mod yolu tek klasör/dosya adı olmalıdır.".into());
            }
        }
    }
    let mut clean_parts = Vec::with_capacity(parts.len());
    for p in parts {
        clean_parts.push(validate_single_segment(p)?);
    }
    Ok(clean_parts.join("/"))
}

fn is_symlink_path(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

#[derive(Default)]
struct VfsOwnedRoots {
    plugins: HashSet<String>,
    skins: HashSet<String>,
    editor_data: HashSet<String>,
    graphics: HashSet<String>,
}

impl VfsOwnedRoots {
    fn record_target_rel(&mut self, target_rel: &str) {
        let norm = normalize_rel_slashes(target_rel).to_ascii_lowercase();
        if let Some(rest) = norm.strip_prefix("bepinex/plugins/") {
            if let Some(top) = rest.split('/').next().filter(|s| !s.is_empty()) {
                self.plugins.insert(top.to_string());
            }
        } else if let Some(rest) = norm.strip_prefix("$docs/skins/") {
            if let Some(top) = rest.split('/').next().filter(|s| !s.is_empty()) {
                self.skins.insert(top.to_string());
            }
        } else if let Some(rest) = norm.strip_prefix("$docs/editor data/") {
            if let Some(top) = rest.split('/').next().filter(|s| !s.is_empty()) {
                self.editor_data.insert(top.to_string());
            }
        } else if let Some(rest) = norm.strip_prefix("$docs/graphics/") {
            let mut parts = rest.split('/').filter(|s| !s.is_empty());
            if let Some(cat) = parts.next() {
                if let Some(pack) = parts.next() {
                    self.graphics.insert(format!("{cat}/{pack}"));
                } else {
                    self.graphics.insert(cat.to_string());
                }
            }
        }
    }

    fn contains_rel(&self, kind: ExternalModKind, rel_target: &str) -> bool {
        let lower = rel_target.trim().to_ascii_lowercase();
        let top = lower.split('/').next().unwrap_or("");
        match kind {
            ExternalModKind::PluginDir | ExternalModKind::PluginDll => self.plugins.contains(top),
            ExternalModKind::Skin => self.skins.contains(top),
            ExternalModKind::EditorData => self.editor_data.contains(top),
            ExternalModKind::Graphics => {
                self.graphics.contains(top) || self.graphics.contains(&lower)
            }
        }
    }
}

fn collect_vfs_owned_roots(state: &LauncherState) -> VfsOwnedRoots {
    let mut owned = VfsOwnedRoots::default();
    for link in &state.active_links {
        owned.record_target_rel(&link.target_rel);
    }
    for m in &state.installed_mods {
        if let Ok(mappings) = compute_mod_file_mappings(m) {
            for (_, target_rel, _) in mappings {
                owned.record_target_rel(&target_rel);
            }
        }
    }
    owned
}

fn dir_size_capped(dir: &Path) -> u64 {
    let mut total = 0u64;
    for entry in WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_symlink() && e.file_type().is_file())
        .take(MAX_DIR_SIZE_FILES)
    {
        if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

fn strip_disabled_dll_suffix(file_name: &str) -> Option<String> {
    let lower = file_name.to_ascii_lowercase();
    if let Some(idx) = lower.find(".dll.disabled") {
        let base = &file_name[..idx + 4];
        return Some(base.to_string());
    }
    None
}

fn strip_disabled_data_suffix(file_name: &str) -> Option<String> {
    let lower = file_name.to_ascii_lowercase();
    for ext in [".fmf.disabled", ".dbc.disabled"] {
        if let Some(idx) = lower.find(ext) {
            let base = &file_name[..idx + 4];
            return Some(base.to_string());
        }
    }
    None
}

fn is_editor_data_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".fmf") || lower.ends_with(".dbc")
}

fn strip_suffix_case_insensitive<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let split = s.len().checked_sub(suffix.len())?;
    if s.is_char_boundary(split) && s[split..].eq_ignore_ascii_case(suffix) {
        Some(&s[..split])
    } else {
        None
    }
}

fn inspect_plugin_dir_dlls(dir: &Path) -> (bool, bool) {
    let mut has_active = false;
    let mut has_disabled = false;
    for entry in WalkDir::new(dir)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_symlink() && e.file_type().is_file())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_ascii_lowercase().ends_with(".dll") {
            has_active = true;
        } else if strip_disabled_dll_suffix(&name).is_some() {
            has_disabled = true;
        }
    }
    (has_active, has_disabled)
}

fn resolve_kind_dirs(
    state: &LauncherState,
    kind: ExternalModKind,
) -> Result<(PathBuf, PathBuf), String> {
    let docs_dir = state.effective_fm_docs_dir();
    match kind {
        ExternalModKind::PluginDir | ExternalModKind::PluginDll => {
            if state.game_dir.trim().is_empty() {
                return Err("FM27 oyun klasörü ayarlı değil.".into());
            }
            let bep = PathBuf::from(&state.game_dir).join("BepInEx");
            Ok((bep.join("plugins"), bep.join("plugins_disabled")))
        }
        ExternalModKind::Skin => Ok((docs_dir.join("skins"), docs_dir.join("skins_disabled"))),
        ExternalModKind::EditorData => Ok((
            docs_dir.join("editor data"),
            docs_dir.join("editor data_disabled"),
        )),
        ExternalModKind::Graphics => {
            Ok((docs_dir.join("graphics"), docs_dir.join("graphics_disabled")))
        }
    }
}

fn make_single_item(
    kind: ExternalModKind,
    target: String,
    display_name: String,
    enabled: bool,
    size_bytes: u64,
    location_label: String,
    parent_dir: String,
) -> ExternalModItem {
    ExternalModItem {
        id: format!("ext:{}:{}", kind.key(), target),
        kind,
        targets: vec![target],
        display_name,
        enabled,
        active_count: usize::from(enabled),
        total_count: 1,
        size_bytes,
        location_label,
        parent_dir,
        companion_note: None,
        sub_items: vec![],
    }
}

fn make_group_item(
    kind: ExternalModKind,
    group_key: &str,
    display_name: String,
    subs: Vec<ExternalSubItem>,
    location_label: String,
    parent_dir: String,
) -> ExternalModItem {
    let active_count = subs.iter().filter(|s| s.enabled).count();
    let total_count = subs.len();
    let size_bytes = subs.iter().fold(0u64, |acc, s| acc.saturating_add(s.size_bytes));
    let targets = subs.iter().map(|s| s.target.clone()).collect();
    ExternalModItem {
        id: format!("ext:{}:pack:{}", kind.key(), group_key),
        kind,
        targets,
        display_name,
        enabled: active_count > 0,
        active_count,
        total_count,
        size_bytes,
        location_label,
        parent_dir,
        companion_note: None,
        sub_items: if total_count > 1 { subs } else { vec![] },
    }
}

fn scan_plugins(
    active_dir: &Path,
    disabled_dir: &Path,
    owned: &VfsOwnedRoots,
    out: &mut Vec<ExternalModItem>,
) {
    let mut seen_dirs: HashSet<String> = HashSet::new();
    let mut seen_dlls: HashSet<String> = HashSet::new();
    let mut asset_companions: HashMap<String, (u64, String)> = HashMap::new();

    for (dir, is_active_root) in [(active_dir, true), (disabled_dir, false)] {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let raw_name = entry.file_name().to_string_lossy().to_string();
            let Ok(clean_name) = validate_single_segment(&raw_name) else {
                continue;
            };

            if ft.is_dir() {
                if owned.contains_rel(ExternalModKind::PluginDir, &clean_name) {
                    continue;
                }
                let lower = clean_name.to_ascii_lowercase();
                let (has_active, has_disabled) = inspect_plugin_dir_dlls(&entry.path());
                if !has_active && !has_disabled {
                    // Non-DLL companion asset folder (e.g. CustomStadium / BroadcastAssets)
                    if is_active_root {
                        asset_companions
                            .insert(lower, (dir_size_capped(&entry.path()), clean_name));
                    }
                    continue;
                }
                if !seen_dirs.insert(lower) {
                    continue;
                }
                let enabled = is_active_root && has_active;
                out.push(make_single_item(
                    ExternalModKind::PluginDir,
                    clean_name.clone(),
                    clean_name,
                    enabled,
                    dir_size_capped(&entry.path()),
                    ExternalModKind::PluginDir.location_label().to_string(),
                    dir.to_string_lossy().to_string(),
                ));
            } else if ft.is_file() {
                let (base_name, enabled) =
                    if let Some(orig) = strip_disabled_dll_suffix(&clean_name) {
                        (orig, false)
                    } else if clean_name.to_ascii_lowercase().ends_with(".dll") {
                        (clean_name.clone(), is_active_root)
                    } else {
                        continue;
                    };

                if owned.contains_rel(ExternalModKind::PluginDll, &base_name) {
                    continue;
                }
                if !seen_dlls.insert(base_name.to_ascii_lowercase()) {
                    continue;
                }
                let display_name = strip_suffix_case_insensitive(&base_name, ".dll")
                    .unwrap_or(&base_name)
                    .to_string();
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(make_single_item(
                    ExternalModKind::PluginDll,
                    base_name,
                    display_name,
                    enabled,
                    size_bytes,
                    ExternalModKind::PluginDll.location_label().to_string(),
                    dir.to_string_lossy().to_string(),
                ));
            }
        }
    }

    // Attach companion asset folder metadata cleanly to their owner plugin
    for item in out.iter_mut() {
        let lower_name = item.display_name.to_ascii_lowercase();
        if lower_name == "stadiuminjection" {
            if let Some((sz, cname)) = asset_companions.get("customstadium") {
                item.size_bytes = item.size_bytes.saturating_add(*sz);
                item.companion_note = Some(format!("+ {cname}"));
            }
        } else if lower_name.starts_with("fm27broadcastsuite") || lower_name == "fmscoreboards" {
            if let Some((sz, cname)) = asset_companions.get("broadcastassets") {
                item.size_bytes = item.size_bytes.saturating_add(*sz);
                item.companion_note = Some(format!("+ {cname}"));
            }
        }
    }
}

fn capitalize_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.eq_ignore_ascii_case("fmredux") {
        return "FMRedux".to_string();
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    format!("{}{}", first.to_uppercase(), chars.as_str())
}

fn extract_skin_family(name: &str) -> Option<String> {
    for sep in ['-', '_', ' '] {
        if let Some((prefix, _)) = name.split_once(sep) {
            let clean = prefix.trim();
            if clean.chars().count() >= 3 {
                return Some(clean.to_ascii_lowercase());
            }
        }
    }
    None
}

fn scan_skins(
    active_dir: &Path,
    disabled_dir: &Path,
    owned: &VfsOwnedRoots,
    out: &mut Vec<ExternalModItem>,
) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut subs: Vec<ExternalSubItem> = Vec::new();

    for (dir, is_active_root) in [(active_dir, true), (disabled_dir, false)] {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() || !ft.is_dir() {
                continue;
            }
            let raw_name = entry.file_name().to_string_lossy().to_string();
            let Ok(clean_name) = validate_single_segment(&raw_name) else {
                continue;
            };
            if owned.contains_rel(ExternalModKind::Skin, &clean_name) {
                continue;
            }
            if !seen.insert(clean_name.to_ascii_lowercase()) {
                continue;
            }
            subs.push(ExternalSubItem {
                target: clean_name.clone(),
                display_name: clean_name,
                enabled: is_active_root,
                size_bytes: dir_size_capped(&entry.path()),
            });
        }
    }

    let mut by_family: HashMap<String, Vec<ExternalSubItem>> = HashMap::new();
    let mut standalone: Vec<ExternalSubItem> = Vec::new();
    for s in subs {
        if let Some(fam) = extract_skin_family(&s.display_name) {
            by_family.entry(fam).or_default().push(s);
        } else {
            standalone.push(s);
        }
    }

    let parent_str = active_dir.to_string_lossy().to_string();
    let loc = ExternalModKind::Skin.location_label().to_string();
    for (fam, mut group) in by_family {
        if group.len() >= 2 {
            group.sort_by(|a, b| a.display_name.cmp(&b.display_name));
            let label = format!("{} Skin Paketi", capitalize_label(&fam));
            out.push(make_group_item(
                ExternalModKind::Skin,
                &fam,
                label,
                group,
                loc.clone(),
                parent_str.clone(),
            ));
        } else if let Some(single) = group.pop() {
            out.push(make_single_item(
                ExternalModKind::Skin,
                single.target,
                single.display_name,
                single.enabled,
                single.size_bytes,
                loc.clone(),
                parent_str.clone(),
            ));
        }
    }
    for single in standalone {
        out.push(make_single_item(
            ExternalModKind::Skin,
            single.target,
            single.display_name,
            single.enabled,
            single.size_bytes,
            loc.clone(),
            parent_str.clone(),
        ));
    }
}

fn extract_graphics_family(name: &str) -> Option<(String, String)> {
    let trimmed = name.trim();
    let stripped = if trimmed
        .as_bytes()
        .get(..3)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"3d "))
    {
        trimmed[3..].trim()
    } else {
        trimmed
    };
    if let Some((prefix, _)) = stripped.split_once(" - ") {
        let clean = prefix.trim();
        if clean.chars().count() >= 3 {
            return Some((clean.to_ascii_lowercase(), capitalize_label(clean)));
        }
    }
    if let Some((prefix, _)) = stripped.split_once('_') {
        let clean = prefix.trim();
        if clean.chars().count() >= 3 {
            return Some((clean.to_ascii_lowercase(), capitalize_label(clean)));
        }
    }
    None
}

fn category_display_suffix(cat: &str) -> &'static str {
    match cat {
        "kits" => "Forma Paketi",
        "faces" => "Yüz Paketi",
        "logos" => "Arma Paketi",
        "trophies" => "Kupa Paketi",
        "stadiums" => "Stadyum Paketi",
        _ => "Grafik Paketi",
    }
}

fn scan_graphics(
    active_dir: &Path,
    disabled_dir: &Path,
    owned: &VfsOwnedRoots,
    out: &mut Vec<ExternalModItem>,
) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut by_category: BTreeMap<String, Vec<ExternalSubItem>> = BTreeMap::new();

    for (root, is_active_root) in [(active_dir, true), (disabled_dir, false)] {
        let Ok(rd) = fs::read_dir(root) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() || !ft.is_dir() {
                continue;
            }
            let raw_top = entry.file_name().to_string_lossy().to_string();
            let Ok(clean_top) = validate_single_segment(&raw_top) else {
                continue;
            };
            let top_lower = clean_top.to_ascii_lowercase();

            if GRAPHICS_CATEGORIES.contains(&top_lower.as_str()) {
                let mut has_child_dirs = false;
                if let Ok(sub_rd) = fs::read_dir(entry.path()) {
                    for sub_entry in sub_rd.flatten() {
                        let Ok(sub_ft) = sub_entry.file_type() else {
                            continue;
                        };
                        if sub_ft.is_symlink() || !sub_ft.is_dir() {
                            continue;
                        }
                        has_child_dirs = true;
                        let raw_sub = sub_entry.file_name().to_string_lossy().to_string();
                        let Ok(clean_sub) = validate_single_segment(&raw_sub) else {
                            continue;
                        };
                        let rel = format!("{clean_top}/{clean_sub}");
                        if owned.contains_rel(ExternalModKind::Graphics, &rel) {
                            continue;
                        }
                        if !seen.insert(rel.to_ascii_lowercase()) {
                            continue;
                        }
                        by_category.entry(top_lower.clone()).or_default().push(
                            ExternalSubItem {
                                target: rel,
                                display_name: clean_sub,
                                enabled: is_active_root,
                                size_bytes: dir_size_capped(&sub_entry.path()),
                            },
                        );
                    }
                }
                if !has_child_dirs {
                    let has_files = fs::read_dir(entry.path())
                        .into_iter()
                        .flatten()
                        .flatten()
                        .any(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false));
                    if has_files
                        && !owned.contains_rel(ExternalModKind::Graphics, &clean_top)
                        && seen.insert(top_lower.clone())
                    {
                        by_category.entry(top_lower.clone()).or_default().push(
                            ExternalSubItem {
                                target: clean_top.clone(),
                                display_name: clean_top,
                                enabled: is_active_root,
                                size_bytes: dir_size_capped(&entry.path()),
                            },
                        );
                    }
                }
            } else if !owned.contains_rel(ExternalModKind::Graphics, &clean_top)
                && seen.insert(top_lower.clone())
            {
                by_category
                    .entry("custom".to_string())
                    .or_default()
                    .push(ExternalSubItem {
                        target: clean_top.clone(),
                        display_name: clean_top,
                        enabled: is_active_root,
                        size_bytes: dir_size_capped(&entry.path()),
                    });
            }
        }
    }

    for (cat, items) in by_category {
        let loc = if cat == "custom" {
            "Belgeler/graphics".to_string()
        } else {
            format!("Belgeler/graphics/{cat}")
        };
        let parent = if cat == "custom" {
            active_dir.to_string_lossy().to_string()
        } else {
            active_dir.join(&cat).to_string_lossy().to_string()
        };

        let mut families: HashMap<String, (String, Vec<ExternalSubItem>)> = HashMap::new();
        let mut standalone: Vec<ExternalSubItem> = Vec::new();
        for item in items {
            if let Some((fam_key, fam_label)) = extract_graphics_family(&item.display_name) {
                let entry = families
                    .entry(fam_key)
                    .or_insert_with(|| (fam_label, Vec::new()));
                entry.1.push(item);
            } else {
                standalone.push(item);
            }
        }

        for (fam_key, (fam_label, mut group)) in families {
            if group.len() >= 2 {
                group.sort_by(|a, b| a.display_name.cmp(&b.display_name));
                let title = format!("{fam_label} {}", category_display_suffix(&cat));
                out.push(make_group_item(
                    ExternalModKind::Graphics,
                    &format!("{cat}:{fam_key}"),
                    title,
                    group,
                    loc.clone(),
                    parent.clone(),
                ));
            } else if let Some(single) = group.pop() {
                out.push(make_single_item(
                    ExternalModKind::Graphics,
                    single.target,
                    single.display_name,
                    single.enabled,
                    single.size_bytes,
                    loc.clone(),
                    parent.clone(),
                ));
            }
        }
        for single in standalone {
            out.push(make_single_item(
                ExternalModKind::Graphics,
                single.target,
                single.display_name,
                single.enabled,
                single.size_bytes,
                loc.clone(),
                parent.clone(),
            ));
        }
    }
}

fn is_world_confed_file(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    WORLD_CONFEDERATIONS.iter().any(|p| upper.starts_with(p))
}

fn extract_editor_author_family(name: &str) -> Option<(String, String)> {
    let stem = strip_suffix_case_insensitive(name, ".fmf")
        .or_else(|| strip_suffix_case_insensitive(name, ".dbc"))
        .unwrap_or(name);
    if let Some((prefix, _)) = stem.split_once(" - ") {
        let clean = prefix.trim();
        if clean.chars().count() >= 3 {
            return Some((clean.to_ascii_lowercase(), clean.to_string()));
        }
    }
    None
}

fn scan_editor_data(
    active_dir: &Path,
    disabled_dir: &Path,
    owned: &VfsOwnedRoots,
    out: &mut Vec<ExternalModItem>,
) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut all_files: Vec<ExternalSubItem> = Vec::new();

    for (dir, is_active_root) in [(active_dir, true), (disabled_dir, false)] {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() || !ft.is_file() {
                continue;
            }
            let raw_name = entry.file_name().to_string_lossy().to_string();
            let (base_name, enabled) = if let Some(orig) = strip_disabled_data_suffix(&raw_name) {
                (orig, false)
            } else if is_editor_data_file(&raw_name) {
                (raw_name.clone(), is_active_root)
            } else {
                continue;
            };

            let Ok(clean_name) = validate_single_segment(&base_name) else {
                continue;
            };
            if owned.contains_rel(ExternalModKind::EditorData, &clean_name) {
                continue;
            }
            if !seen.insert(clean_name.to_ascii_lowercase()) {
                continue;
            }
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            all_files.push(ExternalSubItem {
                target: clean_name.clone(),
                display_name: clean_name,
                enabled,
                size_bytes,
            });
        }
    }

    let mut world_leagues: Vec<ExternalSubItem> = Vec::new();
    let mut remaining: Vec<ExternalSubItem> = Vec::new();
    for f in all_files {
        if is_world_confed_file(&f.display_name) {
            world_leagues.push(f);
        } else {
            remaining.push(f);
        }
    }

    let loc = ExternalModKind::EditorData.location_label().to_string();
    let parent_str = active_dir.to_string_lossy().to_string();

    if world_leagues.len() >= 3 {
        world_leagues.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        out.push(make_group_item(
            ExternalModKind::EditorData,
            "world-leagues-megapack",
            "Dünya Ligleri Megapack (UEFA · AFC · CAF · CONCACAF)".into(),
            world_leagues,
            loc.clone(),
            parent_str.clone(),
        ));
    } else {
        remaining.extend(world_leagues);
    }

    let mut by_author: HashMap<String, (String, Vec<ExternalSubItem>)> = HashMap::new();
    let mut standalone: Vec<ExternalSubItem> = Vec::new();
    for f in remaining {
        if let Some((key, label)) = extract_editor_author_family(&f.display_name) {
            let entry = by_author
                .entry(key)
                .or_insert_with(|| (label, Vec::new()));
            entry.1.push(f);
        } else {
            standalone.push(f);
        }
    }

    for (key, (label, mut group)) in by_author {
        if group.len() >= 2 {
            group.sort_by(|a, b| a.display_name.cmp(&b.display_name));
            out.push(make_group_item(
                ExternalModKind::EditorData,
                &format!("author-{key}"),
                format!("{label} Veri Paketi"),
                group,
                loc.clone(),
                parent_str.clone(),
            ));
        } else if let Some(single) = group.pop() {
            standalone.push(single);
        }
    }

    for single in standalone {
        out.push(make_single_item(
            ExternalModKind::EditorData,
            single.target,
            single.display_name,
            single.enabled,
            single.size_bytes,
            loc.clone(),
            parent_str.clone(),
        ));
    }
}

pub fn scan_external_mods(state: &LauncherState) -> Vec<ExternalModItem> {
    let owned = collect_vfs_owned_roots(state);
    let mut out = Vec::new();

    if !state.game_dir.trim().is_empty() && Path::new(&state.game_dir).is_dir() {
        if let Ok((plugins_dir, plugins_disabled)) =
            resolve_kind_dirs(state, ExternalModKind::PluginDir)
        {
            scan_plugins(&plugins_dir, &plugins_disabled, &owned, &mut out);
        }
    }

    if let Ok((skins_dir, skins_disabled)) = resolve_kind_dirs(state, ExternalModKind::Skin) {
        scan_skins(&skins_dir, &skins_disabled, &owned, &mut out);
    }

    if let Ok((gfx_dir, gfx_disabled)) = resolve_kind_dirs(state, ExternalModKind::Graphics) {
        scan_graphics(&gfx_dir, &gfx_disabled, &owned, &mut out);
    }

    if let Ok((ed_dir, ed_disabled)) = resolve_kind_dirs(state, ExternalModKind::EditorData) {
        scan_editor_data(&ed_dir, &ed_disabled, &owned, &mut out);
    }

    out.sort_by(|a, b| {
        b.enabled.cmp(&a.enabled).then_with(|| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        })
    });
    out
}

fn enable_disabled_dlls_inside(dir: &Path) {
    for entry in WalkDir::new(dir)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_symlink() && e.file_type().is_file())
    {
        let raw_name = entry.file_name().to_string_lossy().to_string();
        if let Some(orig) = strip_disabled_dll_suffix(&raw_name) {
            if let Some(parent) = entry.path().parent() {
                let target = parent.join(orig);
                if !target.exists() {
                    let _ = fs::rename(entry.path(), target);
                }
            }
        }
    }
}

fn find_legacy_disabled_sibling(active_dir: &Path, clean_rel: &str) -> Option<PathBuf> {
    let exact = active_dir.join(format!("{clean_rel}.disabled"));
    if exact.exists() {
        return Some(exact);
    }
    let rel_path = Path::new(clean_rel);
    let parent = rel_path.parent().map(|p| active_dir.join(p)).unwrap_or_else(|| active_dir.to_path_buf());
    let base_name = rel_path.file_name()?.to_string_lossy();
    let prefix = format!("{base_name}.disabled").to_ascii_lowercase();
    let rd = fs::read_dir(&parent).ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_ascii_lowercase().starts_with(&prefix) {
            return Some(entry.path());
        }
    }
    None
}

fn toggle_single_target(
    active_dir: &Path,
    disabled_dir: &Path,
    kind: ExternalModKind,
    clean_rel: &str,
    enable: bool,
) -> Result<(), String> {
    let rel_os = clean_rel.replace('/', std::path::MAIN_SEPARATOR_STR);
    let active_path = active_dir.join(&rel_os);
    let disabled_path = disabled_dir.join(&rel_os);

    if enable {
        if let Some(parent) = active_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Aktif mod klasörü oluşturulamadı: {e}"))?;
        }

        if disabled_path.exists() {
            if is_symlink_path(&disabled_path) {
                return Err("Güvenlik sebebiyle sembolik link taşınamaz.".into());
            }
            if active_path.exists() || is_symlink_path(&active_path) {
                return Err(format!(
                    "Aktif klasörde '{clean_rel}' zaten mevcut, çakışma önlendi."
                ));
            }
            fs::rename(&disabled_path, &active_path)
                .map_err(|e| format!("Mod aktifleştirilemedi ({clean_rel}): {e}"))?;
            if let Some(dp) = disabled_path.parent() {
                if dp != disabled_dir && fs::read_dir(dp).map(|mut it| it.next().is_none()).unwrap_or(false) {
                    let _ = fs::remove_dir(dp);
                }
            }
            if kind == ExternalModKind::PluginDir {
                enable_disabled_dlls_inside(&active_path);
            }
            return Ok(());
        }

        if let Some(legacy) = find_legacy_disabled_sibling(active_dir, clean_rel) {
            if is_symlink_path(&legacy) {
                return Err("Güvenlik sebebiyle sembolik link taşınamaz.".into());
            }
            if active_path.exists() || is_symlink_path(&active_path) {
                return Err(format!(
                    "Aktif klasörde '{clean_rel}' zaten mevcut, çakışma önlendi."
                ));
            }
            fs::rename(&legacy, &active_path)
                .map_err(|e| format!("Mod aktifleştirilemedi ({clean_rel}): {e}"))?;
            return Ok(());
        }

        if kind == ExternalModKind::PluginDir && active_path.is_dir() {
            enable_disabled_dlls_inside(&active_path);
            return Ok(());
        }

        if active_path.exists() {
            return Ok(());
        }
        return Err(format!("Devre dışı bırakılmış mod bulunamadı: {clean_rel}"));
    }

    if !active_path.exists() {
        if disabled_path.exists() || find_legacy_disabled_sibling(active_dir, clean_rel).is_some() {
            return Ok(());
        }
        return Err(format!("Aktif mod bulunamadı: {clean_rel}"));
    }
    if is_symlink_path(&active_path) {
        return Err("Güvenlik sebebiyle sembolik link taşınamaz.".into());
    }
    if disabled_path.exists() || is_symlink_path(&disabled_path) {
        return Err(format!(
            "Yedek klasörde '{clean_rel}' zaten mevcut, üzerine yazma engellendi."
        ));
    }
    if let Some(parent) = disabled_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Devre dışı klasörü oluşturulamadı: {e}"))?;
    }
    fs::rename(&active_path, &disabled_path)
        .map_err(|e| format!("Mod devre dışı bırakılamadı ({clean_rel}): {e}"))?;
    Ok(())
}

pub fn toggle_external_mod_targets(
    state: &LauncherState,
    kind: ExternalModKind,
    targets: &[String],
    enable: bool,
    fm_running: bool,
) -> Result<(), String> {
    if fm_running {
        return Err("FM27 açıkken harici modlar açılıp kapatılamaz. Önce oyunu kapatın.".into());
    }
    if targets.is_empty() || targets.len() > 2000 {
        return Err("Geçersiz mod hedef listesi.".into());
    }

    let owned = collect_vfs_owned_roots(state);
    let mut clean_targets = Vec::with_capacity(targets.len());
    for raw in targets {
        let clean = validate_rel_target(kind, raw)?;
        if owned.contains_rel(kind, &clean) {
            return Err(
                "Bu mod FMRedux Launcher kütüphanesine ait. Lütfen Kitaplık listesinden yönetin."
                    .into(),
            );
        }
        clean_targets.push(clean);
    }

    let (active_dir, disabled_dir) = resolve_kind_dirs(state, kind)?;
    for clean in clean_targets {
        toggle_single_target(&active_dir, &disabled_dir, kind, &clean, enable)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DeployedLink, LinkMethod};
    use tempfile::tempdir;

    #[test]
    fn groups_world_leagues_graphics_kits_skins_and_toggles_whole_packs() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        // Plugins: StadiumInjection + CustomStadium companion, plus version-disabled DLL
        let plugins = game_dir.join("BepInEx/plugins");
        fs::create_dir_all(plugins.join("StadiumInjection")).unwrap();
        fs::write(plugins.join("StadiumInjection/StadiumInjection.dll"), b"MZ_STAD").unwrap();
        fs::create_dir_all(plugins.join("CustomStadium/TURKISH LEAGUES")).unwrap();
        fs::write(plugins.join("CustomStadium/TURKISH LEAGUES/stadium.bin"), vec![1u8; 4096]).unwrap();

        fs::create_dir_all(plugins.join("FMManager3DHead")).unwrap();
        fs::write(
            plugins.join("FMManager3DHead/FMManager3DHead.dll.disabled_27_2_0"),
            b"MZ_3DHEAD",
        )
        .unwrap();
        fs::write(plugins.join("FMScoreboards.dll.disabled"), b"MZ_SB").unwrap();

        // Skins: 3-theme FMRedux pack + 1 standalone
        let skins = docs_dir.join("skins");
        for theme in ["fmredux-crimson", "fmredux-gold", "fmredux-midnight", "WTCSGold"] {
            fs::create_dir_all(skins.join(theme)).unwrap();
            fs::write(skins.join(format!("{theme}/skin_config.xml")), b"<skin/>").unwrap();
        }

        // Graphics: faces/DF11 Pure..., kits/3D Turkey - 1 Lig + Turkey - Superlig, stadiums/*.bin
        let gfx = docs_dir.join("graphics");
        fs::create_dir_all(gfx.join("faces/DF11 Pure - Megapack Men FM26")).unwrap();
        fs::write(
            gfx.join("faces/DF11 Pure - Megapack Men FM26/config.xml"),
            b"<record/>",
        )
        .unwrap();
        for kit_dir in ["3D Turkey - 1 Lig", "3D Turkey - Süper Lig", "Turkey - Superlig", "Turkey - 1 lig"] {
            fs::create_dir_all(gfx.join(format!("kits/{kit_dir}"))).unwrap();
            fs::write(gfx.join(format!("kits/{kit_dir}/config.xml")), b"<kit/>").unwrap();
        }
        fs::create_dir_all(gfx.join("stadiums")).unwrap();
        fs::write(gfx.join("stadiums/custom_turf.bundle"), b"TURF").unwrap();

        // Editor data: 12 confederation .fmf files + 2 fmbagimlisi + 1 standalone
        let ed = docs_dir.join("editor data");
        fs::create_dir_all(&ed).unwrap();
        for name in [
            "UEFA Albania.fmf",
            "UEFA Georgia.fmf",
            "AFC Japan.fmf",
            "CAF Morocco.fmf",
            "fmbagimlisi - Kuralsiz.fmf",
            "fmbagimlisi - 14 Yabanci.fmf",
            "FMUpdate - Real Media.fmf",
        ] {
            fs::write(ed.join(name), b"FMF").unwrap();
        }

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        let found = scan_external_mods(&st);
        // Should collapse cleanly into:
        // Plugins: StadiumInjection (+CustomStadium), FMManager3DHead (off), FMScoreboards (off) -> 3 (NO CustomStadium explosion!)
        // Skins: FMRedux Skin Paketi (3), WTCSGold -> 2
        // Graphics: DF11 Pure - Megapack Men FM26, Turkey Forma Paketi (4), stadiums -> 3
        // EditorData: Dünya Ligleri Megapack (4), fmbagimlisi Veri Paketi (2), FMUpdate - Real Media.fmf -> 3
        assert_eq!(found.len(), 11);

        let stad = found
            .iter()
            .find(|x| x.display_name == "StadiumInjection")
            .unwrap();
        assert_eq!(stad.companion_note.as_deref(), Some("+ CustomStadium"));
        assert!(stad.size_bytes >= 4096);

        let world = found
            .iter()
            .find(|x| x.display_name.contains("Dünya Ligleri Megapack"))
            .unwrap();
        assert_eq!(world.total_count, 4);
        assert_eq!(world.active_count, 4);

        let tk_kits = found
            .iter()
            .find(|x| x.display_name == "Turkey Forma Paketi")
            .unwrap();
        assert_eq!(tk_kits.total_count, 4);

        let head3d = found
            .iter()
            .find(|x| x.display_name == "FMManager3DHead")
            .unwrap();
        assert!(!head3d.enabled);

        // Toggle whole World Leagues pack OFF and back ON in 1 call
        toggle_external_mod_targets(&st, ExternalModKind::EditorData, &world.targets, false, false).unwrap();
        assert!(!ed.join("UEFA Albania.fmf").exists());
        assert!(docs_dir.join("editor data_disabled/UEFA Albania.fmf").exists());
        toggle_external_mod_targets(&st, ExternalModKind::EditorData, &world.targets, true, false).unwrap();
        assert!(ed.join("UEFA Albania.fmf").exists());

        // Toggle whole Turkey Kits pack OFF and back ON
        toggle_external_mod_targets(&st, ExternalModKind::Graphics, &tk_kits.targets, false, false).unwrap();
        assert!(!gfx.join("kits/3D Turkey - Süper Lig").exists());
        assert!(docs_dir.join("graphics_disabled/kits/3D Turkey - Süper Lig").exists());
        toggle_external_mod_targets(&st, ExternalModKind::Graphics, &tk_kits.targets, true, false).unwrap();
        assert!(gfx.join("kits/3D Turkey - Süper Lig").exists());

        // Re-enable .dll.disabled_27_2_0 mod cleanly
        toggle_external_mod_targets(&st, head3d.kind, &head3d.targets, true, false).unwrap();
        assert!(plugins.join("FMManager3DHead/FMManager3DHead.dll").exists());
        assert!(!plugins.join("FMManager3DHead/FMManager3DHead.dll.disabled_27_2_0").exists());
    }

    #[test]
    fn excludes_vfs_owned_mods_and_blocks_traversal_or_running_fm() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        let plugins = game_dir.join("BepInEx/plugins");
        fs::create_dir_all(plugins.join("FM27TurkishCommentary")).unwrap();
        fs::write(
            plugins.join("FM27TurkishCommentary/FM27TurkishCommentary.dll"),
            b"VFS_OWNED",
        )
        .unwrap();
        fs::create_dir_all(plugins.join("ManualExternal")).unwrap();
        fs::write(plugins.join("ManualExternal/Manual.dll"), b"EXT").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());
        st.active_links.push(DeployedLink {
            mod_id: "fmredux.turkce-spiker".into(),
            version: "4.6.0".into(),
            target_rel: "BepInEx/plugins/FM27TurkishCommentary/FM27TurkishCommentary.dll".into(),
            source_abs: "unused".into(),
            method: LinkMethod::Hardlink,
            backed_up_original: false,
        });

        let found = scan_external_mods(&st);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display_name, "ManualExternal");

        assert!(toggle_external_mod_targets(
            &st,
            ExternalModKind::PluginDir,
            &["FM27TurkishCommentary".into()],
            false,
            false
        )
        .is_err());

        assert!(toggle_external_mod_targets(
            &st,
            ExternalModKind::Graphics,
            &["faces/../../fm.exe".into()],
            false,
            false
        )
        .is_err());

        assert!(toggle_external_mod_targets(
            &st,
            ExternalModKind::PluginDir,
            &["ManualExternal".into()],
            false,
            true
        )
        .is_err());
    }

    #[test]
    fn vfs_owned_graphics_pack_does_not_hide_sibling_user_packs_in_same_category() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        fs::create_dir_all(docs_dir.join("graphics/trophies/FMRedux_Trophy_Pack")).unwrap();
        fs::write(
            docs_dir.join("graphics/trophies/FMRedux_Trophy_Pack/config.xml"),
            b"<record/>",
        )
        .unwrap();
        fs::create_dir_all(docs_dir.join("graphics/trophies/CustomTrophies")).unwrap();
        fs::write(
            docs_dir.join("graphics/trophies/CustomTrophies/config.xml"),
            b"<record/>",
        )
        .unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());
        st.active_links.push(DeployedLink {
            mod_id: "fmredux.world-trophy-pack".into(),
            version: "1.0.0".into(),
            target_rel: "$docs/graphics/trophies/FMRedux_Trophy_Pack/config.xml".into(),
            source_abs: "unused".into(),
            method: LinkMethod::Hardlink,
            backed_up_original: false,
        });

        let found = scan_external_mods(&st);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, ExternalModKind::Graphics);
        assert_eq!(found[0].display_name, "CustomTrophies");
        assert!(found[0]
            .targets
            .iter()
            .any(|t| t == "trophies/CustomTrophies"));
    }

    #[test]
    fn utf8_multibyte_names_never_panic_in_external_mod_scan() {
        // Multi-byte UTF-8 chars at byte index 2/3 (en-dash `–`, Turkish `Ü`, `ç`, `ö`, `ğ`, `ş`)
        assert_eq!(extract_graphics_family("26–27 Formalar"), None);
        assert_eq!(
            extract_graphics_family("Üçlü_Paket").map(|(k, _)| k),
            Some("Üçlü".to_string())
        );
        assert_eq!(
            extract_graphics_family("3D Üçlü - Paket").map(|(k, _)| k),
            Some("Üçlü".to_string())
        );
        assert_eq!(strip_suffix_case_insensitive("gözle", ".fmf"), None);
        assert_eq!(
            strip_suffix_case_insensitive("Süper_Lig_26–27.FMF", ".fmf"),
            Some("Süper_Lig_26–27")
        );

        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        fs::create_dir_all(docs_dir.join("graphics/kits/26–27 Süper Lig")).unwrap();
        fs::write(
            docs_dir.join("graphics/kits/26–27 Süper Lig/config.xml"),
            b"<record/>",
        )
        .unwrap();
        fs::create_dir_all(docs_dir.join("graphics/faces/Üçlü_Paket")).unwrap();
        fs::write(
            docs_dir.join("graphics/faces/Üçlü_Paket/config.xml"),
            b"<record/>",
        )
        .unwrap();
        fs::create_dir_all(docs_dir.join("editor data")).unwrap();
        fs::write(docs_dir.join("editor data/gözle.fmf"), b"FMF").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        let found = scan_external_mods(&st);
        assert_eq!(found.len(), 3);
    }
}
