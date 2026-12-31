use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

use crate::game_detect::is_fm_running;
use crate::installer::DownloadProgressEvent;
use crate::security::{ZipExtractLimits, atomic_write_bytes, extract_zip_safely};

const MAX_BEPINEX_DOWNLOAD_BYTES: u64 = 150 * 1024 * 1024;
static BEPINEX_INSTALL_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "macos")]
const MACOS_PATCHED_LIBDOBBY: &[u8] =
    include_bytes!("../resources/macos_bepinex/libdobby.dylib");
#[cfg(target_os = "macos")]
const MACOS_PATCHED_IL2CPP_INTEROP: &[u8] =
    include_bytes!("../resources/macos_bepinex/Il2CppInterop.Runtime.dll");

struct InFlightGuard;
impl Drop for InFlightGuard {
    fn drop(&mut self) {
        BEPINEX_INSTALL_IN_FLIGHT.store(false, Ordering::SeqCst);
    }
}

fn acquire_in_flight_guard() -> Result<InFlightGuard, String> {
    if BEPINEX_INSTALL_IN_FLIGHT
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("BepInEx kurulumu zaten devam ediyor, lütfen tamamlanmasını bekleyin.".into());
    }
    Ok(InFlightGuard)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BepInExStatus {
    pub installed: bool,
    pub core_ok: bool,
    pub dotnet_ok: bool,
    pub doorstop_ok: bool,
    pub doorstop_enabled: bool,
    pub il2cpp_target_ok: bool,
    pub proxy_type: Option<String>,
    pub proxy_conflict: bool,
    pub existing_plugins: Vec<String>,
    pub log_exists: bool,
    pub interop_ready: bool,
    pub version_hint: Option<String>,
}

fn parse_doorstop_ini(game_dir: &Path) -> (bool, bool, bool) {
    let ini_path = game_dir.join("doorstop_config.ini");
    if !ini_path.exists() {
        return (false, false, false);
    }
    let content = fs::read_to_string(&ini_path).unwrap_or_default();
    let mut enabled = false;
    let mut il2cpp_target = false;
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_ascii_lowercase();
            if key == "enabled" && val == "true" {
                enabled = true;
            } else if key == "target_assembly" && val.contains("bepinex.unity.il2cpp.dll") {
                il2cpp_target = true;
            }
        }
    }
    (true, enabled, il2cpp_target)
}

fn parse_run_bepinex_sh(game_dir: &Path) -> (bool, bool, bool) {
    let sh_path = game_dir.join("run_bepinex.sh");
    if !sh_path.exists() {
        return (false, false, false);
    }
    let content = fs::read_to_string(&sh_path).unwrap_or_default();
    let mut enabled = true;
    let mut il2cpp_target = false;
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some((k, v)) = lower.split_once('=') {
            let key = k.trim().trim_start_matches("export").trim();
            let val = v.trim().trim_matches(|c| c == '"' || c == '\'');
            if (key == "doorstop_enable" || key == "enabled") && (val == "false" || val == "0") {
                enabled = false;
            }
            if (key == "doorstop_target_assembly" || key == "target_assembly")
                && val.contains("bepinex.unity.il2cpp.dll")
            {
                il2cpp_target = true;
            }
        }
        if lower.contains("bepinex.unity.il2cpp.dll") {
            il2cpp_target = true;
        }
    }
    (true, enabled, il2cpp_target)
}

pub fn validate_safe_macos_app_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || !trimmed.to_ascii_lowercase().ends_with(".app")
    {
        return Err(format!("Geçersiz macOS uygulama paketi adı: {name}"));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'.' | b'_' | b'+' | b'-'))
    {
        return Err(format!(
            "Güvenlik reddi: macOS uygulama paketi adı izin verilmeyen karakterler içeriyor ({name})."
        ));
    }
    Ok(trimmed)
}

pub fn configure_macos_run_bepinex_sh(game_dir: &Path) -> Result<(), String> {
    let sh_path = game_dir.join("run_bepinex.sh");
    if !sh_path.exists() {
        return Err("run_bepinex.sh bulunamadı.".into());
    }
    let app_bundle = crate::game_detect::find_macos_fm_app(game_dir)
        .unwrap_or_else(|| game_dir.join("fm.app"));
    let app_name_owned = app_bundle
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "fm.app".to_string());
    let app_name = validate_safe_macos_app_name(&app_name_owned)?;
    let raw = fs::read_to_string(&sh_path).map_err(|e| format!("run_bepinex.sh okunamadı: {e}"))?;
    let normalized = raw.replace("\r\n", "\n");
    let mut out_lines: Vec<String> = Vec::new();
    let mut set_exec = false;
    let mut set_arch = false;
    for line in normalized.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('#') {
            if let Some((k, _)) = trimmed.split_once('=') {
                let key = k.trim();
                if key.eq_ignore_ascii_case("executable_name") {
                    out_lines.push(format!("executable_name=\"{app_name}\""));
                    set_exec = true;
                    continue;
                }
                if key.eq_ignore_ascii_case("archpreference") {
                    // BepInEx IL2CPP macOS ships x86_64 libcoreclr.dylib; force x86_64 so
                    // universal fm.app runs under Rosetta 2 on Apple Silicon without arch mismatch.
                    out_lines.push("archpreference=\"x86_64\"".to_string());
                    set_arch = true;
                    continue;
                }
                if key.eq_ignore_ascii_case("doorstop_enable") {
                    out_lines.push("doorstop_enable=\"TRUE\"".to_string());
                    continue;
                }
                if key.eq_ignore_ascii_case("enabled") {
                    out_lines.push("enabled=\"1\"".to_string());
                    continue;
                }
                if key == "dyld_library_path" && !line.contains("Contents/Frameworks") {
                    let indent_len = line.len() - line.trim_start().len();
                    let indent = &line[..indent_len];
                    out_lines.push(format!(
                        "{indent}dyld_library_path=\"${{doorstop_directory}}:${{BASEDIR}}/{app_name}/Contents/Frameworks:${{DYLD_LIBRARY_PATH}}\""
                    ));
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }
    if !set_exec {
        out_lines.push(format!("executable_name=\"{app_name}\""));
    }
    if !set_arch {
        out_lines.push("archpreference=\"x86_64\"".to_string());
    }
    let mut content = out_lines.join("\n");
    content.push('\n');
    atomic_write_bytes(&sh_path, content.as_bytes())?;

    // Ensure ScanMethodRefs = false in BepInEx.cfg (Pass16ScanMethodRefs throws on Mach-O universal binaries).
    ensure_macos_bepinex_cfg_compat(game_dir)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&sh_path)
            .map_err(|e| format!("run_bepinex.sh izinleri okunamadı: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&sh_path, perms)
            .map_err(|e| format!("run_bepinex.sh çalıştırma izni (chmod +x) verilemedi: {e}"))?;

        let dotnet_bin = game_dir.join("dotnet").join("dotnet");
        if dotnet_bin.is_file() {
            if let Ok(meta) = fs::metadata(&dotnet_bin) {
                let mut dp = meta.permissions();
                dp.set_mode(0o755);
                let _ = fs::set_permissions(&dotnet_bin, dp);
            }
        }

        // Create compatibility symlinks verified on real macOS Sequoia + FM27 + BepInEx 6 IL2CPP:
        // 1) <ExecName>_Data -> fm.app/Contents/Resources/Data (fixes gameDataPath null exception)
        // 2) GameAssembly.so & GameAssembly.dylib -> fm.app/Contents/Frameworks/GameAssembly.dylib
        //    (fixes Preloader.DllImportResolver and IL2CPPChainloader NativeLibrary.TryLoad)
        let contents_dir = app_bundle.join("Contents");
        let macos_dir = contents_dir.join("MacOS");
        let resources_data = contents_dir.join("Resources").join("Data");
        if resources_data.is_dir() {
            let exec_name = detect_macos_bundle_exec_name(&macos_dir)
                .unwrap_or_else(|| "Football Manager 27".to_string());
            let data_link_name = format!("{exec_name}_Data");
            let _ = create_or_replace_unix_symlink(&resources_data, &game_dir.join(&data_link_name));
            if macos_dir.is_dir() {
                let _ = create_or_replace_unix_symlink(&resources_data, &macos_dir.join(&data_link_name));
            }
        }

        let game_assembly = contents_dir.join("Frameworks").join("GameAssembly.dylib");
        if game_assembly.is_file() {
            // Link GameAssembly.dylib in game_dir (required by BepInEx Cpp2IL InteropManager,
            // which opens <GameRootPath>/GameAssembly.dylib directly from disk) AND GameAssembly.so
            // (used by Preloader.DllImportResolver). Keep Contents/MacOS free of duplicate .dylib.
            let _ = create_or_replace_unix_symlink(&game_assembly, &game_dir.join("GameAssembly.dylib"));
            let _ = create_or_replace_unix_symlink(&game_assembly, &game_dir.join("GameAssembly.so"));
            if macos_dir.is_dir() {
                let _ = create_or_replace_unix_symlink(&game_assembly, &macos_dir.join("GameAssembly.so"));
                let stale_macos_dylib = macos_dir.join("GameAssembly.dylib");
                if let Ok(meta) = fs::symlink_metadata(&stale_macos_dylib) {
                    if meta.file_type().is_symlink() {
                        let _ = fs::remove_file(&stale_macos_dylib);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        // Apply FMRedux-verified macOS Sequoia / Rosetta 2 runtime patches:
        // 1) libdobby.dylib: COW mach_vm_protect + sys_icache_invalidate + unified NearMemoryArena
        // 2) Il2CppInterop.Runtime.dll: null-safe ProcessModule fallback + Clang tail-jump resolver
        let core_dir = game_dir.join("BepInEx").join("core");
        if core_dir.is_dir() {
            let dobby_path = core_dir.join("libdobby.dylib");
            atomic_write_bytes(&dobby_path, MACOS_PATCHED_LIBDOBBY)?;
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = fs::metadata(&dobby_path) {
                    let mut p = meta.permissions();
                    p.set_mode(0o755);
                    let _ = fs::set_permissions(&dobby_path, p);
                }
            }
            let _ = std::process::Command::new("codesign")
                .args(["--force", "--sign", "-"])
                .arg(&dobby_path)
                .output();
            let interop_path = core_dir.join("Il2CppInterop.Runtime.dll");
            atomic_write_bytes(&interop_path, MACOS_PATCHED_IL2CPP_INTEROP)?;
        }

        for target in [
            game_dir.join("libdoorstop.dylib"),
            game_dir.join("BepInEx"),
            game_dir.join("dotnet"),
            sh_path,
        ] {
            if target.exists() {
                let _ = std::process::Command::new("xattr")
                    .arg("-cr")
                    .arg(&target)
                    .output();
            }
        }
    }

    Ok(())
}

fn ensure_macos_bepinex_cfg_compat(game_dir: &Path) -> Result<(), String> {
    let cfg_dir = game_dir.join("BepInEx").join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| format!("BepInEx/config oluşturulamadı: {e}"))?;
    let cfg_path = cfg_dir.join("BepInEx.cfg");
    if !cfg_path.exists() {
        let initial = "[IL2CPP]\nScanMethodRefs = false\n";
        atomic_write_bytes(&cfg_path, initial.as_bytes())?;
        return Ok(());
    }
    let raw = fs::read_to_string(&cfg_path).unwrap_or_default();
    let normalized = raw.replace("\r\n", "\n");
    let mut out_lines: Vec<String> = Vec::new();
    let mut replaced = false;
    let mut has_il2cpp_section = false;
    let mut in_il2cpp = false;
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_il2cpp && !replaced {
                out_lines.push("ScanMethodRefs = false".to_string());
                replaced = true;
            }
            in_il2cpp = trimmed.eq_ignore_ascii_case("[IL2CPP]");
            if in_il2cpp {
                has_il2cpp_section = true;
            }
        } else if in_il2cpp && !trimmed.starts_with('#') {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("ScanMethodRefs") {
                    out_lines.push("ScanMethodRefs = false".to_string());
                    replaced = true;
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }
    if !replaced {
        if !has_il2cpp_section {
            if !out_lines.is_empty() && !out_lines.last().map(|s| s.is_empty()).unwrap_or(true) {
                out_lines.push(String::new());
            }
            out_lines.push("[IL2CPP]".to_string());
        }
        out_lines.push("ScanMethodRefs = false".to_string());
    }
    let mut out = out_lines.join("\n");
    out.push('\n');
    atomic_write_bytes(&cfg_path, out.as_bytes())
}

#[cfg(unix)]
fn detect_macos_bundle_exec_name(macos_dir: &Path) -> Option<String> {
    let entries = fs::read_dir(macos_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || name.ends_with(".log")
            || name.ends_with(".dylib")
            || name.ends_with(".so")
            || name.ends_with("_Data")
        {
            continue;
        }
        return Some(name);
    }
    None
}

#[cfg(unix)]
fn create_or_replace_unix_symlink(target: &Path, link_path: &Path) -> std::io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(link_path) {
        if meta.file_type().is_symlink() || meta.is_file() {
            let _ = fs::remove_file(link_path);
        } else {
            return Ok(());
        }
    }
    std::os::unix::fs::symlink(target, link_path)
}

fn detect_bepinex_version_hint(game_dir: &Path) -> Option<String> {
    let log_path = game_dir.join("BepInEx").join("LogOutput.log");
    if let Ok(content) = fs::read_to_string(log_path) {
        for line in content.lines().take(12) {
            if let Some(pos) = line.find("BepInEx ") {
                let tail = line[pos..].trim();
                let ver: String = tail.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
                if !ver.is_empty() {
                    return Some(ver);
                }
            }
        }
    }
    let changelog = game_dir.join("changelog.txt");
    if let Ok(content) = fs::read_to_string(changelog) {
        for line in content.lines().take(6) {
            let t = line.trim();
            if !t.is_empty() && t.contains("6.0") {
                return Some(t.chars().take(40).collect());
            }
        }
    }
    None
}

pub fn inspect_bepinex(game_dir: &Path) -> BepInExStatus {
    let bep_dir = game_dir.join("BepInEx");
    let core_dir = bep_dir.join("core");
    let core_ok = core_dir.join("BepInEx.Core.dll").exists()
        || core_dir.join("BepInEx.Unity.IL2CPP.dll").exists();
    let dotnet_ok = game_dir.join("dotnet").is_dir();
    let has_winhttp = game_dir.join("winhttp.dll").exists();
    let has_version = game_dir.join("version.dll").exists();
    let has_dylib = game_dir.join("libdoorstop.dylib").exists()
        || game_dir.join("doorstop_libs").join("libdoorstop.dylib").exists();
    let (has_run_sh, sh_enabled, sh_il2cpp) = parse_run_bepinex_sh(game_dir);

    let (doorstop_ok, doorstop_enabled, il2cpp_target_ok, proxy_conflict, proxy_type, installed) =
        if !has_winhttp && !has_version && (has_dylib || has_run_sh) {
            let p_type = match (has_dylib, has_run_sh) {
                (true, true) => Some("libdoorstop.dylib + run_bepinex.sh".into()),
                (true, false) => Some("libdoorstop.dylib".into()),
                (false, true) => Some("run_bepinex.sh".into()),
                (false, false) => None,
            };
            let d_ok = has_dylib && has_run_sh;
            let il2cpp_ok = sh_il2cpp || core_dir.join("BepInEx.Unity.IL2CPP.dll").exists();
            let inst = core_ok && dotnet_ok && d_ok && sh_enabled;
            (d_ok, sh_enabled, il2cpp_ok, false, p_type, inst)
        } else {
            let (d_ok, d_enabled, il2cpp_ok) = parse_doorstop_ini(game_dir);
            let p_conflict = has_winhttp && has_version;
            let p_type = match (has_winhttp, has_version) {
                (true, true) => Some("winhttp.dll + version.dll (ÇAKIŞMA!)".into()),
                (true, false) => Some("winhttp.dll".into()),
                (false, true) => Some("version.dll".into()),
                (false, false) => None,
            };
            let inst = core_ok
                && dotnet_ok
                && d_ok
                && d_enabled
                && (has_winhttp || has_version)
                && !p_conflict;
            (d_ok, d_enabled, il2cpp_ok, p_conflict, p_type, inst)
        };

    let mut existing_plugins = Vec::new();
    let plugins_dir = bep_dir.join("plugins");
    if let Ok(entries) = fs::read_dir(&plugins_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            existing_plugins.push(name);
        }
    }
    existing_plugins.sort();

    let log_exists = bep_dir.join("LogOutput.log").exists();
    let interop_dir = bep_dir.join("interop");
    let interop_ready = fs::read_dir(&interop_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".dll")
        });
    let version_hint = if core_ok {
        detect_bepinex_version_hint(game_dir)
    } else {
        None
    };

    BepInExStatus {
        installed,
        core_ok,
        dotnet_ok,
        doorstop_ok,
        doorstop_enabled,
        il2cpp_target_ok,
        proxy_type,
        proxy_conflict,
        existing_plugins,
        log_exists,
        interop_ready,
        version_hint,
    }
}

fn validate_bepinex_entry(rel_str: &str) -> Result<(), String> {
    let lower = rel_str.to_ascii_lowercase();
    let allowed = lower.starts_with("bepinex/")
        || lower.starts_with("dotnet/")
        || lower.starts_with("doorstop_libs/")
        || lower == "doorstop_config.ini"
        || lower == "winhttp.dll"
        || lower == "version.dll"
        || lower == "libdoorstop.dylib"
        || lower == "run_bepinex.sh"
        || lower == ".doorstop_version"
        || lower == "changelog.txt"
        || lower == "readme.md";
    if !allowed {
        return Err(format!(
            "Güvenlik uyarısı: BepInEx arşivi izin verilmeyen dosya içeriyor ({rel_str})."
        ));
    }
    Ok(())
}

fn enable_doorstop_ini_inner(game_dir: &Path) -> Result<(), String> {
    let ini_path = game_dir.join("doorstop_config.ini");
    if !ini_path.exists() {
        return Err("doorstop_config.ini bulunamadı.".into());
    }
    let raw = fs::read_to_string(&ini_path).map_err(|e| format!("doorstop_config.ini okunamadı: {e}"))?;
    let mut lines: Vec<String> = Vec::new();
    let mut updated = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('#') && !trimmed.starts_with(';') {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("enabled") {
                    if !v.trim().eq_ignore_ascii_case("true") {
                        lines.push("enabled = true".to_string());
                    } else {
                        lines.push(line.to_string());
                    }
                    updated = true;
                    continue;
                }
            }
        }
        lines.push(line.to_string());
    }
    if !updated {
        lines.push("[General]".into());
        lines.push("enabled = true".into());
    }
    let mut content = lines.join("\r\n");
    content.push_str("\r\n");
    atomic_write_bytes(&ini_path, content.as_bytes())
}

pub fn ensure_doorstop_enabled(game_dir: &Path, fm_running: bool) -> Result<BepInExStatus, String> {
    if fm_running {
        return Err(
            "Football Manager şu an açık! Doorstop ayarı için lütfen önce oyunu kapatın."
                .into(),
        );
    }
    if game_dir.join("doorstop_config.ini").exists() {
        enable_doorstop_ini_inner(game_dir)?;
    } else if game_dir.join("run_bepinex.sh").exists() {
        configure_macos_run_bepinex_sh(game_dir)?;
    } else {
        return Err("doorstop_config.ini veya run_bepinex.sh bulunamadı.".into());
    }
    Ok(inspect_bepinex(game_dir))
}

pub fn fix_bepinex_proxy_conflict(
    game_dir: &Path,
    library_dir: &Path,
    fm_running: bool,
) -> Result<BepInExStatus, String> {
    if fm_running {
        return Err(
            "Football Manager şu an açık! Proxy onarımı için lütfen önce oyunu kapatın.".into(),
        );
    }
    let winhttp = game_dir.join("winhttp.dll");
    let version = game_dir.join("version.dll");
    if winhttp.exists() && version.exists() {
        let bak_dir = library_dir.join("backups").join("proxy_conflict");
        fs::create_dir_all(&bak_dir).map_err(|e| format!("Yedek klasörü açılamadı: {e}"))?;
        let bak_file = bak_dir.join("version.dll.bak");
        fs::copy(&version, &bak_file).map_err(|e| format!("version.dll yedeklenemedi: {e}"))?;
        fs::remove_file(&version).map_err(|e| format!("version.dll kaldırılamadı: {e}"))?;
    }
    Ok(inspect_bepinex(game_dir))
}

struct TempDirClean(Option<PathBuf>);
impl Drop for TempDirClean {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = fs::remove_dir_all(p);
        }
    }
}

pub fn extract_bepinex_archive<R: Read + Seek>(
    game_dir: &Path,
    reader: R,
) -> Result<BepInExStatus, String> {
    extract_bepinex_archive_with_fm_check(game_dir, reader, is_fm_running())
}

pub fn extract_bepinex_archive_with_fm_check<R: Read + Seek>(
    game_dir: &Path,
    reader: R,
    fm_running: bool,
) -> Result<BepInExStatus, String> {
    if fm_running {
        return Err(
            "Football Manager şu an açık! BepInEx kurulumu için lütfen önce oyunu kapatın."
                .into(),
        );
    }
    if game_dir.as_os_str().is_empty() || !game_dir.exists() {
        return Err("Oyun klasörü bulunamadı.".into());
    }
    let limits = ZipExtractLimits {
        max_files: 5_000,
        max_single_file_bytes: 128 * 1024 * 1024,
        max_total_bytes: 512 * 1024 * 1024,
    };

    // Extract to temporary sibling directory first so wrapper directories are handled cleanly
    // and disallowed entries abort before mutating game_dir.
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_stage = game_dir.join(format!(".fmredux_bep_stage_{}_{}", std::process::id(), seq));
    let _guard = TempDirClean(Some(tmp_stage.clone()));
    if tmp_stage.exists() {
        let _ = fs::remove_dir_all(&tmp_stage);
    }
    extract_zip_safely(reader, &tmp_stage, limits, None)?;

    // Determine effective root (direct or single wrapper folder like BepInEx-Unity.IL2CPP-win-x64/)
    let has_bep_markers = |p: &Path| {
        p.join("BepInEx").is_dir()
            || p.join("doorstop_config.ini").exists()
            || p.join("run_bepinex.sh").exists()
    };
    let source_root = if has_bep_markers(&tmp_stage) {
        tmp_stage.clone()
    } else {
        let dirs: Vec<PathBuf> = fs::read_dir(&tmp_stage)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if dirs.len() == 1 && has_bep_markers(&dirs[0]) {
            dirs[0].clone()
        } else {
            tmp_stage.clone()
        }
    };

    // Validate all staged files against strict BepInEx whitelist before touching game_dir
    let mut staged_files: Vec<(PathBuf, String)> = Vec::new();
    for entry in WalkDir::new(&source_root).into_iter().filter_map(|e| e.ok()) {
        if entry.path_is_symlink() || !entry.file_type().is_file() {
            continue;
        }
        let abs = entry.path().to_path_buf();
        let rel = abs.strip_prefix(&source_root).map_err(|e| e.to_string())?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        validate_bepinex_entry(&rel_str)?;
        staged_files.push((abs, rel_str));
    }

    if staged_files.is_empty() {
        return Err("BepInEx arşivi boş veya geçersiz.".into());
    }

    for (src, rel_str) in staged_files {
        let dst = game_dir.join(rel_str.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
        }
        fs::copy(&src, &dst).map_err(|e| format!("Dosya kopyalanamadı ({rel_str}): {e}"))?;
    }

    fs::create_dir_all(game_dir.join("BepInEx").join("plugins"))
        .map_err(|e| format!("plugins klasörü oluşturulamadı: {e}"))?;
    fs::create_dir_all(game_dir.join("BepInEx").join("config"))
        .map_err(|e| format!("config klasörü oluşturulamadı: {e}"))?;
    if game_dir.join("doorstop_config.ini").exists() {
        let _ = enable_doorstop_ini_inner(game_dir);
    }
    if game_dir.join("run_bepinex.sh").exists() {
        configure_macos_run_bepinex_sh(game_dir)?;
    }
    let _ = set_bepinex_console_visibility(game_dir, true);

    Ok(inspect_bepinex(game_dir))
}

pub fn install_bepinex_from_zip(game_dir: &Path, zip_path: &Path) -> Result<BepInExStatus, String> {
    let file = File::open(zip_path).map_err(|e| format!("BepInEx zip açılamadı: {e}"))?;
    extract_bepinex_archive(game_dir, file)
}

pub fn pick_bepinex_download_url(page_html: &str, target_os: &str) -> Option<String> {
    let patterns: &[&str] = if target_os.eq_ignore_ascii_case("macos") {
        &[
            "BepInEx-Unity.IL2CPP-macos-universal",
            "BepInEx-Unity.IL2CPP-macos-x64",
        ]
    } else {
        &["BepInEx-Unity.IL2CPP-win-x64"]
    };

    for pat in patterns {
        for token in page_html.split('"') {
            if token.contains(pat) && token.ends_with(".zip") {
                let candidate = if token.starts_with("https://") {
                    token.to_string()
                } else if token.starts_with('/') {
                    format!("https://builds.bepinex.dev{token}")
                } else {
                    continue;
                };
                if candidate.starts_with("https://builds.bepinex.dev/") {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub async fn resolve_latest_bepinex_be_url(client: &reqwest::Client) -> Result<String, String> {
    let page = client
        .get("https://builds.bepinex.dev/projects/bepinex_be")
        .send()
        .await
        .map_err(|e| format!("BepInEx sunucusuna ulaşılamadı: {e}"))?
        .text()
        .await
        .map_err(|e| format!("BepInEx yanıtı okunamadı: {e}"))?;

    if let Some(url) = pick_bepinex_download_url(&page, std::env::consts::OS) {
        return Ok(url);
    }

    Err(
        "Otomatik BepInEx indirme bağlantısı çözümlenemedi. Ayarlardan yerel BepInEx .zip seçebilirsiniz."
            .into(),
    )
}

struct BepProgressFinishGuard<'a> {
    app: Option<&'a AppHandle>,
}

impl Drop for BepProgressFinishGuard<'_> {
    fn drop(&mut self) {
        if let Some(a) = self.app {
            let _ = a.emit(
                "download-progress",
                DownloadProgressEvent {
                    mod_id: "bepinex.core".into(),
                    downloaded: 0,
                    total: 0,
                    percent: 100.0,
                    speed_mbps: 0.0,
                    stage: "done".into(),
                    speed_limited: false,
                },
            );
        }
    }
}

pub async fn install_bepinex_online(
    app: Option<&AppHandle>,
    game_dir: &Path,
) -> Result<BepInExStatus, String> {
    if is_fm_running() {
        return Err(
            "Football Manager şu an açık! BepInEx kurulumu için lütfen önce oyunu kapatın."
                .into(),
        );
    }
    if game_dir.as_os_str().is_empty() || !game_dir.exists() {
        return Err("Oyun klasörü bulunamadı. Önce Ayarlar'dan FM27 klasörünü seçin.".into());
    }
    let _in_flight = acquire_in_flight_guard()?;
    let _progress_guard = BepProgressFinishGuard { app };

    let client = crate::security::build_resilient_http_client(25, Some(45), None)?;

    // Prefer our Cloudflare R2 edge mirror if available, seamlessly falling back to builds.bepinex.dev
    #[cfg(target_os = "macos")]
    let cdn_mirror = "https://cdn.fmredux.com/runtime/BepInEx-Unity.IL2CPP-macos-x64.zip";
    #[cfg(not(target_os = "macos"))]
    let cdn_mirror = "https://cdn.fmredux.com/runtime/BepInEx-Unity.IL2CPP-win-x64.zip";
    let url = match client.head(cdn_mirror).send().await {
        Ok(r) if r.status().is_success() => cdn_mirror.to_string(),
        _ => resolve_latest_bepinex_be_url(&client).await?,
    };
    let mut last_err = String::new();

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_zip = std::env::temp_dir().join(format!(
        "fmredux_bepinex_{}_{}.zip.part",
        std::process::id(),
        seq
    ));
    let mut downloaded: u64 = 0;
    let mut total: u64 = 0;
    let started = std::time::Instant::now();
    let mut last_emit = std::time::Instant::now();

    const MAX_ATTEMPTS: u8 = 6;
    for attempt in 1..=MAX_ATTEMPTS {
        let mut req = client.get(&url);
        if downloaded > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={downloaded}-"));
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = crate::security::format_network_error("BepInEx indirilemedi", &e);
                if attempt < MAX_ATTEMPTS {
                    tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(4))).await;
                    continue;
                }
                let _ = fs::remove_file(&tmp_zip);
                return Err(last_err);
            }
        };
        let status = resp.status();
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && total > 0 && downloaded >= total {
            break;
        }
        if !status.is_success() {
            last_err = format!("BepInEx sunucusu HTTP {} döndü", status);
            if attempt < MAX_ATTEMPTS {
                tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(4))).await;
                continue;
            }
            let _ = fs::remove_file(&tmp_zip);
            return Err(last_err);
        }

        let is_partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
        if is_partial {
            if total == 0 {
                total = downloaded + resp.content_length().unwrap_or(0);
            }
        } else {
            downloaded = 0;
            total = resp.content_length().unwrap_or(0);
        }
        if total > MAX_BEPINEX_DOWNLOAD_BYTES {
            let _ = fs::remove_file(&tmp_zip);
            return Err("BepInEx arşivi beklenen boyut sınırını aşıyor.".into());
        }

        let mut file = if is_partial && downloaded > 0 {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&tmp_zip)
                .map_err(|e| format!("Geçici dosya açılamadı: {e}"))?
        } else {
            File::create(&tmp_zip).map_err(|e| format!("Geçici dosya açılamadı: {e}"))?
        };
        let mut stream = resp.bytes_stream();
        let mut stream_err: Option<String> = None;

        while let Some(chunk) = stream.next().await {
            let data = match chunk {
                Ok(d) => d,
                Err(e) => {
                    stream_err = Some(crate::security::format_network_error(
                        "BepInEx indirme akışı kesildi",
                        &e,
                    ));
                    break;
                }
            };
            downloaded = downloaded.saturating_add(data.len() as u64);
            if downloaded > MAX_BEPINEX_DOWNLOAD_BYTES {
                drop(file);
                let _ = fs::remove_file(&tmp_zip);
                return Err("BepInEx arşivi güvenlik boyut sınırını aştı.".into());
            }
            if let Err(e) = file.write_all(&data) {
                drop(file);
                let _ = fs::remove_file(&tmp_zip);
                return Err(e.to_string());
            }
            if let Some(a) = app {
                if last_emit.elapsed().as_millis() >= 120 || (total > 0 && downloaded == total) {
                    let secs = started.elapsed().as_secs_f64().max(0.05);
                    let mbps = (downloaded as f64 / (1024.0 * 1024.0)) / secs;
                    let pct = if total > 0 {
                        (downloaded as f64 / total as f64) * 100.0
                    } else {
                        0.0
                    };
                    let _ = a.emit(
                        "download-progress",
                        DownloadProgressEvent {
                            mod_id: "bepinex.core".into(),
                            downloaded,
                            total,
                            percent: pct,
                            speed_mbps: mbps,
                            stage: "downloading".into(),
                            speed_limited: false,
                        },
                    );
                    last_emit = std::time::Instant::now();
                }
            }
        }

        if let Err(e) = file.flush().and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&tmp_zip);
            return Err(format!("BepInEx dosyası diske yazılamadı: {e}"));
        }
        drop(file);

        if let Some(err) = stream_err {
            last_err = err;
            if attempt < MAX_ATTEMPTS {
                tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(4))).await;
                continue;
            }
            let _ = fs::remove_file(&tmp_zip);
            return Err(last_err);
        }

        if downloaded < 1024 || (total > 0 && downloaded != total) {
            last_err = format!(
                "BepInEx indirmesi eksik tamamlandı ({downloaded}/{total} bayt). İnternet bağlantınızı kontrol edip tekrar deneyin."
            );
            if attempt < MAX_ATTEMPTS {
                tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(4))).await;
                continue;
            }
            let _ = fs::remove_file(&tmp_zip);
            return Err(last_err);
        }

        let archive_ok = File::open(&tmp_zip)
            .ok()
            .and_then(|f| zip::ZipArchive::new(f).ok())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if !archive_ok {
            let _ = fs::remove_file(&tmp_zip);
            downloaded = 0;
            last_err = "BepInEx arşivi doğrulamadan geçemedi (bozuk veya eksik ZIP). İnternet bağlantınızı kontrol edip tekrar deneyin.".into();
            if attempt < MAX_ATTEMPTS {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                continue;
            }
            return Err(last_err);
        }

        if let Some(a) = app {
            let _ = a.emit(
                "download-progress",
                DownloadProgressEvent {
                    mod_id: "bepinex.core".into(),
                    downloaded: 0,
                    total: 0,
                    percent: 100.0,
                    speed_mbps: 0.0,
                    stage: "installing".into(),
                    speed_limited: false,
                },
            );
        }

        let gdir = game_dir.to_path_buf();
        let tmp_clone = tmp_zip.clone();
        let res = tokio::task::spawn_blocking(move || install_bepinex_from_zip(&gdir, &tmp_clone))
            .await
            .map_err(|e| format!("BepInEx kurulum görevi başarısız: {e}"));
        let _ = fs::remove_file(&tmp_zip);
        match res? {
            Ok(status) => return Ok(status),
            Err(err) => {
                downloaded = 0;
                last_err = err;
                if attempt < MAX_ATTEMPTS {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    continue;
                }
                return Err(last_err);
            }
        }
    }

    Err(if last_err.is_empty() {
        "BepInEx çevrimiçi kurulumu tamamlanamadı.".into()
    } else {
        last_err
    })
}

pub fn set_bepinex_console_visibility(game_dir: &Path, hide_console: bool) -> Result<(), String> {
    if game_dir.as_os_str().is_empty() || !game_dir.join("BepInEx").is_dir() {
        return Ok(());
    }
    let cfg_dir = game_dir.join("BepInEx").join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| format!("BepInEx/config klasörü açılamadı: {e}"))?;
    let cfg_path = cfg_dir.join("BepInEx.cfg");
    let target_val = if hide_console { "false" } else { "true" };

    #[cfg(unix)]
    let eol = "\n";
    #[cfg(not(unix))]
    let eol = "\r\n";

    if !cfg_path.exists() {
        let content = format!("[Logging.Console]{eol}Enabled = {target_val}{eol}");
        atomic_write_bytes(&cfg_path, content.as_bytes())?;
        #[cfg(target_os = "macos")]
        {
            let _ = ensure_macos_bepinex_cfg_compat(game_dir);
        }
        return Ok(());
    }

    let raw = fs::read_to_string(&cfg_path).map_err(|e| format!("BepInEx.cfg okunamadı: {e}"))?;
    let mut out_lines: Vec<String> = Vec::new();
    let mut current_section = String::new();
    let mut found_console_section = false;
    let mut updated_enabled_in_console = false;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if current_section.eq_ignore_ascii_case("Logging.Console") && !updated_enabled_in_console {
                out_lines.push(format!("Enabled = {target_val}"));
                updated_enabled_in_console = true;
            }
            let sec = trimmed[1..trimmed.len() - 1].trim();
            current_section = sec.to_string();
            if current_section.eq_ignore_ascii_case("Logging.Console") {
                found_console_section = true;
            }
            out_lines.push(raw_line.to_string());
            continue;
        }

        if current_section.eq_ignore_ascii_case("Logging.Console")
            && !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
        {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("Enabled") {
                    out_lines.push(format!("Enabled = {target_val}"));
                    updated_enabled_in_console = true;
                    continue;
                }
            }
        }
        out_lines.push(raw_line.to_string());
    }

    if current_section.eq_ignore_ascii_case("Logging.Console") && !updated_enabled_in_console {
        out_lines.push(format!("Enabled = {target_val}"));
        updated_enabled_in_console = true;
    }

    if !found_console_section {
        if out_lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
            out_lines.push(String::new());
        }
        out_lines.push("[Logging.Console]".to_string());
        out_lines.push(format!("Enabled = {target_val}"));
    } else if !updated_enabled_in_console {
        out_lines.push(format!("Enabled = {target_val}"));
    }

    let mut content = out_lines.join(eol);
    content.push_str(eol);
    atomic_write_bytes(&cfg_path, content.as_bytes())?;
    #[cfg(target_os = "macos")]
    {
        let _ = ensure_macos_bepinex_cfg_compat(game_dir);
    }
    Ok(())
}

pub fn read_bepinex_log(game_dir: &Path, tail_lines: usize) -> Result<String, String> {
    let log_path = game_dir.join("BepInEx").join("LogOutput.log");
    if !log_path.exists() {
        return Ok("LogOutput.log henüz oluşmamış. Oyunu bir kez çalıştırın.".into());
    }
    let content = fs::read_to_string(&log_path)
        .map_err(|e| format!("Log dosyası okunamadı: {e}"))?;
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(tail_lines);
    Ok(lines[start..].join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn inspects_full_il2cpp_bepinex_and_detects_missing_dotnet_or_disabled_doorstop() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        fs::create_dir_all(game.join("BepInEx/core")).unwrap();
        fs::create_dir_all(game.join("dotnet")).unwrap();
        fs::write(game.join("BepInEx/core/BepInEx.Core.dll"), b"C").unwrap();
        fs::write(game.join("winhttp.dll"), b"W").unwrap();
        fs::write(
            game.join("doorstop_config.ini"),
            "[General]\nenabled = false\ntarget_assembly = BepInEx\\core\\BepInEx.Unity.IL2CPP.dll\n",
        )
        .unwrap();

        let st1 = inspect_bepinex(&game);
        assert!(!st1.installed);
        assert!(st1.core_ok);
        assert!(st1.dotnet_ok);
        assert!(!st1.doorstop_enabled);
        assert!(st1.il2cpp_target_ok);

        let st2 = ensure_doorstop_enabled(&game, false).unwrap();
        assert!(st2.installed);
        assert!(st2.doorstop_enabled);
    }

    #[test]
    fn extracts_wrapped_bepinex_zip_and_blocks_fm_exe_injection() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        fs::create_dir_all(&game).unwrap();

        // Valid wrapped archive
        let mut valid_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut valid_buf));
            let opts = SimpleFileOptions::default();
            zw.start_file("BepInEx-x64/BepInEx/core/BepInEx.Unity.IL2CPP.dll", opts)
                .unwrap();
            zw.write_all(b"IL2CPP").unwrap();
            zw.start_file("BepInEx-x64/dotnet/System.Runtime.dll", opts)
                .unwrap();
            zw.write_all(b"NET").unwrap();
            zw.start_file("BepInEx-x64/winhttp.dll", opts).unwrap();
            zw.write_all(b"WINHTTP").unwrap();
            zw.start_file("BepInEx-x64/doorstop_config.ini", opts)
                .unwrap();
            zw.write_all(b"[General]\nenabled = false\ntarget_assembly = BepInEx\\core\\BepInEx.Unity.IL2CPP.dll\n")
                .unwrap();
            zw.finish().unwrap();
        }
        let st = extract_bepinex_archive_with_fm_check(&game, Cursor::new(&valid_buf), false).unwrap();
        assert!(st.installed);
        assert!(st.doorstop_enabled);
        assert!(game.join("BepInEx/plugins").is_dir());
        assert!(game.join("BepInEx/config").is_dir());
        assert!(extract_bepinex_archive_with_fm_check(&game, Cursor::new(&valid_buf), true).is_err());

        // Malicious fm.exe overwrite must fail
        let mut evil_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut evil_buf));
            zw.start_file("fm.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"EVIL").unwrap();
            zw.finish().unwrap();
        }
        assert!(extract_bepinex_archive_with_fm_check(&game, Cursor::new(&evil_buf), false).is_err());
    }

    #[test]
    fn fixes_proxy_conflict_and_enables_doorstop() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(game.join("BepInEx/core")).unwrap();
        fs::create_dir_all(game.join("dotnet")).unwrap();
        fs::write(game.join("BepInEx/core/BepInEx.Core.dll"), b"C").unwrap();
        fs::write(game.join("winhttp.dll"), b"W").unwrap();
        fs::write(game.join("version.dll"), b"V").unwrap();
        fs::write(
            game.join("doorstop_config.ini"),
            "[General]\nenabled=true\ntarget_assembly=BepInEx\\core\\BepInEx.Unity.IL2CPP.dll\n",
        )
        .unwrap();

        let bad = inspect_bepinex(&game);
        assert!(bad.proxy_conflict);
        assert!(!bad.installed);

        let fixed = fix_bepinex_proxy_conflict(&game, &lib, false).unwrap();
        assert!(!fixed.proxy_conflict);
        assert!(fixed.installed);
        assert!(lib.join("backups/proxy_conflict/version.dll.bak").exists());
    }

    #[test]
    fn toggles_bepinex_console_visibility_preserving_other_sections() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        fs::create_dir_all(game.join("BepInEx/config")).unwrap();

        set_bepinex_console_visibility(&game, true).unwrap();
        let cfg_path = game.join("BepInEx/config/BepInEx.cfg");
        let created = fs::read_to_string(&cfg_path).unwrap();
        assert!(created.contains("[Logging.Console]"));
        assert!(created.contains("Enabled = false"));

        fs::write(
            &cfg_path,
            "[Logging.Console]\r\n# keep comment\r\nEnabled = true\r\n[Logging.Disk]\r\nEnabled = true\r\n",
        )
        .unwrap();
        set_bepinex_console_visibility(&game, true).unwrap();
        let updated = fs::read_to_string(&cfg_path).unwrap().replace("\r\n", "\n");
        assert!(updated.contains("# keep comment"));
        assert!(updated.contains("[Logging.Console]\n# keep comment\nEnabled = false"));
        assert!(updated.contains("[Logging.Disk]\nEnabled = true"));

        set_bepinex_console_visibility(&game, false).unwrap();
        let re_enabled = fs::read_to_string(&cfg_path).unwrap().replace("\r\n", "\n");
        assert!(re_enabled.contains("[Logging.Console]\n# keep comment\nEnabled = true"));
        assert!(re_enabled.contains("[Logging.Disk]\nEnabled = true"));
    }

    #[test]
    fn in_flight_guard_blocks_concurrent_install_and_releases_on_drop() {
        let g = acquire_in_flight_guard().unwrap();
        let err = acquire_in_flight_guard().err().unwrap();
        assert!(err.contains("zaten devam ediyor"));
        drop(g);
        let g2 = acquire_in_flight_guard().unwrap();
        drop(g2);
    }

    #[test]
    fn truncated_bepinex_zip_fails_and_cleans_stage_dirs() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        fs::create_dir_all(&game).unwrap();

        let mut valid_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut valid_buf));
            let opts = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("dotnet/coreclr.dll", opts).unwrap();
            zw.write_all(&vec![0x5Au8; 64 * 1024]).unwrap();
            zw.finish().unwrap();
        }
        let truncated = &valid_buf[..valid_buf.len() / 2];
        assert!(extract_bepinex_archive_with_fm_check(&game, Cursor::new(truncated), false).is_err());

        let leftovers: Vec<_> = fs::read_dir(&game)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".fmredux_bep_stage_"))
            .collect();
        assert!(leftovers.is_empty(), "leftover stage dirs: {leftovers:?}");
    }

    #[test]
    fn extracts_macos_bepinex_configures_run_script_and_picks_urls() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("Football Manager 27");
        fs::create_dir_all(game.join("fm.app/Contents/MacOS")).unwrap();
        fs::create_dir_all(game.join("fm.app/Contents/Resources/Data")).unwrap();
        fs::create_dir_all(game.join("fm.app/Contents/Frameworks")).unwrap();
        fs::write(game.join("fm.app/Contents/MacOS/Football Manager 27"), b"BIN").unwrap();
        fs::write(game.join("fm.app/Contents/Frameworks/GameAssembly.dylib"), b"GA").unwrap();

        let mut mac_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut mac_buf));
            let opts = SimpleFileOptions::default();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/BepInEx/core/BepInEx.Unity.IL2CPP.dll", opts)
                .unwrap();
            zw.write_all(b"IL2CPP").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/dotnet/System.Runtime.dll", opts)
                .unwrap();
            zw.write_all(b"NET").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/libdoorstop.dylib", opts)
                .unwrap();
            zw.write_all(b"DYLIB").unwrap();
            zw.start_file("BepInEx-Unity.IL2CPP-macos-x64/run_bepinex.sh", opts)
                .unwrap();
            zw.write_all(b"#!/bin/sh\r\nexecutable_name=\"\"\r\narchpreference=\"arm64,x86_64\"\r\nenabled=\"0\"\r\ndoorstop_enable=\"FALSE\"\r\n        dyld_library_path=\"${doorstop_directory}:${DYLD_LIBRARY_PATH}\"\r\n")
                .unwrap();
            zw.finish().unwrap();
        }

        let st = extract_bepinex_archive_with_fm_check(&game, Cursor::new(&mac_buf), false).unwrap();
        assert!(st.installed);
        assert!(st.core_ok);
        assert!(st.dotnet_ok);
        assert!(st.doorstop_ok);
        assert!(st.doorstop_enabled);
        assert!(st.il2cpp_target_ok);
        assert_eq!(st.proxy_type.as_deref(), Some("libdoorstop.dylib + run_bepinex.sh"));

        let sh = fs::read_to_string(game.join("run_bepinex.sh")).unwrap();
        assert!(sh.contains("executable_name=\"fm.app\""));
        assert!(sh.contains("archpreference=\"x86_64\""));
        assert!(sh.contains("enabled=\"1\""));
        assert!(sh.contains("doorstop_enable=\"TRUE\""));
        assert!(sh.contains("${BASEDIR}/fm.app/Contents/Frameworks"));
        assert!(!sh.contains('\r'));

        let cfg = fs::read_to_string(game.join("BepInEx/config/BepInEx.cfg")).unwrap();
        assert!(cfg.contains("[IL2CPP]"));
        assert!(cfg.contains("ScanMethodRefs = false"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(game.join("run_bepinex.sh")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
            assert!(fs::symlink_metadata(game.join("Football Manager 27_Data")).unwrap().file_type().is_symlink());
            assert!(fs::symlink_metadata(game.join("GameAssembly.dylib")).unwrap().file_type().is_symlink());
            assert!(fs::symlink_metadata(game.join("GameAssembly.so")).unwrap().file_type().is_symlink());
            assert!(fs::symlink_metadata(game.join("fm.app/Contents/MacOS/GameAssembly.so")).unwrap().file_type().is_symlink());
        }

        #[cfg(target_os = "macos")]
        {
            let dobby_out = game.join("BepInEx/core/libdobby.dylib");
            // Ad-hoc codesign appends a Mach-O signature blob to libdobby.dylib, so the signed file is >= raw bytes.
            assert!(fs::read(&dobby_out).unwrap().len() >= MACOS_PATCHED_LIBDOBBY.len());
            assert!(
                std::process::Command::new("codesign")
                    .args(["--verify", "--strict"])
                    .arg(&dobby_out)
                    .status()
                    .unwrap()
                    .success()
            );
            assert_eq!(
                fs::read(game.join("BepInEx/core/Il2CppInterop.Runtime.dll")).unwrap().len(),
                MACOS_PATCHED_IL2CPP_INTEROP.len()
            );
        }

        let html = r#"
            <a href="/artifacts/738/BepInEx-Unity.IL2CPP-win-x64-6.0.0-be.738.zip">win</a>
            <a href="/artifacts/738/BepInEx-Unity.IL2CPP-macos-x64-6.0.0-be.738.zip">mac</a>
            <a href="/artifacts/738/BepInEx-Unity.IL2CPP-macos-universal-6.0.0-be.738.zip">mac-uni</a>
        "#;
        assert_eq!(
            pick_bepinex_download_url(html, "windows").as_deref(),
            Some("https://builds.bepinex.dev/artifacts/738/BepInEx-Unity.IL2CPP-win-x64-6.0.0-be.738.zip")
        );
        assert_eq!(
            pick_bepinex_download_url(html, "macos").as_deref(),
            Some("https://builds.bepinex.dev/artifacts/738/BepInEx-Unity.IL2CPP-macos-universal-6.0.0-be.738.zip")
        );
    }

    #[test]
    fn rejects_shell_injection_in_macos_app_bundle_name() {
        assert_eq!(validate_safe_macos_app_name("fm.app").unwrap(), "fm.app");
        assert_eq!(
            validate_safe_macos_app_name("Football Manager 27.app").unwrap(),
            "Football Manager 27.app"
        );
        assert!(validate_safe_macos_app_name("Football Manager $(id).app").is_err());
        assert!(validate_safe_macos_app_name("fm`id`.app").is_err());
        assert!(validate_safe_macos_app_name("../fm.app").is_err());
        assert!(validate_safe_macos_app_name("fm\";rm -rf /.app").is_err());
        assert!(validate_safe_macos_app_name("notanapp.exe").is_err());
    }
}
