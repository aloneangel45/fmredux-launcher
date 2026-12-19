use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::bepinex::inspect_bepinex;
use crate::game_detect::is_fm_running;
use crate::state::LauncherState;
use crate::telemetry::sanitize_telemetry_text as mask_sensitive_text;
use crate::vfs::{SyncResult, sync_active_profile};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheClearResult {
    pub removed_files: usize,
    pub freed_bytes: u64,
    pub cache_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportBundleResult {
    pub zip_path: String,
    pub parent_dir: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub summary_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub title: String,
    pub status: String, // "ok" | "warn" | "error"
    pub detail: String,
    pub fix_action: Option<String>, // "repair_vfs" | "install_bepinex"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub checked_at: String,
    pub overall: String, // "healthy" | "warnings" | "issues"
    pub checks: Vec<DiagnosticCheck>,
    pub recent_errors: Vec<String>,
}

pub fn run_health_diagnostics(state: &LauncherState) -> DiagnosticReport {
    run_health_diagnostics_with_fm(state, is_fm_running())
}

pub fn run_health_diagnostics_with_fm(state: &LauncherState, fm_running: bool) -> DiagnosticReport {
    let game_dir = PathBuf::from(&state.game_dir);
    let mut checks = Vec::new();
    let mut recent_errors = Vec::new();

    // 1. FM executable
    #[cfg(windows)]
    let (fm_exec_title, fm_exec_path) = (
        "Football Manager Yürütücüsü (fm.exe)",
        game_dir.join("fm.exe"),
    );
    #[cfg(not(windows))]
    let (fm_exec_title, fm_exec_path) = (
        "Football Manager Uygulaması (fm.app)",
        crate::game_detect::find_macos_fm_app(&game_dir)
            .unwrap_or_else(|| game_dir.join("fm.exe")),
    );
    checks.push(if crate::game_detect::has_fm_executable(&game_dir) {
        DiagnosticCheck {
            id: "fm_exe".into(),
            title: fm_exec_title.into(),
            status: "ok".into(),
            detail: format!("Doğrulandı: {}", fm_exec_path.display()),
            fix_action: None,
        }
    } else {
        DiagnosticCheck {
            id: "fm_exe".into(),
            title: fm_exec_title.into(),
            status: "error".into(),
            detail: format!("Bulunamadı: {}", game_dir.display()),
            fix_action: None,
        }
    });

    // 2. Live fm.exe lock status
    checks.push(if fm_running {
        DiagnosticCheck {
            id: "fm_running".into(),
            title: "Çalışan Oyun Koruması".into(),
            status: "warn".into(),
            detail: "Football Manager şu an çalışıyor; dosya değişiklikleri kuyruğa alınır, oyun kapatılmaz.".into(),
            fix_action: None,
        }
    } else {
        DiagnosticCheck {
            id: "fm_running".into(),
            title: "Çalışan Oyun Koruması".into(),
            status: "ok".into(),
            detail: "Oyun kapalı — anlık hardlink/aç-kapa hazır.".into(),
            fix_action: None,
        }
    });

    // 3. BepInEx core + dotnet runtime
    let bep = inspect_bepinex(&game_dir);
    checks.push(if bep.core_ok && bep.dotnet_ok {
        DiagnosticCheck {
            id: "bepinex_core".into(),
            title: "BepInEx 6 IL2CPP Çekirdeği & .NET 6".into(),
            status: "ok".into(),
            detail: format!(
                "{} · {} plugin dizini",
                bep.version_hint.as_deref().unwrap_or("Çekirdek + .NET 6 hazır"),
                bep.existing_plugins.len()
            ),
            fix_action: None,
        }
    } else if bep.core_ok && !bep.dotnet_ok {
        DiagnosticCheck {
            id: "bepinex_core".into(),
            title: "BepInEx 6 IL2CPP Çekirdeği & .NET 6".into(),
            status: "warn".into(),
            detail: "BepInEx çekirdeği mevcut ancak .NET 6 (dotnet/) çalışma zamanı klasörü eksik.".into(),
            fix_action: Some("install_bepinex".into()),
        }
    } else {
        DiagnosticCheck {
            id: "bepinex_core".into(),
            title: "BepInEx 6 IL2CPP Çekirdeği & .NET 6".into(),
            status: "error".into(),
            detail: "BepInEx 6 çekirdek DLL dosyaları eksik.".into(),
            fix_action: Some("install_bepinex".into()),
        }
    });

    // 4. doorstop_config.ini enabled=true check
    checks.push(if bep.doorstop_ok && bep.doorstop_enabled {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (doorstop_config.ini)".into(),
            status: "ok".into(),
            detail: "enabled = true doğrulanmış.".into(),
            fix_action: None,
        }
    } else if bep.doorstop_ok {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (doorstop_config.ini)".into(),
            status: "warn".into(),
            detail: "doorstop_config.ini içinde enabled=false; pluginler yüklenmez.".into(),
            fix_action: Some("enable_doorstop".into()),
        }
    } else {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (doorstop_config.ini)".into(),
            status: "error".into(),
            detail: "doorstop_config.ini bulunamadı.".into(),
            fix_action: Some("install_bepinex".into()),
        }
    });

    // 5. Proxy conflict
    checks.push(if bep.proxy_conflict {
        DiagnosticCheck {
            id: "proxy".into(),
            title: "DLL Proxy (winhttp.dll / version.dll)".into(),
            status: "error".into(),
            detail: "Hem winhttp.dll hem version.dll mevcut! Çakışan version.dll tek tıkla yedeklenip temizlenebilir.".into(),
            fix_action: Some("fix_proxy".into()),
        }
    } else if let Some(px) = &bep.proxy_type {
        DiagnosticCheck {
            id: "proxy".into(),
            title: "DLL Proxy".into(),
            status: "ok".into(),
            detail: format!("Tek temiz proxy aktif: {px}"),
            fix_action: None,
        }
    } else {
        DiagnosticCheck {
            id: "proxy".into(),
            title: "DLL Proxy".into(),
            status: "error".into(),
            detail: "winhttp.dll veya version.dll bulunamadı.".into(),
            fix_action: Some("install_bepinex".into()),
        }
    });

    // 6. VFS link integrity (detects Steam Verify wipes & $docs links)
    let mut missing_links = 0usize;
    for link in &state.active_links {
        match state.resolve_validated_target_path(&link.target_rel) {
            Ok(resolved) => {
                if !resolved.exists() {
                    missing_links += 1;
                }
            }
            Err(_) => {
                missing_links += 1;
            }
        }
    }
    checks.push(if state.active_links.is_empty() {
        DiagnosticCheck {
            id: "vfs_integrity".into(),
            title: "Sanal Mod Katmanı (VFS) Bütünlüğü".into(),
            status: "ok".into(),
            detail: "Aktif sanal link yok (temiz/kurulum bekliyor).".into(),
            fix_action: None,
        }
    } else if missing_links == 0 {
        DiagnosticCheck {
            id: "vfs_integrity".into(),
            title: "Sanal Mod Katmanı (VFS) Bütünlüğü".into(),
            status: "ok".into(),
            detail: format!("{} bağlı dosya eksiksiz doğrulandı.", state.active_links.len()),
            fix_action: None,
        }
    } else {
        DiagnosticCheck {
            id: "vfs_integrity".into(),
            title: "Sanal Mod Katmanı (VFS) Bütünlüğü".into(),
            status: "warn".into(),
            detail: format!("{missing_links} bağlı mod dosyası eksik (Steam doğrulaması silmiş olabilir)."),
            fix_action: Some("repair_vfs".into()),
        }
    });

    // 7. LogOutput.log scanner
    let log_path = game_dir.join("BepInEx").join("LogOutput.log");
    if log_path.exists() {
        if let Ok(content) = fs::read_to_string(&log_path) {
            for line in content.lines() {
                let lower = line.to_ascii_lowercase();
                if lower.contains("[error") || lower.contains("exception:") {
                    recent_errors.push(line.chars().take(180).collect());
                }
            }
            if recent_errors.len() > 8 {
                let start = recent_errors.len() - 8;
                recent_errors = recent_errors[start..].to_vec();
            }
        }
        checks.push(if recent_errors.is_empty() {
            DiagnosticCheck {
                id: "log_scan".into(),
                title: "BepInEx Günlük Taraması (LogOutput.log)".into(),
                status: "ok".into(),
                detail: "Son oturumda kritik plugin hatası görülmedi.".into(),
                fix_action: None,
            }
        } else {
            DiagnosticCheck {
                id: "log_scan".into(),
                title: "BepInEx Günlük Taraması (LogOutput.log)".into(),
                status: "warn".into(),
                detail: format!("{} hata/istisna satırı tespit edildi.", recent_errors.len()),
                fix_action: None,
            }
        });
    } else {
        checks.push(DiagnosticCheck {
            id: "log_scan".into(),
            title: "BepInEx Günlük Taraması (LogOutput.log)".into(),
            status: "warn".into(),
            detail: "LogOutput.log henüz oluşmamış (oyun BepInEx ile henüz açılmamış).".into(),
            fix_action: None,
        });
    }

    // 8. Graphics packs & config.xml integrity check
    let docs_dir = state.effective_fm_docs_dir();
    let graphics_dir = docs_dir.join("graphics");
    if graphics_dir.is_dir() {
        let mut cfg_ok = 0usize;
        let mut cfg_empty = 0usize;
        for entry in WalkDir::new(&graphics_dir)
            .max_depth(4)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("config.xml")
            {
                let meta_len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if meta_len < 20 {
                    cfg_empty += 1;
                } else {
                    cfg_ok += 1;
                }
            }
        }
        checks.push(if cfg_empty > 0 {
            DiagnosticCheck {
                id: "graphics_config".into(),
                title: "Grafik Paketleri & config.xml Bütünlüğü".into(),
                status: "warn".into(),
                detail: format!(
                    "{cfg_ok} geçerli config.xml bulundu, ancak {cfg_empty} adet boş/bozuk config.xml tespit edildi."
                ),
                fix_action: Some("repair_vfs".into()),
            }
        } else if cfg_ok > 0 {
            DiagnosticCheck {
                id: "graphics_config".into(),
                title: "Grafik Paketleri & config.xml Bütünlüğü".into(),
                status: "ok".into(),
                detail: format!(
                    "{cfg_ok} grafik config.xml dosyası doğrulandı (yüz/logo/forma/kupa)."
                ),
                fix_action: None,
            }
        } else {
            DiagnosticCheck {
                id: "graphics_config".into(),
                title: "Grafik Paketleri & config.xml Bütünlüğü".into(),
                status: "ok".into(),
                detail: "Henüz grafik paketi kurulmamış.".into(),
                fix_action: None,
            }
        });
    }

    // 9. FM27 Cache size check (helps fix invisible faces/kits/logos)
    if let Some(cache_dir) = resolve_fm27_cache_dir() {
        let (cache_files, cache_bytes) = scan_dir_stats(&cache_dir, 4000);
        let mb = cache_bytes as f64 / (1024.0 * 1024.0);
        checks.push(if cache_files > 0 {
            DiagnosticCheck {
                id: "fm_cache".into(),
                title: "FM27 Grafik Önbelleği (Caches)".into(),
                status: if mb > 250.0 { "warn".into() } else { "ok".into() },
                detail: format!(
                    "{cache_files} önbellek dosyası ({mb:.1} MB). Yüz, logo veya forma oyunda görünmüyorsa tek tıkla temizle."
                ),
                fix_action: Some("clear_fm_cache".into()),
            }
        } else {
            DiagnosticCheck {
                id: "fm_cache".into(),
                title: "FM27 Grafik Önbelleği (Caches)".into(),
                status: "ok".into(),
                detail: "FM27 grafik önbelleği temiz.".into(),
                fix_action: None,
            }
        });
    }

    let has_error = checks.iter().any(|c| c.status == "error");
    let has_warn = checks.iter().any(|c| c.status == "warn");
    let overall = if has_error {
        "issues"
    } else if has_warn {
        "warnings"
    } else {
        "healthy"
    }
    .to_string();

    DiagnosticReport {
        checked_at: Utc::now().to_rfc3339(),
        overall,
        checks,
        recent_errors,
    }
}

pub fn repair_vfs_links(state: &mut LauncherState) -> Result<SyncResult, String> {
    if is_fm_running() {
        return Err("Oyun açıkken VFS onarımı yapılamaz. Önce Football Manager'ı kapatın.".into());
    }
    sync_active_profile(state, "health repair")
}

pub fn resolve_fm27_cache_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        let p = local_app
            .join("Sports Interactive")
            .join("Football Manager 27")
            .join("Caches");
        if p.is_dir() {
            return Some(p);
        }
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        for cand in [
            home.join("Library/Caches/Sports Interactive/Football Manager 27"),
            home.join("Library/Application Support/Sports Interactive/Football Manager 27/Caches"),
        ] {
            if cand.is_dir() {
                return Some(cand);
            }
        }
        return None;
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

fn resolve_unity_player_log() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from)?;
        let p = profile
            .join("AppData")
            .join("LocalLow")
            .join("Sports Interactive")
            .join("Football Manager 27")
            .join("Player.log");
        if p.is_file() {
            return Some(p);
        }
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        let p = home.join("Library/Logs/Sports Interactive/Football Manager 27/Player.log");
        if p.is_file() {
            return Some(p);
        }
        return None;
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

fn scan_dir_stats(dir: &Path, max_files: usize) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    for entry in WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .take(max_files)
    {
        files += 1;
        bytes = bytes.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
    }
    (files, bytes)
}

pub fn clear_fm27_cache_in_dir(cache_dir: &Path, fm_running: bool) -> Result<CacheClearResult, String> {
    if fm_running {
        return Err("Oyun açıkken FM27 önbelleği temizlenemez. Lütfen önce Football Manager'ı kapatın.".into());
    }
    if !cache_dir.is_dir() {
        return Ok(CacheClearResult {
            removed_files: 0,
            freed_bytes: 0,
            cache_dir: cache_dir.to_string_lossy().to_string(),
        });
    }
    let (before_files, before_bytes) = scan_dir_stats(cache_dir, 50_000);
    let mut removed_files = 0usize;
    let entries = fs::read_dir(cache_dir)
        .map_err(|e| format!("Önbellek klasörü okunamadı: {e}"))?;
    for ent in entries.flatten() {
        let p = ent.path();
        if p.is_dir() {
            if fs::remove_dir_all(&p).is_ok() {
                removed_files += 1;
            }
        } else if p.is_file() && fs::remove_file(&p).is_ok() {
            removed_files += 1;
        }
    }
    Ok(CacheClearResult {
        removed_files: before_files.max(removed_files),
        freed_bytes: before_bytes,
        cache_dir: cache_dir.to_string_lossy().to_string(),
    })
}

pub fn clear_fm27_cache(fm_running: bool) -> Result<CacheClearResult, String> {
    let Some(cache_dir) = resolve_fm27_cache_dir() else {
        return Ok(CacheClearResult {
            removed_files: 0,
            freed_bytes: 0,
            cache_dir: String::new(),
        });
    };
    clear_fm27_cache_in_dir(&cache_dir, fm_running)
}

fn read_tail_masked(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > max_bytes {
        let _ = file.seek(SeekFrom::Start(len - max_bytes));
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf).to_string();
    Some(mask_sensitive_text(&text))
}

pub fn export_support_log_bundle_to_dir(
    state: &LauncherState,
    output_dir: &Path,
) -> Result<SupportBundleResult, String> {
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Log klasörü oluşturulamadı: {e}"))?;
    let report = run_health_diagnostics(state);
    let stamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let zip_path = output_dir.join(format!("FMRedux_Support_Log_{stamp}.zip"));

    let mut summary = String::new();
    summary.push_str(&format!(
        "=== FMRedux Destek & Tanılama Raporu ===\nOluşturulma: {}\nLauncher: v{}\nOS: {}\nAktif Profil: {}\nKurulu Mod Sayısı: {}\nAktif Link Sayısı: {}\n\n--- Sağlık Kontrolleri ({}) ---\n",
        report.checked_at,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        state.active_profile_id,
        state.installed_mods.len(),
        state.active_links.len(),
        report.overall
    ));
    for chk in &report.checks {
        summary.push_str(&format!(
            "[{}] {}: {}\n",
            chk.status.to_uppercase(),
            chk.title,
            mask_sensitive_text(&chk.detail)
        ));
    }
    summary.push_str("\n--- Kurulu Modlar ---\n");
    for m in &state.installed_mods {
        let enabled = state
            .active_profile()
            .map(|p| p.enabled_mods.iter().any(|x| x == &m.id))
            .unwrap_or(false);
        summary.push_str(&format!(
            "- {} (v{}) [{}]\n",
            m.id,
            m.active_version,
            if enabled { "AKTİF" } else { "PASİF" }
        ));
    }
    if !report.recent_errors.is_empty() {
        summary.push_str("\n--- Son BepInEx Hata Satırları ---\n");
        for line in &report.recent_errors {
            summary.push_str(&format!("{}\n", mask_sensitive_text(line)));
        }
    }

    let file = File::create(&zip_path)
        .map_err(|e| format!("Destek ZIP dosyası oluşturulamadı: {e}"))?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut file_count = 0usize;

    zw.start_file("00_summary.txt", opts)
        .map_err(|e| e.to_string())?;
    zw.write_all(summary.as_bytes()).map_err(|e| e.to_string())?;
    file_count += 1;

    let game_dir = PathBuf::from(&state.game_dir);
    if let Some(bep_log) = read_tail_masked(&game_dir.join("BepInEx").join("LogOutput.log"), 1024 * 1024) {
        zw.start_file("BepInEx_LogOutput.log", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(bep_log.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    if let Some(doorstop) = read_tail_masked(&game_dir.join("doorstop_config.ini"), 64 * 1024) {
        zw.start_file("doorstop_config.ini", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(doorstop.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    if let Some(player_log_path) = resolve_unity_player_log() {
        if let Some(player_log) = read_tail_masked(&player_log_path, 512 * 1024) {
            zw.start_file("Unity_Player.log", opts)
                .map_err(|e| e.to_string())?;
            zw.write_all(player_log.as_bytes())
                .map_err(|e| e.to_string())?;
            file_count += 1;
        }
    }

    let mods_json = serde_json::json!({
        "launcherVersion": env!("CARGO_PKG_VERSION"),
        "activeProfileId": state.active_profile_id,
        "installedMods": state.installed_mods.iter().map(|m| serde_json::json!({
            "id": m.id,
            "name": m.name,
            "activeVersion": m.active_version,
            "category": m.category,
        })).collect::<Vec<_>>(),
        "activeLinksCount": state.active_links.len(),
    });
    if let Ok(pretty) = serde_json::to_string_pretty(&mods_json) {
        zw.start_file("installed_mods.json", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(pretty.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    zw.finish().map_err(|e| format!("ZIP kapatılamadı: {e}"))?;
    let size_bytes = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);

    Ok(SupportBundleResult {
        zip_path: zip_path.to_string_lossy().to_string(),
        parent_dir: output_dir.to_string_lossy().to_string(),
        file_count,
        size_bytes,
        summary_text: summary,
    })
}

pub fn export_support_log_bundle(state: &LauncherState) -> Result<SupportBundleResult, String> {
    let desktop = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .map(|p| p.join("Desktop"))
        .filter(|p| p.is_dir());
    let out_dir = desktop.unwrap_or_else(|| PathBuf::from(&state.library_dir).join("support_logs"));
    export_support_log_bundle_to_dir(state, &out_dir)
}

pub fn read_legal_bundle() -> serde_json::Value {
    let try_read = |rel: &str, fallback: &str| -> String {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
        fs::read_to_string(p).unwrap_or_else(|_| fallback.to_string())
    };
    serde_json::json!({
        "license": include_str!("../../LICENSE"),
        "disclaimer": include_str!("../../DISCLAIMER.md"),
        "privacy": include_str!("../../PRIVACY.md"),
        "thirdParty": try_read("THIRD_PARTY_LICENSES.md", include_str!("../../THIRD_PARTY_LICENSES.md")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DeployedLink, LinkMethod};
    use tempfile::tempdir;

    #[test]
    fn detects_missing_vfs_links_and_doorstop_config() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(game_dir.join("BepInEx/core")).unwrap();
        fs::write(game_dir.join("fm.exe"), b"FM").unwrap();
        fs::write(game_dir.join("winhttp.dll"), b"PROXY").unwrap();
        fs::write(game_dir.join("BepInEx/core/BepInEx.Core.dll"), b"CORE").unwrap();
        fs::write(game_dir.join("doorstop_config.ini"), "[General]\nenabled=true\n").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.active_links.push(DeployedLink {
            mod_id: "test.mod".into(),
            version: "1.0.0".into(),
            target_rel: "BepInEx/plugins/Missing.dll".into(),
            source_abs: lib_dir.join("packages/test.mod/1.0.0/Missing.dll").to_string_lossy().to_string(),
            method: LinkMethod::Hardlink,
            backed_up_original: false,
        });

        let report = run_health_diagnostics_with_fm(&st, false);
        let vfs_chk = report.checks.iter().find(|c| c.id == "vfs_integrity").unwrap();
        assert_eq!(vfs_chk.status, "warn");
        assert_eq!(vfs_chk.fix_action.as_deref(), Some("repair_vfs"));

        let door_chk = report.checks.iter().find(|c| c.id == "doorstop").unwrap();
        assert_eq!(door_chk.status, "ok");
    }

    #[test]
    fn clears_fm27_cache_safely_and_exports_masked_support_bundle() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        let cache_dir = tmp.path().join("FM27Caches");
        let out_dir = tmp.path().join("DesktopOut");
        fs::create_dir_all(game_dir.join("BepInEx")).unwrap();
        fs::create_dir_all(cache_dir.join("skins")).unwrap();
        fs::write(game_dir.join("fm.exe"), b"FM").unwrap();
        fs::write(
            game_dir.join("BepInEx/LogOutput.log"),
            b"[Info] Loaded C:\\Users\\SecretName\\FM27\n[Error] Sample error\n",
        )
        .unwrap();
        fs::write(cache_dir.join("skins/test.cache"), vec![1u8; 4096]).unwrap();

        // Refuses while FM is running
        assert!(clear_fm27_cache_in_dir(&cache_dir, true).is_err());
        let cleared = clear_fm27_cache_in_dir(&cache_dir, false).unwrap();
        assert_eq!(cleared.removed_files, 1);
        assert_eq!(cleared.freed_bytes, 4096);
        assert!(!cache_dir.join("skins/test.cache").exists());

        let st = LauncherState::new_default(&game_dir, &lib_dir);
        let bundle = export_support_log_bundle_to_dir(&st, &out_dir).unwrap();
        assert!(Path::new(&bundle.zip_path).is_file());
        assert!(bundle.file_count >= 3);
        assert!(!bundle.summary_text.contains("SecretName"));

        let zf = File::open(&bundle.zip_path).unwrap();
        let mut arch = zip::ZipArchive::new(zf).unwrap();
        let mut bep_log = String::new();
        arch.by_name("BepInEx_LogOutput.log")
            .unwrap()
            .read_to_string(&mut bep_log)
            .unwrap();
        assert!(!bep_log.contains("SecretName"));
        assert!(bep_log.contains("Sample error"));
    }
}
