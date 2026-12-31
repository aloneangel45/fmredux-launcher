use chrono::Utc;
use serde::{Deserialize, Serialize};
#[cfg(all(target_os = "macos", not(test)))]
use sha2::{Digest, Sha256};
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

    // 4. Doorstop launcher config check
    #[cfg(not(target_os = "macos"))]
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
    #[cfg(target_os = "macos")]
    checks.push(if bep.doorstop_ok && bep.doorstop_enabled {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (run_bepinex.sh)".into(),
            status: "ok".into(),
            detail: "run_bepinex.sh yapılandırılmış ve aktif.".into(),
            fix_action: None,
        }
    } else if bep.doorstop_ok {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (run_bepinex.sh)".into(),
            status: "warn".into(),
            detail: "run_bepinex.sh içinde Doorstop kapalı; pluginler yüklenmez.".into(),
            fix_action: Some("enable_doorstop".into()),
        }
    } else {
        DiagnosticCheck {
            id: "doorstop".into(),
            title: "Doorstop Başlatıcı (run_bepinex.sh)".into(),
            status: "error".into(),
            detail: "run_bepinex.sh bulunamadı.".into(),
            fix_action: Some("install_bepinex".into()),
        }
    });

    // 5. Proxy / Doorstop library check
    #[cfg(not(target_os = "macos"))]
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
    #[cfg(target_os = "macos")]
    checks.push(
        if bep
            .proxy_type
            .as_deref()
            .map(|p| p.contains("libdoorstop.dylib"))
            .unwrap_or(false)
        {
            DiagnosticCheck {
                id: "proxy".into(),
                title: "Doorstop Kütüphanesi (libdoorstop.dylib)".into(),
                status: "ok".into(),
                detail: format!(
                    "{} hazır.",
                    bep.proxy_type.as_deref().unwrap_or("libdoorstop.dylib")
                ),
                fix_action: None,
            }
        } else {
            DiagnosticCheck {
                id: "proxy".into(),
                title: "Doorstop Kütüphanesi (libdoorstop.dylib)".into(),
                status: "error".into(),
                detail: "libdoorstop.dylib bulunamadı.".into(),
                fix_action: Some("install_bepinex".into()),
            }
        },
    );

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

    // 10. Mod hard dependencies & plugin bridges (e.g. Modular Scoreboard -> Broadcast UI >= 5.4.0-beta.6)
    let enabled_ids: Vec<String> = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();
    let mut dep_checked = 0usize;
    let mut dep_issues: Vec<String> = Vec::new();
    for m in &state.installed_mods {
        if !enabled_ids.contains(&m.id) {
            continue;
        }
        let Some(ver) = m.versions.iter().find(|v| v.version == m.active_version) else {
            continue;
        };
        if ver.manifest.requires.mods.is_empty() {
            continue;
        }
        dep_checked += 1;
        for dep in &ver.manifest.requires.mods {
            let Some(dep_mod) = state
                .installed_mods
                .iter()
                .find(|x| x.id.eq_ignore_ascii_case(&dep.id))
            else {
                dep_issues.push(format!("{} → {} kurulu değil", m.name, dep.id));
                continue;
            };
            if !enabled_ids.contains(&dep_mod.id) {
                dep_issues.push(format!("{} → {} devre dışı", m.name, dep_mod.name));
                continue;
            }
            if !crate::installer::satisfies_mod_version_req(
                &dep_mod.active_version,
                dep.version.as_deref(),
            ) {
                let req_str = dep.version.as_deref().unwrap_or("*");
                dep_issues.push(format!(
                    "{} → {} v{} kurulu (gereken: {})",
                    m.name, dep_mod.name, dep_mod.active_version, req_str
                ));
            }
        }
    }
    if dep_checked > 0 {
        checks.push(if dep_issues.is_empty() {
            DiagnosticCheck {
                id: "mod_dependencies".into(),
                title: "Mod Bağımlılıkları & Eklenti Köprüleri".into(),
                status: "ok".into(),
                detail: "Tüm bağımlı eklentiler kurulu ve uyumlu.".into(),
                fix_action: None,
            }
        } else {
            DiagnosticCheck {
                id: "mod_dependencies".into(),
                title: "Mod Bağımlılıkları & Eklenti Köprüleri".into(),
                status: "warn".into(),
                detail: dep_issues.join(" · "),
                fix_action: None,
            }
        });
    }

    // 11. Early-access device license (.fmredux.lic) verification for installed active mods
    let expected_dev_hash = crate::auth::current_device_hash();
    let mut lic_checked = 0usize;
    let mut lic_issues: Vec<String> = Vec::new();
    for m in &state.installed_mods {
        if !enabled_ids.contains(&m.id) {
            continue;
        }
        let needs_lic = crate::license::mod_requires_device_license(&m.id, None, None, None)
            || m.versions
                .iter()
                .find(|v| v.version == m.active_version)
                .map(|v| Path::new(&v.package_dir).join(crate::license::MOD_LICENSE_FILENAME).is_file())
                .unwrap_or(false);
        if !needs_lic {
            continue;
        }
        lic_checked += 1;
        let Some(ver) = m.versions.iter().find(|v| v.version == m.active_version) else {
            lic_issues.push(format!("{}: aktif sürüm bulunamadı", m.name));
            continue;
        };
        let lic_path = Path::new(&ver.package_dir).join(crate::license::MOD_LICENSE_FILENAME);
        if !lic_path.is_file() {
            lic_issues.push(format!("{}: .fmredux.lic eksik", m.name));
            continue;
        }
        let Ok(raw) = fs::read_to_string(&lic_path) else {
            lic_issues.push(format!("{}: .fmredux.lic okunamadı", m.name));
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<crate::license::ModLicenseFile>(&raw) else {
            lic_issues.push(format!("{}: .fmredux.lic bozuk", m.name));
            continue;
        };
        if !crate::license::verify_mod_license_signature(&parsed, &expected_dev_hash) {
            lic_issues.push(format!(
                "{}: imza, cihaz kilidi veya lisans süresi geçersiz",
                m.name
            ));
        }
    }
    if lic_checked > 0 {
        checks.push(if lic_issues.is_empty() {
            DiagnosticCheck {
                id: "mod_licenses".into(),
                title: "Erken Erişim Cihaz Lisansları (.fmredux.lic)".into(),
                status: "ok".into(),
                detail: format!(
                    "{lic_checked} erken erişim mod lisansı bu bilgisayar ({expected_dev_hash}) için doğrulandı."
                ),
                fix_action: None,
            }
        } else {
            DiagnosticCheck {
                id: "mod_licenses".into(),
                title: "Erken Erişim Cihaz Lisansları (.fmredux.lic)".into(),
                status: "error".into(),
                detail: lic_issues.join(" · "),
                fix_action: Some("repair_vfs".into()),
            }
        });
    }

    // 12. macOS-specific deep runtime, Steam LaunchOptions & DiagnosticReports checks
    #[cfg(target_os = "macos")]
    {
        if bep.installed || game_dir.join("run_bepinex.sh").exists() || game_dir.join("BepInEx").is_dir() {
            checks.push(inspect_macos_bepinex_runtime_health(&game_dir));
        }
        if bep.installed {
            let launch_status = inspect_macos_steam_launch_options_on_disk();
            checks.push(match launch_status {
                SteamLaunchOptStatus::Configured => DiagnosticCheck {
                    id: "macos_steam_launch_opts".into(),
                    title: "macOS Steam Başlatma Seçenekleri".into(),
                    status: "ok".into(),
                    detail: "Steam Başlatma Seçenekleri (./run_bepinex.sh %command%) doğrulandı.".into(),
                    fix_action: None,
                },
                SteamLaunchOptStatus::Missing | SteamLaunchOptStatus::NotFound => DiagnosticCheck {
                    id: "macos_steam_launch_opts".into(),
                    title: "macOS Steam Başlatma Seçenekleri".into(),
                    status: "warn".into(),
                    detail: "Steam'de FM27 Başlatma Seçenekleri içinde ./run_bepinex.sh %command% bulunamadı! Steam → FM27 → Özellikler → Başlatma Seçenekleri kutusuna yapıştırın.".into(),
                    fix_action: None,
                },
            });
        }
        let crashes = find_recent_macos_crash_reports(7);
        if let Some((_, latest)) = crashes.first() {
            checks.push(DiagnosticCheck {
                id: "macos_crash_reports".into(),
                title: "macOS Çökme Raporları (.ips)".into(),
                status: "warn".into(),
                detail: format!(
                    "Son çökme: {} ({})",
                    latest.headline,
                    if latest.capture_time.is_empty() {
                        &latest.file_name
                    } else {
                        &latest.capture_time
                    }
                ),
                fix_action: None,
            });
            for line in latest.stack_text.lines().take(4) {
                if !line.trim().is_empty() {
                    recent_errors.push(line.chars().take(180).collect());
                }
            }
            if recent_errors.len() > 12 {
                let start = recent_errors.len() - 12;
                recent_errors = recent_errors[start..].to_vec();
            }
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamLaunchOptStatus {
    Configured,
    Missing,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacCrashSummary {
    pub file_name: String,
    pub proc_name: String,
    pub capture_time: String,
    pub os_train: String,
    pub cpu_type: String,
    pub translated: bool,
    pub exception_type: String,
    pub signal: String,
    pub subtype: String,
    pub headline: String,
    pub stack_text: String,
}

fn tokenize_vdf(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '{' || ch == '}' {
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }
        if ch == '"' {
            i += 1;
            let mut val = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                }
                val.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && chars[i] == '"' {
                i += 1;
            }
            tokens.push(val);
            continue;
        }
        let mut word = String::new();
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' && chars[i] != '}' {
            word.push(chars[i]);
            i += 1;
        }
        if !word.is_empty() {
            tokens.push(word);
        }
    }
    tokens
}

pub fn inspect_steam_vdf_launch_options(raw_vdf: &str, app_ids: &[&str]) -> SteamLaunchOptStatus {
    let tokens = tokenize_vdf(raw_vdf);
    let mut stack: Vec<String> = Vec::new();
    let mut pending_key: Option<String> = None;
    let mut found_app = false;

    for tok in tokens {
        if tok == "{" {
            let key = pending_key.take().unwrap_or_default().to_ascii_lowercase();
            stack.push(key);
            if stack.len() >= 2
                && stack[stack.len() - 2] == "apps"
                && app_ids
                    .iter()
                    .any(|id| id.eq_ignore_ascii_case(&stack[stack.len() - 1]))
            {
                found_app = true;
            }
            continue;
        }
        if tok == "}" {
            pending_key = None;
            let _ = stack.pop();
            continue;
        }
        if let Some(key) = pending_key.take() {
            let in_target_app = stack.len() >= 2
                && stack[stack.len() - 2] == "apps"
                && app_ids
                    .iter()
                    .any(|id| id.eq_ignore_ascii_case(&stack[stack.len() - 1]));
            if in_target_app
                && key.eq_ignore_ascii_case("LaunchOptions")
                && tok.to_ascii_lowercase().contains("run_bepinex.sh")
            {
                return SteamLaunchOptStatus::Configured;
            }
        } else {
            pending_key = Some(tok);
        }
    }
    if found_app {
        SteamLaunchOptStatus::Missing
    } else {
        SteamLaunchOptStatus::NotFound
    }
}

pub fn inspect_macos_steam_launch_options_on_disk() -> SteamLaunchOptStatus {
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return SteamLaunchOptStatus::NotFound;
        };
        let userdata = home.join("Library/Application Support/Steam/userdata");
        let Ok(entries) = fs::read_dir(&userdata) else {
            return SteamLaunchOptStatus::NotFound;
        };
        let mut saw_missing = false;
        for ent in entries.flatten() {
            let vdf = ent.path().join("config").join("localconfig.vdf");
            if !vdf.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&vdf) {
                match inspect_steam_vdf_launch_options(&raw, &["4530370", "2911000"]) {
                    SteamLaunchOptStatus::Configured => return SteamLaunchOptStatus::Configured,
                    SteamLaunchOptStatus::Missing => saw_missing = true,
                    SteamLaunchOptStatus::NotFound => {}
                }
            }
        }
        if saw_missing {
            SteamLaunchOptStatus::Missing
        } else {
            SteamLaunchOptStatus::NotFound
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        SteamLaunchOptStatus::NotFound
    }
}

pub fn inspect_macos_bepinex_runtime_health(game_dir: &Path) -> DiagnosticCheck {
    let mut warnings: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    let sh_path = game_dir.join("run_bepinex.sh");
    if !sh_path.is_file() {
        errors.push("run_bepinex.sh eksik".into());
    } else {
        let raw_sh = fs::read_to_string(&sh_path).unwrap_or_default();
        let lower_sh = raw_sh.to_ascii_lowercase();
        if !lower_sh.contains("executable_name=") {
            warnings.push("run_bepinex.sh içinde executable_name yok".into());
        }
        if !lower_sh.contains("archpreference=\"x86_64\"") && !lower_sh.contains("archpreference='x86_64'") {
            warnings.push("run_bepinex.sh içinde archpreference=\"x86_64\" eksik".into());
        }
        if !raw_sh.contains("Contents/Frameworks") {
            warnings.push("run_bepinex.sh dyld_library_path Contents/Frameworks içermiyor".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&sh_path)
                .map(|m| m.permissions().mode())
                .unwrap_or(0);
            if mode & 0o111 == 0 {
                warnings.push("run_bepinex.sh çalıştırma izni (+x) yok".into());
            }
        }
    }

    let cfg_path = game_dir.join("BepInEx").join("config").join("BepInEx.cfg");
    if cfg_path.is_file() {
        let raw_cfg = fs::read_to_string(&cfg_path).unwrap_or_default();
        let has_scan_false = raw_cfg.lines().any(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.starts_with(';') {
                return false;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                k.trim().eq_ignore_ascii_case("ScanMethodRefs")
                    && v.trim().eq_ignore_ascii_case("false")
            } else {
                false
            }
        });
        if !has_scan_false {
            warnings.push("BepInEx.cfg içinde ScanMethodRefs = false yok".into());
        }
    } else {
        warnings.push("BepInEx.cfg bulunamadı (ScanMethodRefs ayarı doğrulanamadı)".into());
    }

    let dobby_path = game_dir.join("BepInEx").join("core").join("libdobby.dylib");
    let interop_path = game_dir
        .join("BepInEx")
        .join("core")
        .join("Il2CppInterop.Runtime.dll");
    if !dobby_path.is_file() {
        errors.push("BepInEx/core/libdobby.dylib eksik".into());
    }
    if !interop_path.is_file() {
        errors.push("BepInEx/core/Il2CppInterop.Runtime.dll eksik".into());
    }

    if let Some(app_bundle) = crate::game_detect::find_macos_fm_app(game_dir) {
        let contents = app_bundle.join("Contents");
        if contents.join("Frameworks").join("GameAssembly.dylib").is_file() {
            if !game_dir.join("GameAssembly.dylib").exists() {
                warnings.push("GameAssembly.dylib symlink eksik (Cpp2IL interop için gerekli)".into());
            }
            if !game_dir.join("GameAssembly.so").exists() {
                warnings.push("GameAssembly.so symlink eksik".into());
            }
        }
        if contents.join("Resources").join("Data").is_dir() {
            let has_data_link = fs::read_dir(game_dir)
                .ok()
                .map(|it| {
                    it.flatten().any(|e| {
                        e.file_name().to_string_lossy().ends_with("_Data")
                    })
                })
                .unwrap_or(false);
            if !has_data_link {
                warnings.push("*_Data uyumluluk symlink eksik".into());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if dobby_path.is_file() {
            let verify_ok = std::process::Command::new("codesign")
                .args(["--verify", "--strict"])
                .arg(&dobby_path)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if !verify_ok {
                warnings.push("libdobby.dylib imzası (codesign) geçersiz".into());
            }
        }
        for qtarget in [game_dir.join("libdoorstop.dylib"), game_dir.join("run_bepinex.sh")] {
            if qtarget.exists() {
                let has_quarantine = std::process::Command::new("xattr")
                    .args(["-p", "com.apple.quarantine"])
                    .arg(&qtarget)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if has_quarantine {
                    let name = qtarget
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    warnings.push(format!("{name} üzerinde Apple karantina (quarantine) bayrağı var"));
                }
            }
        }
    }

    if !errors.is_empty() {
        let mut all = errors;
        all.extend(warnings);
        DiagnosticCheck {
            id: "macos_bepinex_runtime".into(),
            title: "macOS BepInEx Rosetta 2 & Symlink Bütünlüğü".into(),
            status: "error".into(),
            detail: all.join(" · "),
            fix_action: Some("enable_doorstop".into()),
        }
    } else if !warnings.is_empty() {
        DiagnosticCheck {
            id: "macos_bepinex_runtime".into(),
            title: "macOS BepInEx Rosetta 2 & Symlink Bütünlüğü".into(),
            status: "warn".into(),
            detail: warnings.join(" · "),
            fix_action: Some("enable_doorstop".into()),
        }
    } else {
        DiagnosticCheck {
            id: "macos_bepinex_runtime".into(),
            title: "macOS BepInEx Rosetta 2 & Symlink Bütünlüğü".into(),
            status: "ok".into(),
            detail: "run_bepinex.sh, ScanMethodRefs=false, symlinks ve yamalı libdobby/Il2CppInterop doğrulandı.".into(),
            fix_action: None,
        }
    }
}

pub fn parse_macos_ips_crash_summary(file_name: &str, raw_ips: &str) -> Option<MacCrashSummary> {
    let trimmed = raw_ips.trim();
    if trimmed.is_empty() {
        return None;
    }
    let body_val: serde_json::Value = if let Some((first_line, rest)) = trimmed.split_once('\n') {
        let rest_trim = rest.trim_start();
        if rest_trim.starts_with('{')
            && serde_json::from_str::<serde_json::Value>(first_line.trim()).is_ok()
        {
            serde_json::from_str(rest_trim).ok()?
        } else {
            serde_json::from_str(trimmed).ok()?
        }
    } else {
        serde_json::from_str(trimmed).ok()?
    };

    let proc_name = body_val
        .get("procName")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let capture_time = body_val
        .get("captureTime")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let os_train = body_val
        .pointer("/osVersion/train")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let os_build = body_val
        .pointer("/osVersion/build")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let os_label = if !os_train.is_empty() && !os_build.is_empty() {
        format!("{os_train} ({os_build})")
    } else {
        os_train.clone()
    };
    let cpu_type = body_val
        .get("cpuType")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let translated = body_val
        .get("translated")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let exception_type = body_val
        .pointer("/exception/type")
        .and_then(|v| v.as_str())
        .unwrap_or("UNKNOWN")
        .to_string();
    let signal = body_val
        .pointer("/exception/signal")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let subtype = body_val
        .pointer("/exception/subtype")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let termination = body_val
        .pointer("/termination/indicator")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let mut image_names: Vec<String> = Vec::new();
    if let Some(arr) = body_val.get("usedImages").and_then(|v| v.as_array()) {
        for img in arr {
            let name = img
                .get("name")
                .and_then(|v| v.as_str())
                .or_else(|| img.get("path").and_then(|v| v.as_str()))
                .unwrap_or("?");
            image_names.push(mask_sensitive_text(name));
        }
    }

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "Process: {proc_name} | OS: {os_label} | CPU: {cpu_type} (translated={translated})"
    ));
    if !termination.is_empty() {
        lines.push(format!("Termination: {}", mask_sensitive_text(termination)));
    }
    let fault_idx = body_val
        .get("faultingThread")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    if let Some(frames) = body_val
        .pointer(&format!("/threads/{fault_idx}/frames"))
        .and_then(|v| v.as_array())
    {
        for (idx, fr) in frames.iter().take(15).enumerate() {
            let img_idx = fr.get("imageIndex").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let img_name = image_names
                .get(img_idx)
                .map(|s| s.as_str())
                .unwrap_or("?");
            let offset = fr
                .get("imageOffset")
                .and_then(|v| v.as_u64())
                .map(|o| format!("+0x{o:x}"))
                .unwrap_or_default();
            let sym = fr
                .get("symbol")
                .and_then(|v| v.as_str())
                .map(|s| format!(" ({})", mask_sensitive_text(s)))
                .unwrap_or_default();
            lines.push(format!("#{idx} {img_name}{offset}{sym}"));
        }
    }

    let sig_part = if signal.is_empty() {
        String::new()
    } else {
        format!("/{signal}")
    };
    let sub_part = if subtype.is_empty() {
        String::new()
    } else {
        format!(" — {}", mask_sensitive_text(&subtype))
    };
    let headline = mask_sensitive_text(&format!(
        "{proc_name}: {exception_type}{sig_part}{sub_part}"
    ));
    let stack_text = mask_sensitive_text(&lines.join("\n"));

    Some(MacCrashSummary {
        file_name: mask_sensitive_text(file_name),
        proc_name: mask_sensitive_text(&proc_name),
        capture_time,
        os_train: os_label,
        cpu_type,
        translated,
        exception_type,
        signal,
        subtype: mask_sensitive_text(&subtype),
        headline,
        stack_text,
    })
}

pub fn find_recent_macos_crash_reports(max_age_days: u64) -> Vec<(PathBuf, MacCrashSummary)> {
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        let dir = home.join("Library/Logs/DiagnosticReports");
        let Ok(entries) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let cutoff = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(max_age_days * 86_400))
            .unwrap_or(std::time::UNIX_EPOCH);
        let mut found: Vec<(std::time::SystemTime, PathBuf, MacCrashSummary)> = Vec::new();
        for ent in entries.flatten() {
            let path = ent.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let matches_app = lower.starts_with("football manager 27")
                || lower.starts_with("fmreduxlauncher")
                || lower.starts_with("fm-");
            if !matches_app || !lower.ends_with(".ips") {
                continue;
            }
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) if !m.file_type().is_symlink() && m.file_type().is_file() => m,
                _ => continue,
            };
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            if modified < cutoff {
                continue;
            }
            if let Ok(file) = fs::File::open(&path) {
                let mut buf = Vec::new();
                if file.take(512 * 1024).read_to_end(&mut buf).is_ok() {
                    let parse_src = String::from_utf8_lossy(&buf);
                    if let Some(summary) = parse_macos_ips_crash_summary(name, &parse_src) {
                        found.push((modified, path, summary));
                    }
                }
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().take(5).map(|(_, p, s)| (p, s)).collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = max_age_days;
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
fn collect_macos_env_and_links_report(state: &LauncherState) -> String {
    let mut out = String::new();
    out.push_str(&format!("OS: {}\n", crate::telemetry::os_env_summary()));
    out.push_str(&format!(
        "Steam LaunchOptions: {:?}\n",
        inspect_macos_steam_launch_options_on_disk()
    ));

    let game_dir = PathBuf::from(&state.game_dir);
    let docs_dir = state.effective_fm_docs_dir();
    let sections = [
        ("FM27 Root", game_dir.clone(), 1usize),
        ("BepInEx/core", game_dir.join("BepInEx/core"), 1usize),
        ("BepInEx/plugins", game_dir.join("BepInEx/plugins"), 2usize),
        ("FM27 Docs/graphics", docs_dir.join("graphics"), 2usize),
    ];
    for (title, root, max_depth) in sections {
        out.push_str(&format!("\n--- {title}: {} ---\n", mask_sensitive_text(&root.to_string_lossy())));
        if !root.exists() {
            out.push_str("(mevcut değil)\n");
            continue;
        }
        for entry in WalkDir::new(&root)
            .min_depth(1)
            .max_depth(max_depth)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .take(150)
        {
            let p = entry.path();
            let rel = p
                .strip_prefix(&root)
                .map(|r| r.to_string_lossy().to_string())
                .unwrap_or_default();
            let Ok(meta) = fs::symlink_metadata(p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                let target = fs::read_link(p)
                    .map(|t| mask_sensitive_text(&t.to_string_lossy()))
                    .unwrap_or_else(|_| "?".into());
                out.push_str(&format!("[SYMLINK] {} -> {target}\n", mask_sensitive_text(&rel)));
            } else if meta.is_dir() {
                out.push_str(&format!("[DIR] {}\n", mask_sensitive_text(&rel)));
            } else {
                out.push_str(&format!("[FILE {}B] {}\n", meta.len(), mask_sensitive_text(&rel)));
            }
        }
    }

    out.push_str("\n--- codesign & quarantine ---\n");
    for path in [
        game_dir.join("libdoorstop.dylib"),
        game_dir.join("BepInEx/core/libdobby.dylib"),
        game_dir.join("run_bepinex.sh"),
    ] {
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if !path.exists() {
            out.push_str(&format!("{label}: missing\n"));
            continue;
        }
        let cs = std::process::Command::new("codesign")
            .args(["--verify", "--strict"])
            .arg(&path)
            .output()
            .map(|o| format!("ok={}", o.status.success()))
            .unwrap_or_else(|_| "unavailable".into());
        let qa = std::process::Command::new("xattr")
            .args(["-p", "com.apple.quarantine"])
            .arg(&path)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        out.push_str(&format!("{label}: codesign=({cs}), quarantine={qa}\n"));
    }
    mask_sensitive_text(&out)
}

#[cfg(all(target_os = "macos", not(test)))]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastReportedDiagState {
    last_ips_key: Option<String>,
    last_bep_err_hash: Option<String>,
}

/// Automatically scans macOS runtime environment, recent .ips crashes, and BepInEx error logs
/// once per boot, sending deduplicated masked reports to fmredux.com/api/v1/launcher/telemetry.
pub fn scan_and_report_macos_runtime_issues(state: &LauncherState) {
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let _ = state;
        return;
    }
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let game_dir = PathBuf::from(&state.game_dir);
        if game_dir.join("run_bepinex.sh").is_file()
            && (!game_dir.join("GameAssembly.dylib").exists()
                || !game_dir.join("GameAssembly.so").exists())
        {
            match crate::bepinex::configure_macos_run_bepinex_sh(&game_dir) {
                Ok(()) => crate::telemetry::append_launcher_log(
                    "INFO",
                    "macos.bepinex_auto_repair",
                    "Restored missing macOS GameAssembly.dylib / GameAssembly.so compatibility symlinks.",
                ),
                Err(err) => crate::telemetry::append_launcher_log(
                    "WARN",
                    "macos.bepinex_auto_repair",
                    &format!("Auto-repair skipped: {err}"),
                ),
            }
        }
        let bep = inspect_bepinex(&game_dir);
        let steam_opts = inspect_macos_steam_launch_options_on_disk();
        let enabled_mods: Vec<String> = state
            .active_profile()
            .map(|p| p.enabled_mods.clone())
            .unwrap_or_default();
        crate::telemetry::report_usage_event(
            &state.settings.api_base_url,
            &state.install_id,
            "macos_env_snapshot",
            serde_json::json!({
                "bepinexInstalled": bep.installed,
                "doorstopEnabled": bep.doorstop_enabled,
                "steamLaunchOptions": format!("{steam_opts:?}"),
                "installedModCount": state.installed_mods.len(),
                "enabledMods": enabled_mods,
            }),
        );

        let marker_path = crate::telemetry::launcher_logs_dir()
            .map(|d| d.join("last_reported_diag.json"));
        let mut marker = marker_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<LastReportedDiagState>(&s).ok())
            .unwrap_or_default();
        let mut marker_dirty = false;

        if let Some((_, latest)) = find_recent_macos_crash_reports(7).first() {
            let ips_key = format!("{}|{}", latest.file_name, latest.capture_time);
            if marker.last_ips_key.as_deref() != Some(ips_key.as_str()) {
                crate::telemetry::report_crash_event(
                    "rust",
                    "macos.ips_crash",
                    &latest.headline,
                    Some(&latest.stack_text),
                );
                marker.last_ips_key = Some(ips_key);
                marker_dirty = true;
            }
        }

        let log_path = game_dir.join("BepInEx").join("LogOutput.log");
        if let Some(tail) = read_tail_masked(&log_path, 128 * 1024) {
            let matching: Vec<String> = tail
                .lines()
                .filter(|line| {
                    let l = line.to_ascii_lowercase();
                    l.contains("[error")
                        || l.contains("exception:")
                        || l.contains("dllnotfoundexception")
                        || l.contains("entrypointnotfoundexception")
                        || l.contains("missingmethodexception")
                        || l.contains("sigbus")
                        || l.contains("sigsegv")
                })
                .map(|line| line.chars().take(240).collect())
                .collect();
            if !matching.is_empty() {
                let start = matching.len().saturating_sub(8);
                let recent = &matching[start..];
                let joined = recent.join("\n");
                let mut hasher = Sha256::new();
                hasher.update(joined.as_bytes());
                let digest = hex::encode(&hasher.finalize()[..8]);
                if marker.last_bep_err_hash.as_deref() != Some(digest.as_str()) {
                    let headline = recent
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "BepInEx runtime error".into());
                    crate::telemetry::report_rust_error(
                        "macos.bepinex_runtime",
                        &headline,
                        Some(&joined),
                    );
                    marker.last_bep_err_hash = Some(digest);
                    marker_dirty = true;
                }
            }
        }

        if marker_dirty {
            if let Some(ref mp) = marker_path {
                if let Some(parent) = mp.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Ok(json) = serde_json::to_string_pretty(&marker) {
                    let _ = fs::write(mp, json);
                }
            }
        }
    }
}

pub fn build_remote_diagnostics_payload(
    state: &LauncherState,
    report: &DiagnosticReport,
) -> (String, String, String) {
    let event_type = if report.overall == "issues" {
        "error".to_string()
    } else {
        "diagnostics_snapshot".to_string()
    };
    let env_sum = crate::telemetry::os_env_summary();
    let ok_count = report.checks.iter().filter(|c| c.status == "ok").count();
    let non_ok: Vec<&DiagnosticCheck> = report.checks.iter().filter(|c| c.status != "ok").collect();
    let headline = mask_sensitive_text(&format!(
        "Diagnostics [{}]: {} ok, {} issue/warn | {env_sum}",
        report.overall,
        ok_count,
        non_ok.len()
    ))
    .chars()
    .take(260)
    .collect::<String>();

    let mut body = String::new();
    body.push_str(&format!("OS: {env_sum}\n"));
    body.push_str(&format!(
        "Launcher: v{} | Profile: {} | Checks ok={ok_count} nonOk={}\n",
        env!("CARGO_PKG_VERSION"),
        state.active_profile_id,
        non_ok.len()
    ));
    for chk in non_ok {
        body.push_str(&format!(
            "[{}] {}: {}\n",
            chk.status.to_ascii_uppercase(),
            chk.id,
            chk.detail
        ));
    }

    let enabled_ids: Vec<String> = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();
    let mod_summary: Vec<String> = state
        .installed_mods
        .iter()
        .filter(|m| enabled_ids.contains(&m.id))
        .map(|m| format!("{}@{}", m.id, m.active_version))
        .collect();
    if !mod_summary.is_empty() {
        body.push_str(&format!("Enabled: {}\n", mod_summary.join(", ")));
    }
    if !report.recent_errors.is_empty() {
        body.push_str("--- Recent Errors ---\n");
        for line in report.recent_errors.iter().take(8) {
            body.push_str(&format!("{line}\n"));
        }
    }
    let log_tail = crate::telemetry::read_launcher_log_tail(12);
    if !log_tail.is_empty() {
        body.push_str("--- Launcher Log ---\n");
        for line in log_tail {
            body.push_str(&format!("{line}\n"));
        }
    }

    let masked = mask_sensitive_text(&body);
    let capped: String = masked.chars().take(3100).collect();
    (event_type, headline, capped)
}

pub async fn upload_diagnostics_snapshot_now(state: &LauncherState) -> Result<String, String> {
    let state_clone = state.clone();
    let report = tokio::task::spawn_blocking(move || run_health_diagnostics(&state_clone))
        .await
        .map_err(|e| format!("Tanılama çalıştırılamadı: {e}"))?;
    let (event_type, headline, body) = build_remote_diagnostics_payload(state, &report);
    let env = crate::telemetry::current_os_env();
    let payload_json = serde_json::json!({
        "appVersion": crate::telemetry::APP_VERSION,
        "eventType": event_type,
        "payload": {
            "source": "diagnostics",
            "action": "diagnostics.snapshot",
            "message": headline,
            "stack": body,
            "os": env.os,
            "arch": env.arch,
            "osDetail": crate::telemetry::os_env_summary(),
        }
    });
    let url = crate::telemetry::resolve_telemetry_url(&state.settings.api_base_url);
    let client = crate::security::build_resilient_http_client(8, None, Some(12))?;
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&payload_json)
        .send()
        .await
        .map_err(|e| format!("Tanılama sunucuya gönderilemedi: {e}"))?;
    if !resp.status().is_success() {
        let code = resp.status();
        let detail = resp.text().await.unwrap_or_default();
        let msg = format!("Sunucu reddetti (HTTP {code}): {}", detail.chars().take(160).collect::<String>());
        crate::telemetry::append_launcher_log("WARN", "diagnostics.upload", &msg);
        return Err(msg);
    }
    let summary = format!(
        "Tanılama gönderildi ({}) — durum: {}",
        report.checked_at, report.overall
    );
    crate::telemetry::append_launcher_log("INFO", "diagnostics.upload", &summary);
    Ok(summary)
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

    let device_hash = crate::auth::current_device_hash();
    let device_prefix: String = device_hash.chars().take(10).collect();
    let mut summary = String::new();
    summary.push_str(&format!(
        "=== FMRedux Destek & Tanılama Raporu ===\nOluşturulma: {}\nLauncher: v{}\nOS: {}\nOS Detayı: {}\nCihaz Kimliği (Önek): {}...\nAktif Profil: {}\nKurulu Mod Sayısı: {}\nAktif Link Sayısı: {}\n",
        report.checked_at,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        crate::telemetry::os_env_summary(),
        device_prefix,
        state.active_profile_id,
        state.installed_mods.len(),
        state.active_links.len(),
    ));
    #[cfg(target_os = "macos")]
    {
        summary.push_str(&format!(
            "Steam LaunchOptions: {:?}\n",
            inspect_macos_steam_launch_options_on_disk()
        ));
        if let Some((_, latest)) = find_recent_macos_crash_reports(7).first() {
            summary.push_str(&format!("Son macOS Çökme: {}\n", latest.headline));
        }
    }
    summary.push_str(&format!("\n--- Sağlık Kontrolleri ({}) ---\n", report.overall));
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

    if let Some(run_sh) = read_tail_masked(&game_dir.join("run_bepinex.sh"), 64 * 1024) {
        zw.start_file("run_bepinex.sh", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(run_sh.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    if let Some(bep_err) = read_tail_masked(&game_dir.join("BepInEx").join("ErrorLog.log"), 256 * 1024) {
        zw.start_file("BepInEx_ErrorLog.log", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(bep_err.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    if let Some(bep_cfg) = read_tail_masked(
        &game_dir.join("BepInEx").join("config").join("BepInEx.cfg"),
        64 * 1024,
    ) {
        zw.start_file("BepInEx_cfg.ini", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(bep_cfg.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;
    }

    if let Some(logs_dir) = crate::telemetry::launcher_logs_dir() {
        if let Some(l_log) = read_tail_masked(&logs_dir.join("launcher.log"), 512 * 1024) {
            zw.start_file("launcher.log", opts)
                .map_err(|e| e.to_string())?;
            zw.write_all(l_log.as_bytes()).map_err(|e| e.to_string())?;
            file_count += 1;
        }
        if let Some(l_prev) = read_tail_masked(&logs_dir.join("launcher.prev.log"), 256 * 1024) {
            zw.start_file("launcher.prev.log", opts)
                .map_err(|e| e.to_string())?;
            zw.write_all(l_prev.as_bytes()).map_err(|e| e.to_string())?;
            file_count += 1;
        }
    }

    if let Some(player_log_path) = resolve_unity_player_log() {
        if let Some(player_log) = read_tail_masked(&player_log_path, 512 * 1024) {
            zw.start_file("Unity_Player.log", opts)
                .map_err(|e| e.to_string())?;
            zw.write_all(player_log.as_bytes())
                .map_err(|e| e.to_string())?;
            file_count += 1;
        }
        if let Some(prev_path) = player_log_path.parent().map(|p| p.join("Player-prev.log")) {
            if let Some(player_prev) = read_tail_masked(&prev_path, 512 * 1024) {
                zw.start_file("Unity_Player-prev.log", opts)
                    .map_err(|e| e.to_string())?;
                zw.write_all(player_prev.as_bytes())
                    .map_err(|e| e.to_string())?;
                file_count += 1;
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let env_links = collect_macos_env_and_links_report(state);
        zw.start_file("macos_env_and_links.txt", opts)
            .map_err(|e| e.to_string())?;
        zw.write_all(env_links.as_bytes()).map_err(|e| e.to_string())?;
        file_count += 1;

        if let Some((ips_path, ips_summary)) = find_recent_macos_crash_reports(7).into_iter().next() {
            let txt = format!(
                "File: {}\nCaptureTime: {}\nHeadline: {}\n\n{}\n",
                ips_summary.file_name,
                ips_summary.capture_time,
                ips_summary.headline,
                ips_summary.stack_text
            );
            zw.start_file("macos_latest_crash_summary.txt", opts)
                .map_err(|e| e.to_string())?;
            zw.write_all(txt.as_bytes()).map_err(|e| e.to_string())?;
            file_count += 1;

            if let Some(raw_ips) = read_tail_masked(&ips_path, 256 * 1024) {
                zw.start_file("macos_latest_crash.ips", opts)
                    .map_err(|e| e.to_string())?;
                zw.write_all(raw_ips.as_bytes()).map_err(|e| e.to_string())?;
                file_count += 1;
            }
        }
    }

    let enabled_ids: Vec<String> = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();
    let expected_dev_hash = crate::auth::current_device_hash();
    let mods_json = serde_json::json!({
        "launcherVersion": env!("CARGO_PKG_VERSION"),
        "osDetail": crate::telemetry::os_env_summary(),
        "activeProfileId": state.active_profile_id,
        "installedMods": state.installed_mods.iter().map(|m| {
            let enabled = enabled_ids.contains(&m.id);
            let active_ver = m.versions.iter().find(|v| v.version == m.active_version);
            let needs_lic = crate::license::mod_requires_device_license(&m.id, None, None, None)
                || active_ver
                    .map(|v| Path::new(&v.package_dir).join(crate::license::MOD_LICENSE_FILENAME).is_file())
                    .unwrap_or(false);
            let license_status = if !needs_lic {
                "not_required"
            } else if let Some(ver) = active_ver {
                let lp = Path::new(&ver.package_dir).join(crate::license::MOD_LICENSE_FILENAME);
                if !lp.is_file() {
                    "missing"
                } else if fs::read_to_string(&lp)
                    .ok()
                    .and_then(|s| serde_json::from_str::<crate::license::ModLicenseFile>(&s).ok())
                    .map(|f| crate::license::verify_mod_license_signature(&f, &expected_dev_hash))
                    .unwrap_or(false)
                {
                    "valid"
                } else {
                    "invalid"
                }
            } else {
                "missing"
            };
            serde_json::json!({
                "id": m.id,
                "name": m.name,
                "activeVersion": m.active_version,
                "category": m.category,
                "enabled": enabled,
                "multiFmGraphics": m.multi_fm_graphics,
                "enabledTargets": m.enabled_targets,
                "licenseStatus": license_status,
            })
        }).collect::<Vec<_>>(),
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
        "terms": include_str!("../../TERMS.md"),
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

    #[test]
    fn legal_bundle_includes_terms_and_diagnostics_flag_missing_mod_license() {
        let bundle = read_legal_bundle();
        for key in ["terms", "license", "disclaimer", "privacy", "thirdParty"] {
            let text = bundle.get(key).and_then(|v| v.as_str()).unwrap_or("");
            assert!(text.len() > 100, "legal doc '{key}' missing or too short");
        }

        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        let pkg_dir = lib_dir.join("packages/fmredux.superlig-stadyum-3d/4.7.0");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&pkg_dir).unwrap();
        fs::write(game_dir.join("fm.exe"), b"FM").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        let manifest = crate::manifest::ModManifest {
            schema: 1,
            id: "fmredux.superlig-stadyum-3d".into(),
            name: "FMRedux 3D Stadyumlar".into(),
            summary: None,
            version: "4.7.0".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Stadium,
            game: crate::manifest::GameCompat {
                fm: "27".into(),
                build_min: None,
                build_max: None,
            },
            requires: crate::manifest::ModRequires::default(),
            conflicts: vec![],
            install: vec![crate::manifest::InstallRule {
                from: "".into(),
                to: "BepInEx/plugins/FMReduxStadiums/".into(),
                overwrite: crate::manifest::OverwriteMode::Always,
            }],
            config_file: None,
            config_schema: None,
            license: "proprietary".into(),
            access: crate::manifest::AccessTier::EarlyAccess,
            contains_licensed_assets: false,
            executes_code: true,
            support_url: None,
            homepage_url: None,
            changelog: None,
            files: vec![crate::manifest::ManifestFile {
                path: "FMReduxStadiums.dll".into(),
                sha256: "0".repeat(64),
                size: 10,
            }],
            signature: None,
        };
        st.installed_mods.push(crate::state::InstalledMod {
            id: "fmredux.superlig-stadyum-3d".into(),
            name: "FMRedux 3D Stadyumlar".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Stadium,
            active_version: "4.7.0".into(),
            versions: vec![crate::state::InstalledModVersion {
                version: "4.7.0".into(),
                package_dir: pkg_dir.to_string_lossy().to_string(),
                manifest,
                trust: crate::manifest::TrustLevel::Verified,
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
            .push("fmredux.superlig-stadyum-3d".into());

        let rep = run_health_diagnostics_with_fm(&st, false);
        let lic_chk = rep
            .checks
            .iter()
            .find(|c| c.id == "mod_licenses")
            .expect("mod_licenses check should be present");
        assert_eq!(lic_chk.status, "error");
        assert!(lic_chk.detail.contains(".fmredux.lic eksik"));
    }

    #[test]
    fn diagnostics_detects_missing_or_outdated_mod_dependencies() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&lib).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);

        let msb_pkg = lib.join("packages/fmredux.modular-scoreboard/1.0.0-beta.1");
        let bui_pkg = lib.join("packages/fmredux.broadcast-ui/5.4.0-beta.5");
        fs::create_dir_all(&msb_pkg).unwrap();
        fs::create_dir_all(&bui_pkg).unwrap();

        let make_manifest = |id: &str, name: &str, ver: &str, deps: Vec<crate::manifest::ModDep>| {
            crate::manifest::ModManifest {
                schema: 1,
                id: id.into(),
                name: name.into(),
                summary: None,
                version: ver.into(),
                author: "FMRedux".into(),
                category: crate::manifest::ModCategory::Ui,
                game: crate::manifest::GameCompat {
                    fm: "27".into(),
                    build_min: None,
                    build_max: None,
                },
                requires: crate::manifest::ModRequires {
                    bepinex: Some(">=6.0.0-be.738".into()),
                    mods: deps,
                },
                conflicts: vec![],
                install: vec![],
                config_file: None,
                config_schema: None,
                license: "proprietary".into(),
                access: crate::manifest::AccessTier::Public,
                contains_licensed_assets: false,
                executes_code: true,
                support_url: None,
                homepage_url: None,
                changelog: None,
                files: vec![],
                signature: None,
            }
        };

        st.installed_mods.push(crate::state::InstalledMod {
            id: "fmredux.modular-scoreboard".into(),
            name: "FMRedux Modüler Süper Lig Skorbord".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Ui,
            active_version: "1.0.0-beta.1".into(),
            versions: vec![crate::state::InstalledModVersion {
                version: "1.0.0-beta.1".into(),
                package_dir: msb_pkg.to_string_lossy().to_string(),
                manifest: make_manifest(
                    "fmredux.modular-scoreboard",
                    "FMRedux Modüler Süper Lig Skorbord",
                    "1.0.0-beta.1",
                    vec![crate::manifest::ModDep {
                        id: "fmredux.broadcast-ui".into(),
                        version: Some(">=5.4.0-beta.6".into()),
                    }],
                ),
                trust: crate::manifest::TrustLevel::Verified,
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
            .push("fmredux.modular-scoreboard".into());

        // Missing dependency
        let rep_missing = run_health_diagnostics_with_fm(&st, false);
        let chk_missing = rep_missing
            .checks
            .iter()
            .find(|c| c.id == "mod_dependencies")
            .expect("mod_dependencies check should exist");
        assert_eq!(chk_missing.status, "warn");
        assert!(chk_missing.detail.contains("kurulu değil"));

        // Outdated dependency
        st.installed_mods.push(crate::state::InstalledMod {
            id: "fmredux.broadcast-ui".into(),
            name: "FMRedux TV Yayın Paketi".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Ui,
            active_version: "5.4.0-beta.5".into(),
            versions: vec![crate::state::InstalledModVersion {
                version: "5.4.0-beta.5".into(),
                package_dir: bui_pkg.to_string_lossy().to_string(),
                manifest: make_manifest(
                    "fmredux.broadcast-ui",
                    "FMRedux TV Yayın Paketi",
                    "5.4.0-beta.5",
                    vec![],
                ),
                trust: crate::manifest::TrustLevel::Verified,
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
            .push("fmredux.broadcast-ui".into());

        let rep_old = run_health_diagnostics_with_fm(&st, false);
        let chk_old = rep_old
            .checks
            .iter()
            .find(|c| c.id == "mod_dependencies")
            .unwrap();
        assert_eq!(chk_old.status, "warn");
        assert!(chk_old.detail.contains("5.4.0-beta.5"));
        assert!(chk_old.detail.contains(">=5.4.0-beta.6"));

        // Compatible dependency
        st.installed_mods[1].active_version = "5.4.0-beta.6".into();
        st.installed_mods[1].versions[0].version = "5.4.0-beta.6".into();
        st.installed_mods[1].versions[0].manifest.version = "5.4.0-beta.6".into();
        let rep_ok = run_health_diagnostics_with_fm(&st, false);
        let chk_ok = rep_ok
            .checks
            .iter()
            .find(|c| c.id == "mod_dependencies")
            .unwrap();
        assert_eq!(chk_ok.status, "ok");
    }

    #[test]
    fn macos_bepinex_runtime_health_detects_misconfig_and_passes_valid() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        fs::create_dir_all(game.join("BepInEx/core")).unwrap();
        fs::create_dir_all(game.join("BepInEx/config")).unwrap();

        // Missing run_bepinex.sh, libdobby.dylib, Il2CppInterop.Runtime.dll -> error
        let bad = inspect_macos_bepinex_runtime_health(&game);
        assert_eq!(bad.status, "error");
        assert_eq!(bad.fix_action.as_deref(), Some("enable_doorstop"));

        // Present core libs but bad run_bepinex.sh & ScanMethodRefs=true -> warn
        fs::write(game.join("BepInEx/core/libdobby.dylib"), b"DOBBY").unwrap();
        fs::write(game.join("BepInEx/core/Il2CppInterop.Runtime.dll"), b"INTEROP").unwrap();
        fs::write(game.join("run_bepinex.sh"), "#!/bin/sh\necho bad\n").unwrap();
        fs::write(game.join("BepInEx/config/BepInEx.cfg"), "[IL2CPP]\nScanMethodRefs = true\n").unwrap();
        let warn = inspect_macos_bepinex_runtime_health(&game);
        assert_eq!(warn.status, "warn");
        assert!(warn.detail.contains("ScanMethodRefs"));
        assert!(warn.detail.contains("archpreference"));

        // Valid config passes on non-macOS (and on macOS skips codesign/xattr only when signed)
        let valid_sh = "#!/bin/sh\nexecutable_name=\"fm.app\"\narchpreference=\"x86_64\"\ndyld_library_path=\"${BASEDIR}/fm.app/Contents/Frameworks\"\n";
        fs::write(game.join("run_bepinex.sh"), valid_sh).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(game.join("run_bepinex.sh")).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(game.join("run_bepinex.sh"), perms).unwrap();
        }
        fs::write(game.join("BepInEx/config/BepInEx.cfg"), "[IL2CPP]\nScanMethodRefs = false\n").unwrap();
        let ok = inspect_macos_bepinex_runtime_health(&game);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(ok.status, "ok", "unexpected detail: {}", ok.detail);
        #[cfg(target_os = "macos")]
        assert!(!ok.detail.contains("ScanMethodRefs") && !ok.detail.contains("archpreference"));
    }

    #[test]
    fn parses_steam_vdf_launch_options_accurately() {
        let configured = r#"
        "UserLocalConfigStore" {
            "Software" {
                "Valve" {
                    "Steam" {
                        "apps" {
                            "4530370" {
                                "LaunchOptions" "./run_bepinex.sh %command%"
                            }
                        }
                    }
                }
            }
        }"#;
        assert_eq!(
            inspect_steam_vdf_launch_options(configured, &["4530370", "2911000"]),
            SteamLaunchOptStatus::Configured
        );

        let missing = r#"
        "UserLocalConfigStore" {
            "Software" { "Valve" { "Steam" { "apps" {
                "4530370" { "Playtime" "120" }
            }}}}
        }"#;
        assert_eq!(
            inspect_steam_vdf_launch_options(missing, &["4530370", "2911000"]),
            SteamLaunchOptStatus::Missing
        );

        let absent = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "570" { "LaunchOptions" "-novid" } } } } } }"#;
        assert_eq!(
            inspect_steam_vdf_launch_options(absent, &["4530370", "2911000"]),
            SteamLaunchOptStatus::NotFound
        );
    }

    #[test]
    fn parses_macos_ips_crash_and_masks_user_paths() {
        let raw = "{\"app_name\":\"Football Manager 27\",\"timestamp\":\"2026-12-30\"}\n{\"procName\":\"Football Manager 27\",\"captureTime\":\"2026-12-30 03:12:00\",\"osVersion\":{\"train\":\"macOS 15.4.1\",\"build\":\"24E263\"},\"cpuType\":\"X86-64\",\"translated\":true,\"exception\":{\"type\":\"EXC_BAD_ACCESS\",\"signal\":\"SIGBUS\",\"subtype\":\"KERN_PROTECTION_FAILURE at 0x100\"},\"termination\":{\"indicator\":\"Bus error: 10\"},\"faultingThread\":0,\"usedImages\":[{\"name\":\"libdobby.dylib\",\"path\":\"/Users/alice/FM27/libdobby.dylib\"}],\"threads\":[{\"frames\":[{\"imageIndex\":0,\"imageOffset\":4096,\"symbol\":\"CodePatch\"}]}]}";
        let summary = parse_macos_ips_crash_summary("Football Manager 27-2026.ips", raw).unwrap();
        assert_eq!(summary.exception_type, "EXC_BAD_ACCESS");
        assert_eq!(summary.signal, "SIGBUS");
        assert!(summary.translated);
        assert!(summary.headline.contains("SIGBUS"));
        assert!(summary.stack_text.contains("#0 libdobby.dylib+0x1000 (CodePatch)"));
        assert!(!summary.stack_text.contains("/Users/alice"));
    }

    #[test]
    fn builds_compact_masked_remote_diagnostics_payload() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        let st = LauncherState::new_default(&game, &lib);
        let rep = DiagnosticReport {
            checked_at: "2026-12-30T00:00:00Z".into(),
            overall: "issues".into(),
            checks: vec![DiagnosticCheck {
                id: "macos_bepinex_runtime".into(),
                title: "Runtime".into(),
                status: "error".into(),
                detail: "Error for alice@example.com /Users/alice/FM27 FMRX-AB12-CD34".into(),
                fix_action: Some("enable_doorstop".into()),
            }],
            recent_errors: vec!["ERR /Users/alice/a".repeat(200); 8],
        };
        let (ev_type, headline, body) = build_remote_diagnostics_payload(&st, &rep);
        assert_eq!(ev_type, "error");
        let wrapped = serde_json::json!({
            "appVersion": crate::telemetry::APP_VERSION,
            "eventType": ev_type,
            "payload": {
                "source": "diagnostics",
                "action": "diagnostics.snapshot",
                "message": headline,
                "stack": body,
                "os": crate::telemetry::normalize_os(),
            }
        });
        let s = serde_json::to_string(&wrapped).unwrap();
        assert!(s.len() < 5000, "remote payload too large: {} bytes", s.len());
        assert!(!s.contains("alice@example.com"));
        assert!(!s.contains("/Users/alice"));
        assert!(!s.contains("AB12-CD34"));
    }

    #[test]
    fn macos_full_sandbox_e2e_pipeline() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("steamapps/common/Football Manager 27");
        let lib = tmp.path().join("FMReduxLibrary");
        let out_dir = tmp.path().join("SupportOut");
        let gfx_src = lib.join("packages/fmredux.logo-megapack/1.0.0/logos");
        let gfx_dst = tmp.path().join("Docs/graphics/logos/pack");
        fs::create_dir_all(game.join("fm.app/Contents/MacOS")).unwrap();
        fs::create_dir_all(game.join("fm.app/Contents/Resources/Data/il2cpp_data")).unwrap();
        fs::create_dir_all(game.join("fm.app/Contents/Frameworks")).unwrap();
        fs::create_dir_all(game.join("shared/data/database/db/2720/lnc/all")).unwrap();
        fs::create_dir_all(&gfx_src).unwrap();
        fs::write(game.join("fm.app/Contents/MacOS/Football Manager 27"), b"MACBIN").unwrap();
        fs::write(game.join("fm.app/Contents/Frameworks/GameAssembly.dylib"), b"GA").unwrap();
        fs::write(game.join("shared/data/database/db/2720/lnc/all/fake.lnc"), b"FAKE").unwrap();
        fs::write(gfx_src.join("config.xml"), b"<record/>").unwrap();

        // 1. Extract realistic macOS BepInEx 6 ZIP
        let mut mac_zip = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut mac_zip));
            let opts = SimpleFileOptions::default();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/BepInEx/core/BepInEx.Unity.IL2CPP.dll", opts).unwrap();
            zw.write_all(b"IL2CPP").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/BepInEx/core/libdobby.dylib", opts).unwrap();
            zw.write_all(b"DOBBY").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/BepInEx/core/Il2CppInterop.Runtime.dll", opts).unwrap();
            zw.write_all(b"INTEROP").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/dotnet/System.Runtime.dll", opts).unwrap();
            zw.write_all(b"NET").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/libdoorstop.dylib", opts).unwrap();
            zw.write_all(b"DOORSTOP").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/run_bepinex.sh", opts).unwrap();
            zw.write_all(b"#!/bin/sh\nexecutable_name=\"\"\narchpreference=\"arm64,x86_64\"\nenabled=\"0\"\ndoorstop_enable=\"FALSE\"\ndyld_library_path=\"${doorstop_directory}:${DYLD_LIBRARY_PATH}\"\n").unwrap();
            zw.finish().unwrap();
        }
        let bep = crate::bepinex::extract_bepinex_archive_with_fm_check(&game, std::io::Cursor::new(&mac_zip), false).unwrap();
        assert!(bep.installed);
        assert!(bep.doorstop_enabled);

        // 2. Toggle console visibility & confirm ScanMethodRefs=false is preserved on macOS
        crate::bepinex::set_bepinex_console_visibility(&game, true).unwrap();
        let cfg = fs::read_to_string(game.join("BepInEx/config/BepInEx.cfg")).unwrap();
        #[cfg(target_os = "macos")]
        {
            assert!(cfg.contains("ScanMethodRefs = false"), "ScanMethodRefs lost: {cfg}");
            assert!(!cfg.contains('\r'), "CRLF written on macOS");
        }
        let _ = cfg;

        // 3. Real Name Fix install + clean revert
        crate::security::apply_real_name_fix(&game, true, false).unwrap();
        assert!(crate::security::real_name_fix_status(&game));
        crate::security::apply_real_name_fix(&game, false, false).unwrap();
        assert!(!crate::security::real_name_fix_status(&game));

        // 4. Zero-copy Multi-FM link mount + unmount
        crate::vfs::mount_junction(&gfx_src, &gfx_dst).unwrap();
        assert!(crate::vfs::is_dir_link(&gfx_dst));
        assert!(crate::vfs::unmount_junction_only(&gfx_dst).unwrap());
        assert!(!crate::vfs::is_dir_link(&gfx_dst));
        assert!(gfx_src.join("config.xml").is_file());

        // 5. Device hash format matches pc_<32 hex>
        let dh = crate::auth::current_device_hash();
        assert!(dh.starts_with("pc_") && dh.len() == 35, "bad device hash: {dh}");

        // 6. Diagnostics + Support Log ZIP bundle
        let st = LauncherState::new_default(&game, &lib);
        let rep = run_health_diagnostics_with_fm(&st, false);
        #[cfg(not(windows))]
        assert_eq!(rep.checks.iter().find(|c| c.id == "fm_exe").unwrap().status, "ok");
        assert_eq!(rep.checks.iter().find(|c| c.id == "bepinex_core").unwrap().status, "ok");
        assert_eq!(rep.checks.iter().find(|c| c.id == "doorstop").unwrap().status, "ok");
        #[cfg(target_os = "macos")]
        {
            assert_eq!(rep.checks.iter().find(|c| c.id == "proxy").unwrap().status, "ok");
            assert_eq!(
                rep.checks.iter().find(|c| c.id == "macos_bepinex_runtime").unwrap().status,
                "ok"
            );
        }

        let bundle = export_support_log_bundle_to_dir(&st, &out_dir).unwrap();
        let zf = File::open(&bundle.zip_path).unwrap();
        let mut arch = zip::ZipArchive::new(zf).unwrap();
        assert!(arch.by_name("00_summary.txt").is_ok());
        assert!(arch.by_name("run_bepinex.sh").is_ok());
        assert!(arch.by_name("BepInEx_cfg.ini").is_ok());
        assert!(arch.by_name("installed_mods.json").is_ok());
        #[cfg(target_os = "macos")]
        assert!(arch.by_name("macos_env_and_links.txt").is_ok());
    }
}
