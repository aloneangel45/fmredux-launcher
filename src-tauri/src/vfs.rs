use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::manifest::{
    OverwriteMode, normalize_rel_slashes, validate_rel_no_traversal, validate_target_rel_path,
};
use crate::state::{DeployedLink, InstalledMod, LauncherState, LinkMethod, SnapshotRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileConflict {
    pub target_rel: String,
    pub mod_ids: Vec<String>,
    pub winner_mod_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub deployed_count: usize,
    pub removed_count: usize,
    pub method_summary: LinkMethod,
    pub conflicts: Vec<FileConflict>,
}

fn backup_subpath(target_rel: &str) -> String {
    let norm = normalize_rel_slashes(target_rel);
    if let Some(rest) = norm.strip_prefix("$docs/") {
        format!("_docs/{rest}")
    } else if let Some(rest) = norm.strip_prefix("$DOCS/") {
        format!("_docs/{rest}")
    } else {
        norm
    }
}

fn is_skipped_package_helper(rel_str: &str) -> bool {
    let lower = rel_str.to_ascii_lowercase();
    lower == "fmredux.json"
        || lower == "kurulum.md"
        || lower.ends_with(".bat")
        || lower.ends_with(".cmd")
        || lower.ends_with(".ps1")
}

fn is_docs_graphics_pack_dir_target(to_norm: &str) -> bool {
    let trimmed = to_norm.trim().trim_end_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("$docs/graphics/") {
        return false;
    }
    let segments: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    // Require at least 4 segments: $docs / graphics / <category> / <pack_folder>
    // so we never replace a whole graphics/ or trophies/ root directory.
    segments.len() >= 4
}

pub fn compute_mod_file_mappings(
    installed: &InstalledMod,
) -> Result<Vec<(PathBuf, String, OverwriteMode)>, String> {
    let ver = installed
        .versions
        .iter()
        .find(|v| v.version == installed.active_version)
        .ok_or_else(|| format!("Aktif sürüm bulunamadı: {}", installed.id))?;
    let pkg_dir = PathBuf::from(&ver.package_dir);
    if !pkg_dir.is_dir() {
        return Err(format!(
            "Mod paket klasörü bulunamadı ({}). Lütfen modu yeniden indirin.",
            installed.name
        ));
    }

    let mut mappings = Vec::new();
    for rule in &ver.manifest.install {
        let from_norm = normalize_rel_slashes(&rule.from);
        let to_norm = normalize_rel_slashes(&rule.to);
        let src_base = if from_norm.is_empty() || from_norm == "." {
            pkg_dir.clone()
        } else {
            let safe_from = validate_rel_no_traversal(&from_norm)?;
            pkg_dir.join(safe_from)
        };
        if !src_base.exists() {
            continue;
        }
        if src_base.is_dir()
            && (pkg_dir.join(".fmrpack_mount").exists()
                || is_docs_graphics_pack_dir_target(&to_norm))
        {
            let target_rel = to_norm.trim_end_matches('/').to_string();
            validate_target_rel_path(&format!("{target_rel}/config.xml"))?;
            mappings.push((src_base, target_rel, rule.overwrite.clone()));
        } else if src_base.is_file() {
            let file_name = src_base
                .file_name()
                .ok_or("Dosya adı yok")?
                .to_string_lossy()
                .to_string();
            let target_rel = if to_norm.ends_with('/') {
                format!("{to_norm}{file_name}")
            } else {
                to_norm.clone()
            };
            validate_target_rel_path(&target_rel)?;
            mappings.push((src_base, target_rel, rule.overwrite.clone()));
        } else {
            for entry in WalkDir::new(&src_base).into_iter().filter_map(|e| e.ok()) {
                if entry.path_is_symlink() || !entry.file_type().is_file() {
                    continue;
                }
                let abs = entry.path().to_path_buf();
                let rel = abs
                    .strip_prefix(&src_base)
                    .map_err(|e| format!("Prefix hatası: {e}"))?;
                let rel_str = normalize_rel_slashes(&rel.to_string_lossy());
                if is_skipped_package_helper(&rel_str) {
                    continue;
                }
                let target_rel = if to_norm.ends_with('/') {
                    format!("{to_norm}{rel_str}")
                } else {
                    format!("{to_norm}/{rel_str}")
                };
                validate_target_rel_path(&target_rel)?;
                mappings.push((abs, target_rel, rule.overwrite.clone()));
            }
        }
    }

    // Automatically deploy device-bound `.fmredux.lic` beside every plugin DLL and
    // BepInEx/plugins `.pak` custom overlay archive so toggle, profile switch, pending
    // queue flush, and VFS repair always preserve licensing.
    let lic_src = pkg_dir.join(crate::license::MOD_LICENSE_FILENAME);
    if lic_src.is_file() {
        let mut lic_parents: Vec<String> = Vec::new();
        for (_, target_rel, _) in &mappings {
            let lower = target_rel.to_ascii_lowercase();
            let is_plugin_dll = !lower.starts_with("$docs/") && lower.ends_with(".dll");
            let is_custom_pak = lower.starts_with("bepinex/plugins/") && lower.ends_with(".pak");
            if is_plugin_dll || is_custom_pak {
                if let Some((parent, _)) = target_rel.rsplit_once('/') {
                    if !lic_parents.iter().any(|p| p.eq_ignore_ascii_case(parent)) {
                        lic_parents.push(parent.to_string());
                    }
                }
            }
        }
        for parent in lic_parents {
            let lic_rel = format!("{parent}/{}", crate::license::MOD_LICENSE_FILENAME);
            let exists_already = mappings
                .iter()
                .any(|(_, rel, _)| rel.eq_ignore_ascii_case(&lic_rel));
            if !exists_already && validate_target_rel_path(&lic_rel).is_ok() {
                mappings.push((lic_src.clone(), lic_rel, OverwriteMode::Always));
            }
        }
    }

    Ok(mappings)
}

pub fn detect_conflicts(state: &LauncherState) -> Vec<FileConflict> {
    let enabled_ids: Vec<String> = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();

    let mut by_target: HashMap<String, Vec<String>> = HashMap::new();
    for mod_id in &enabled_ids {
        if let Some(m) = state.installed_mods.iter().find(|x| &x.id == mod_id) {
            if let Ok(maps) = compute_mod_file_mappings(m) {
                for (_, target_rel, _) in maps {
                    let key = target_rel.to_ascii_lowercase();
                    let list = by_target.entry(key).or_default();
                    if !list.contains(mod_id) {
                        list.push(mod_id.clone());
                    }
                }
            }
        }
    }

    let mut out = Vec::new();
    for (target, mods) in by_target {
        if mods.len() > 1 {
            let winner = mods.last().cloned().unwrap_or_default();
            out.push(FileConflict {
                target_rel: target,
                mod_ids: mods,
                winner_mod_id: winner,
            });
        }
    }
    out.sort_by(|a, b| a.target_rel.cmp(&b.target_rel));
    out
}

fn format_dir_create_err(prefix: &str, e: std::io::Error) -> String {
    if matches!(e.raw_os_error(), Some(2) | Some(5)) {
        format!(
            "{prefix}: {e} — Windows Güvenliği (Denetimli Klasör Erişimi / Fidye Yazılımı Koruması) veya antivirüs klasör oluşturmayı engelliyor olabilir; FMReduxLauncher.exe'ye izin verip tekrar deneyin."
        )
    } else {
        format!("{prefix}: {e}")
    }
}

pub fn is_dir_link(path: &Path) -> bool {
    #[cfg(windows)]
    {
        junction::exists(path).unwrap_or(false)
    }
    #[cfg(unix)]
    {
        fs::symlink_metadata(path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        false
    }
}

fn create_dir_link(src_dir: &Path, dst_link: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        junction::create(src_dir, dst_link).map_err(|e| {
            format!(
                "Klasör bağlantısı (junction) oluşturulamadı {:?} -> {:?}: {e}",
                src_dir, dst_link
            )
        })
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src_dir, dst_link).map_err(|e| {
            format!(
                "Klasör bağlantısı (symlink) oluşturulamadı {:?} -> {:?}: {e}",
                src_dir, dst_link
            )
        })
    }
}

fn remove_dir_link(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        junction::delete(path).map_err(|e| format!("Junction kaldırılamadı {:?}: {e}", path))?;
        let _ = fs::remove_dir(path);
        Ok(())
    }
    #[cfg(unix)]
    {
        fs::remove_file(path)
            .or_else(|_| fs::remove_dir(path))
            .map_err(|e| format!("Symlink kaldırılamadı {:?}: {e}", path))
    }
}

/// Creates a directory junction (Windows NTFS) or directory symlink (Unix/macOS) at `dst_junction`
/// pointing to `src_dir` (0 extra bytes, ~1ms).
/// Refuses to overwrite a real non-link folder so existing user packs are never wiped.
pub fn mount_junction(src_dir: &Path, dst_junction: &Path) -> Result<(), String> {
    if !src_dir.is_dir() {
        return Err(format!(
            "Paylaşılacak kaynak klasör bulunamadı: {}",
            src_dir.display()
        ));
    }
    if let Some(parent) = dst_junction.parent() {
        fs::create_dir_all(parent).map_err(|e| format_dir_create_err("Hedef klasör hatası", e))?;
    }
    if is_dir_link(dst_junction) {
        let _ = remove_dir_link(dst_junction);
    } else if dst_junction.exists() || fs::symlink_metadata(dst_junction).is_ok() {
        return Err(format!(
            "Hedef konumda zaten mevcut bir klasör var (üzerine yazılmadı): {}",
            dst_junction.display()
        ));
    }
    create_dir_link(src_dir, dst_junction)
}

/// Safely removes ONLY a directory junction/symlink without touching Library source files.
pub fn unmount_junction_only(dst_junction: &Path) -> Result<bool, String> {
    if is_dir_link(dst_junction) {
        remove_dir_link(dst_junction)?;
        return Ok(true);
    }
    Ok(false)
}

const SHARING_VIOLATION_BACKOFF_MS: [u64; 5] = [50, 100, 200, 400, 800];

fn is_sharing_violation(err: &std::io::Error) -> bool {
    err.raw_os_error() == Some(32)
}

fn retry_on_sharing_violation<T, F>(mut op: F) -> std::io::Result<T>
where
    F: FnMut() -> std::io::Result<T>,
{
    let mut attempt = 0usize;
    loop {
        match op() {
            Ok(val) => return Ok(val),
            Err(err)
                if is_sharing_violation(&err) && attempt < SHARING_VIOLATION_BACKOFF_MS.len() =>
            {
                std::thread::sleep(std::time::Duration::from_millis(
                    SHARING_VIOLATION_BACKOFF_MS[attempt],
                ));
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

fn format_file_io_err(context: &str, src: &Path, dst: &Path, e: std::io::Error) -> String {
    let dst_lower = dst.to_string_lossy().to_ascii_lowercase();
    if is_sharing_violation(&e) {
        if dst_lower.ends_with(".dll") || dst_lower.contains("bepinex") {
            "Football Manager açık veya antivirüs oyun dosyasını kilitliyor. Oyunu tamamen kapatıp tekrar deneyin."
                .to_string()
        } else {
            "OneDrive veya antivirüs Belgeler klasöründeki dosyayı kilitliyor. OneDrive eşitlemesini geçici duraklatıp tekrar deneyin."
                .to_string()
        }
    } else if e.raw_os_error() == Some(5) {
        "Windows Güvenliği (Denetimli Klasör Erişimi) veya antivirüs dosya yazmayı engelliyor. FMReduxLauncher.exe'ye izin verip tekrar deneyin."
            .to_string()
    } else {
        format!("{context} {:?} -> {:?}: {e}", src, dst)
    }
}

fn link_file_smart(src: &Path, dst: &Path) -> Result<LinkMethod, String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format_dir_create_err("Hedef klasör hatası", e))?;
    }
    if src.is_dir() {
        if is_dir_link(dst) {
            let _ = remove_dir_link(dst);
        } else if dst.exists() {
            let _ = fs::remove_dir_all(dst);
        }
        create_dir_link(src, dst)?;
        return Ok(LinkMethod::Symlink);
    }
    if dst.exists() || fs::symlink_metadata(dst).is_ok() {
        let _ = retry_on_sharing_violation(|| fs::remove_file(dst));
    }
    if retry_on_sharing_violation(|| fs::hard_link(src, dst)).is_ok() {
        return Ok(LinkMethod::Hardlink);
    }
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_file(src, dst).is_ok() {
            return Ok(LinkMethod::Symlink);
        }
    }
    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(src, dst).is_ok() {
            return Ok(LinkMethod::Symlink);
        }
    }
    retry_on_sharing_violation(|| fs::copy(src, dst))
        .map_err(|e| format_file_io_err("Dosya kopyalanamadı", src, dst, e))?;
    Ok(LinkMethod::CopyFallback)
}

fn remove_empty_parents(file_path: &Path, stop_at: &Path) {
    let mut cur = file_path.parent();
    while let Some(dir) = cur {
        if dir == stop_at || !dir.starts_with(stop_at) {
            break;
        }
        let is_empty = fs::read_dir(dir)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = fs::remove_dir(dir);
            cur = dir.parent();
        } else {
            break;
        }
    }
}

fn cleanup_deployed_links(
    state: &LauncherState,
    links: &[DeployedLink],
    game_dir: &Path,
    docs_dir: &Path,
    lib_dir: &Path,
) -> usize {
    let mut removed_count = 0usize;
    for link in links {
        let Ok(target_abs) = state.resolve_validated_target_path(&link.target_rel) else {
            continue;
        };
        if is_dir_link(&target_abs) {
            let _ = remove_dir_link(&target_abs);
            removed_count += 1;
        } else if target_abs.exists() || fs::symlink_metadata(&target_abs).is_ok() {
            let _ = retry_on_sharing_violation(|| fs::remove_file(&target_abs));
            removed_count += 1;
        }
        let bak_sub = backup_subpath(&link.target_rel);
        let orig_bak = lib_dir.join("originals").join(&bak_sub);
        if link.backed_up_original && orig_bak.exists() && !target_abs.exists() {
            if let Some(parent) = target_abs.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = retry_on_sharing_violation(|| fs::copy(&orig_bak, &target_abs));
        } else {
            let stop_root = if link.target_rel.to_ascii_lowercase().starts_with("$docs/") {
                docs_dir
            } else {
                game_dir
            };
            remove_empty_parents(&target_abs, stop_root);
        }
    }
    removed_count
}

/// Unmounts every FMRedux-deployed link/junction recorded in `state.active_links`
/// and restores any backed-up stock game files.
pub fn unmount_all_deployed_links(state: &LauncherState) -> usize {
    let game_dir = PathBuf::from(&state.game_dir);
    let docs_dir = state.effective_fm_docs_dir();
    let lib_dir = PathBuf::from(&state.library_dir);
    cleanup_deployed_links(state, &state.active_links, &game_dir, &docs_dir, &lib_dir)
}

pub fn take_snapshot(state: &mut LauncherState, reason: &str) -> String {
    let id = format!("snap-{}", Utc::now().format("%Y%m%d-%H%M%S-%3f"));
    let prev_profile = if state.last_synced_profile_id.is_empty() {
        state.active_profile_id.clone()
    } else {
        state.last_synced_profile_id.clone()
    };
    state.snapshots.push(SnapshotRecord {
        id: id.clone(),
        created_at: Utc::now().to_rfc3339(),
        reason: reason.to_string(),
        active_profile_id: prev_profile,
        enabled_mods_before: state.last_synced_enabled_mods.clone(),
        links_before: state.active_links.clone(),
    });
    if state.snapshots.len() > 12 {
        let overflow = state.snapshots.len() - 12;
        state.snapshots.drain(0..overflow);
    }
    id
}

/// Removes ghost/stale mod records whose `package_dir` no longer exists on disk
/// (e.g., deleted by antivirus, external cleanup, or a legacy update) so a single missing
/// folder can never block `sync_active_profile` for all other mods.
/// Returns the list of pruned mod IDs.
pub fn prune_missing_installed_mods(state: &mut LauncherState) -> Vec<String> {
    let mut removed_ids: Vec<String> = Vec::new();
    let mut changed = false;

    for m in &mut state.installed_mods {
        let before = m.versions.len();
        m.versions.retain(|v| Path::new(&v.package_dir).is_dir());
        if m.versions.len() != before {
            changed = true;
        }
        if !m.versions.is_empty() && !m.versions.iter().any(|v| v.version == m.active_version) {
            m.active_version = m.versions[0].version.clone();
            changed = true;
        }
    }

    state.installed_mods.retain(|m| {
        if m.versions.is_empty() {
            removed_ids.push(m.id.clone());
            changed = true;
            false
        } else {
            true
        }
    });

    if !removed_ids.is_empty() {
        for prof in &mut state.profiles {
            prof.enabled_mods.retain(|id| !removed_ids.contains(id));
        }
        state
            .pending_queue
            .retain(|q| !removed_ids.contains(&q.mod_id));
        state
            .active_links
            .retain(|l| !removed_ids.contains(&l.mod_id));
    }

    if changed {
        let _ = state.save();
    }
    removed_ids
}

pub fn sync_active_profile(state: &mut LauncherState, reason: &str) -> Result<SyncResult, String> {
    prune_missing_installed_mods(state);

    let game_dir = PathBuf::from(&state.game_dir);
    let lib_dir = PathBuf::from(&state.library_dir);
    let docs_dir = state.effective_fm_docs_dir();

    let enabled_ids: Vec<String> = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();

    let has_non_docs_active_link = state
        .active_links
        .iter()
        .any(|l| !l.target_rel.to_ascii_lowercase().starts_with("$docs/"));

    let mut has_non_docs_mapping = false;
    for mod_id in &enabled_ids {
        if let Some(m) = state.installed_mods.iter().find(|x| &x.id == mod_id) {
            if let Ok(mappings) = compute_mod_file_mappings(m) {
                if mappings
                    .iter()
                    .any(|(_, rel, _)| !rel.to_ascii_lowercase().starts_with("$docs/"))
                {
                    has_non_docs_mapping = true;
                    break;
                }
            }
        }
    }

    let needs_game_dir = has_non_docs_active_link || has_non_docs_mapping;
    if needs_game_dir && (state.game_dir.trim().is_empty() || !game_dir.exists()) {
        return Err(
            "Bu mod yalnızca Football Manager 27 (FM27) gerektirir. Lütfen Ayarlar'dan FM27 oyun klasörünü seçin."
                .into(),
        );
    }

    let snap_id = take_snapshot(state, reason);
    let backup_root = lib_dir.join("backups").join(&snap_id);

    // 1. Remove previously deployed active links (restore original backup if one existed)
    let old_links = std::mem::take(&mut state.active_links);
    let removed_count = cleanup_deployed_links(state, &old_links, &game_dir, &docs_dir, &lib_dir);

    // 2. Deploy all enabled mods in active profile order
    let conflicts = detect_conflicts(state);

    let mut deployed_count = 0usize;
    let mut method_summary = LinkMethod::Hardlink;
    let mut new_links: Vec<DeployedLink> = Vec::new();

    for mod_id in &enabled_ids {
        let Some(m) = state.installed_mods.iter().find(|x| &x.id == mod_id) else {
            continue;
        };
        let mappings = match compute_mod_file_mappings(m) {
            Ok(mp) => mp,
            Err(err) => {
                cleanup_deployed_links(state, &new_links, &game_dir, &docs_dir, &lib_dir);
                let _ = state.save();
                return Err(err);
            }
        };
        for (src_abs, target_rel, overwrite) in mappings {
            let target_abs = match state.resolve_validated_target_path(&target_rel) {
                Ok(p) => p,
                Err(err) => {
                    cleanup_deployed_links(state, &new_links, &game_dir, &docs_dir, &lib_dir);
                    let _ = state.save();
                    return Err(err);
                }
            };

            let already_tracked_here = new_links
                .iter()
                .position(|l| l.target_rel.eq_ignore_ascii_case(&target_rel));

            let bak_sub = backup_subpath(&target_rel);
            if !src_abs.is_dir() && target_abs.exists() && already_tracked_here.is_none() {
                match overwrite {
                    OverwriteMode::Never | OverwriteMode::IfMissing => {
                        continue;
                    }
                    OverwriteMode::Always => {
                        let orig_bak = lib_dir.join("originals").join(&bak_sub);
                        if !orig_bak.exists() {
                            if let Some(p) = orig_bak.parent() {
                                let _ = fs::create_dir_all(p);
                            }
                            let _ = fs::copy(&target_abs, &orig_bak);
                        }
                        let snap_bak = backup_root.join(&bak_sub);
                        if let Some(p) = snap_bak.parent() {
                            let _ = fs::create_dir_all(p);
                        }
                        let _ = fs::copy(&target_abs, &snap_bak);
                    }
                }
            }

            let method = match link_file_smart(&src_abs, &target_abs) {
                Ok(mth) => mth,
                Err(err) => {
                    cleanup_deployed_links(state, &new_links, &game_dir, &docs_dir, &lib_dir);
                    let _ = state.save();
                    return Err(err);
                }
            };
            if method == LinkMethod::CopyFallback {
                method_summary = LinkMethod::CopyFallback;
            } else if method == LinkMethod::Symlink && method_summary == LinkMethod::Hardlink {
                method_summary = LinkMethod::Symlink;
            }

            let orig_exists = lib_dir.join("originals").join(&bak_sub).exists();
            let entry = DeployedLink {
                mod_id: m.id.clone(),
                version: m.active_version.clone(),
                target_rel,
                source_abs: src_abs.to_string_lossy().to_string(),
                method,
                backed_up_original: orig_exists,
            };

            if let Some(idx) = already_tracked_here {
                new_links[idx] = entry;
            } else {
                new_links.push(entry);
            }
            deployed_count += 1;
        }
    }

    state.active_links = new_links;
    state.last_synced_profile_id = state.active_profile_id.clone();
    state.last_synced_enabled_mods = enabled_ids;
    state.save()?;

    Ok(SyncResult {
        deployed_count,
        removed_count,
        method_summary,
        conflicts,
    })
}

pub fn rollback_last_snapshot(state: &mut LauncherState) -> Result<SyncResult, String> {
    let snap = state
        .snapshots
        .pop()
        .ok_or_else(|| "Geri alınacak snapshot bulunamadı.".to_string())?;
    state.active_profile_id = snap.active_profile_id.clone();
    if let Some(prof) = state
        .profiles
        .iter_mut()
        .find(|p| p.id == snap.active_profile_id)
    {
        prof.enabled_mods = snap.enabled_mods_before.clone();
    }
    let game_dir = PathBuf::from(&state.game_dir);
    let lib_dir = PathBuf::from(&state.library_dir);
    let docs_dir = state.effective_fm_docs_dir();

    let old_links = std::mem::take(&mut state.active_links);
    let removed_count = cleanup_deployed_links(state, &old_links, &game_dir, &docs_dir, &lib_dir);

    let mut deployed_count = 0usize;
    let mut method_summary = LinkMethod::Hardlink;
    let mut restored_links = Vec::new();
    for link in snap.links_before {
        let src = PathBuf::from(&link.source_abs);
        if !src.exists() {
            continue;
        }
        let Ok(dst) = state.resolve_validated_target_path(&link.target_rel) else {
            continue;
        };
        let method = link_file_smart(&src, &dst)?;
        if method == LinkMethod::CopyFallback {
            method_summary = LinkMethod::CopyFallback;
        }
        deployed_count += 1;
        restored_links.push(DeployedLink { method, ..link });
    }
    state.active_links = restored_links;
    state.last_synced_profile_id = state.active_profile_id.clone();
    state.last_synced_enabled_mods = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();
    let conflicts = detect_conflicts(state);
    state.save()?;

    Ok(SyncResult {
        deployed_count,
        removed_count,
        method_summary,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::*;
    use crate::state::InstalledModVersion;
    use tempfile::tempdir;

    #[test]
    fn hardlink_toggle_backup_and_rollback_isolated() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(game_dir.join("BepInEx/plugins/TestMod")).unwrap();
        fs::write(
            game_dir.join("BepInEx/plugins/TestMod/Test.dll"),
            b"OLD_ORIGINAL",
        )
        .unwrap();

        let pkg_dir = lib_dir.join("packages/test.mod/1.0.0");
        fs::create_dir_all(&pkg_dir).unwrap();
        fs::write(pkg_dir.join("Test.dll"), b"NEW_MOD_DLL").unwrap();

        let manifest = ModManifest {
            schema: 1,
            id: "test.mod".into(),
            name: "Test Mod".into(),
            summary: None,
            version: "1.0.0".into(),
            author: "tester".into(),
            category: ModCategory::Plugin,
            game: GameCompat {
                fm: "27".into(),
                build_min: None,
                build_max: None,
            },
            requires: ModRequires::default(),
            conflicts: vec![],
            install: vec![InstallRule {
                from: "".into(),
                to: "BepInEx/plugins/TestMod/".into(),
                overwrite: OverwriteMode::Always,
            }],
            config_file: None,
            config_schema: None,
            license: "free".into(),
            access: AccessTier::Public,
            contains_licensed_assets: false,
            executes_code: true,
            support_url: None,
            homepage_url: None,
            changelog: None,
            files: vec![ManifestFile {
                path: "Test.dll".into(),
                sha256: "0".repeat(64),
                size: 11,
            }],
            signature: None,
        };

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.installed_mods.push(InstalledMod {
            id: "test.mod".into(),
            name: "Test Mod".into(),
            author: "tester".into(),
            category: ModCategory::Plugin,
            active_version: "1.0.0".into(),
            versions: vec![InstalledModVersion {
                version: "1.0.0".into(),
                package_dir: pkg_dir.to_string_lossy().to_string(),
                manifest,
                trust: TrustLevel::Verified,
                installed_at: "now".into(),
            }],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        });
        st.active_profile_mut()
            .unwrap()
            .enabled_mods
            .push("test.mod".into());

        // Deploy mod
        let res = sync_active_profile(&mut st, "enable test.mod").unwrap();
        assert_eq!(res.deployed_count, 1);
        assert_eq!(res.method_summary, LinkMethod::Hardlink);
        assert_eq!(
            fs::read(game_dir.join("BepInEx/plugins/TestMod/Test.dll")).unwrap(),
            b"NEW_MOD_DLL"
        );

        // Disable mod -> original file restored!
        st.active_profile_mut().unwrap().enabled_mods.clear();
        sync_active_profile(&mut st, "disable test.mod").unwrap();
        assert_eq!(
            fs::read(game_dir.join("BepInEx/plugins/TestMod/Test.dll")).unwrap(),
            b"OLD_ORIGINAL"
        );

        // Rollback -> mod re-enabled!
        rollback_last_snapshot(&mut st).unwrap();
        assert_eq!(
            fs::read(game_dir.join("BepInEx/plugins/TestMod/Test.dll")).unwrap(),
            b"NEW_MOD_DLL"
        );
        assert!(st.active_profile().unwrap().enabled_mods.contains(&"test.mod".to_string()));

        // Auto-deploy `.fmredux.lic` beside DLL on sync, remove on disable, re-link on enable
        fs::write(pkg_dir.join(".fmredux.lic"), b"{\"schema\":1}").unwrap();
        sync_active_profile(&mut st, "sync license").unwrap();
        assert_eq!(
            fs::read(game_dir.join("BepInEx/plugins/TestMod/.fmredux.lic")).unwrap(),
            b"{\"schema\":1}"
        );
        st.active_profile_mut().unwrap().enabled_mods.clear();
        sync_active_profile(&mut st, "disable with license").unwrap();
        assert!(!game_dir.join("BepInEx/plugins/TestMod/.fmredux.lic").exists());
        st.active_profile_mut().unwrap().enabled_mods.push("test.mod".into());
        sync_active_profile(&mut st, "re-enable with license").unwrap();
        assert!(game_dir.join("BepInEx/plugins/TestMod/.fmredux.lic").is_file());
    }

    #[test]
    fn detects_file_conflicts_between_enabled_mods() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        for id in ["mod.a", "mod.b"] {
            let p = lib_dir.join(format!("packages/{id}/1.0.0"));
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("shared.dll"), id.as_bytes()).unwrap();
        }
        let mk = |id: &str| InstalledMod {
            id: id.into(),
            name: id.into(),
            author: "t".into(),
            category: ModCategory::Plugin,
            active_version: "1.0.0".into(),
            versions: vec![InstalledModVersion {
                version: "1.0.0".into(),
                package_dir: lib_dir.join(format!("packages/{id}/1.0.0")).to_string_lossy().to_string(),
                manifest: ModManifest {
                    schema: 1,
                    id: id.into(),
                    name: id.into(),
                    summary: None,
                    version: "1.0.0".into(),
                    author: "t".into(),
                    category: ModCategory::Plugin,
                    game: GameCompat { fm: "27".into(), build_min: None, build_max: None },
                    requires: ModRequires::default(),
                    conflicts: vec![],
                    install: vec![InstallRule { from: "".into(), to: "BepInEx/plugins/Same/".into(), overwrite: OverwriteMode::Always }],
                    config_file: None,
                    config_schema: None,
                    license: "free".into(),
                    access: AccessTier::Public,
                    contains_licensed_assets: false,
                    executes_code: true,
                    support_url: None,
                    homepage_url: None,
                    changelog: None,
                    files: vec![ManifestFile { path: "shared.dll".into(), sha256: "0".repeat(64), size: 5 }],
                    signature: None,
                },
                trust: TrustLevel::LocalUnsigned,
                installed_at: "now".into(),
            }],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        };
        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.installed_mods.push(mk("mod.a"));
        st.installed_mods.push(mk("mod.b"));
        st.active_profile_mut().unwrap().enabled_mods = vec!["mod.a".into(), "mod.b".into()];
        let conflicts = detect_conflicts(&st);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].winner_mod_id, "mod.b");
    }

    #[test]
    fn mounts_and_unmounts_dir_link_safely_preserving_source_and_real_dirs() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("lib/logos/content");
        let dst = tmp.path().join("docs/graphics/logos/FMRedux_Logos");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("config.xml"), b"<record/>").unwrap();

        mount_junction(&src, &dst).unwrap();
        assert!(is_dir_link(&dst));
        assert!(dst.join("config.xml").is_file());

        assert!(unmount_junction_only(&dst).unwrap());
        assert!(!is_dir_link(&dst));
        assert!(!dst.exists());
        assert!(src.join("config.xml").is_file());

        // Real non-link directory must never be overwritten
        fs::create_dir_all(&dst).unwrap();
        fs::write(dst.join("user.txt"), b"keep").unwrap();
        assert!(mount_junction(&src, &dst).is_err());
        assert!(dst.join("user.txt").is_file());
    }

    #[test]
    fn retries_sharing_violation_and_formats_onedrive_message() {
        let mut calls = 0usize;
        let ok = retry_on_sharing_violation(|| {
            calls += 1;
            if calls < 3 {
                Err(std::io::Error::from_raw_os_error(32))
            } else {
                Ok("ok")
            }
        })
        .unwrap();
        assert_eq!(ok, "ok");
        assert_eq!(calls, 3);

        let err_msg = format_file_io_err(
            "Dosya kopyalanamadı",
            Path::new("a.png"),
            Path::new("b.png"),
            std::io::Error::from_raw_os_error(32),
        );
        assert!(err_msg.contains("OneDrive"));
        assert!(!err_msg.contains("os error 32"));
    }

    #[test]
    fn docs_graphics_pack_dir_uses_single_junction_mapping() {
        assert!(is_docs_graphics_pack_dir_target(
            "$docs/graphics/trophies/FMRedux_Trophy_Pack"
        ));
        assert!(!is_docs_graphics_pack_dir_target("$docs/graphics/trophies"));
        assert!(!is_docs_graphics_pack_dir_target("$docs/graphics"));
        assert!(!is_docs_graphics_pack_dir_target("BepInEx/plugins/Test"));

        let tmp = tempdir().unwrap();
        let pkg = tmp.path().join("pkg");
        fs::create_dir_all(pkg.join("content")).unwrap();
        fs::write(pkg.join("content/config.xml"), b"<record/>").unwrap();
        fs::write(pkg.join("content/1.png"), b"PNG").unwrap();
        fs::write(pkg.join("content/2.png"), b"PNG").unwrap();

        let m = InstalledMod {
            id: "fmredux.world-trophy-pack".into(),
            name: "World Trophy Pack".into(),
            author: "FMRedux".into(),
            category: ModCategory::Logopack,
            active_version: "1.0.0".into(),
            versions: vec![InstalledModVersion {
                version: "1.0.0".into(),
                package_dir: pkg.to_string_lossy().to_string(),
                manifest: ModManifest {
                    schema: 1,
                    id: "fmredux.world-trophy-pack".into(),
                    name: "World Trophy Pack".into(),
                    summary: None,
                    version: "1.0.0".into(),
                    author: "FMRedux".into(),
                    category: ModCategory::Logopack,
                    game: GameCompat {
                        fm: "27".into(),
                        build_min: None,
                        build_max: None,
                    },
                    requires: Default::default(),
                    conflicts: vec![],
                    install: vec![InstallRule {
                        from: "content".into(),
                        to: "$docs/graphics/trophies/FMRedux_Trophy_Pack".into(),
                        overwrite: OverwriteMode::Always,
                    }],
                    config_file: None,
                    config_schema: None,
                    license: "Proprietary".into(),
                    access: AccessTier::Public,
                    contains_licensed_assets: false,
                    executes_code: false,
                    support_url: None,
                    homepage_url: None,
                    changelog: None,
                    files: vec![],
                    signature: None,
                },
                trust: TrustLevel::Verified,
                installed_at: "2026-12-19T00:00:00Z".into(),
            }],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: true,
            enabled_targets: vec!["fm27".into()],
        };

        let mappings = compute_mod_file_mappings(&m).unwrap();
        assert_eq!(
            mappings.len(),
            1,
            "multi-file $docs/graphics/<cat>/<pack> must emit a single 1ms junction mapping"
        );
        assert!(mappings[0].0.is_dir());
        assert_eq!(mappings[0].1, "$docs/graphics/trophies/FMRedux_Trophy_Pack");
    }

    #[test]
    fn prunes_missing_package_dirs_so_ghost_mod_never_blocks_sync() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let valid_pkg = lib_dir.join("packages/mod.valid/1.0.0");
        fs::create_dir_all(&valid_pkg).unwrap();
        fs::write(valid_pkg.join("ok.dll"), b"DLL").unwrap();

        let missing_pkg = lib_dir.join("packages/mod.ghost/1.0.0"); // intentionally NOT created

        let mk = |id: &str, pkg: &Path, file: &str| InstalledMod {
            id: id.into(),
            name: id.into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            active_version: "1.0.0".into(),
            versions: vec![InstalledModVersion {
                version: "1.0.0".into(),
                package_dir: pkg.to_string_lossy().to_string(),
                manifest: ModManifest {
                    schema: 1,
                    id: id.into(),
                    name: id.into(),
                    summary: None,
                    version: "1.0.0".into(),
                    author: "FMRedux".into(),
                    category: ModCategory::Plugin,
                    game: GameCompat {
                        fm: "27".into(),
                        build_min: None,
                        build_max: None,
                    },
                    requires: Default::default(),
                    conflicts: vec![],
                    install: vec![InstallRule {
                        from: file.into(),
                        to: format!("BepInEx/plugins/{id}/{file}"),
                        overwrite: OverwriteMode::Always,
                    }],
                    config_file: None,
                    config_schema: None,
                    license: "MIT".into(),
                    access: AccessTier::Public,
                    contains_licensed_assets: false,
                    executes_code: true,
                    support_url: None,
                    homepage_url: None,
                    changelog: None,
                    files: vec![],
                    signature: None,
                },
                trust: TrustLevel::Verified,
                installed_at: "2026-12-23T00:00:00Z".into(),
            }],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        };

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());
        st.installed_mods.push(mk("mod.ghost", &missing_pkg, "ghost.dll"));
        st.installed_mods.push(mk("mod.valid", &valid_pkg, "ok.dll"));
        st.active_profile_mut().unwrap().enabled_mods =
            vec!["mod.ghost".into(), "mod.valid".into()];

        let sync = sync_active_profile(&mut st, "test ghost prune")
            .expect("sync must self-heal ghost mod instead of failing");
        assert_eq!(sync.deployed_count, 1);
        assert!(!st.installed_mods.iter().any(|m| m.id == "mod.ghost"));
        assert!(st.installed_mods.iter().any(|m| m.id == "mod.valid"));
        assert!(game_dir.join("BepInEx/plugins/mod.valid/ok.dll").is_file());
    }

    #[test]
    fn deploys_license_beside_custom_pak_overlays_and_reports_missing_pkg_dir() {
        let tmp = tempdir().unwrap();
        let pkg = tmp.path().join("pkg_custom");
        fs::create_dir_all(&pkg).unwrap();
        let pak = pkg.join("custom_voice.pak");
        fs::write(&pak, b"pak-bytes").unwrap();
        let lic = pkg.join(crate::license::MOD_LICENSE_FILENAME);
        fs::write(&lic, br#"{"schema":1}"#).unwrap();

        let make_mod = |pkg_dir: &Path| InstalledMod {
            id: "fmredux.custom-ord-1".into(),
            name: "Özel Ses".into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            active_version: "1.0.0".into(),
            versions: vec![InstalledModVersion {
                version: "1.0.0".into(),
                package_dir: pkg_dir.to_string_lossy().to_string(),
                manifest: ModManifest {
                    schema: 1,
                    id: "fmredux.custom-ord-1".into(),
                    name: "Özel Ses".into(),
                    summary: None,
                    version: "1.0.0".into(),
                    author: "FMRedux".into(),
                    category: ModCategory::Plugin,
                    game: GameCompat {
                        fm: "27".into(),
                        build_min: None,
                        build_max: None,
                    },
                    requires: Default::default(),
                    conflicts: vec![],
                    install: vec![InstallRule {
                        from: "custom_voice.pak".into(),
                        to: "BepInEx/plugins/FMReduxCustom/ORD-1/custom_voice.pak".into(),
                        overwrite: OverwriteMode::Always,
                    }],
                    config_file: None,
                    config_schema: None,
                    license: "Proprietary".into(),
                    access: AccessTier::EarlyAccess,
                    contains_licensed_assets: false,
                    executes_code: false,
                    support_url: None,
                    homepage_url: None,
                    changelog: None,
                    files: vec![],
                    signature: None,
                },
                trust: TrustLevel::Verified,
                installed_at: "2026-12-30T00:00:00Z".into(),
            }],
            auto_update: false,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        };

        let mappings = compute_mod_file_mappings(&make_mod(&pkg)).unwrap();
        assert!(
            mappings.iter().any(|(_, rel, _)| {
                rel.eq_ignore_ascii_case("BepInEx/plugins/FMReduxCustom/ORD-1/.fmredux.lic")
            }),
            "expected .fmredux.lic beside custom .pak, got: {mappings:?}"
        );

        let missing = tmp.path().join("missing_pkg");
        let err = compute_mod_file_mappings(&make_mod(&missing)).unwrap_err();
        assert!(err.contains("yeniden indirin"), "unexpected error: {err}");
    }
}
