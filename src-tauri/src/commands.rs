use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

static PROFILE_SEQ: AtomicU64 = AtomicU64::new(1);
static INSTALL_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static APP_OPEN_REPORTED: OnceLock<()> = OnceLock::new();
static LICENSE_SYNC_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
static VFS_MUTATION_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn lock_vfs_mutation() -> tokio::sync::MutexGuard<'static, ()> {
    VFS_MUTATION_LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

const ENV_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(60);

struct InstallFlightGuard;
impl Drop for InstallFlightGuard {
    fn drop(&mut self) {
        INSTALL_IN_FLIGHT.store(false, Ordering::SeqCst);
    }
}

fn acquire_install_slot() -> Result<InstallFlightGuard, String> {
    if INSTALL_IN_FLIGHT
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Başka bir mod kurulumu devam ediyor. Lütfen bitmesini bekleyin.".into());
    }
    Ok(InstallFlightGuard)
}

use crate::auth::{
    AuthSessionStatus, BugReportInput, CreatorApplicationInput, CreatorApplicationResult,
    RedeemCodeResult, UserEntitlements, fetch_entitlements, login_with_site, logout_from_site,
    redeem_pro_code, register_with_site, resend_verification_email,
    ProtectedDownloadInfo, resolve_protected_download_url_info, submit_bug_report, submit_creator_application,
    verify_stored_session,
};
use crate::bepinex::{
    BepInExStatus, ensure_doorstop_enabled, fix_bepinex_proxy_conflict, inspect_bepinex,
    install_bepinex_from_zip, install_bepinex_online, read_bepinex_log,
};
use crate::cfg_editor::{CfgDocument, merge_cfg_with_schema, read_cfg_file, save_cfg_file};
use crate::diagnostics::{
    DiagnosticReport, read_legal_bundle, repair_vfs_links, run_health_diagnostics,
};
use crate::external_mods::{
    ExternalModItem, ExternalModKind, scan_external_mods, toggle_external_mod_targets,
};
use crate::game_detect::{
    DetectedGame, default_library_dir, detect_games, infer_fm_version, is_fm_running,
    is_unity_fm_dir,
};
use crate::installer::{
    CatalogItem, DEFAULT_SPIKER_DIR, DownloadProgressEvent, LocalModInspection, SaveBackupResult,
    ToggleResult, backup_fm_saves, fetch_catalog, inspect_local_mod_source,
    install_from_source_with_expected_id, install_from_url, launch_fm_game,
    set_mod_enabled_with_fm_check,
};
use crate::manifest::{validate_config_rel_path, validate_mod_id};
use crate::security::{
    ZipExtractLimits, apply_real_name_fix, extract_zip_safely, real_name_fix_status,
    validate_existing_directory_for_opener, validate_https_url,
};
use crate::state::{
    BootstrapPointer, InstalledMod, LauncherSettings, LauncherState, ModProfile, load_bootstrap,
    save_bootstrap,
};
use crate::telemetry::{
    report_frontend_error, report_rust_error, report_usage_event, start_heartbeat_loop,
};
use crate::updater::{UpdateReport, check_for_updates, download_and_launch_self_update};
use crate::vfs::{
    FileConflict, SyncResult, detect_conflicts, rollback_last_snapshot, sync_active_profile,
};

#[derive(Clone)]
pub struct CachedEnvSnapshot {
    pub game_dir: String,
    pub library_dir: String,
    pub detected_games: Vec<DetectedGame>,
    pub launchable_games: Vec<crate::game_detect::LaunchableFmGame>,
    pub bepinex: BepInExStatus,
    pub external_mods: Vec<ExternalModItem>,
    pub captured_at: std::time::Instant,
}

impl CachedEnvSnapshot {
    fn is_valid_for(&self, state: &LauncherState) -> bool {
        self.game_dir == state.game_dir
            && self.library_dir == state.library_dir
            && self.captured_at.elapsed() < ENV_CACHE_TTL
    }
}

pub struct AppContext {
    pub state: LauncherState,
    pub env_cache: Option<CachedEnvSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapResponse {
    pub state: LauncherState,
    pub detected_games: Vec<DetectedGame>,
    pub launchable_games: Vec<crate::game_detect::LaunchableFmGame>,
    pub bepinex: BepInExStatus,
    pub fm_running: bool,
    pub conflicts: Vec<FileConflict>,
    pub external_mods: Vec<ExternalModItem>,
}

fn capture_env_snapshot(state: &LauncherState) -> CachedEnvSnapshot {
    let detected_games = detect_games();
    let game_path = PathBuf::from(&state.game_dir);
    let fm27_custom = if state.game_dir.trim().is_empty() {
        None
    } else {
        Some(game_path.as_path())
    };
    let launchable_games = crate::game_detect::detect_all_fm_games(fm27_custom);
    let bepinex = inspect_bepinex(&game_path);
    let external_mods = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        scan_external_mods(state)
    }))
    .unwrap_or_default();
    CachedEnvSnapshot {
        game_dir: state.game_dir.clone(),
        library_dir: state.library_dir.clone(),
        detected_games,
        launchable_games,
        bepinex,
        external_mods,
        captured_at: std::time::Instant::now(),
    }
}

fn build_bootstrap_response_for_state(state: LauncherState) -> (BootstrapResponse, CachedEnvSnapshot) {
    crate::discord_rpc::update_rpc_context(&state);
    let env = capture_env_snapshot(&state);
    let conflicts = detect_conflicts(&state);
    let boot = BootstrapResponse {
        state,
        detected_games: env.detected_games.clone(),
        launchable_games: env.launchable_games.clone(),
        bepinex: env.bepinex.clone(),
        fm_running: is_fm_running(),
        conflicts,
        external_mods: env.external_mods.clone(),
    };
    (boot, env)
}

fn build_fast_bootstrap_response(
    state: LauncherState,
    cached: Option<CachedEnvSnapshot>,
    fm_running_opt: Option<bool>,
) -> (BootstrapResponse, CachedEnvSnapshot) {
    crate::discord_rpc::update_rpc_context(&state);
    let env = match cached {
        Some(c) if c.is_valid_for(&state) => c,
        _ => capture_env_snapshot(&state),
    };
    let conflicts = detect_conflicts(&state);
    let fm_running = fm_running_opt.unwrap_or_else(is_fm_running);
    let boot = BootstrapResponse {
        state,
        detected_games: env.detected_games.clone(),
        launchable_games: env.launchable_games.clone(),
        bepinex: env.bepinex.clone(),
        fm_running,
        conflicts,
        external_mods: env.external_mods.clone(),
    };
    (boot, env)
}

async fn build_bootstrap_response_async_cached(
    ctx: &State<'_, Mutex<AppContext>>,
    state: LauncherState,
    force_refresh: bool,
) -> Result<BootstrapResponse, String> {
    let cached = if force_refresh {
        None
    } else {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.env_cache.clone()
    };
    let (boot, env) = tokio::task::spawn_blocking(move || {
        if force_refresh {
            build_bootstrap_response_for_state(state)
        } else {
            build_fast_bootstrap_response(state, cached, None)
        }
    })
    .await
    .map_err(|e| format!("Durum taraması tamamlanamadı: {e}"))?;
    if let Ok(mut guard) = ctx.lock() {
        guard.env_cache = Some(env);
    }
    Ok(boot)
}

pub fn init_app_context() -> AppContext {
    let detected = detect_games();
    let boot = load_bootstrap();

    let saved_game_dir = boot
        .as_ref()
        .map(|b| PathBuf::from(&b.game_dir))
        .filter(|p| !p.as_os_str().is_empty() && p.exists());

    // Auto-heal if an earlier version accidentally selected FM24 (non-Unity) while FM27 is installed.
    let game_dir = match saved_game_dir {
        Some(p) if is_unity_fm_dir(&p) => p,
        Some(p) => detected
            .first()
            .map(|g| PathBuf::from(&g.path))
            .unwrap_or(p),
        None => detected
            .first()
            .map(|g| PathBuf::from(&g.path))
            .unwrap_or_default(),
    };

    let lib_dir = boot
        .as_ref()
        .map(|b| PathBuf::from(&b.library_dir))
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| {
            default_library_dir(if game_dir.as_os_str().is_empty() {
                None
            } else {
                Some(&game_dir)
            })
        });

    let mut state = LauncherState::load_or_create(&game_dir, &lib_dir)
        .unwrap_or_else(|_| LauncherState::new_default(&game_dir, &lib_dir));
    if (state.game_dir.is_empty()
        || (!is_unity_fm_dir(Path::new(&state.game_dir)) && is_unity_fm_dir(&game_dir)))
        && !game_dir.as_os_str().is_empty()
    {
        state.game_dir = game_dir.to_string_lossy().to_string();
        let _ = state.save();
    }
    crate::vfs::prune_missing_installed_mods(&mut state);
    crate::installer::reconcile_preinstalled_fmredux_mods(&mut state);
    crate::updater::cleanup_stale_launcher_updates(&state.library_dir);
    let _ = save_bootstrap(&BootstrapPointer {
        game_dir: state.game_dir.clone(),
        library_dir: state.library_dir.clone(),
    });
    AppContext {
        state,
        env_cache: None,
    }
}

#[tauri::command]
pub async fn get_bootstrap_state(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<BootstrapResponse, String> {
    let mut state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (next_state, boot, env) = tokio::task::spawn_blocking(move || {
        crate::vfs::prune_missing_installed_mods(&mut state);
        crate::installer::reconcile_preinstalled_fmredux_mods(&mut state);
        state.refresh_fm_targets();
        let (boot, env) = build_bootstrap_response_for_state(state.clone());
        (state, boot, env)
    })
    .await
    .map_err(|e| format!("Başlangıç durumu hazırlanamadı: {e}"))?;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    if APP_OPEN_REPORTED.set(()).is_ok() {
        let api_base = boot.state.settings.api_base_url.clone();
        let install_id = boot.state.install_id.clone();
        report_usage_event(
            &api_base,
            &install_id,
            "app_open",
            serde_json::json!({
                "installedModCount": boot.state.installed_mods.len(),
                "bepinexInstalled": boot.bepinex.installed,
                "activeProfileId": boot.state.active_profile_id,
            }),
        );
        start_heartbeat_loop(api_base, install_id);
        crate::discord_rpc::start_discord_rpc_loop(&boot.state);
        crate::telemetry::append_launcher_log(
            "INFO",
            "app.boot",
            &format!(
                "v{} {} mods={} bepinex={}",
                crate::telemetry::APP_VERSION,
                crate::telemetry::os_env_summary(),
                boot.state.installed_mods.len(),
                boot.bepinex.installed
            ),
        );
        let state_for_diag = boot.state.clone();
        let _ = tokio::task::spawn_blocking(move || {
            crate::diagnostics::scan_and_report_macos_runtime_issues(&state_for_diag);
        });
        // Proactively verify / refresh installed device licenses on boot even if user later launches from Steam.
        spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
    }
    Ok(boot)
}

#[tauri::command]
pub fn detect_games_cmd() -> Vec<DetectedGame> {
    detect_games()
}

#[tauri::command]
pub fn check_fm_running_cmd() -> bool {
    is_fm_running()
}

#[tauri::command]
pub async fn scan_external_mods_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<Vec<ExternalModItem>, String> {
    let state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    tokio::task::spawn_blocking(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scan_external_mods(&state)))
            .unwrap_or_default()
    })
    .await
    .map_err(|e| format!("Harici mod taraması başarısız: {e}"))
}

#[tauri::command]
pub async fn toggle_external_mod_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    kind: ExternalModKind,
    targets: Vec<String>,
    enable: bool,
) -> Result<BootstrapResponse, String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (boot, env) = tokio::task::spawn_blocking(move || -> Result<(BootstrapResponse, CachedEnvSnapshot), String> {
        let fm_running = is_fm_running();
        toggle_external_mod_targets(&state, kind, &targets, enable, fm_running)?;
        Ok(build_bootstrap_response_for_state(state))
    })
    .await
    .map_err(|e| format!("Harici mod geçişi başarısız: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.env_cache = Some(env);
    }
    Ok(boot)
}

#[tauri::command]
pub async fn set_game_dir(
    ctx: State<'_, Mutex<AppContext>>,
    path: String,
) -> Result<BootstrapResponse, String> {
    let mut p = PathBuf::from(path.trim());
    if p.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("fm_Data") || n.to_ascii_lowercase().ends_with(".app"))
        .unwrap_or(false)
    {
        if let Some(parent) = p.parent() {
            if crate::game_detect::has_fm_executable(parent) {
                p = parent.to_path_buf();
            }
        }
    }
    if !p.exists() || !p.is_dir() {
        return Err("Seçilen oyun klasörü mevcut değil.".into());
    }
    let clean_path = p.to_string_lossy().to_string();
    let inferred_ver = infer_fm_version(&clean_path);
    if matches!(inferred_ver.as_str(), "24" | "23" | "22" | "21" | "20")
        || (crate::game_detect::has_fm_executable(&p) && !is_unity_fm_dir(&p))
    {
        return Err(
            "Seçilen klasör eski bir Football Manager sürümü (FM24 veya öncesi) — Unity fm_Data klasörü bulunamadı. Lütfen Football Manager 27 klasörünü seçin."
                .into(),
        );
    }
    let mut state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (next_state, boot, env) = tokio::task::spawn_blocking(move || -> Result<(LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
        state.game_dir = clean_path;
        crate::vfs::prune_missing_installed_mods(&mut state);
        crate::installer::reconcile_preinstalled_fmredux_mods(&mut state);
        state.refresh_fm_targets();
        state.save()?;
        save_bootstrap(&BootstrapPointer {
            game_dir: state.game_dir.clone(),
            library_dir: state.library_dir.clone(),
        })?;
        let (boot, env) = build_bootstrap_response_for_state(state.clone());
        Ok((state, boot, env))
    })
    .await
    .map_err(|e| format!("Oyun klasörü güncellenemedi: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    Ok(boot)
}

#[tauri::command]
pub async fn set_library_dir(
    ctx: State<'_, Mutex<AppContext>>,
    path: String,
) -> Result<BootstrapResponse, String> {
    let p = PathBuf::from(&path);
    fs::create_dir_all(&p).map_err(|e| format!("Kütüphane klasörü açılamadı: {e}"))?;
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir = path;
        guard.env_cache = None;
        guard.state.save()?;
        save_bootstrap(&BootstrapPointer {
            game_dir: guard.state.game_dir.clone(),
            library_dir: guard.state.library_dir.clone(),
        })?;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, true).await
}

#[tauri::command]
pub fn inspect_bepinex_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<BepInExStatus, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    Ok(inspect_bepinex(Path::new(&guard.state.game_dir)))
}

#[tauri::command]
pub async fn install_bepinex_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    zip_path: Option<String>,
) -> Result<BepInExStatus, String> {
    let (game_dir, api_base, install_id) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            PathBuf::from(&guard.state.game_dir),
            guard.state.settings.api_base_url.clone(),
            guard.state.install_id.clone(),
        )
    };
    let is_zip = zip_path.is_some();
    let action = if is_zip {
        "bepinex.install_zip"
    } else {
        "bepinex.install_online"
    };
    crate::telemetry::append_launcher_log(
        "INFO",
        action,
        &format!("start source={}", if is_zip { "zip" } else { "online" }),
    );
    let res = if let Some(zp) = zip_path {
        let pb = PathBuf::from(zp);
        tokio::task::spawn_blocking(move || install_bepinex_from_zip(&game_dir, &pb))
            .await
            .map_err(|e| format!("BepInEx zip kurulumu başarısız: {e}"))?
    } else {
        install_bepinex_online(Some(&app), &game_dir).await
    };
    match &res {
        Ok(status) => {
            if let Ok(mut guard) = ctx.lock() {
                guard.env_cache = None;
            }
            crate::telemetry::append_launcher_log(
                "INFO",
                action,
                &format!(
                    "ok installed={} interop={} version={:?}",
                    status.installed, status.interop_ready, status.version_hint
                ),
            );
            report_usage_event(
                &api_base,
                &install_id,
                "bepinex_install_ok",
                serde_json::json!({
                    "source": if is_zip { "zip" } else { "online" },
                    "versionHint": status.version_hint,
                }),
            );
        }
        Err(err) => {
            report_rust_error(action, err, None);
        }
    }
    res
}

#[tauri::command]
pub fn fix_bepinex_proxy_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<BepInExStatus, String> {
    let (game_dir, lib_dir) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            PathBuf::from(&guard.state.game_dir),
            PathBuf::from(&guard.state.library_dir),
        )
    };
    let res = fix_bepinex_proxy_conflict(&game_dir, &lib_dir, is_fm_running());
    if res.is_ok() {
        if let Ok(mut guard) = ctx.lock() {
            guard.env_cache = None;
        }
        crate::telemetry::append_launcher_log("INFO", "bepinex.fix_proxy", "ok");
    }
    if let Err(ref err) = res {
        report_rust_error("bepinex.fix_proxy", err, None);
    }
    res
}

#[tauri::command]
pub fn enable_doorstop_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<BepInExStatus, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        PathBuf::from(&guard.state.game_dir)
    };
    let res = ensure_doorstop_enabled(&game_dir, is_fm_running());
    if res.is_ok() {
        if let Ok(mut guard) = ctx.lock() {
            guard.env_cache = None;
        }
        crate::telemetry::append_launcher_log("INFO", "bepinex.enable_doorstop", "ok");
    }
    if let Err(ref err) = res {
        report_rust_error("bepinex.enable_doorstop", err, None);
    }
    res
}

#[tauri::command]
pub fn read_bepinex_log_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    tail_lines: Option<usize>,
) -> Result<String, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    read_bepinex_log(Path::new(&guard.state.game_dir), tail_lines.unwrap_or(120))
}

#[tauri::command]
pub async fn get_catalog_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<Vec<CatalogItem>, String> {
    let (api_base, beta_enabled) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            guard.state.settings.api_base_url.clone(),
            guard.state.settings.beta_channel_enabled,
        )
    };
    Ok(fetch_catalog(&api_base, beta_enabled).await)
}

async fn run_install_blocking(
    ctx: &State<'_, Mutex<AppContext>>,
    source_path: PathBuf,
    auto_enable: bool,
    progress_ctx: Option<(AppHandle, String)>,
    expected_mod_id: Option<String>,
) -> Result<(InstalledMod, ToggleResult, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let mut snapshot = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (next_state, installed, toggle) = tokio::task::spawn_blocking(move || {
        let fm_running = is_fm_running();
        let cb_holder = progress_ctx.map(|(app, mod_id)| {
            let _ = app.emit(
                "download-progress",
                DownloadProgressEvent {
                    mod_id: mod_id.clone(),
                    downloaded: 0,
                    total: 0,
                    percent: 0.0,
                    speed_mbps: 0.0,
                    stage: "installing".into(),
                    speed_limited: false,
                },
            );
            move |cur: usize, total: usize| {
                let pct = if total > 0 {
                    (cur as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
                let _ = app.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        mod_id: mod_id.clone(),
                        downloaded: cur as u64,
                        total: total as u64,
                        percent: pct,
                        speed_mbps: 0.0,
                        stage: "installing".into(),
                        speed_limited: false,
                    },
                );
            }
        });
        let cb_ref: Option<&(dyn Fn(usize, usize) + Sync)> =
            cb_holder.as_ref().map(|f| f as &(dyn Fn(usize, usize) + Sync));
        let (installed, toggle) = install_from_source_with_expected_id(
            &mut snapshot,
            &source_path,
            auto_enable,
            fm_running,
            cb_ref,
            expected_mod_id.as_deref(),
        )?;
        Ok::<_, String>((snapshot, installed, toggle))
    })
    .await
    .map_err(|e| format!("Kurulum görevi başarısız: {e}"))??;

    let snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = None;
        guard.state.save()?;
        guard.state.clone()
    };
    let boot = build_bootstrap_response_async_cached(ctx, snapshot, true).await?;
    Ok((installed, toggle, boot))
}

#[tauri::command]
pub async fn install_local_mod(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    source_path: String,
    auto_enable: Option<bool>,
) -> Result<(InstalledMod, ToggleResult, BootstrapResponse), String> {
    let _flight = acquire_install_slot()?;
    let hint = Path::new(&source_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "local-mod".into());
    let res = run_install_blocking(
        &ctx,
        PathBuf::from(source_path),
        auto_enable.unwrap_or(true),
        Some((app, hint)),
        None,
    )
    .await;
    match &res {
        Ok((installed, _, boot)) => {
            crate::telemetry::append_launcher_log(
                "INFO",
                "mod.install_local",
                &format!("ok id={} v={}", installed.id, installed.active_version),
            );
            report_usage_event(
                &boot.state.settings.api_base_url,
                &boot.state.install_id,
                "mod_install_ok",
                serde_json::json!({
                    "modId": installed.id,
                    "version": installed.active_version,
                    "source": "local",
                }),
            );
        }
        Err(err) => {
            report_rust_error("mod.install_local", err, None);
        }
    }
    res
}

#[tauri::command]
pub async fn install_spiker_local(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<(InstalledMod, ToggleResult, BootstrapResponse), String> {
    let _flight = acquire_install_slot()?;
    let res = run_install_blocking(&ctx, PathBuf::from(DEFAULT_SPIKER_DIR), true, None, None).await;
    match &res {
        Ok((installed, _, boot)) => {
            report_usage_event(
                &boot.state.settings.api_base_url,
                &boot.state.install_id,
                "mod_install_ok",
                serde_json::json!({
                    "modId": installed.id,
                    "version": installed.active_version,
                    "source": "local",
                }),
            );
        }
        Err(err) => {
            report_rust_error("mod.install_spiker_local", err, None);
        }
    }
    res
}

#[tauri::command]
pub fn pause_mod_download_cmd(mod_id: String) -> Result<(), String> {
    validate_mod_id(&mod_id)?;
    crate::installer::request_download_abort(&mod_id, crate::installer::DownloadAbortReason::Paused);
    Ok(())
}

#[tauri::command]
pub fn cancel_mod_download_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
) -> Result<(), String> {
    validate_mod_id(&mod_id)?;
    crate::installer::request_download_abort(&mod_id, crate::installer::DownloadAbortReason::Cancelled);
    if let Ok(guard) = ctx.lock() {
        crate::installer::cleanup_partial_download(&guard.state.library_dir, &mod_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn install_remote_mod(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    url: String,
    expected_sha256: Option<String>,
) -> Result<(InstalledMod, ToggleResult, BootstrapResponse), String> {
    let _flight = acquire_install_slot()?;
    let lib_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };
    crate::telemetry::append_launcher_log(
        "INFO",
        "mod.install_remote",
        &format!("start id={mod_id}"),
    );
    let zip_path = match install_from_url(&app, &mod_id, &url, expected_sha256.as_deref(), &lib_dir).await {
        Ok(p) => p,
        Err(err) => {
            if err != "__DOWNLOAD_PAUSED__" && err != "__DOWNLOAD_CANCELLED__" {
                report_rust_error(
                    &format!("mod.download:{mod_id}"),
                    &err,
                    None,
                );
            }
            return Err(err);
        }
    };
    let res = run_install_blocking(
        &ctx,
        zip_path.clone(),
        true,
        Some((app.clone(), mod_id.clone())),
        Some(mod_id.clone()),
    )
    .await;
    let _ = fs::remove_file(&zip_path);
    match &res {
        Ok((installed, _, boot)) => {
            crate::telemetry::append_launcher_log(
                "INFO",
                "mod.install_remote",
                &format!("ok id={} v={}", installed.id, installed.active_version),
            );
            report_usage_event(
                &boot.state.settings.api_base_url,
                &boot.state.install_id,
                "mod_install_ok",
                serde_json::json!({
                    "modId": installed.id,
                    "version": installed.active_version,
                    "source": "catalog",
                }),
            );
        }
        Err(err) => {
            report_rust_error(&format!("mod.install_remote:{mod_id}"), err, None);
        }
    }
    res
}

#[tauri::command]
pub async fn update_mod_with_delta_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    delta_patches: Vec<crate::updater::DeltaPatchStep>,
    full_url: Option<String>,
    full_sha256: Option<String>,
) -> Result<(InstalledMod, BootstrapResponse, bool), String> {
    let _flight = acquire_install_slot()?;
    let lib_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };

    // 1. Try incremental delta patch chain first if available
    if !delta_patches.is_empty() {
        let mut downloaded_steps: Vec<(PathBuf, String)> = Vec::with_capacity(delta_patches.len());
        let mut delta_err: Option<String> = None;

        for step in &delta_patches {
            match install_from_url(&app, &mod_id, &step.url, Some(&step.sha256), &lib_dir).await {
                Ok(path) => downloaded_steps.push((path, step.to_version.clone())),
                Err(err) => {
                    delta_err = Some(err);
                    break;
                }
            }
        }

        if delta_err.is_none() {
            let state_snapshot = {
                let guard = ctx.lock().map_err(|_| "State lock hatası")?;
                guard.state.clone()
            };
            let fm_running = is_fm_running();
            let steps_for_worker = downloaded_steps.clone();
            let mod_id_worker = mod_id.clone();
            let mod_id_for_apply = mod_id.clone();
            let app_for_worker = app.clone();

            let apply_res = tokio::task::spawn_blocking(move || {
                let mut working_state = state_snapshot;
                let cb = move |done: usize, total: usize| {
                    let pct = if total > 0 {
                        (done as f64 / total as f64) * 100.0
                    } else {
                        0.0
                    };
                    let _ = app_for_worker.emit(
                        "download-progress",
                        crate::installer::DownloadProgressEvent {
                            mod_id: mod_id_worker.clone(),
                            downloaded: done as u64,
                            total: total as u64,
                            percent: pct,
                            speed_mbps: 0.0,
                            stage: "installing".into(),
                            speed_limited: false,
                        },
                    );
                };
                crate::installer::apply_fmrpack_delta_patch_chain(
                    &mut working_state,
                    &mod_id_for_apply,
                    &steps_for_worker,
                    fm_running,
                    Some(&cb),
                )
                .map(|(installed, report)| (working_state, installed, report))
            })
            .await
            .map_err(|e| format!("Delta patch iş parçacığı hatası: {e}"));

            for (p, _) in &downloaded_steps {
                let _ = fs::remove_file(p);
            }

            match apply_res {
                Ok(Ok((new_state, installed, _report))) => {
                    let snapshot = {
                        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
                        guard.state = new_state;
                        guard.env_cache = None;
                        guard.state.clone()
                    };
                    let boot = build_bootstrap_response_async_cached(&ctx, snapshot, true).await?;
                    report_usage_event(
                        &boot.state.settings.api_base_url,
                        &boot.state.install_id,
                        "mod_delta_update_ok",
                        serde_json::json!({
                            "modId": installed.id,
                            "version": installed.active_version,
                            "steps": delta_patches.len(),
                        }),
                    );
                    return Ok((installed, boot, true));
                }
                Ok(Err(err)) => {
                    delta_err = Some(err);
                }
                Err(err) => {
                    delta_err = Some(err);
                }
            }
        } else {
            for (p, _) in &downloaded_steps {
                let _ = fs::remove_file(p);
            }
        }

        // If FM is running, never fall back to full download — return immediately.
        if is_fm_running() {
            return Err(delta_err.unwrap_or_else(|| {
                "Oyun açıkken mod güncellenemez. Lütfen önce Football Manager'ı kapatın.".into()
            }));
        }

        // Automatic fallback to Full package if delta failed and full_url is available
        if let Some(ref err_msg) = delta_err {
            report_rust_error(
                &format!("mod.delta_fallback:{mod_id}"),
                err_msg,
                None,
            );
            if full_url.is_none() {
                return Err(err_msg.clone());
            }
        }
    }

    // 2. Full package download & install (direct or automatic fallback)
    let url = full_url.ok_or("Tam güncelleme indirme bağlantısı bulunamadı.")?;
    let zip_path = install_from_url(&app, &mod_id, &url, full_sha256.as_deref(), &lib_dir).await?;
    let res = run_install_blocking(
        &ctx,
        zip_path.clone(),
        true,
        Some((app.clone(), mod_id.clone())),
        Some(mod_id.clone()),
    )
    .await;
    let _ = fs::remove_file(&zip_path);
    match res {
        Ok((installed, _, boot)) => {
            report_usage_event(
                &boot.state.settings.api_base_url,
                &boot.state.install_id,
                "mod_install_ok",
                serde_json::json!({
                    "modId": installed.id,
                    "version": installed.active_version,
                    "source": "delta_fallback_full",
                }),
            );
            Ok((installed, boot, false))
        }
        Err(err) => {
            report_rust_error(&format!("mod.update_full:{mod_id}"), &err, None);
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn toggle_mod(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    enabled: bool,
) -> Result<(ToggleResult, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let mod_id_for_lic = mod_id.clone();
    let (res, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(ToggleResult, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            let res = match set_mod_enabled_with_fm_check(&mut state, &mod_id, enabled, fm_running) {
                Ok(r) => r,
                Err(err) => {
                    report_rust_error(&format!("mod.toggle:{mod_id}"), &err, None);
                    return Err(err);
                }
            };
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((res, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Mod durumu değiştirilemedi: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    if enabled {
        spawn_background_license_refresh(
            app,
            LicenseEnsureScope::SingleMod {
                mod_id: mod_id_for_lic,
                slug_override: None,
                force: false,
            },
        );
    }
    Ok((res, boot))
}

#[tauri::command]
pub async fn toggle_mod_fm_target_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    target_id: String,
    enabled: bool,
) -> Result<(Option<String>, BootstrapResponse), String> {
    validate_mod_id(&mod_id)?;
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (auto_disabled, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(Option<String>, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            let (_, auto_disabled) = crate::installer::toggle_mod_fm_target_inner(
                &mut state,
                &mod_id,
                &target_id,
                enabled,
                fm_running,
            )?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((auto_disabled, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Çoklu FM hedefi güncellenemedi: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    Ok((auto_disabled, boot))
}

#[tauri::command]
pub async fn sync_all_graphics_to_target_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    target_id: String,
) -> Result<(usize, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (count, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(usize, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            let count = crate::installer::sync_all_graphics_to_target_inner(
                &mut state,
                &target_id,
                fm_running,
            )?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((count, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Çoklu FM grafik paylaşımı başarısız: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    Ok((count, boot))
}

#[tauri::command]
pub async fn add_custom_fm_target_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    label: String,
    docs_dir: String,
) -> Result<BootstrapResponse, String> {
    let trimmed_label = label.trim().to_string();
    let trimmed_dir = docs_dir.trim().to_string();
    if trimmed_label.is_empty() || trimmed_dir.is_empty() {
        return Err("Hedef adı ve klasör yolu zorunludur.".into());
    }
    let p = PathBuf::from(&trimmed_dir);
    if !p.is_dir() {
        return Err("Seçilen FM kullanıcı veri klasörü bulunamadı.".into());
    }
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        let id = format!(
            "custom-{}",
            trimmed_label
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
        );
        if guard
            .state
            .fm_targets
            .iter()
            .any(|t| t.docs_dir.eq_ignore_ascii_case(&trimmed_dir) || t.id == id)
        {
            return Err("Bu FM klasörü zaten hedefler listesinde mevcut.".into());
        }
        guard.state.fm_targets.push(crate::state::FmTarget {
            id,
            label: trimmed_label.chars().take(24).collect(),
            docs_dir: trimmed_dir,
            detected: true,
        });
        guard.state.save()?;
        guard.env_cache = None;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, true).await
}

#[tauri::command]
pub async fn uninstall_mod(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
) -> Result<BootstrapResponse, String> {
    validate_mod_id(&mod_id)?;
    let _vfs_guard = lock_vfs_mutation().await;
    let mut state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            if is_fm_running() {
                return Err(
                    "Oyun açıkken mod kaldırılamaz. Lütfen önce Football Manager'ı kapatın.".into(),
                );
            }
            crate::installer::unmount_secondary_fm_targets_for_mod(&state, &mod_id);
            for prof in &mut state.profiles {
                prof.enabled_mods.retain(|x| x != &mod_id);
            }
            state.pending_queue.retain(|q| q.mod_id != mod_id);
            sync_active_profile(&mut state, &format!("uninstall {mod_id}"))?;

            let packages_base = PathBuf::from(&state.library_dir).join("packages");
            if let Some(pos) = state.installed_mods.iter().position(|m| m.id == mod_id) {
                let removed = state.installed_mods.remove(pos);
                for v in removed.versions {
                    let p = PathBuf::from(&v.package_dir);
                    if p.exists() && p.starts_with(&packages_base) {
                        let _ = fs::remove_dir_all(p);
                    }
                }
                let mod_root = packages_base.join(&mod_id);
                if mod_root.exists() && mod_root.starts_with(&packages_base) {
                    let _ = fs::remove_dir_all(mod_root);
                }
            }
            state.save()?;
            report_usage_event(
                &state.settings.api_base_url,
                &state.install_id,
                "mod_uninstall",
                serde_json::json!({ "modId": mod_id }),
            );
            let (boot, env) = build_bootstrap_response_for_state(state.clone());
            Ok((state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Mod kaldırılamadı: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    Ok(boot)
}

pub fn switch_mod_version_inner(
    state: &mut LauncherState,
    mod_id: &str,
    version: &str,
    fm_running: bool,
) -> Result<(), String> {
    if fm_running {
        return Err("Sürüm değiştirmek için lütfen önce Football Manager'ı kapatın.".into());
    }
    let prev_version = {
        let m = state
            .installed_mods
            .iter_mut()
            .find(|x| x.id == mod_id)
            .ok_or("Mod bulunamadı")?;
        if !m.versions.iter().any(|v| v.version == version) {
            return Err("Belirtilen sürüm kayıtlı değil.".into());
        }
        let prev = m.active_version.clone();
        m.active_version = version.to_string();
        prev
    };
    if let Err(err) = sync_active_profile(state, &format!("switch version {mod_id}@{version}")) {
        if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == mod_id) {
            m.active_version = prev_version;
        }
        return Err(err);
    }
    Ok(())
}

#[tauri::command]
pub async fn switch_mod_version(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    version: String,
) -> Result<BootstrapResponse, String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            switch_mod_version_inner(&mut state, &mod_id, &version, fm_running)?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Sürüm geçişi başarısız: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    spawn_background_license_refresh(app, LicenseEnsureScope::ActiveProfileOnly);
    Ok(boot)
}

#[tauri::command]
pub async fn rollback_snapshot_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<(SyncResult, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (sync, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(SyncResult, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            if fm_running {
                return Err(
                    "Snapshot geri almak için lütfen önce Football Manager'ı kapatın.".into(),
                );
            }
            let sync = rollback_last_snapshot(&mut state)?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((sync, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Geri alma işlemi başarısız: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    crate::telemetry::append_launcher_log(
        "INFO",
        "vfs.repair",
        &format!("ok deployed={} removed={}", sync.deployed_count, sync.removed_count),
    );
    Ok((sync, boot))
}

#[tauri::command]
pub async fn flush_pending_queue(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<(SyncResult, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (sync, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(SyncResult, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            if fm_running {
                return Err("Football Manager hala açık. Önce oyunu kapatın.".into());
            }
            state.pending_queue.clear();
            let sync = sync_active_profile(&mut state, "flush pending queue")?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((sync, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Bekleyen kuyruk uygulanamadı: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    spawn_background_license_refresh(app, LicenseEnsureScope::ActiveProfileOnly);
    Ok((sync, boot))
}

pub fn create_profile_inner(
    state: &mut LauncherState,
    name: &str,
    clone_active: bool,
) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profil adı boş olamaz.".into());
    }
    if trimmed.chars().count() > 60 {
        return Err("Profil adı en fazla 60 karakter olabilir.".into());
    }
    if state.profiles.len() >= 50 {
        return Err("En fazla 50 profil oluşturulabilir.".into());
    }
    let enabled = if clone_active {
        state
            .active_profile()
            .map(|p| p.enabled_mods.clone())
            .unwrap_or_default()
    } else {
        vec![]
    };
    let seq = PROFILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let id = format!("prof-{}-{seq}", Utc::now().timestamp_millis());
    state.profiles.push(ModProfile {
        id,
        name: trimmed.to_string(),
        enabled_mods: enabled,
        created_at: Utc::now().to_rfc3339(),
    });
    state.save()?;
    Ok(())
}

#[tauri::command]
pub async fn create_profile(
    ctx: State<'_, Mutex<AppContext>>,
    name: String,
    clone_active: Option<bool>,
) -> Result<BootstrapResponse, String> {
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        create_profile_inner(&mut guard.state, &name, clone_active.unwrap_or(false))?;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, false).await
}

pub fn switch_profile_inner(
    state: &mut LauncherState,
    profile_id: &str,
    fm_running: bool,
) -> Result<bool, String> {
    if !state.profiles.iter().any(|p| p.id == profile_id) {
        return Err("Profil bulunamadı.".into());
    }
    let prev_profile = state.active_profile_id.clone();
    state.active_profile_id = profile_id.to_string();
    if fm_running {
        state.pending_queue.push(crate::state::PendingAction {
            action: "switch_profile".into(),
            mod_id: "*".into(),
            version: None,
            profile_id: Some(profile_id.to_string()),
            created_at: Utc::now().to_rfc3339(),
        });
        state.save()?;
        return Ok(true);
    }
    if let Err(err) = sync_active_profile(state, &format!("switch profile {profile_id}")) {
        state.active_profile_id = prev_profile;
        return Err(err);
    }
    state.pending_queue.clear();
    let _ = state.save();
    Ok(false)
}

#[tauri::command]
pub async fn switch_profile(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    profile_id: String,
) -> Result<(bool, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let (mut state, cached) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (guard.state.clone(), guard.env_cache.clone())
    };
    let (queued, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(bool, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let fm_running = is_fm_running();
            let queued = switch_profile_inner(&mut state, &profile_id, fm_running)?;
            let (boot, env) = build_fast_bootstrap_response(state.clone(), cached, Some(fm_running));
            Ok((queued, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("Profil değiştirilemedi: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    spawn_background_license_refresh(app, LicenseEnsureScope::ActiveProfileOnly);
    Ok((queued, boot))
}

#[tauri::command]
pub async fn delete_profile(
    ctx: State<'_, Mutex<AppContext>>,
    profile_id: String,
) -> Result<BootstrapResponse, String> {
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        if guard.state.profiles.len() <= 1 {
            return Err("En az bir profil kalmalıdır.".into());
        }
        if guard.state.active_profile_id == profile_id {
            return Err("Aktif profil silinemez; önce başka bir profile geçin.".into());
        }
        guard.state.profiles.retain(|p| p.id != profile_id);
        guard.state.save()?;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, false).await
}

#[tauri::command]
pub fn export_profile(
    ctx: State<'_, Mutex<AppContext>>,
    profile_id: String,
) -> Result<String, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    let prof = guard
        .state
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or("Profil bulunamadı")?;
    let payload = serde_json::json!({
        "name": prof.name,
        "enabledMods": prof.enabled_mods,
    });
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    Ok(format!("FMREDUX-PROF:{}", URL_SAFE_NO_PAD.encode(json.as_bytes())))
}

pub fn import_profile_inner(state: &mut LauncherState, code: &str) -> Result<(), String> {
    let trimmed = code.trim();
    if trimmed.len() > 16_384 {
        return Err("Profil kodu izin verilen maksimum boyutu (16 KB) aşıyor.".into());
    }
    if state.profiles.len() >= 50 {
        return Err("En fazla 50 profil saklanabilir.".into());
    }
    let b64 = trimmed
        .strip_prefix("FMREDUX-PROF:")
        .ok_or("Geçersiz profil kodu (FMREDUX-PROF: ile başlamalı)")?;
    let bytes = URL_SAFE_NO_PAD
        .decode(b64)
        .map_err(|_| "Profil kodu çözülemedi.")?;
    let val: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Profil JSON hatalı.")?;
    let raw_name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("İçe Aktarılan Profil")
        .trim();
    let name: String = if raw_name.is_empty() {
        "İçe Aktarılan Profil".into()
    } else {
        raw_name.chars().take(60).collect()
    };

    let mut mods: Vec<String> = Vec::new();
    if let Some(arr) = val.get("enabledMods").and_then(|v| v.as_array()) {
        for x in arr.iter().take(100) {
            if let Some(s) = x.as_str() {
                if validate_mod_id(s).is_ok() && !mods.iter().any(|existing| existing == s) {
                    mods.push(s.to_string());
                }
            }
        }
    }

    let seq = PROFILE_SEQ.fetch_add(1, Ordering::Relaxed);
    state.profiles.push(ModProfile {
        id: format!("prof-{}-{seq}", Utc::now().timestamp_millis()),
        name,
        enabled_mods: mods,
        created_at: Utc::now().to_rfc3339(),
    });
    state.save()?;
    Ok(())
}

#[tauri::command]
pub async fn import_profile(
    ctx: State<'_, Mutex<AppContext>>,
    code: String,
) -> Result<BootstrapResponse, String> {
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        import_profile_inner(&mut guard.state, &code)?;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, false).await
}

#[tauri::command]
pub fn read_mod_cfg(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
) -> Result<CfgDocument, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    if guard.state.game_dir.trim().is_empty() {
        return Err("Önce Ayarlar'dan FM27 oyun klasörünü seçin.".into());
    }
    let m = guard
        .state
        .installed_mods
        .iter()
        .find(|x| x.id == mod_id)
        .ok_or("Mod bulunamadı")?;
    let ver = m
        .versions
        .iter()
        .find(|v| v.version == m.active_version)
        .ok_or("Aktif sürüm bulunamadı")?;
    let rel_cfg = ver
        .manifest
        .config_file
        .as_deref()
        .ok_or("Bu mod için .cfg yapılandırma dosyası tanımlanmamış.")?;
    let clean_rel = validate_config_rel_path(rel_cfg)?;
    let full = PathBuf::from(&guard.state.game_dir).join(clean_rel);
    let doc = read_cfg_file(&full)?;
    Ok(merge_cfg_with_schema(doc, ver.manifest.config_schema.as_ref()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfgUpdateItem {
    pub section: String,
    pub key: String,
    pub value: String,
}

#[tauri::command]
pub fn save_mod_cfg(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    updates: Vec<CfgUpdateItem>,
) -> Result<CfgDocument, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    if guard.state.game_dir.trim().is_empty() {
        return Err("Önce Ayarlar'dan FM27 oyun klasörünü seçin.".into());
    }
    let m = guard
        .state
        .installed_mods
        .iter()
        .find(|x| x.id == mod_id)
        .ok_or("Mod bulunamadı")?;
    let ver = m
        .versions
        .iter()
        .find(|v| v.version == m.active_version)
        .ok_or("Aktif sürüm bulunamadı")?;
    let rel_cfg = ver
        .manifest
        .config_file
        .as_deref()
        .ok_or("Bu mod için .cfg dosyası tanımlanmamış.")?;
    let clean_rel = validate_config_rel_path(rel_cfg)?;
    let full = PathBuf::from(&guard.state.game_dir).join(clean_rel);
    let mut map = HashMap::new();
    for u in updates {
        map.insert((u.section, u.key), u.value);
    }
    let doc = save_cfg_file(&full, &map)?;
    Ok(merge_cfg_with_schema(doc, ver.manifest.config_schema.as_ref()))
}

#[derive(Debug, Clone)]
pub enum LicenseEnsureScope {
    AllInstalled,
    ActiveProfileOnly,
    SingleMod {
        mod_id: String,
        slug_override: Option<String>,
        force: bool,
    },
}

#[derive(Debug, Clone, Default)]
pub struct LicenseEnsureSummary {
    pub checked_count: usize,
    pub refreshed_count: usize,
    pub wrote_any: bool,
    pub wrote_enabled_any: bool,
    pub warnings: Vec<String>,
}

struct ModLicensePlan {
    mod_id: String,
    slug: String,
    pkg_dir: PathBuf,
    deployed_dirs: Vec<PathBuf>,
    is_enabled: bool,
    pkg_needs: bool,
    deployed_needs: bool,
    missing_deployed_link: bool,
}

fn collect_deployed_dll_dirs_for_mod(state: &LauncherState, m: &InstalledMod) -> Vec<PathBuf> {
    if state.game_dir.trim().is_empty() {
        return Vec::new();
    }
    let game = PathBuf::from(&state.game_dir);
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push_parent = |rel: &str| {
        let lower = rel.to_ascii_lowercase();
        let is_plugin_dll = !lower.starts_with("$docs/") && lower.ends_with(".dll");
        let is_custom_pak = lower.starts_with("bepinex/plugins/") && lower.ends_with(".pak");
        if !is_plugin_dll && !is_custom_pak {
            return;
        }
        if let Some(parent) = game.join(rel).parent() {
            if parent.is_dir() {
                let pb = parent.to_path_buf();
                if !dirs.iter().any(|d| d == &pb) {
                    dirs.push(pb);
                }
            }
        }
    };
    for link in &state.active_links {
        if link.mod_id == m.id {
            push_parent(&link.target_rel);
        }
    }
    if let Ok(mappings) = crate::vfs::compute_mod_file_mappings(m) {
        for (_, target_rel, _) in mappings {
            push_parent(&target_rel);
        }
    }
    dirs
}

fn self_heal_deployed_from_valid_pkg(
    plan: &ModLicensePlan,
    expected_dev: &str,
) -> (bool, bool) {
    let pkg_lic = plan.pkg_dir.join(crate::license::MOD_LICENSE_FILENAME);
    let Some(valid_json) =
        crate::license::read_valid_mod_license_json(&pkg_lic, &plan.mod_id, expected_dev)
    else {
        return (false, false);
    };
    let mut wrote_any = false;
    let mut wrote_enabled_any = false;
    for dir in &plan.deployed_dirs {
        let dst_lic = dir.join(crate::license::MOD_LICENSE_FILENAME);
        if dir.is_dir()
            && crate::license::read_valid_mod_license_json(&dst_lic, &plan.mod_id, expected_dev)
                .is_none()
        {
            if crate::license::write_mod_license_file(dir, &valid_json).is_ok() {
                wrote_any = true;
                if plan.is_enabled {
                    wrote_enabled_any = true;
                }
            }
        }
    }
    (wrote_any, wrote_enabled_any)
}

async fn ensure_installed_mod_licenses_inner(
    ctx_mutex: &Mutex<AppContext>,
    scope: LicenseEnsureScope,
    has_session: bool,
) -> LicenseEnsureSummary {
    let _guard = LICENSE_SYNC_LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await;

    let expected_dev = crate::auth::current_device_hash();
    let (api_base, plans) = {
        let Ok(guard) = ctx_mutex.lock() else {
            return LicenseEnsureSummary::default();
        };
        let enabled_ids: Vec<String> = guard
            .state
            .active_profile()
            .map(|p| p.enabled_mods.clone())
            .unwrap_or_default();

        let mut ordered: Vec<(&InstalledMod, bool)> = Vec::new();
        for m in &guard.state.installed_mods {
            let is_enabled = enabled_ids.iter().any(|id| id == &m.id);
            match &scope {
                LicenseEnsureScope::AllInstalled => ordered.push((m, is_enabled)),
                LicenseEnsureScope::ActiveProfileOnly => {
                    if is_enabled {
                        ordered.push((m, true));
                    }
                }
                LicenseEnsureScope::SingleMod { mod_id, .. } => {
                    if &m.id == mod_id {
                        ordered.push((m, is_enabled));
                    }
                }
            }
        }
        // Check enabled active-profile mods before disabled installed mods.
        ordered.sort_by_key(|(_, is_enabled)| if *is_enabled { 0u8 } else { 1u8 });

        let (slug_override, force_single) = match &scope {
            LicenseEnsureScope::SingleMod {
                slug_override,
                force,
                ..
            } => (slug_override.as_deref(), *force),
            _ => (None, false),
        };

        let mut plans: Vec<ModLicensePlan> = Vec::new();
        for (m, is_enabled) in ordered {
            let Some(ver) = m.versions.iter().find(|v| v.version == m.active_version) else {
                continue;
            };
            let requires_lic = force_single
                || crate::license::mod_requires_device_license(
                    &m.id,
                    None,
                    None,
                    Some(ver.manifest.access != crate::manifest::AccessTier::Public),
                );
            if !requires_lic {
                continue;
            }
            let pkg_dir = PathBuf::from(&ver.package_dir);
            let deployed_dirs = if is_enabled {
                collect_deployed_dll_dirs_for_mod(&guard.state, m)
            } else {
                Vec::new()
            };
            let pkg_needs = force_single
                || crate::license::license_file_needs_refresh(
                    &pkg_dir.join(crate::license::MOD_LICENSE_FILENAME),
                    &m.id,
                    &expected_dev,
                );
            let deployed_needs = is_enabled
                && deployed_dirs.iter().any(|d| {
                    force_single
                        || crate::license::license_file_needs_refresh(
                            &d.join(crate::license::MOD_LICENSE_FILENAME),
                            &m.id,
                            &expected_dev,
                        )
                });
            let missing_deployed_link = is_enabled
                && !guard.state.game_dir.trim().is_empty()
                && deployed_dirs
                    .iter()
                    .any(|d| !d.join(crate::license::MOD_LICENSE_FILENAME).is_file());

            if pkg_needs || deployed_needs || missing_deployed_link {
                let raw_slug = slug_override.unwrap_or("");
                let slug = crate::license::canonical_license_slug(&m.id, raw_slug);
                plans.push(ModLicensePlan {
                    mod_id: m.id.clone(),
                    slug,
                    pkg_dir,
                    deployed_dirs,
                    is_enabled,
                    pkg_needs,
                    deployed_needs,
                    missing_deployed_link,
                });
            }
        }
        (guard.state.settings.api_base_url.clone(), plans)
    };

    let mut summary = LicenseEnsureSummary {
        checked_count: plans.len(),
        ..Default::default()
    };
    if plans.is_empty() {
        return summary;
    }

    let mut needs_vfs_sync = false;
    if !has_session {
        // Silent offline/logged-out path: still heal deployed DLL dirs from any valid pkg license.
        for plan in &plans {
            let (healed_any, healed_enabled) = self_heal_deployed_from_valid_pkg(plan, &expected_dev);
            if healed_any {
                summary.wrote_any = true;
            }
            if healed_enabled {
                summary.wrote_enabled_any = true;
                needs_vfs_sync = true;
            } else if plan.missing_deployed_link
                && crate::license::read_valid_mod_license_json(
                    &plan.pkg_dir.join(crate::license::MOD_LICENSE_FILENAME),
                    &plan.mod_id,
                    &expected_dev,
                )
                .is_some()
            {
                needs_vfs_sync = true;
            }
        }
        if needs_vfs_sync && !is_fm_running() && !INSTALL_IN_FLIGHT.load(Ordering::SeqCst) {
            let _vfs_guard = lock_vfs_mutation().await;
            if let Ok(mut guard) = ctx_mutex.lock() {
                let _ = crate::vfs::sync_active_profile(&mut guard.state, "ensure mod licenses");
            }
        }
        summary.warnings.push("FMRedux oturumu açık değil.".into());
        return summary;
    }

    for plan in &plans {
        if plan.pkg_needs || plan.deployed_needs {
            match crate::license::fetch_mod_license_from_site(&api_base, &plan.slug).await {
                Ok(Some(lic_json)) => {
                    let mut wrote_this = false;
                    if plan.pkg_dir.is_dir() {
                        match crate::license::write_mod_license_file(&plan.pkg_dir, &lic_json) {
                            Ok(_) => wrote_this = true,
                            Err(err) => {
                                summary.warnings.push(format!("{}: {err}", plan.mod_id));
                            }
                        }
                    }
                    for dir in &plan.deployed_dirs {
                        if dir.is_dir() {
                            match crate::license::write_mod_license_file(dir, &lic_json) {
                                Ok(_) => wrote_this = true,
                                Err(err) => {
                                    summary.warnings.push(format!("{}: {err}", plan.mod_id));
                                }
                            }
                        }
                    }
                    if wrote_this {
                        summary.refreshed_count += 1;
                        summary.wrote_any = true;
                        if plan.is_enabled {
                            summary.wrote_enabled_any = true;
                            needs_vfs_sync = true;
                        }
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    summary.warnings.push(format!("{}: {err}", plan.mod_id));
                    let (healed_any, healed_enabled) =
                        self_heal_deployed_from_valid_pkg(plan, &expected_dev);
                    if healed_any {
                        summary.wrote_any = true;
                    }
                    if healed_enabled {
                        summary.wrote_enabled_any = true;
                        needs_vfs_sync = true;
                    }
                }
            }
        } else if plan.missing_deployed_link {
            let (healed_any, healed_enabled) = self_heal_deployed_from_valid_pkg(plan, &expected_dev);
            if healed_any {
                summary.wrote_any = true;
            }
            if healed_enabled {
                summary.wrote_enabled_any = true;
            }
            needs_vfs_sync = true;
        }
    }

    if (summary.wrote_enabled_any || needs_vfs_sync)
        && !is_fm_running()
        && !INSTALL_IN_FLIGHT.load(Ordering::SeqCst)
    {
        let _vfs_guard = lock_vfs_mutation().await;
        if let Ok(mut guard) = ctx_mutex.lock() {
            let _ = crate::vfs::sync_active_profile(&mut guard.state, "ensure mod licenses");
        }
    }

    if summary.refreshed_count > 0 || !summary.warnings.is_empty() {
        crate::telemetry::append_launcher_log(
            if summary.warnings.is_empty() { "INFO" } else { "WARN" },
            "license.sync",
            &format!(
                "checked={} refreshed={} warnings={}",
                summary.checked_count,
                summary.refreshed_count,
                summary.warnings.join(" | ")
            ),
        );
    }
    summary
}

pub async fn ensure_installed_mod_licenses(
    ctx_mutex: &Mutex<AppContext>,
    scope: LicenseEnsureScope,
) -> LicenseEnsureSummary {
    ensure_installed_mod_licenses_inner(ctx_mutex, scope, crate::auth::has_stored_session()).await
}

fn spawn_background_license_refresh(app: AppHandle, scope: LicenseEnsureScope) {
    tauri::async_runtime::spawn(async move {
        let ctx = app.state::<Mutex<AppContext>>();
        let _ = ensure_installed_mod_licenses(ctx.inner(), scope).await;
    });
}

#[tauri::command]
pub async fn launch_game_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    target_id: Option<String>,
) -> Result<String, String> {
    // Shared pre-launch license check/refresh for active early-access / licensed mods
    let lic_summary =
        ensure_installed_mod_licenses(ctx.inner(), LicenseEnsureScope::ActiveProfileOnly).await;
    let license_warning = lic_summary.warnings.first().cloned();

    let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
    let res = launch_fm_game(&app, &mut guard.state, target_id.as_deref());
    match &res {
        Ok(msg) => {
            let enabled_count = guard
                .state
                .active_profile()
                .map(|p| p.enabled_mods.len())
                .unwrap_or(0);
            crate::telemetry::append_launcher_log(
                "INFO",
                "game.launch",
                &format!(
                    "target={:?} enabledMods={} licWarn={}",
                    guard.state.active_launch_game_id,
                    enabled_count,
                    license_warning.as_deref().unwrap_or("none")
                ),
            );
            report_usage_event(
                &guard.state.settings.api_base_url,
                &guard.state.install_id,
                "game_launch",
                serde_json::json!({
                    "profileId": guard.state.active_profile_id,
                    "enabledModCount": enabled_count,
                    "targetGame": guard.state.active_launch_game_id,
                }),
            );
            return Ok(if let Some(warn) = license_warning {
                format!("{msg} — Uyarı: lisans yenilenemedi ({warn})")
            } else {
                msg.clone()
            });
        }
        Err(err) => {
            crate::telemetry::append_launcher_log("ERROR", "game.launch", err);
        }
    }
    res
}

#[tauri::command]
pub async fn set_active_launch_game_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    target_id: String,
) -> Result<BootstrapResponse, String> {
    let cleaned = target_id.trim().to_ascii_lowercase();
    if !matches!(cleaned.as_str(), "fm27" | "fm26" | "fm24" | "fm23" | "fm22") {
        return Err("Geçersiz FM sürümü seçimi.".into());
    }
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.active_launch_game_id = Some(cleaned);
        guard.state.save()?;
        guard.state.clone()
    };
    build_bootstrap_response_async_cached(&ctx, state_snapshot, false).await
}

#[tauri::command]
pub async fn backup_saves_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<SaveBackupResult, String> {
    let library_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };
    tokio::task::spawn_blocking(move || backup_fm_saves(&library_dir))
        .await
        .map_err(|e| format!("Save yedekleme görevi başarısız: {e}"))?
}

#[tauri::command]
pub fn list_auto_save_backups_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<Vec<crate::installer::AutoSaveBackupEntry>, String> {
    let library_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };
    Ok(crate::installer::list_auto_save_backups(Path::new(&library_dir)))
}

#[tauri::command]
pub async fn trigger_auto_save_backup_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<Option<crate::installer::AutoSaveBackupEntry>, String> {
    let (library_dir, enabled) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            guard.state.library_dir.clone(),
            guard.state.settings.auto_save_backup_enabled,
        )
    };
    if !enabled {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || crate::installer::trigger_fm27_auto_save_backup(&library_dir))
        .await
        .map_err(|e| format!("Otomatik save yedekleme görevi başarısız: {e}"))?
}

#[tauri::command]
pub async fn restore_auto_save_backup_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    backup_id: String,
) -> Result<String, String> {
    let library_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };
    tokio::task::spawn_blocking(move || {
        crate::installer::restore_auto_save_backup(
            Path::new(&library_dir),
            &backup_id,
            crate::game_detect::is_fm_running(),
        )
    })
    .await
    .map_err(|e| format!("Save geri yükleme görevi başarısız: {e}"))?
}

#[tauri::command]
pub async fn auth_get_session_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<AuthSessionStatus, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    let status = verify_stored_session(&api_base).await;
    if status.authenticated {
        spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
    }
    Ok(status)
}

#[tauri::command]
pub async fn auth_login_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    email: String,
    password: String,
) -> Result<AuthSessionStatus, String> {
    let (api_base, install_id) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            guard.state.settings.api_base_url.clone(),
            guard.state.install_id.clone(),
        )
    };
    let res = login_with_site(&api_base, &email, &password).await;
    if let Ok(ref status) = res {
        if status.authenticated {
            report_usage_event(
                &api_base,
                &install_id,
                "auth_login_ok",
                serde_json::json!({
                    "source": "launcher",
                    "emailVerified": status.user.as_ref().map(|u| u.email_verified).unwrap_or(false),
                }),
            );
            spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
        }
    }
    res
}

#[tauri::command]
pub async fn auth_register_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    display_name: String,
    email: String,
    password: String,
    locale: String,
) -> Result<AuthSessionStatus, String> {
    let (api_base, install_id) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            guard.state.settings.api_base_url.clone(),
            guard.state.install_id.clone(),
        )
    };
    let res = register_with_site(&api_base, &display_name, &email, &password, &locale).await;
    if let Ok(ref status) = res {
        if status.authenticated {
            report_usage_event(
                &api_base,
                &install_id,
                "auth_register_ok",
                serde_json::json!({
                    "source": "launcher",
                    "locale": if locale == "en" { "en" } else { "tr" },
                }),
            );
            spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
        }
    }
    res
}

#[tauri::command]
pub async fn auth_resend_verification_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    email: String,
) -> Result<(), String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    resend_verification_email(&api_base, &email).await
}

#[tauri::command]
pub async fn auth_logout_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<(), String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    logout_from_site(&api_base).await
}

#[tauri::command]
pub async fn detect_user_country_cmd() -> String {
    crate::auth::detect_user_country().await
}

#[tauri::command]
pub async fn get_entitlements_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<UserEntitlements, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    let res = fetch_entitlements(&api_base).await;
    if res.is_ok() && crate::auth::has_stored_session() {
        spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
    }
    res
}

#[tauri::command]
pub async fn redeem_pro_code_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    code: String,
) -> Result<RedeemCodeResult, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    let res = redeem_pro_code(&api_base, &code).await;
    match &res {
        Ok(r) => {
            crate::telemetry::append_launcher_log(
                "INFO",
                "pro.redeem",
                &format!("ok tier={}", r.tier),
            );
            spawn_background_license_refresh(app, LicenseEnsureScope::AllInstalled);
        }
        Err(err) => {
            // Never log the raw activation code.
            crate::telemetry::append_launcher_log("WARN", "pro.redeem", err);
        }
    }
    res
}

#[tauri::command]
pub async fn resolve_mod_download_url_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    slug: String,
    version: Option<String>,
) -> Result<ProtectedDownloadInfo, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    resolve_protected_download_url_info(&api_base, &slug, version.as_deref()).await
}

#[tauri::command]
pub async fn fetch_and_write_mod_license_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    mod_id: String,
    slug: String,
) -> Result<bool, String> {
    validate_mod_id(&mod_id)?;
    let summary = ensure_installed_mod_licenses(
        ctx.inner(),
        LicenseEnsureScope::SingleMod {
            mod_id,
            slug_override: Some(slug),
            force: true,
        },
    )
    .await;
    if !summary.wrote_any {
        if let Some(first_err) = summary.warnings.into_iter().next() {
            return Err(first_err);
        }
    }
    Ok(summary.wrote_any)
}

#[tauri::command]
pub async fn get_my_custom_orders_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<Vec<crate::auth::CustomOrderItem>, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    crate::auth::fetch_my_custom_orders(&api_base).await
}

#[tauri::command]
pub async fn install_custom_order_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    order_ref: String,
    mod_id: String,
    download_endpoint: String,
    license_endpoint: Option<String>,
    expected_sha256: Option<String>,
) -> Result<(InstalledMod, ToggleResult, BootstrapResponse), String> {
    let clean_ref = order_ref.trim();
    if clean_ref.is_empty()
        || !clean_ref
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Geçersiz sipariş referans kodu.".into());
    }
    validate_mod_id(&mod_id)?;
    if crate::security::trusted_fmredux_mod_download_origin(&download_endpoint).is_none() {
        return Err("Güvenlik reddi: Özel sipariş indirme bağlantısı yalnızca fmredux.com olabilir.".into());
    }
    if let Some(ref lic_ep) = license_endpoint {
        if !lic_ep.trim().is_empty()
            && crate::security::trusted_fmredux_custom_order_license_origin(lic_ep).is_none()
        {
            return Err("Güvenlik reddi: Özel sipariş lisans bağlantısı geçersiz.".into());
        }
    }

    let _flight = acquire_install_slot()?;
    let lib_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };

    crate::telemetry::append_launcher_log(
        "INFO",
        "custom_order.install",
        &format!("start id={mod_id}"),
    );
    let zip_path = match install_from_url(
        &app,
        &mod_id,
        &download_endpoint,
        expected_sha256.as_deref(),
        &lib_dir,
    )
    .await {
        Ok(p) => p,
        Err(err) => {
            crate::telemetry::append_launcher_log("ERROR", "custom_order.install", &err);
            return Err(err);
        }
    };

    let (installed, toggle, mut boot) = run_install_blocking(
        &ctx,
        zip_path.clone(),
        true,
        Some((app.clone(), mod_id.clone())),
        Some(mod_id.clone()),
    )
    .await?;
    let _ = fs::remove_file(&zip_path);

    if let Some(lic_ep) = license_endpoint.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match crate::license::fetch_custom_order_license_from_endpoint(lic_ep).await {
            Ok(Some(lic_json)) => {
                let mut wrote_any = false;
                if let Ok(mut guard) = ctx.lock() {
                    if let Some(m) = guard.state.installed_mods.iter().find(|x| x.id == installed.id) {
                        if let Some(ver) = m.versions.iter().find(|v| v.version == m.active_version) {
                            let pkg_dir = PathBuf::from(&ver.package_dir);
                            if pkg_dir.is_dir()
                                && crate::license::write_mod_license_file(&pkg_dir, &lic_json).is_ok()
                            {
                                wrote_any = true;
                            }
                        }
                        let deployed_dirs = collect_deployed_dll_dirs_for_mod(&guard.state, m);
                        for dir in deployed_dirs {
                            if dir.is_dir()
                                && crate::license::write_mod_license_file(&dir, &lic_json).is_ok()
                            {
                                wrote_any = true;
                            }
                        }
                    }
                    if wrote_any && !is_fm_running() {
                        let _ = crate::vfs::sync_active_profile(&mut guard.state, "custom order license");
                    }
                }
                if wrote_any {
                    let snap = {
                        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
                        guard.state.clone()
                    };
                    if let Ok(fresh) = build_bootstrap_response_async_cached(&ctx, snap, false).await {
                        boot = fresh;
                    }
                }
            }
            Ok(None) => {}
            Err(lic_err) => {
                return Err(format!(
                    "Özel paket kuruldu ancak 1 PC cihaz lisansı (.fmredux.lic) alınamadı: {lic_err}"
                ));
            }
        }
    }

    crate::telemetry::append_launcher_log(
        "INFO",
        "custom_order.install",
        &format!("ok id={} v={}", installed.id, installed.active_version),
    );
    report_usage_event(
        &boot.state.settings.api_base_url,
        &boot.state.install_id,
        "custom_order_install_ok",
        serde_json::json!({
            "modId": installed.id,
            "version": installed.active_version,
        }),
    );

    Ok((installed, toggle, boot))
}

#[tauri::command]
pub async fn submit_creator_application_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    input: CreatorApplicationInput,
) -> Result<CreatorApplicationResult, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    submit_creator_application(&api_base, input).await
}

#[tauri::command]
pub async fn submit_bug_report_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    input: BugReportInput,
) -> Result<CreatorApplicationResult, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    submit_bug_report(&api_base, input).await
}

#[tauri::command]
pub fn open_folder_cmd(app: AppHandle, path: String) -> Result<(), String> {
    let canon = validate_existing_directory_for_opener(&path)?;
    app.opener()
        .open_path(canon.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn open_external_url_cmd(app: AppHandle, url: String) -> Result<(), String> {
    let safe = validate_https_url(&url, false)?;
    app.opener()
        .open_url(&safe, None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn check_updates_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<UpdateReport, String> {
    let snapshot = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    Ok(check_for_updates(&snapshot).await)
}

#[tauri::command]
pub async fn apply_launcher_update_cmd(
    app: AppHandle,
    ctx: State<'_, Mutex<AppContext>>,
    url: String,
    expected_sha256: Option<String>,
) -> Result<String, String> {
    let lib_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.library_dir.clone()
    };
    let res = download_and_launch_self_update(&app, &url, expected_sha256.as_deref(), &lib_dir).await;
    if let Err(ref err) = res {
        report_rust_error("launcher.self_update", err, None);
    }
    res
}

#[tauri::command]
pub async fn run_diagnostics_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<DiagnosticReport, String> {
    let state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    tokio::task::spawn_blocking(move || run_health_diagnostics(&state))
        .await
        .map_err(|e| format!("Sağlık taraması tamamlanamadı: {e}"))
}

#[tauri::command]
pub async fn repair_vfs_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<(SyncResult, BootstrapResponse), String> {
    let _vfs_guard = lock_vfs_mutation().await;
    let mut state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let (sync, next_state, boot, env) = tokio::task::spawn_blocking(
        move || -> Result<(SyncResult, LauncherState, BootstrapResponse, CachedEnvSnapshot), String> {
            let sync = match repair_vfs_links(&mut state) {
                Ok(s) => s,
                Err(err) => {
                    report_rust_error("vfs.repair", &err, None);
                    return Err(err);
                }
            };
            let (boot, env) = build_bootstrap_response_for_state(state.clone());
            Ok((sync, state, boot, env))
        },
    )
    .await
    .map_err(|e| format!("VFS onarımı başarısız: {e}"))??;
    {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state = next_state;
        guard.env_cache = Some(env);
    }
    crate::telemetry::append_launcher_log(
        "INFO",
        "vfs.repair",
        &format!("ok deployed={} removed={}", sync.deployed_count, sync.removed_count),
    );
    Ok((sync, boot))
}

#[tauri::command]
pub async fn clear_fm_cache_cmd() -> Result<crate::diagnostics::CacheClearResult, String> {
    tokio::task::spawn_blocking(|| crate::diagnostics::clear_fm27_cache(is_fm_running()))
        .await
        .map_err(|e| format!("Önbellek temizleme görevi başarısız: {e}"))?
}

#[tauri::command]
pub async fn export_support_log_bundle_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<crate::diagnostics::SupportBundleResult, String> {
    let state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    let res = tokio::task::spawn_blocking(move || crate::diagnostics::export_support_log_bundle(&state))
        .await
        .map_err(|e| format!("Destek paketi oluşturulamadı: {e}"))?;
    if let Ok(ref bundle) = res {
        crate::telemetry::append_launcher_log(
            "INFO",
            "diagnostics.export_zip",
            &format!("ok files={} bytes={}", bundle.file_count, bundle.size_bytes),
        );
    }
    res
}

#[tauri::command]
pub async fn upload_diagnostics_telemetry_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<String, String> {
    let state = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.clone()
    };
    crate::diagnostics::upload_diagnostics_snapshot_now(&state).await
}

#[tauri::command]
pub fn get_legal_docs_cmd() -> serde_json::Value {
    read_legal_bundle()
}

#[tauri::command]
pub async fn save_settings_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    mut settings: LauncherSettings,
) -> Result<BootstrapResponse, String> {
    settings.api_base_url = crate::security::validate_trusted_api_base_url(&settings.api_base_url)?;
    settings.download_limit_mbps = settings.download_limit_mbps.min(10_000);
    let norm_lang = settings.language.trim().to_ascii_lowercase();
    settings.language = match norm_lang.as_str() {
        "tr" | "en" | "ar" | "pt" | "es" | "fr" | "de" | "id" | "it" | "pl" | "ja" => norm_lang,
        _ => "tr".into(),
    };
    settings.theme = "dark".into();
    let state_snapshot = {
        let mut guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings = settings;
        guard.state.save()?;
        guard.state.clone()
    };
    let (boot, env) = tokio::task::spawn_blocking(move || {
        if !state_snapshot.game_dir.trim().is_empty() && !is_fm_running() {
            let _ = crate::bepinex::set_bepinex_console_visibility(
                Path::new(&state_snapshot.game_dir),
                state_snapshot.settings.hide_bepinex_console,
            );
        }
        build_bootstrap_response_for_state(state_snapshot)
    })
    .await
    .map_err(|e| format!("Ayarlar kaydedilemedi: {e}"))?;
    if let Ok(mut guard) = ctx.lock() {
        guard.env_cache = Some(env);
    }
    Ok(boot)
}

#[tauri::command]
pub async fn fetch_showcase_cmd() -> Option<crate::showcase::ShowcaseManifest> {
    crate::showcase::fetch_remote_showcase().await
}

#[tauri::command]
pub async fn fetch_news_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<serde_json::Value, String> {
    let api_base = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.settings.api_base_url.clone()
    };
    if let Ok(safe_base) = crate::security::validate_trusted_api_base_url(&api_base) {
        let client = crate::security::build_resilient_http_client(6, None, Some(8))?;
        let url = format!("{}/api/v1/news", safe_base.trim_end_matches('/'));
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    return Ok(val);
                }
            }
        }
    }
    Ok(serde_json::json!({
        "items": [
            {
                "slug": "turkce-spiker-v5-3-0",
                "title": "FM27 Türkçe Canlı Spiker Yayında",
                "summary": "Tek Spiker (Yalçın) / Çift Kabin (Nihat Kahveci) canlı kontrolü, 4.326 mastered ses klibi ve 781 futbolcu ismi.",
                "publishedAt": "2026-12-10"
            },
            {
                "slug": "fmredux-launcher-v0-3-0",
                "title": "FMRedux Launcher v0.3.0 — Güvenlik & Sıfırdan Kurulum Hazırlığı",
                "summary": "Strict CSP, imza/hash doğrulamalı kurulum, performans profilleri, saf Rust Real Name Fix ve FM24 Edition Skin VFS desteği.",
                "publishedAt": "2026-12-10"
            }
        ]
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtrasStatus {
    pub performance_profile: String,
    pub nihat_freq: f32,
    pub real_name_fix_installed: bool,
}

#[tauri::command]
pub fn get_extras_status_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<ExtrasStatus, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        guard.state.game_dir.clone()
    };
    if game_dir.trim().is_empty() {
        return Ok(ExtrasStatus {
            performance_profile: "Standard".into(),
            nihat_freq: 1.0,
            real_name_fix_installed: false,
        });
    }
    let game_path = PathBuf::from(&game_dir);
    let cfg_dir = game_path.join("BepInEx").join("config");
    let b_cfg = cfg_dir.join("tr.fmredux.broadcastui.cfg");
    let s_cfg = cfg_dir.join("tr.fm27.turkishcommentary.cfg");

    let mut performance_profile = "Standard".to_string();
    if let Ok(doc) = read_cfg_file(&b_cfg) {
        if let Some(val) = doc
            .sections
            .iter()
            .flat_map(|s| s.entries.iter())
            .find(|e| e.key.eq_ignore_ascii_case("PerformanceMode"))
            .map(|e| e.value.trim().to_string())
        {
            if val.eq_ignore_ascii_case("Lite") {
                performance_profile = "Lite".into();
            } else if val.eq_ignore_ascii_case("Ultra") {
                performance_profile = "Ultra".into();
            } else {
                performance_profile = "Standard".into();
            }
        }
    }

    let mut nihat_freq = 1.0f32;
    if let Ok(doc) = read_cfg_file(&s_cfg) {
        if let Some(val) = doc
            .sections
            .iter()
            .flat_map(|s| s.entries.iter())
            .find(|e| e.key.eq_ignore_ascii_case("NihatFrequency"))
            .and_then(|e| e.value.trim().parse::<f32>().ok())
        {
            nihat_freq = val.clamp(0.0, 2.0);
        }
    }

    Ok(ExtrasStatus {
        performance_profile,
        nihat_freq,
        real_name_fix_installed: real_name_fix_status(&game_path),
    })
}

fn upsert_cfg_key(cfg_path: &Path, section: &str, key: &str, value: &str) -> Result<(), String> {
    let mut updates = HashMap::new();
    updates.insert((section.to_string(), key.to_string()), value.to_string());
    save_cfg_file(cfg_path, &updates)?;
    Ok(())
}

#[tauri::command]
pub fn apply_performance_profile_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    profile: String,
) -> Result<String, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        if guard.state.game_dir.trim().is_empty() {
            return Err("FM27 klasörü ayarlı değil".to_string());
        }
        guard.state.game_dir.clone()
    };
    let cfg_dir = PathBuf::from(&game_dir).join("BepInEx").join("config");
    let b_cfg = cfg_dir.join("tr.fmredux.broadcastui.cfg");
    let s_cfg = cfg_dir.join("tr.fm27.turkishcommentary.cfg");

    let norm = match profile.to_lowercase().as_str() {
        "lite" => {
            upsert_cfg_key(&b_cfg, "General", "PerformanceMode", "Lite")?;
            let mut s_upd = HashMap::new();
            s_upd.insert(
                ("BroadcastIntro".into(), "EnableBumperVideo".into()),
                "false".into(),
            );
            s_upd.insert(("BroadcastIntro".into(), "IntroMode".into()), "Quick".into());
            save_cfg_file(&s_cfg, &s_upd)?;
            "Lite (Düşük PC — Hafif Canlı Skorbord)"
        }
        "standard" => {
            upsert_cfg_key(&b_cfg, "General", "PerformanceMode", "Standard")?;
            let mut s_upd = HashMap::new();
            s_upd.insert(
                ("BroadcastIntro".into(), "EnableBumperVideo".into()),
                "true".into(),
            );
            s_upd.insert(("BroadcastIntro".into(), "IntroMode".into()), "Full".into());
            save_cfg_file(&s_cfg, &s_upd)?;
            "Standart (1080p Dengeli)"
        }
        _ => {
            upsert_cfg_key(&b_cfg, "General", "PerformanceMode", "Ultra")?;
            let mut s_upd = HashMap::new();
            s_upd.insert(
                ("BroadcastIntro".into(), "EnableBumperVideo".into()),
                "true".into(),
            );
            s_upd.insert(("BroadcastIntro".into(), "IntroMode".into()), "Full".into());
            save_cfg_file(&s_cfg, &s_upd)?;
            "Ultra (4K 18-Kart Tam TV Yayını)"
        }
    };
    Ok(format!("Performans profili uygulandı: {}", norm))
}

#[tauri::command]
pub fn set_commentator_mode_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    nihat_freq: f32,
) -> Result<String, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        if guard.state.game_dir.trim().is_empty() {
            return Err("FM27 klasörü ayarlı değil".to_string());
        }
        guard.state.game_dir.clone()
    };
    let s_cfg = PathBuf::from(&game_dir)
        .join("BepInEx")
        .join("config")
        .join("tr.fm27.turkishcommentary.cfg");
    let clamped = nihat_freq.clamp(0.0, 2.0);
    upsert_cfg_key(&s_cfg, "Playback", "NihatFrequency", &format!("{}", clamped))?;
    let label = if clamped < 0.05 {
        "Tek Spiker (Sadece Yalçın Çetin)"
    } else if clamped < 0.75 {
        "Az Yorumcu (0.5x)"
    } else if clamped < 1.5 {
        "Normal Çift Kabin (1.0x)"
    } else {
        "Bol Yorumcu (2.0x)"
    };
    Ok(format!("Spiker kabin modu güncellendi: {}", label))
}

#[tauri::command]
pub fn get_real_name_fix_status_cmd(ctx: State<'_, Mutex<AppContext>>) -> Result<bool, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        if guard.state.game_dir.trim().is_empty() {
            return Ok(false);
        }
        guard.state.game_dir.clone()
    };
    Ok(real_name_fix_status(Path::new(&game_dir)))
}

#[tauri::command]
pub async fn toggle_real_name_fix_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    enable: bool,
) -> Result<String, String> {
    let game_dir = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        if guard.state.game_dir.trim().is_empty() {
            return Err("FM27 klasörü ayarlı değil".to_string());
        }
        guard.state.game_dir.clone()
    };
    tokio::task::spawn_blocking(move || {
        apply_real_name_fix(Path::new(&game_dir), enable, is_fm_running())
    })
    .await
    .map_err(|e| format!("Real Name Fix görevi başarısız: {e}"))?
}

fn copy_dir_recursive_safe(src: &Path, dst: &Path) -> Result<usize, String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            count += copy_dir_recursive_safe(&entry.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

#[tauri::command]
pub async fn inspect_local_mod_cmd(source_path: String) -> Result<LocalModInspection, String> {
    tokio::task::spawn_blocking(move || inspect_local_mod_source(Path::new(&source_path)))
        .await
        .map_err(|e| format!("Yerel mod inceleme görevi başarısız: {e}"))?
}

fn install_graphics_pack_sync(
    source_path: &str,
    pack_type: &str,
    docs_dir: PathBuf,
) -> Result<String, String> {
    let src = PathBuf::from(source_path);
    if !src.exists() {
        return Err("Seçilen kaynak klasör veya ZIP bulunamadı.".to_string());
    }
    let sub = match pack_type.to_lowercase().as_str() {
        "kits" => "kits",
        "faces" => "faces",
        "logos" => "logos",
        _ => "custom",
    };
    let dest = docs_dir.join("graphics").join(sub);
    fs::create_dir_all(&dest).map_err(|e| {
        if matches!(e.raw_os_error(), Some(2) | Some(5)) {
            format!(
                "Hedef klasör oluşturulamadı: {e} — Windows Güvenliği (Denetimli Klasör Erişimi / Fidye Yazılımı Koruması) veya antivirüs Belgeler klasörüne yazmayı engelliyor olabilir; FMReduxLauncher.exe'ye izin verip tekrar deneyin."
            )
        } else {
            format!("Hedef klasör oluşturulamadı: {e}")
        }
    })?;

    if src.is_dir() {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.contains("..") && !n.contains('/') && !n.contains('\\'))
            .unwrap_or(sub);
        let target = dest.join(name);
        let copied = copy_dir_recursive_safe(&src, &target)?;
        let has_cfg = target.join("config.xml").exists();
        Ok(format!(
            "Grafik paketi kuruldu ({} dosya -> graphics/{}/{}) | config.xml: {}",
            copied,
            sub,
            name,
            if has_cfg { "OK" } else { "Alt klasörlerde kontrol ediniz" }
        ))
    } else {
        let mut archive = crate::security::open_zip_archive_checked(&src)?;
        let mut has_root_files = false;
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                if !entry.is_dir() {
                    let norm = entry.name().replace('\\', "/");
                    if !norm.trim_start_matches('/').contains('/') {
                        has_root_files = true;
                        break;
                    }
                }
            }
        }
        drop(archive);

        let target_dir = if has_root_files {
            let stem = src
                .file_stem()
                .and_then(|n| n.to_str())
                .filter(|n| !n.contains("..") && !n.contains('/') && !n.contains('\\'))
                .unwrap_or(sub);
            dest.join(stem)
        } else {
            dest.clone()
        };
        let file = fs::File::open(&src).map_err(|e| format!("ZIP açılamadı: {e}"))?;
        let extracted =
            extract_zip_safely(file, &target_dir, ZipExtractLimits::default(), None)?;
        let rel_label = target_dir
            .strip_prefix(&docs_dir)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| format!("graphics/{sub}"));
        Ok(format!(
            "ZIP grafik paketi güvenli olarak açıldı ({} dosya -> {})",
            extracted, rel_label
        ))
    }
}

#[tauri::command]
pub async fn install_graphics_pack_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    source_path: String,
    pack_type: String,
) -> Result<String, String> {
    let (api_base, install_id, docs_dir) = {
        let guard = ctx.lock().map_err(|_| "State lock hatası")?;
        (
            guard.state.settings.api_base_url.clone(),
            guard.state.install_id.clone(),
            guard.state.effective_fm_docs_dir(),
        )
    };
    let pt = pack_type.clone();
    let res = tokio::task::spawn_blocking(move || {
        install_graphics_pack_sync(&source_path, &pack_type, docs_dir)
    })
    .await
    .map_err(|e| format!("Grafik kurulum görevi başarısız: {e}"))?;
    match &res {
        Ok(_) => {
            report_usage_event(
                &api_base,
                &install_id,
                "mod_install_ok",
                serde_json::json!({
                    "modId": format!("graphics.{pt}"),
                    "source": "graphics",
                }),
            );
        }
        Err(err) => {
            report_rust_error(&format!("mod.install_graphics:{pt}"), err, None);
        }
    }
    res
}

#[tauri::command]
pub fn report_telemetry_error_cmd(action: String, message: String, stack: Option<String>) {
    report_frontend_error(&action, &message, stack.as_deref());
}

#[tauri::command]
pub fn get_manager_photo_state_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<crate::manager_photo::ManagerPhotoState, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    Ok(crate::manager_photo::get_state(&guard.state))
}

#[tauri::command]
pub fn upload_manager_photo_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    source_path: String,
) -> Result<crate::manager_photo::ManagerPhotoState, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::manager_photo::upload_photo(&guard.state, &source_path)
}

#[tauri::command]
pub fn save_manager_photo_settings_cmd(
    ctx: State<'_, Mutex<AppContext>>,
    enabled: bool,
    custom_name: String,
    sync_game_faces: bool,
    manual_uid: u32,
) -> Result<crate::manager_photo::ManagerPhotoState, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::manager_photo::save_settings(
        &guard.state,
        enabled,
        custom_name,
        sync_game_faces,
        manual_uid,
    )
}

#[tauri::command]
pub fn remove_manager_photo_cmd(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<crate::manager_photo::ManagerPhotoState, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::manager_photo::remove_photo(&guard.state)
}

#[tauri::command]
pub fn get_stadium_mappings(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<crate::stadium_mappings::StadiumMappingsResponse, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::stadium_mappings::load_stadium_mappings_for_game_dir(&guard.state.game_dir)
}

#[tauri::command]
pub fn save_stadium_mappings(
    ctx: State<'_, Mutex<AppContext>>,
    mappings: crate::stadium_mappings::CustomStadiumMappings,
) -> Result<crate::stadium_mappings::StadiumMappingsResponse, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::stadium_mappings::save_stadium_mappings_for_game_dir(&guard.state.game_dir, mappings)
}

#[tauri::command]
pub fn reset_stadium_mappings(
    ctx: State<'_, Mutex<AppContext>>,
) -> Result<crate::stadium_mappings::StadiumMappingsResponse, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::stadium_mappings::reset_stadium_mappings_for_game_dir(&guard.state.game_dir)
}

#[tauri::command]
pub fn set_external_stadium_priority(
    ctx: State<'_, Mutex<AppContext>>,
    priority: String,
) -> Result<crate::stadium_mappings::StadiumMappingsResponse, String> {
    let guard = ctx.lock().map_err(|_| "State lock hatası")?;
    crate::stadium_mappings::set_external_stadium_priority_for_game_dir(
        &guard.state.game_dir,
        &priority,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_malicious_profile_create_and_import_fuzzing() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);

        // Blank / overly long names rejected
        assert!(create_profile_inner(&mut st, "   ", false).is_err());
        assert!(create_profile_inner(&mut st, &"a".repeat(61), false).is_err());

        // Oversized & unprefixed imports rejected
        assert!(import_profile_inner(&mut st, "BAD:123").is_err());
        assert!(import_profile_inner(&mut st, &format!("FMREDUX-PROF:{}", "A".repeat(17_000))).is_err());

        // Valid import filters out unsafe mod IDs while keeping valid ones
        let payload = serde_json::json!({
            "name": "   Fener Kariyer   ",
            "enabledMods": ["fmredux.turkce-spiker", "../evil.mod", "fmredux.turkce-spiker"]
        });
        let code = format!(
            "FMREDUX-PROF:{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap())
        );
        import_profile_inner(&mut st, &code).unwrap();
        let added = st.profiles.last().unwrap();
        assert_eq!(added.name, "Fener Kariyer");
        assert_eq!(added.enabled_mods, vec!["fmredux.turkce-spiker".to_string()]);
    }

    #[test]
    fn switch_profile_restores_state_if_sync_fails() {
        let tmp = tempdir().unwrap();
        let missing_game = tmp.path().join("DOES_NOT_EXIST_FM27");
        let lib = tmp.path().join("Lib");
        let mut st = LauncherState::new_default(&missing_game, &lib);
        assert_eq!(st.active_profile_id, "default-superlig");
        // Seed a non-$docs (game-dir) active link so sync_active_profile requires FM27 game_dir
        st.active_links.push(crate::state::DeployedLink {
            mod_id: "fmredux.test-bepinex".into(),
            version: "1.0.0".into(),
            target_rel: "BepInEx/plugins/Test/test.dll".into(),
            source_abs: "unused".into(),
            method: crate::state::LinkMethod::Hardlink,
            backed_up_original: false,
        });

        // Switch should fail cleanly because game dir is missing, AND revert active_profile_id
        assert!(switch_profile_inner(&mut st, "vanilla", false).is_err());
        assert_eq!(st.active_profile_id, "default-superlig");
    }

    #[tokio::test]
    async fn ensure_installed_mod_licenses_handles_offline_without_panicking() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        let mod_id = "fmredux.superlig-stadyum-3d";
        let pkg_dir = lib.join("packages").join(mod_id).join("5.3.0-beta.2");
        let deployed_dir = game.join("BepInEx").join("plugins").join("FMReduxStadiums");
        fs::create_dir_all(&pkg_dir).unwrap();
        fs::create_dir_all(&deployed_dir).unwrap();
        fs::write(pkg_dir.join("FMReduxStadiums.dll"), b"stub").unwrap();
        fs::write(deployed_dir.join("FMReduxStadiums.dll"), b"stub").unwrap();

        let manifest = crate::manifest::ModManifest {
            schema: 1,
            id: mod_id.into(),
            name: "FMRedux Stadiums".into(),
            summary: None,
            version: "5.3.0-beta.2".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Plugin,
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
            license: "Proprietary".into(),
            access: crate::manifest::AccessTier::EarlyAccess,
            contains_licensed_assets: false,
            executes_code: true,
            support_url: None,
            homepage_url: None,
            changelog: None,
            files: vec![],
            signature: None,
        };

        let mut st = LauncherState::new_default(&game, &lib);
        st.installed_mods.push(InstalledMod {
            id: mod_id.into(),
            name: "FMRedux Stadiums".into(),
            author: "FMRedux".into(),
            category: crate::manifest::ModCategory::Plugin,
            active_version: "5.3.0-beta.2".into(),
            versions: vec![crate::state::InstalledModVersion {
                version: "5.3.0-beta.2".into(),
                package_dir: pkg_dir.to_string_lossy().to_string(),
                manifest,
                trust: crate::manifest::TrustLevel::Verified,
                installed_at: Utc::now().to_rfc3339(),
            }],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec![],
        });
        if let Some(p) = st.profiles.iter_mut().find(|p| p.id == st.active_profile_id) {
            p.enabled_mods.push(mod_id.into());
        }
        st.active_links.push(crate::state::DeployedLink {
            mod_id: mod_id.into(),
            version: "5.3.0-beta.2".into(),
            target_rel: "BepInEx/plugins/FMReduxStadiums/FMReduxStadiums.dll".into(),
            source_abs: pkg_dir.join("FMReduxStadiums.dll").to_string_lossy().to_string(),
            method: crate::state::LinkMethod::Hardlink,
            backed_up_original: false,
        });

        let ctx_mutex = Mutex::new(AppContext {
            state: st,
            env_cache: None,
        });

        // Offline / logged-out with missing .fmredux.lic -> returns cleanly without panic
        let summary = ensure_installed_mod_licenses_inner(
            &ctx_mutex,
            LicenseEnsureScope::AllInstalled,
            false,
        )
        .await;
        assert_eq!(summary.checked_count, 1);
        assert!(!summary.wrote_any);
        assert!(!summary.warnings.is_empty());

        // SingleMod with non-licensed mod -> 0 checked, 0 warnings
        let skip = ensure_installed_mod_licenses_inner(
            &ctx_mutex,
            LicenseEnsureScope::SingleMod {
                mod_id: "fmredux.nonexistent".into(),
                slug_override: None,
                force: false,
            },
            false,
        )
        .await;
        assert_eq!(skip.checked_count, 0);
        assert!(skip.warnings.is_empty());
    }

    #[test]
    fn fast_bootstrap_reuses_valid_cache_and_invalidates_on_game_dir_change() {
        let tmp = tempdir().unwrap();
        let game1 = tmp.path().join("FM27_A");
        let game2 = tmp.path().join("FM27_B");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game1).unwrap();
        fs::create_dir_all(&game2).unwrap();
        let st1 = LauncherState::new_default(&game1, &lib);
        let sentinel_env = CachedEnvSnapshot {
            game_dir: st1.game_dir.clone(),
            library_dir: st1.library_dir.clone(),
            detected_games: vec![DetectedGame {
                name: "Football Manager 27".into(),
                fm_version: "27".into(),
                path: st1.game_dir.clone(),
                source: "sentinel".into(),
                app_id: None,
                build_hint: None,
                has_fm_exe: true,
            }],
            launchable_games: vec![],
            bepinex: inspect_bepinex(&game1),
            external_mods: vec![],
            captured_at: std::time::Instant::now(),
        };
        assert!(sentinel_env.is_valid_for(&st1));

        let (boot_hit, _) = build_fast_bootstrap_response(st1.clone(), Some(sentinel_env.clone()), Some(false));
        assert_eq!(boot_hit.detected_games.len(), 1);
        assert_eq!(boot_hit.detected_games[0].source, "sentinel");
        assert!(!boot_hit.fm_running);

        let st2 = LauncherState::new_default(&game2, &lib);
        assert!(!sentinel_env.is_valid_for(&st2));
    }
}
