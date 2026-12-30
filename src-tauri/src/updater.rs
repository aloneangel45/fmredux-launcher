use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
#[cfg(target_os = "macos")]
use tauri_plugin_opener::OpenerExt;

use crate::crypto::sha256_file;
use crate::installer::{DEFAULT_SPIKER_DIR, DownloadProgressEvent};
use crate::manifest::ModManifest;
use crate::security::validate_https_url;
use crate::state::LauncherState;

const MAX_UPDATER_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
    pub notes: Option<String>,
    pub release_date: Option<String>,
    #[serde(default)]
    pub mandatory: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeltaPatchStep {
    pub from_version: String,
    pub to_version: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
    #[serde(default)]
    pub image_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdateInfo {
    pub mod_id: String,
    pub name: String,
    pub installed_version: String,
    pub latest_version: String,
    pub download_url: Option<String>,
    pub local_source_dir: Option<String>,
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delta_patches: Vec<DeltaPatchStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default)]
    pub requires_protected_download: bool,
    #[serde(default)]
    pub is_delta: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReport {
    pub checked_at: String,
    pub online: bool,
    pub launcher: LauncherUpdateInfo,
    pub mod_updates: Vec<ModUpdateInfo>,
}

fn parse_semver_parts(raw: &str) -> ((u64, u64, u64), bool, String, u64) {
    let cleaned = raw.trim().trim_start_matches('v');
    let mut split = cleaned.splitn(2, '-');
    let core = split.next().unwrap_or(cleaned);
    let pre = split.next().unwrap_or("").trim().to_ascii_lowercase();
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let is_stable = pre.is_empty();
    let (pre_tag, pre_num) = if let Some((tag, num_s)) = pre.rsplit_once('.') {
        if let Ok(n) = num_s.parse::<u64>() {
            (tag.to_string(), n)
        } else {
            (pre, 0)
        }
    } else {
        (pre, 0)
    };
    ((major, minor, patch), is_stable, pre_tag, pre_num)
}

pub fn cdn_latest_manifest_url() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "https://cdn.fmredux.com/launcher/latest-macos.json"
    }
    #[cfg(not(target_os = "macos"))]
    {
        "https://cdn.fmredux.com/launcher/latest.json"
    }
}

pub fn select_launcher_update_for_os<'a>(
    l: &'a serde_json::Value,
    is_macos: bool,
) -> Option<&'a serde_json::Value> {
    if !is_macos {
        return Some(l);
    }
    if let Some(mac) = l.get("macos").filter(|v| v.is_object()) {
        return Some(mac);
    }
    if let Some(mac) = l
        .get("platforms")
        .and_then(|p| p.get("macos").or_else(|| p.get("darwin")))
        .filter(|v| v.is_object())
    {
        return Some(mac);
    }
    let url = l
        .get("downloadUrl")
        .or_else(|| l.get("manifestUrl"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if url.ends_with(".dmg") || url.ends_with("latest-macos.json") {
        Some(l)
    } else {
        None
    }
}

pub fn validate_installer_magic(path: &Path, is_macos: bool) -> Result<(), String> {
    if !is_macos {
        let mut magic = [0u8; 2];
        let is_mz = File::open(path)
            .and_then(|mut f| f.read_exact(&mut magic))
            .map(|()| &magic == b"MZ")
            .unwrap_or(false);
        if !is_mz {
            return Err(
                "İndirilen güncelleme dosyası geçerli bir Windows kurulumu (PE/MZ) değil.".into(),
            );
        }
        return Ok(());
    }

    let mut f = File::open(path).map_err(|e| format!("DMG dosyası açılamadı: {e}"))?;
    let len = f
        .metadata()
        .map_err(|e| format!("DMG boyutu okunamadı: {e}"))?
        .len();
    if len < 512 {
        return Err("İndirilen güncelleme dosyası geçerli bir macOS .dmg paketi değil.".into());
    }
    let mut head = [0u8; 16];
    let n = f.read(&mut head).unwrap_or(0);
    let prefix = &head[..n];
    let lower_head = String::from_utf8_lossy(prefix).to_ascii_lowercase();
    if prefix.starts_with(b"MZ")
        || lower_head.starts_with("<html")
        || lower_head.starts_with("<!doc")
        || lower_head.starts_with("{")
    {
        return Err("İndirilen güncelleme dosyası geçerli bir macOS .dmg paketi değil.".into());
    }

    f.seek(SeekFrom::End(-512))
        .map_err(|e| format!("DMG son bloğu okunamadı: {e}"))?;
    let mut trailer = [0u8; 4];
    f.read_exact(&mut trailer)
        .map_err(|e| format!("DMG imzası okunamadı: {e}"))?;
    if &trailer == b"koly"
        || prefix.starts_with(b"xar!")
        || prefix.starts_with(b"bvx2")
        || prefix.starts_with(b"BZh")
    {
        return Ok(());
    }
    Err("İndirilen güncelleme dosyası geçerli bir macOS UDIF .dmg görüntüsü değil.".into())
}

pub fn compare_semver(a: &str, b: &str) -> Ordering {
    let (va, sa, ta, na) = parse_semver_parts(a);
    let (vb, sb, tb, nb) = parse_semver_parts(b);
    va.cmp(&vb)
        .then_with(|| sa.cmp(&sb))
        .then_with(|| ta.cmp(&tb))
        .then_with(|| na.cmp(&nb))
}

pub fn parse_launcher_update_json(
    l: &serde_json::Value,
    current: &str,
    lang: &str,
) -> Option<(String, String, Option<String>, Option<String>, Option<String>)> {
    let latest = l
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or(current)
        .trim()
        .to_string();
    if compare_semver(&latest, current) != Ordering::Greater {
        return None;
    }

    let raw_url = l
        .get("downloadUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            l.get("manifestUrl")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
        })?;
    let safe_url = crate::security::validate_trusted_self_update_url(raw_url).ok()?;

    let sha_valid = l
        .get("sha256")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));

    let notes = l
        .get("notes")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            let primary = if lang == "en" { "notesEn" } else { "notesTr" };
            let secondary = if lang == "en" { "notesTr" } else { "notesEn" };
            l.get(primary)
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| l.get(secondary).and_then(|v| v.as_str()))
                .map(|s| s.to_string())
        });

    let released_at = l
        .get("releasedAt")
        .or_else(|| l.get("updatedAt"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Some((latest, safe_url, sha_valid, notes, released_at))
}

pub async fn check_for_updates(state: &LauncherState) -> UpdateReport {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let lang = if state.settings.language.eq_ignore_ascii_case("tr") { "tr" } else { "en" };
    let mut launcher = LauncherUpdateInfo {
        current_version: current.clone(),
        latest_version: current.clone(),
        has_update: false,
        download_url: None,
        sha256: None,
        notes: None,
        release_date: None,
        mandatory: false,
        min_version: None,
    };
    let mut mod_updates = Vec::new();
    let mut online = false;

    // 1. Check local Spiker release folder if newer than installed
    let local_manifest_path = Path::new(DEFAULT_SPIKER_DIR).join("fmredux.json");
    if local_manifest_path.exists() {
        if let Ok(raw) = fs::read_to_string(&local_manifest_path) {
            if let Ok(m) = serde_json::from_str::<ModManifest>(&raw) {
                if let Some(inst) = state.installed_mods.iter().find(|x| x.id == m.id) {
                    if compare_semver(&m.version, &inst.active_version) == Ordering::Greater {
                        mod_updates.push(ModUpdateInfo {
                            mod_id: inst.id.clone(),
                            name: inst.name.clone(),
                            installed_version: inst.active_version.clone(),
                            latest_version: m.version,
                            download_url: None,
                            local_source_dir: Some(DEFAULT_SPIKER_DIR.to_string()),
                            sha256: None,
                            size_bytes: None,
                            full_size_bytes: None,
                            delta_patches: vec![],
                            slug: None,
                            channel: None,
                            requires_protected_download: false,
                            is_delta: false,
                        });
                    }
                }
            }
        }
    }

    // 2. Query remote manifest API (4s timeout, offline-safe)
    if let Ok(safe_base) = crate::security::validate_trusted_api_base_url(&state.settings.api_base_url) {
        if let Ok(client) = crate::security::build_resilient_http_client(6, None, Some(8)) {
            let (cookie_opt, is_tester) = crate::auth::stored_session_cookie_and_tester();
            let want_beta = is_tester && state.settings.beta_channel_enabled;
            let url = if want_beta {
                format!(
                    "{}/api/v1/launcher/manifest?channel=beta",
                    safe_base.trim_end_matches('/')
                )
            } else {
                format!("{}/api/v1/launcher/manifest", safe_base.trim_end_matches('/'))
            };
            let mut req = client.get(&url);
            if let Some(ref cookie) = cookie_opt {
                req = req.header(reqwest::header::COOKIE, cookie);
            }
            if let Ok(resp) = req.send().await {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        online = true;
                        if let Some(l) = json
                            .get("launcher")
                            .filter(|v| !v.is_null())
                            .and_then(|v| select_launcher_update_for_os(v, cfg!(target_os = "macos")))
                        {
                            if let Some((latest, mut dl_url, mut sha_valid, mut notes, released_at)) =
                                parse_launcher_update_json(l, &current, lang)
                            {
                                // If site update_channels points to a latest.json manifest URL, resolve the setup EXE URL & SHA-256 from it.
                                if dl_url.to_ascii_lowercase().ends_with(".json") {
                                    if let Ok(m_resp) = client.get(&dl_url).send().await {
                                        if m_resp.status().is_success() {
                                            if let Ok(m_json) = m_resp.json::<serde_json::Value>().await {
                                                if let Some(exe_url) = m_json
                                                    .get("downloadUrl")
                                                    .and_then(|v| v.as_str())
                                                    .and_then(|u| {
                                                        crate::security::validate_trusted_self_update_url(u).ok()
                                                    })
                                                {
                                                    dl_url = exe_url;
                                                }
                                                if let Some(exe_sha) = m_json
                                                    .get("sha256")
                                                    .and_then(|v| v.as_str())
                                                    .map(|s| s.trim().to_string())
                                                    .filter(|s| {
                                                        s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
                                                    })
                                                {
                                                    sha_valid = Some(exe_sha);
                                                }
                                                if notes.is_none() {
                                                    notes = m_json
                                                        .get("notes")
                                                        .and_then(|v| v.as_str())
                                                        .map(|s| s.to_string());
                                                }
                                            }
                                        }
                                    }
                                }

                                if !dl_url.to_ascii_lowercase().ends_with(".json") && sha_valid.is_some() {
                                    let min_ver = l
                                        .get("minVersion")
                                        .or_else(|| l.get("minRequiredVersion"))
                                        .and_then(|v| v.as_str())
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty());
                                    // All launcher updates are mandatory by default so users never stay
                                    // stuck on outdated versions; a release can explicitly opt out via
                                    // `"mandatory": false` (unless `current < minVersion`).
                                    let mut is_mandatory = l
                                        .get("mandatory")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(true);
                                    if let Some(ref mv) = min_ver {
                                        if compare_semver(&current, mv) == Ordering::Less {
                                            is_mandatory = true;
                                        }
                                    }
                                    launcher.latest_version = latest;
                                    launcher.has_update = true;
                                    launcher.download_url = Some(dl_url);
                                    launcher.sha256 = sha_valid;
                                    launcher.notes = notes;
                                    launcher.release_date = released_at;
                                    launcher.mandatory = is_mandatory;
                                    launcher.min_version = min_ver;
                                }
                            }
                        }

                        if let Some(arr) = json.get("mods").and_then(|v| v.as_array()) {
                            for rm in arr {
                                let slug = rm.get("slug").and_then(|v| v.as_str()).unwrap_or_default();
                                if slug.is_empty() {
                                    continue;
                                }
                                let Some(latest_rel) = rm.get("latestRelease").filter(|v| !v.is_null()) else {
                                    continue;
                                };
                                let latest_ver = latest_rel
                                    .get("version")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default();
                                if latest_ver.is_empty() {
                                    continue;
                                }
                                let dl_valid = latest_rel
                                    .get("downloadUrl")
                                    .and_then(|v| v.as_str())
                                    .and_then(|u| validate_https_url(u, false).ok());
                                let rel_channel = latest_rel
                                    .get("channel")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.trim().to_ascii_lowercase());
                                let rel_min_tier = latest_rel
                                    .get("minTier")
                                    .or_else(|| rm.get("minTier"))
                                    .and_then(|v| v.as_str());
                                let rel_protected = rel_channel.as_deref() == Some("early_access")
                                    || rel_min_tier.is_some_and(|t| crate::auth::normalize_plan_tier(t) != "free")
                                    || dl_valid
                                        .as_deref()
                                        .is_some_and(crate::security::is_trusted_fmredux_mod_download_api_url);
                                if let Some(inst) = state
                                    .installed_mods
                                    .iter()
                                    .find(|m| crate::installer::remote_slug_matches_mod_id(&m.id, slug))
                                {
                                    if compare_semver(latest_ver, &inst.active_version) == Ordering::Greater
                                        && !mod_updates.iter().any(|u| u.mod_id == inst.id)
                                    {
                                        if dl_valid.is_some() || rel_protected {
                                            mod_updates.push(ModUpdateInfo {
                                                mod_id: inst.id.clone(),
                                                name: inst.name.clone(),
                                                installed_version: inst.active_version.clone(),
                                                latest_version: latest_ver.to_string(),
                                                download_url: dl_valid,
                                                local_source_dir: None,
                                                sha256: latest_rel
                                                    .get("sha256")
                                                    .and_then(|v| v.as_str())
                                                    .map(|s| s.to_string()),
                                                size_bytes: latest_rel
                                                    .get("fileSizeBytes")
                                                    .or_else(|| latest_rel.get("sizeBytes"))
                                                    .and_then(|v| v.as_u64()),
                                                full_size_bytes: latest_rel
                                                    .get("fileSizeBytes")
                                                    .or_else(|| latest_rel.get("sizeBytes"))
                                                    .and_then(|v| v.as_u64()),
                                                delta_patches: vec![],
                                                slug: Some(slug.to_string()),
                                                channel: rel_channel,
                                                requires_protected_download: rel_protected,
                                                is_delta: false,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            #[cfg(target_os = "macos")]
            if !launcher.has_update {
                if let Ok(lat_resp) = client
                    .get("https://cdn.fmredux.com/launcher/latest-macos.json")
                    .send()
                    .await
                {
                    if lat_resp.status().is_success() {
                        if let Ok(lat_json) = lat_resp.json::<serde_json::Value>().await {
                            online = true;
                            if let Some((latest, dl_url, sha_valid, notes, released_at)) =
                                parse_launcher_update_json(&lat_json, &current, lang)
                            {
                                if !dl_url.to_ascii_lowercase().ends_with(".json")
                                    && sha_valid.is_some()
                                {
                                    let min_ver = lat_json
                                        .get("minVersion")
                                        .or_else(|| lat_json.get("minRequiredVersion"))
                                        .and_then(|v| v.as_str())
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty());
                                    let mut is_mandatory = lat_json
                                        .get("mandatory")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(true);
                                    if let Some(ref mv) = min_ver {
                                        if compare_semver(&current, mv) == Ordering::Less {
                                            is_mandatory = true;
                                        }
                                    }
                                    launcher.latest_version = latest;
                                    launcher.has_update = true;
                                    launcher.download_url = Some(dl_url);
                                    launcher.sha256 = sha_valid;
                                    launcher.notes = notes;
                                    launcher.release_date = released_at;
                                    launcher.mandatory = is_mandatory;
                                    launcher.min_version = min_ver;
                                }
                            }
                        }
                    }
                }
            }
            if launcher.has_update {
                // Also read optional mandatory / minVersion flags from CDN latest manifest
                // only when latest.json is at least as new as the chosen release (so stable
                // v0.1.6 metadata never overrides a newer beta release like v0.1.8).
                if let Ok(lat_resp) = client
                    .get(cdn_latest_manifest_url())
                    .send()
                    .await
                {
                    if lat_resp.status().is_success() {
                        if let Ok(lat_json) = lat_resp.json::<serde_json::Value>().await {
                            let lat_applies = lat_json
                                .get("version")
                                .and_then(|v| v.as_str())
                                .map(|v| compare_semver(v, &launcher.latest_version) != Ordering::Less)
                                .unwrap_or(false);
                            if lat_applies {
                                if let Some(m_flag) = lat_json.get("mandatory").and_then(|v| v.as_bool()) {
                                    launcher.mandatory = m_flag;
                                }
                                if let Some(mv) = lat_json
                                    .get("minVersion")
                                    .or_else(|| lat_json.get("minRequiredVersion"))
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                {
                                    if compare_semver(&current, &mv) == Ordering::Less {
                                        launcher.mandatory = true;
                                    }
                                    launcher.min_version = Some(mv);
                                }
                                if launcher.notes.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true)
                                {
                                    if let Some(n) = lat_json
                                        .get("notes")
                                        .and_then(|v| v.as_str())
                                        .filter(|s| !s.trim().is_empty())
                                    {
                                        launcher.notes = Some(n.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Ok(cdn_resp) = client.get(crate::installer::CDN_MODS_CATALOG_URL).send().await {
                if cdn_resp.status().is_success() {
                    if let Ok(cdn_json) = cdn_resp.json::<serde_json::Value>().await {
                        online = true;
                        collect_cdn_mod_updates(state, &cdn_json, &mut mod_updates);
                    }
                }
            }
            if let Ok(gfx_resp) = client.get(crate::installer::CDN_GRAPHICS_CATALOG_URL).send().await {
                if gfx_resp.status().is_success() {
                    if let Ok(gfx_json) = gfx_resp.json::<serde_json::Value>().await {
                        online = true;
                        collect_graphics_catalog_updates(state, &gfx_json, &mut mod_updates);
                    }
                }
            }
        }
    }

    UpdateReport {
        checked_at: Utc::now().to_rfc3339(),
        online,
        launcher,
        mod_updates,
    }
}

/// Finds the minimum-byte delta patch chain (single hop or multi-hop, max 16 hops) from
/// `installed_version` to `target_version`. Returns `None` if no valid chain exists or if
/// the total patch download size is not smaller than `full_size_bytes`.
pub fn resolve_delta_patch_chain(
    installed_version: &str,
    target_version: &str,
    full_size_bytes: Option<u64>,
    patches: &[DeltaPatchStep],
) -> Option<Vec<DeltaPatchStep>> {
    use std::collections::{HashMap, VecDeque};

    let start = installed_version.trim();
    let goal = target_version.trim();
    if start.is_empty() || goal.is_empty() || start == goal || patches.is_empty() {
        return None;
    }

    let mut adj: HashMap<&str, Vec<&DeltaPatchStep>> = HashMap::new();
    for p in patches {
        let from = p.from_version.trim();
        let to = p.to_version.trim();
        if from.is_empty() || to.is_empty() || from == to {
            continue;
        }
        if validate_https_url(&p.url, false).is_err() {
            continue;
        }
        let sha = p.sha256.trim();
        if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        adj.entry(from).or_default().push(p);
    }

    let mut best_cost: HashMap<&str, u64> = HashMap::new();
    let mut best_chain: Option<(u64, Vec<DeltaPatchStep>)> = None;
    let mut queue: VecDeque<(&str, u64, Vec<DeltaPatchStep>)> = VecDeque::new();
    best_cost.insert(start, 0);
    queue.push_back((start, 0, Vec::new()));

    while let Some((cur_ver, cur_bytes, cur_path)) = queue.pop_front() {
        if cur_path.len() >= 16 {
            continue;
        }
        let Some(edges) = adj.get(cur_ver) else {
            continue;
        };
        for edge in edges {
            let next_ver = edge.to_version.trim();
            if cur_path.iter().any(|step| step.from_version.trim() == next_ver) {
                continue;
            }
            let next_bytes = cur_bytes.saturating_add(edge.size_bytes);
            if let Some((best_b, _)) = &best_chain {
                if next_bytes >= *best_b {
                    continue;
                }
            }
            if let Some(&prev_best) = best_cost.get(next_ver) {
                if next_bytes >= prev_best {
                    continue;
                }
            }
            let mut next_path = cur_path.clone();
            next_path.push((*edge).clone());
            if next_ver == goal {
                best_cost.insert(next_ver, next_bytes);
                best_chain = Some((next_bytes, next_path));
            } else {
                best_cost.insert(next_ver, next_bytes);
                queue.push_back((next_ver, next_bytes, next_path));
            }
        }
    }

    let (total_bytes, chain) = best_chain?;
    if let Some(full_sz) = full_size_bytes {
        if full_sz > 0 && total_bytes >= full_sz {
            return None;
        }
    }
    Some(chain)
}

fn parse_patches_from_json(p: &serde_json::Value) -> Vec<DeltaPatchStep> {
    let Some(arr) = p.get("patches").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(from_version) = item.get("fromVersion").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(to_version) = item.get("toVersion").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(raw_url) = item.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let Ok(url) = validate_https_url(raw_url, false) else {
            continue;
        };
        let Some(sha256) = item
            .get("sha256")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        else {
            continue;
        };
        let size_bytes = item.get("sizeBytes").and_then(|v| v.as_u64()).unwrap_or(0);
        let image_count = item.get("imageCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        out.push(DeltaPatchStep {
            from_version: from_version.trim().to_string(),
            to_version: to_version.trim().to_string(),
            url,
            size_bytes,
            sha256,
            image_count,
        });
    }
    out
}

pub fn collect_graphics_catalog_updates(
    state: &LauncherState,
    gfx_json: &serde_json::Value,
    mod_updates: &mut Vec<ModUpdateInfo>,
) {
    let Some(packs) = gfx_json.get("packs").and_then(|v| v.as_array()) else {
        return;
    };
    for p in packs {
        let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(latest_ver) = p.get("version").and_then(|v| v.as_str()) else {
            continue;
        };
        let dl_valid = p
            .get("downloadUrl")
            .and_then(|v| v.as_str())
            .and_then(|u| validate_https_url(u, false).ok());
        let sha = p
            .get("sha256")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let full_size = p
            .get("packBytes")
            .or_else(|| p.get("sizeBytes"))
            .and_then(|v| v.as_u64());
        let patches = parse_patches_from_json(p);

        let Some(inst) = state.installed_mods.iter().find(|m| m.id == id) else {
            continue;
        };
        if compare_semver(latest_ver, &inst.active_version) != Ordering::Greater {
            continue;
        }

        let resolved_chain =
            resolve_delta_patch_chain(&inst.active_version, latest_ver, full_size, &patches);
        let (delta_patches, is_delta, effective_size) = match resolved_chain {
            Some(chain) => {
                let patch_total: u64 = chain.iter().map(|s| s.size_bytes).sum();
                (chain, true, Some(patch_total))
            }
            None => (Vec::new(), false, full_size),
        };

        let info = ModUpdateInfo {
            mod_id: inst.id.clone(),
            name: inst.name.clone(),
            installed_version: inst.active_version.clone(),
            latest_version: latest_ver.to_string(),
            download_url: dl_valid,
            local_source_dir: None,
            sha256: sha,
            size_bytes: effective_size,
            full_size_bytes: full_size,
            delta_patches,
            slug: None,
            channel: None,
            requires_protected_download: false,
            is_delta,
        };

        if let Some(pos) = mod_updates.iter().position(|u| u.mod_id == inst.id) {
            if compare_semver(latest_ver, &mod_updates[pos].latest_version) == Ordering::Greater
                || (latest_ver == mod_updates[pos].latest_version && info.is_delta)
            {
                mod_updates[pos] = info;
            }
        } else {
            mod_updates.push(info);
        }
    }
}

pub fn collect_cdn_mod_updates(
    state: &LauncherState,
    val: &serde_json::Value,
    mod_updates: &mut Vec<ModUpdateInfo>,
) {
    let arr_opt = val
        .as_array()
        .or_else(|| val.get("mods").and_then(|v| v.as_array()));
    let Some(arr) = arr_opt else {
        return;
    };

    for rm in arr {
        let latest_ver = rm
            .get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .unwrap_or_default();
        if latest_ver.is_empty() || crate::manifest::validate_mod_version(latest_ver).is_err() {
            continue;
        }
        let Some(dl_valid) = rm
            .get("downloadUrl")
            .and_then(|v| v.as_str())
            .and_then(|u| validate_https_url(u, false).ok())
        else {
            continue;
        };
        let Some(sha_valid) = rm
            .get("sha256")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        else {
            continue;
        };

        let raw_id = rm.get("id").and_then(|v| v.as_str()).map(|s| s.trim());
        let raw_slug = rm.get("slug").and_then(|v| v.as_str()).map(|s| s.trim());

        let inst_opt = state.installed_mods.iter().find(|m| {
            raw_id.map(|id| m.id.eq_ignore_ascii_case(id)).unwrap_or(false)
                || raw_slug
                    .map(|sl| crate::installer::remote_slug_matches_mod_id(&m.id, sl))
                    .unwrap_or(false)
        });

        let Some(inst) = inst_opt else {
            continue;
        };
        if compare_semver(latest_ver, &inst.active_version) != Ordering::Greater {
            continue;
        }

        let size_bytes = rm
            .get("sizeBytes")
            .or_else(|| rm.get("fileSizeBytes"))
            .and_then(|v| v.as_u64());
        let info = ModUpdateInfo {
            mod_id: inst.id.clone(),
            name: inst.name.clone(),
            installed_version: inst.active_version.clone(),
            latest_version: latest_ver.to_string(),
            download_url: Some(dl_valid),
            local_source_dir: None,
            sha256: Some(sha_valid),
            size_bytes,
            full_size_bytes: size_bytes,
            delta_patches: vec![],
            slug: raw_slug.map(|s| s.to_string()),
            channel: None,
            requires_protected_download: false,
            is_delta: false,
        };
        if let Some(pos) = mod_updates.iter().position(|u| u.mod_id == inst.id) {
            if compare_semver(latest_ver, &mod_updates[pos].latest_version) == Ordering::Greater {
                mod_updates[pos] = info;
            }
        } else {
            mod_updates.push(info);
        }
    }
}

pub fn validate_self_update_params<'a>(
    url: &'a str,
    expected_sha256: Option<&'a str>,
) -> Result<(String, String), String> {
    let safe_url = crate::security::validate_trusted_self_update_url(url)?;
    let expected = expected_sha256
        .map(|s| s.trim())
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| {
            "Güvenlik reddi: Otomatik güncelleme için geçerli SHA-256 doğrulama imzası zorunludur."
                .to_string()
        })?;
    Ok((safe_url, expected.to_string()))
}

pub fn cleanup_stale_launcher_updates(library_dir: &str) {
    let max_age = std::time::Duration::from_secs(24 * 60 * 60);
    let dirs = [
        PathBuf::from(library_dir).join("updates"),
        std::env::temp_dir().join("FMReduxUpdater"),
    ];
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("FMRedux_Launcher_Update_") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = modified.elapsed() {
                        if age >= max_age {
                            let _ = fs::remove_file(&path);
                        }
                    }
                }
            }
        }
    }
}

pub async fn download_and_launch_self_update(
    app: &AppHandle,
    url: &str,
    expected_sha256: Option<&str>,
    library_dir: &str,
) -> Result<String, String> {
    if crate::game_detect::is_fm_running() {
        return Err(
            "Football Manager 27 şu an açık! Maçını bölmemek için lütfen oyunu kapattıktan sonra güncellemeyi başlat."
                .into(),
        );
    }
    let (safe_url, expected) = validate_self_update_params(url, expected_sha256)?;

    let client = crate::security::build_resilient_http_client(25, Some(45), None)?;

    let resp = client
        .get(&safe_url)
        .send()
        .await
        .map_err(|e| format!("Güncelleme indirilemedi: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Güncelleme sunucusu HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    if total > MAX_UPDATER_BYTES {
        return Err("Güncelleme paketi izin verilen maksimum boyutu aşıyor.".into());
    }
    let mut upd_dir = PathBuf::from(library_dir).join("updates");
    if fs::create_dir_all(&upd_dir).is_err() {
        upd_dir = std::env::temp_dir().join("FMReduxUpdater");
        fs::create_dir_all(&upd_dir).map_err(|e| e.to_string())?;
    }
    let stamp = Utc::now().timestamp_millis();
    #[cfg(target_os = "macos")]
    let (ext, is_macos) = ("dmg", true);
    #[cfg(not(target_os = "macos"))]
    let (ext, is_macos) = ("exe", false);

    let mut part_path = upd_dir.join(format!("FMRedux_Launcher_Update_{stamp}.{ext}.part"));
    let mut installer_path = upd_dir.join(format!("FMRedux_Launcher_Update_{stamp}.{ext}"));

    let mut file = match File::create(&part_path) {
        Ok(f) => f,
        Err(_) => {
            upd_dir = std::env::temp_dir().join("FMReduxUpdater");
            fs::create_dir_all(&upd_dir).map_err(|e| e.to_string())?;
            part_path = upd_dir.join(format!("FMRedux_Launcher_Update_{stamp}.{ext}.part"));
            installer_path = upd_dir.join(format!("FMRedux_Launcher_Update_{stamp}.{ext}"));
            File::create(&part_path).map_err(|e| e.to_string())?
        }
    };
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let started = std::time::Instant::now();
    let mut last_emit = std::time::Instant::now();

    while let Some(chunk) = stream.next().await {
        let data = match chunk {
            Ok(d) => d,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&part_path);
                return Err(format!("İndirme kesildi: {e}"));
            }
        };
        downloaded = downloaded.saturating_add(data.len() as u64);
        if downloaded > MAX_UPDATER_BYTES {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err("Güncelleme indirilirken boyut sınırı aşıldı.".into());
        }
        if let Err(e) = file.write_all(&data) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(e.to_string());
        }
        if last_emit.elapsed().as_millis() >= 120 || (total > 0 && downloaded == total) {
            let secs = started.elapsed().as_secs_f64().max(0.05);
            let mbps = (downloaded as f64 / (1024.0 * 1024.0)) / secs;
            let pct = if total > 0 {
                (downloaded as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            let _ = app.emit(
                "download-progress",
                DownloadProgressEvent {
                    mod_id: "fmredux.launcher".into(),
                    downloaded,
                    total,
                    percent: pct,
                    speed_mbps: mbps,
                    stage: "updating".into(),
                    speed_limited: false,
                },
            );
            last_emit = std::time::Instant::now();
        }
    }
    drop(file);

    let actual = sha256_file(&part_path)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(&part_path);
        return Err("Güncelleme dosyası SHA-256 doğrulamasından geçemedi!".into());
    }

    if let Err(err) = validate_installer_magic(&part_path, is_macos) {
        let _ = fs::remove_file(&part_path);
        return Err(err);
    }

    let mut rename_err: Option<std::io::Error> = None;
    for attempt in 0..4 {
        match fs::rename(&part_path, &installer_path) {
            Ok(()) => {
                rename_err = None;
                break;
            }
            Err(e) => {
                rename_err = Some(e);
                if attempt < 3 {
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
            }
        }
    }
    if let Some(e) = rename_err {
        let _ = fs::remove_file(&part_path);
        return Err(format!("Güncelleme dosyası hazırlanamadı: {e}"));
    }

    #[cfg(target_os = "macos")]
    {
        if std::process::Command::new("open")
            .arg(&installer_path)
            .spawn()
            .is_err()
        {
            app.opener()
                .open_path(installer_path.to_string_lossy().to_string(), None::<&str>)
                .map_err(|e| format!("DMG kurulumu açılamadı: {e}"))?;
        }
        let app_handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(900));
            app_handle.exit(0);
        });
    }

    #[cfg(not(target_os = "macos"))]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        // Wait ~2s in a hidden shell so this process exits and releases its file lock before
        // NSIS runs CheckIfAppIsRunning, then upgrade in-place silently and auto-relaunch (/R).
        // Pass installer path through env var to avoid any quoting/injection issues.
        std::process::Command::new("cmd.exe")
            .raw_arg("/C ping -n 3 127.0.0.1 >nul & start \"\" \"%FMREDUX_UPD_EXE%\" /P /UPDATE /R")
            .env("FMREDUX_UPD_EXE", &installer_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Kurulum başlatılamadı: {e}"))?;

        let app_handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            app_handle.exit(0);
        });
    }

    Ok(format!("Güncelleme doğrulandı ve başlatıldı: {}", installer_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_correctly() {
        assert_eq!(compare_semver("0.3.0", "0.2.0"), Ordering::Greater);
        assert_eq!(compare_semver("v4.6.0", "4.6.0"), Ordering::Equal);
        assert_eq!(compare_semver("4.5.9", "4.6.0"), Ordering::Less);
        assert_eq!(compare_semver("1.0.0-beta.1", "0.9.9"), Ordering::Greater);
        assert_eq!(compare_semver("0.0.7-beta.1", "0.0.6"), Ordering::Greater);
        assert_eq!(compare_semver("0.0.7-beta.2", "0.0.7-beta.1"), Ordering::Greater);
        assert_eq!(compare_semver("0.0.7", "0.0.7-beta.2"), Ordering::Greater);
    }

    #[test]
    fn rejects_unsigned_or_http_self_updates() {
        let valid_sha = "a".repeat(64);
        assert!(validate_self_update_params("http://fmredux.com/setup.exe", Some(&valid_sha)).is_err());
        assert!(validate_self_update_params("https://fmredux.com/setup.exe", None).is_err());
        assert!(validate_self_update_params("https://fmredux.com/setup.exe", Some("short")).is_err());
        assert!(validate_self_update_params("https://fmredux.com/setup.exe", Some(&valid_sha)).is_ok());
    }

    #[test]
    fn parses_live_fmredux_update_channel_schema() {
        let upcoming = serde_json::json!({
            "version": "0.0.0-upcoming",
            "manifestUrl": "",
            "sha256": "",
            "notesTr": "Geliştirme aşamasında",
            "notesEn": "In development"
        });
        assert!(parse_launcher_update_json(&upcoming, "0.0.1", "tr").is_none());

        let v2 = serde_json::json!({
            "version": "0.0.2",
            "manifestUrl": "https://fmredux.com/downloads/FMRedux_Launcher_0.0.2_x64-setup.exe",
            "sha256": "b".repeat(64),
            "notesTr": "Güncelleme 2 hazır",
            "notesEn": "Update 2 ready",
            "updatedAt": "2026-12-11T10:00:00Z"
        });
        let parsed = parse_launcher_update_json(&v2, "0.0.1", "en").unwrap();
        assert_eq!(parsed.0, "0.0.2");
        assert!(parsed.1.ends_with("setup.exe"));
        assert_eq!(parsed.2.as_deref(), Some("b".repeat(64).as_str()));
        assert_eq!(parsed.3.as_deref(), Some("Update 2 ready"));
        assert_eq!(parsed.4.as_deref(), Some("2026-12-11T10:00:00Z"));
    }

    #[test]
    fn matches_remote_mod_slugs_with_installed_ids() {
        assert!(crate::installer::remote_slug_matches_mod_id(
            "fmredux.turkce-spiker",
            "turkce-spiker"
        ));
        assert!(crate::installer::remote_slug_matches_mod_id(
            "fmredux.broadcast-ui",
            "tv-yayin-paketi"
        ));
        assert!(crate::installer::remote_slug_matches_mod_id(
            "fmredux.fm24-skin",
            "fm24-edition-skin"
        ));
        assert!(crate::installer::remote_slug_matches_mod_id(
            "fmredux.custom-tactic",
            "custom-tactic"
        ));
        assert!(!crate::installer::remote_slug_matches_mod_id(
            "fmredux.turkce-spiker",
            "tv-yayin-paketi"
        ));
    }

    #[test]
    fn detects_mod_update_from_cdn_mods_json() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        std::fs::create_dir_all(&game).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);
        st.installed_mods.push(crate::state::InstalledMod {
            id: "fmredux.turkce-spiker".into(),
            name: "FM27 Türkçe Canlı Spiker".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Plugin,
            active_version: "5.4.0".into(),
            versions: vec![],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        });

        let sha = "e".repeat(64);
        let cdn_json = serde_json::json!([
            {
                "id": "fmredux.turkce-spiker",
                "slug": "turkce-spiker",
                "version": "5.5.0",
                "downloadUrl": "https://cdn.fmredux.com/mods/turkce-spiker/FMRedux_Turkce_Spiker_v5.5.0_FM27.zip",
                "sha256": sha
            }
        ]);
        let mut updates = Vec::new();
        collect_cdn_mod_updates(&st, &cdn_json, &mut updates);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].mod_id, "fmredux.turkce-spiker");
        assert_eq!(updates[0].installed_version, "5.4.0");
        assert_eq!(updates[0].latest_version, "5.5.0");
        assert_eq!(updates[0].sha256.as_deref(), Some(sha.as_str()));
    }

    #[test]
    fn resolves_single_and_multi_hop_delta_patch_chains_and_falls_back_to_full() {
        let sha1 = "1".repeat(64);
        let sha2 = "2".repeat(64);
        let sha3 = "3".repeat(64);
        let sha_full = "f".repeat(64);

        let patches = vec![
            DeltaPatchStep {
                from_version: "2027.02".into(),
                to_version: "2027.03".into(),
                url: "https://cdn.fmredux.com/graphics/faces/patch_02_03.fmrpack".into(),
                size_bytes: 2_000_000,
                sha256: sha1.clone(),
                image_count: 150,
            },
            DeltaPatchStep {
                from_version: "2027.03".into(),
                to_version: "2027.04".into(),
                url: "https://cdn.fmredux.com/graphics/faces/patch_03_04.fmrpack".into(),
                size_bytes: 1_500_000,
                sha256: sha2.clone(),
                image_count: 100,
            },
            DeltaPatchStep {
                from_version: "2027.04".into(),
                to_version: "2027.05".into(),
                url: "https://cdn.fmredux.com/graphics/faces/patch_04_05.fmrpack".into(),
                size_bytes: 1_200_000,
                sha256: sha3.clone(),
                image_count: 80,
            },
        ];

        // Multi-hop chain 2027.02 -> 2027.05 (4.7 MB vs 1.8 GB full)
        let chain = resolve_delta_patch_chain("2027.02", "2027.05", Some(1_800_000_000), &patches)
            .expect("chain should resolve");
        assert_eq!(chain.len(), 3);
        assert_eq!(chain[0].to_version, "2027.03");
        assert_eq!(chain[2].to_version, "2027.05");

        // Missing hop 2027.00 -> 2027.05 falls back to None (Full)
        assert!(resolve_delta_patch_chain("2027.00", "2027.05", Some(1_800_000_000), &patches).is_none());

        // Patch chain larger than full pack falls back to None (Full)
        assert!(resolve_delta_patch_chain("2027.02", "2027.05", Some(4_000_000), &patches).is_none());

        // End-to-end graphics.json update collection
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        std::fs::create_dir_all(&game).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);
        st.installed_mods.push(crate::state::InstalledMod {
            id: "fmredux.faces-full".into(),
            name: "FMRedux Oyuncu Yüz Paketi".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Facepack,
            active_version: "2027.02".into(),
            versions: vec![],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: true,
            enabled_targets: vec!["fm27".into()],
        });

        let gfx_json = serde_json::json!({
            "packs": [
                {
                    "id": "fmredux.faces-full",
                    "version": "2027.05",
                    "packBytes": 1_850_000_000u64,
                    "downloadUrl": "https://cdn.fmredux.com/graphics/faces/FMRedux_Faces_v2027.05.fmrpack",
                    "sha256": sha_full,
                    "patches": [
                        { "fromVersion": "2027.02", "toVersion": "2027.03", "url": "https://cdn.fmredux.com/graphics/faces/patch_02_03.fmrpack", "sizeBytes": 2_000_000, "sha256": sha1, "imageCount": 150 },
                        { "fromVersion": "2027.03", "toVersion": "2027.04", "url": "https://cdn.fmredux.com/graphics/faces/patch_03_04.fmrpack", "sizeBytes": 1_500_000, "sha256": sha2, "imageCount": 100 },
                        { "fromVersion": "2027.04", "toVersion": "2027.05", "url": "https://cdn.fmredux.com/graphics/faces/patch_04_05.fmrpack", "sizeBytes": 1_200_000, "sha256": sha3, "imageCount": 80 }
                    ]
                }
            ]
        });

        let mut updates = Vec::new();
        collect_graphics_catalog_updates(&st, &gfx_json, &mut updates);
        assert_eq!(updates.len(), 1);
        assert!(updates[0].is_delta);
        assert_eq!(updates[0].delta_patches.len(), 3);
        assert_eq!(updates[0].size_bytes, Some(4_700_000));
        assert_eq!(updates[0].full_size_bytes, Some(1_850_000_000));
        assert_eq!(
            updates[0].download_url.as_deref(),
            Some("https://cdn.fmredux.com/graphics/faces/FMRedux_Faces_v2027.05.fmrpack")
        );
    }

    #[test]
    fn selects_os_specific_launcher_update_and_validates_dmg_magic() {
        let win_only = serde_json::json!({
            "version": "0.2.0",
            "downloadUrl": "https://cdn.fmredux.com/launcher/FMRedux_Launcher_0.2.0_x64-setup.exe",
            "sha256": "a".repeat(64)
        });
        assert!(select_launcher_update_for_os(&win_only, false).is_some());
        assert!(select_launcher_update_for_os(&win_only, true).is_none());

        let with_macos = serde_json::json!({
            "version": "0.2.0",
            "downloadUrl": "https://cdn.fmredux.com/launcher/FMRedux_Launcher_0.2.0_x64-setup.exe",
            "macos": {
                "version": "0.2.0",
                "manifestUrl": "https://cdn.fmredux.com/launcher/latest-macos.json"
            }
        });
        let mac_obj = select_launcher_update_for_os(&with_macos, true).unwrap();
        assert_eq!(
            mac_obj["manifestUrl"],
            "https://cdn.fmredux.com/launcher/latest-macos.json"
        );

        let direct_dmg = serde_json::json!({
            "version": "0.2.0",
            "downloadUrl": "https://cdn.fmredux.com/launcher/FMRedux_Launcher_0.2.0_universal.dmg",
            "sha256": "b".repeat(64)
        });
        assert!(select_launcher_update_for_os(&direct_dmg, true).is_some());

        let tmp = tempfile::tempdir().unwrap();
        let dmg = tmp.path().join("test.dmg");
        let mut dmg_bytes = vec![0u8; 1024];
        let trailer_pos = dmg_bytes.len() - 512;
        dmg_bytes[trailer_pos..trailer_pos + 4].copy_from_slice(b"koly");
        fs::write(&dmg, &dmg_bytes).unwrap();
        assert!(validate_installer_magic(&dmg, true).is_ok());

        let html = tmp.path().join("err.dmg");
        fs::write(&html, vec![b'<'; 600]).unwrap();
        assert!(validate_installer_magic(&html, true).is_err());

        let exe_as_dmg = tmp.path().join("win.dmg");
        let mut exe_bytes = vec![0u8; 600];
        exe_bytes[0..2].copy_from_slice(b"MZ");
        fs::write(&exe_as_dmg, &exe_bytes).unwrap();
        assert!(validate_installer_magic(&exe_as_dmg, true).is_err());
        assert!(validate_installer_magic(&exe_as_dmg, false).is_ok());
    }
}
