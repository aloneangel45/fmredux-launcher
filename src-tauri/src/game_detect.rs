use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::System;
#[cfg(windows)]
use winreg::RegKey;
#[cfg(windows)]
use winreg::enums::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGame {
    pub fm_version: String,
    pub name: String,
    pub path: String,
    pub source: String,
    pub app_id: Option<String>,
    pub build_hint: Option<String>,
    pub has_fm_exe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchableFmGame {
    pub id: String,         // "fm27" | "fm24" | "fm23" | "fm22"
    pub fm_version: String, // "27" | "24" | "23" | "22"
    pub label: String,      // "FM27" | "FM24" | "FM23" | "FM22"
    pub name: String,
    pub path: String,
    pub source: String,
    pub app_id: Option<String>,
    pub has_fm_exe: bool,
}

pub fn known_steam_app_id(fm_id: &str) -> Option<&'static str> {
    match fm_id {
        "fm27" => Some("4530370"),
        "fm24" => Some("2252570"),
        "fm23" => Some("1904540"),
        "fm22" => Some("1569040"),
        _ => None,
    }
}

pub fn normalize_fm_game_id(ver: &str, app_id: Option<&str>) -> Option<(&'static str, &'static str, &'static str)> {
    if let Some(aid) = app_id {
        match aid.trim() {
            "4530370" => return Some(("fm27", "27", "FM27")),
            "2252570" => return Some(("fm24", "24", "FM24")),
            "1904540" => return Some(("fm23", "23", "FM23")),
            "1569040" => return Some(("fm22", "22", "FM22")),
            _ => {}
        }
    }
    match ver.trim() {
        "27" | "2027" => Some(("fm27", "27", "FM27")),
        "26" | "2026" => Some(("fm26", "26", "FM26")),
        "24" | "2024" => Some(("fm24", "24", "FM24")),
        "23" | "2023" => Some(("fm23", "23", "FM23")),
        "22" | "2022" => Some(("fm22", "22", "FM22")),
        _ => None,
    }
}

pub fn resolve_launch_game<'a>(
    requested_id: Option<&str>,
    saved_active_id: Option<&str>,
    games: &'a [LaunchableFmGame],
) -> Option<&'a LaunchableFmGame> {
    if let Some(req) = requested_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(found) = games.iter().find(|g| g.id.eq_ignore_ascii_case(req)) {
            return Some(found);
        }
    }
    if let Some(saved) = saved_active_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(found) = games.iter().find(|g| g.id.eq_ignore_ascii_case(saved)) {
            return Some(found);
        }
    }
    games
        .iter()
        .find(|g| g.id == "fm27")
        .or_else(|| games.first())
}

pub fn is_fm_process_name_windows(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "fm.exe" || n == "fm26.exe" || n == "fm27.exe"
}

pub fn is_fm_process_name_macos(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    if n == "fm" || n == "fm26" || n == "fm27" || n == "football manager" {
        return true;
    }
    n.starts_with("football manager ") && !is_fm_utility_or_non_main_app(&n)
}

pub fn is_fm_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        let name = p.name().to_string_lossy();
        #[cfg(windows)]
        {
            is_fm_process_name_windows(&name)
        }
        #[cfg(not(windows))]
        {
            is_fm_process_name_macos(&name)
        }
    })
}

pub fn parse_library_folders_vdf(content: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("\"path\"") {
            let parts: Vec<&str> = trimmed.split('"').collect();
            if parts.len() >= 4 {
                let raw = parts[3].replace("\\\\", "\\");
                let pb = PathBuf::from(raw);
                if !roots.contains(&pb) {
                    roots.push(pb);
                }
            }
        }
    }
    roots
}

pub fn parse_appmanifest_acf(content: &str) -> Option<(String, String, String)> {
    let mut appid = None;
    let mut name = None;
    let mut installdir = None;
    for line in content.lines() {
        let trimmed = line.trim();
        let parts: Vec<&str> = trimmed.split('"').collect();
        if parts.len() >= 4 {
            match parts[1] {
                "appid" => appid = Some(parts[3].to_string()),
                "name" => name = Some(parts[3].to_string()),
                "installdir" => installdir = Some(parts[3].to_string()),
                _ => {}
            }
        }
    }
    match (appid, name, installdir) {
        (Some(a), Some(n), Some(d)) => Some((a, n, d)),
        _ => None,
    }
}

pub fn read_build_hint(game_dir: &Path) -> Option<String> {
    let changelog = game_dir.join("changelog.txt");
    if let Ok(text) = fs::read_to_string(changelog) {
        for line in text.lines().take(8) {
            let t = line.trim();
            if !t.is_empty() && (t.contains("27.") || t.contains("26.") || t.contains("24.") || t.to_ascii_lowercase().contains("changelist") || t.to_ascii_lowercase().contains("version")) {
                return Some(t.chars().take(48).collect());
            }
        }
    }
    None
}

pub fn find_macos_fm_app(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("fm.app");
    if direct.exists() {
        return Some(direct);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".app") {
            continue;
        }
        if lower == "fm.app"
            || (lower.starts_with("football manager") && !is_fm_utility_or_non_main_app(&name))
        {
            return Some(p);
        }
    }
    None
}

pub fn has_fm_executable(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        dir.join("fm.exe").exists()
    }
    #[cfg(not(windows))]
    {
        find_macos_fm_app(dir).is_some() || dir.join("fm.exe").exists()
    }
}

pub fn is_macos_unity_app(app: &Path) -> bool {
    let contents = app.join("Contents");
    if !contents.is_dir() {
        return false;
    }
    contents.join("Frameworks/GameAssembly.dylib").exists()
        || contents.join("Frameworks/UnityPlayer.dylib").exists()
        || contents.join("Resources/Data/il2cpp_data").is_dir()
        || contents.join("Resources/Data/globalgamemanagers").exists()
        || contents.join("Resources/Data/boot.config").exists()
}

pub fn is_unity_fm_dir(dir: &Path) -> bool {
    if dir.join("fm_Data").is_dir()
        && (dir.join("GameAssembly.dll").exists() || dir.join("UnityPlayer.dll").exists())
    {
        return true;
    }
    if let Some(app) = find_macos_fm_app(dir) {
        return is_macos_unity_app(&app);
    }
    false
}

pub fn is_fm_utility_or_non_main_app(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("editor")
        || lower.contains("resource archiver")
        || lower.contains("touch")
        || lower.contains("mobile")
        || lower.contains("demo")
}

pub fn infer_fm_version(name_or_dir: &str) -> String {
    let lower = name_or_dir.to_ascii_lowercase();
    for (full, short) in [
        ("2028", "28"),
        ("2027", "27"),
        ("2026", "26"),
        ("2025", "25"),
        ("2024", "24"),
        ("2023", "23"),
        ("2022", "22"),
        ("2021", "21"),
        ("2020", "20"),
    ] {
        if lower.contains(&format!("manager {full}"))
            || lower.contains(&format!("manager {short}"))
            || lower.contains(&format!("fm{full}"))
            || lower.contains(&format!("fm{short}"))
        {
            return short.to_string();
        }
    }
    "unknown".to_string()
}

#[cfg(windows)]
fn read_steam_path() -> Option<PathBuf> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey("Software\\Valve\\Steam") {
        if let Ok(path) = key.get_value::<String, _>("SteamPath") {
            return Some(PathBuf::from(path.replace('/', "\\")));
        }
    }
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for sub in [
        "SOFTWARE\\WOW6432Node\\Valve\\Steam",
        "SOFTWARE\\Valve\\Steam",
    ] {
        if let Ok(key) = hklm.open_subkey(sub) {
            if let Ok(path) = key.get_value::<String, _>("InstallPath") {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn read_steam_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let steam = home.join("Library/Application Support/Steam");
    if steam.exists() {
        Some(steam)
    } else {
        None
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn read_steam_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    for rel in [".local/share/Steam", ".steam/steam"] {
        let p = home.join(rel);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn collect_steam_roots(scan_all_drives: bool) -> Vec<PathBuf> {
    let mut steam_roots: Vec<PathBuf> = Vec::new();
    if let Some(steam_path) = read_steam_path() {
        steam_roots.push(steam_path.clone());
        let vdf = steam_path.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for r in parse_library_folders_vdf(&content) {
                if !steam_roots.contains(&r) {
                    steam_roots.push(r);
                }
            }
        }
    }
    #[cfg(windows)]
    {
        for fixed in [
            "C:\\Program Files (x86)\\Steam",
            "C:\\Program Files\\Steam",
        ] {
            let pb = PathBuf::from(fixed);
            if pb.exists() && !steam_roots.contains(&pb) {
                steam_roots.push(pb);
            }
        }
        if scan_all_drives {
            for letter in b'C'..=b'Z' {
                let drv = letter as char;
                for sub in [
                    "SteamLibrary",
                    "Steam",
                    "Games\\Steam",
                    "Games\\SteamLibrary",
                    "Oyunlar\\Steam",
                    "Oyunlar\\SteamLibrary",
                    "Program Files (x86)\\Steam",
                    "Program Files\\Steam",
                ] {
                    let pb = PathBuf::from(format!("{drv}:\\{sub}"));
                    if pb.exists() && !steam_roots.contains(&pb) {
                        steam_roots.push(pb);
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = scan_all_drives;
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let mac_steam = home.join("Library/Application Support/Steam");
            if mac_steam.exists() && !steam_roots.contains(&mac_steam) {
                steam_roots.push(mac_steam);
            }
        }
        if let Ok(entries) = fs::read_dir("/Volumes") {
            for entry in entries.flatten() {
                let cand = entry.path().join("SteamLibrary");
                if cand.is_dir() && !steam_roots.contains(&cand) {
                    steam_roots.push(cand);
                }
            }
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = scan_all_drives;
    }
    steam_roots
}

pub fn resolve_windows_documents_dir() -> Option<PathBuf> {
    if let Ok(over) = std::env::var("FMREDUX_DOCS_DIR") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    #[cfg(windows)]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders")
        {
            if let Ok(mut raw) = key.get_value::<String, _>("Personal") {
                if let Ok(profile) = std::env::var("USERPROFILE") {
                    raw = raw.replace("%USERPROFILE%", &profile);
                }
                let pb = PathBuf::from(raw.trim());
                if !pb.as_os_str().is_empty() {
                    return Some(pb);
                }
            }
        }
        return std::env::var("USERPROFILE")
            .ok()
            .map(|u| PathBuf::from(u).join("Documents"));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|h| h.join("Library/Application Support"));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|h| h.join("Documents"))
    }
}

pub fn default_fm_user_data_dir(fm_version: &str) -> Option<PathBuf> {
    resolve_windows_documents_dir().map(|docs| {
        docs.join("Sports Interactive")
            .join(format!("Football Manager {fm_version}"))
    })
}

pub fn detect_fm_targets_in_si_dir(
    si_dir: Option<&Path>,
    fm27_override: Option<&Path>,
) -> Vec<crate::state::FmTarget> {
    let candidates: [(&str, &str, &str); 5] = [
        ("fm27", "FM27", "Football Manager 27"),
        ("fm26", "FM26", "Football Manager 26"),
        ("fm24", "FM24", "Football Manager 2024"),
        ("fm23", "FM23", "Football Manager 2023"),
        ("fm22", "FM22", "Football Manager 2022"),
    ];

    let mut out = Vec::with_capacity(candidates.len());
    for (id, label, folder) in candidates {
        let dir_opt: Option<PathBuf> = if id == "fm27" {
            fm27_override
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.to_path_buf())
                .or_else(|| si_dir.map(|si| si.join(folder)))
        } else {
            si_dir.map(|si| si.join(folder))
        };

        if let Some(dir) = dir_opt {
            let detected = dir.is_dir();
            if id == "fm27" || detected {
                out.push(crate::state::FmTarget {
                    id: id.into(),
                    label: label.into(),
                    docs_dir: dir.to_string_lossy().to_string(),
                    detected: if id == "fm27" { true } else { detected },
                });
            }
        }
    }
    out
}

pub fn detect_fm_targets(fm27_override: Option<&Path>) -> Vec<crate::state::FmTarget> {
    let si_dir = resolve_windows_documents_dir().map(|d| d.join("Sports Interactive"));
    detect_fm_targets_in_si_dir(si_dir.as_deref(), fm27_override)
}

fn build_custom_fm_launch_entry(custom: &Path) -> LaunchableFmGame {
    let custom_str = custom.to_string_lossy().to_string();
    let inferred = infer_fm_version(&custom_str);
    let (cid, cver, clabel, cname) = if inferred == "26" {
        ("fm26", "26", "FM26", "Football Manager 26")
    } else {
        ("fm27", "27", "FM27", "Football Manager 27")
    };
    let lower = custom_str.replace('\\', "/").to_ascii_lowercase();
    let (source, app_id) = if lower.contains("steamapps/common") {
        ("steam", known_steam_app_id(cid).map(String::from))
    } else {
        ("custom", None)
    };
    LaunchableFmGame {
        id: cid.into(),
        fm_version: cver.into(),
        label: clabel.into(),
        name: cname.into(),
        path: custom_str,
        source: source.into(),
        app_id,
        has_fm_exe: has_fm_executable(custom),
    }
}

pub fn detect_all_fm_games(fm27_custom_dir: Option<&Path>) -> Vec<LaunchableFmGame> {
    let mut found: Vec<LaunchableFmGame> = Vec::new();
    let mut push_unique = |item: LaunchableFmGame| {
        if !found.iter().any(|existing| existing.id == item.id) {
            found.push(item);
        }
    };

    // 1. Always include FM27 from detect_games() or custom configured game_dir
    for g in detect_games() {
        if let Some((id, ver, label)) = normalize_fm_game_id(&g.fm_version, g.app_id.as_deref()) {
            push_unique(LaunchableFmGame {
                id: id.into(),
                fm_version: ver.into(),
                label: label.into(),
                name: g.name,
                path: g.path,
                source: g.source,
                app_id: g.app_id,
                has_fm_exe: g.has_fm_exe,
            });
        }
    }
    if let Some(custom) = fm27_custom_dir.filter(|p| p.is_dir()) {
        push_unique(build_custom_fm_launch_entry(custom));
    }

    if std::env::var("FMREDUX_ISOLATED_TEST").as_deref() == Ok("1") {
        return found;
    }

    // 2. Scan Steam libraries for FM24 (2252570), FM23 (1904540), FM22 (1569040)
    let steam_roots = collect_steam_roots(false);

    for root in &steam_roots {
        let steamapps = root.join("steamapps");
        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if !(fname.starts_with("appmanifest_") && fname.ends_with(".acf")) {
                    continue;
                }
                let Ok(content) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Some((appid, name, installdir)) = parse_appmanifest_acf(&content) else {
                    continue;
                };
                if !name.to_ascii_lowercase().contains("football manager")
                    || is_fm_utility_or_non_main_app(&name)
                {
                    continue;
                }
                let ver = infer_fm_version(&name);
                let Some((id, norm_ver, label)) = normalize_fm_game_id(&ver, Some(&appid)) else {
                    continue;
                };
                let game_dir = steamapps.join("common").join(&installdir);
                if game_dir.is_dir() {
                    let has_exe = has_fm_executable(&game_dir);
                    push_unique(LaunchableFmGame {
                        id: id.into(),
                        fm_version: norm_ver.into(),
                        label: label.into(),
                        name,
                        path: game_dir.to_string_lossy().to_string(),
                        source: "steam".into(),
                        app_id: Some(appid),
                        has_fm_exe: has_exe,
                    });
                }
            }
        }
    }

    // 3. Scan Epic Games manifests for FM24 / FM23 / FM22
    let mut epic_manifest_dirs: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "/Users/Shared/Epic Games/EpicGamesLauncher/Data/Manifests",
        ));
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            epic_manifest_dirs.push(
                home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests"),
            );
        }
    }
    for epic_dir in epic_manifest_dirs {
        if let Ok(entries) = fs::read_dir(epic_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|s| s.to_str()) != Some("item") {
                    continue;
                }
                let Ok(raw) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                    continue;
                };
                let display = val
                    .get("DisplayName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !display.to_ascii_lowercase().contains("football manager")
                    || is_fm_utility_or_non_main_app(display)
                {
                    continue;
                }
                let loc = val
                    .get("InstallLocation")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if loc.is_empty() {
                    continue;
                }
                let ver = infer_fm_version(display);
                let Some((id, norm_ver, label)) = normalize_fm_game_id(&ver, None) else {
                    continue;
                };
                let game_dir = PathBuf::from(loc);
                let epic_launch_id = format_epic_launch_id(&val);
                if game_dir.is_dir() {
                    let has_exe = has_fm_executable(&game_dir);
                    push_unique(LaunchableFmGame {
                        id: id.into(),
                        fm_version: norm_ver.into(),
                        label: label.into(),
                        name: display.to_string(),
                        path: game_dir.to_string_lossy().to_string(),
                        source: "epic".into(),
                        app_id: epic_launch_id,
                        has_fm_exe: has_exe,
                    });
                }
            }
        }
    }

    // 4. Scan XboxGames / common roots for FM24 / FM23 / FM22
    #[cfg(windows)]
    for letter in b'C'..=b'Z' {
        let drv = letter as char;
        for (id, ver, label, folder) in [
            ("fm26", "26", "FM26", "Football Manager 26"),
            ("fm24", "24", "FM24", "Football Manager 2024"),
            ("fm23", "23", "FM23", "Football Manager 2023"),
            ("fm22", "22", "FM22", "Football Manager 2022"),
        ] {
            for cand in [
                PathBuf::from(format!("{drv}:\\XboxGames\\{folder}\\Content")),
                PathBuf::from(format!("{drv}:\\Games\\{folder}")),
            ] {
                if cand.join("fm.exe").is_file() {
                    push_unique(LaunchableFmGame {
                        id: id.into(),
                        fm_version: ver.into(),
                        label: label.into(),
                        name: folder.into(),
                        path: cand.to_string_lossy().to_string(),
                        source: if cand.to_string_lossy().contains("XboxGames") {
                            "xbox".into()
                        } else {
                            "custom".into()
                        },
                        app_id: None,
                        has_fm_exe: true,
                    });
                    break;
                }
            }
        }
    }

    let rank = |id: &str| match id {
        "fm27" => 0,
        "fm26" => 1,
        "fm24" => 2,
        "fm23" => 3,
        "fm22" => 4,
        _ => 5,
    };
    found.sort_by_key(|g| rank(&g.id));
    found
}

pub fn detect_games() -> Vec<DetectedGame> {
    if let Ok(test_dir) = std::env::var("FMREDUX_TEST_GAME_DIR") {
        let trimmed = test_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.exists() {
                return vec![DetectedGame {
                    fm_version: infer_fm_version(trimmed),
                    name: p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Football Manager 27")
                        .to_string(),
                    build_hint: read_build_hint(&p),
                    path: p.to_string_lossy().to_string(),
                    source: "custom".into(),
                    app_id: None,
                    has_fm_exe: has_fm_executable(&p),
                }];
            }
        }
    }
    if std::env::var("FMREDUX_ISOLATED_TEST").as_deref() == Ok("1") {
        return Vec::new();
    }

    let mut found: Vec<DetectedGame> = Vec::new();
    let mut seen_paths: Vec<String> = Vec::new();

    let steam_roots = collect_steam_roots(true);

    for root in &steam_roots {
        let steamapps = root.join("steamapps");
        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.starts_with("appmanifest_") && fname.ends_with(".acf") {
                    if let Ok(content) = fs::read_to_string(entry.path()) {
                        if let Some((appid, name, installdir)) = parse_appmanifest_acf(&content) {
                            if name.to_ascii_lowercase().contains("football manager")
                                && !is_fm_utility_or_non_main_app(&name)
                            {
                                let game_dir = steamapps.join("common").join(&installdir);
                                let ver = infer_fm_version(&name);
                                if game_dir.exists()
                                    && is_unity_fm_dir(&game_dir)
                                    && matches!(ver.as_str(), "27" | "26" | "28" | "unknown")
                                {
                                    let canon = game_dir.to_string_lossy().to_string();
                                    let key = canon.to_ascii_lowercase();
                                    if !seen_paths.contains(&key) {
                                        seen_paths.push(key);
                                        let has_exe = has_fm_executable(&game_dir);
                                        found.push(DetectedGame {
                                            fm_version: if ver == "unknown" { "27".into() } else { ver },
                                            name,
                                            build_hint: read_build_hint(&game_dir),
                                            path: canon,
                                            source: "steam".into(),
                                            app_id: Some(appid),
                                            has_fm_exe: has_exe,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Direct common folder fallback if .acf is missing
        for ver in ["27", "26"] {
            let folder_name = format!("Football Manager {ver}");
            let game_dir = steamapps.join("common").join(&folder_name);
            if game_dir.exists() && has_fm_executable(&game_dir) && is_unity_fm_dir(&game_dir) {
                let canon = game_dir.to_string_lossy().to_string();
                let key = canon.to_ascii_lowercase();
                if !seen_paths.contains(&key) {
                    seen_paths.push(key);
                    found.push(DetectedGame {
                        fm_version: ver.to_string(),
                        name: folder_name,
                        build_hint: read_build_hint(&game_dir),
                        path: canon,
                        source: "steam".into(),
                        app_id: None,
                        has_fm_exe: true,
                    });
                }
            }
        }
    }

    // Epic Games manifests
    let mut epic_manifest_dirs: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "/Users/Shared/Epic Games/EpicGamesLauncher/Data/Manifests",
        ));
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            epic_manifest_dirs.push(
                home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests"),
            );
        }
    }
    for epic_dir in epic_manifest_dirs {
        if let Ok(entries) = fs::read_dir(epic_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|s| s.to_str()) == Some("item") {
                    if let Ok(text) = fs::read_to_string(entry.path()) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                            let name = val
                                .get("DisplayName")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            let loc = val
                                .get("InstallLocation")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            if name.to_ascii_lowercase().contains("football manager")
                                && !is_fm_utility_or_non_main_app(name)
                                && !loc.is_empty()
                            {
                                let game_dir = PathBuf::from(loc);
                                let ver = infer_fm_version(name);
                                if game_dir.exists()
                                    && is_unity_fm_dir(&game_dir)
                                    && matches!(ver.as_str(), "27" | "26" | "28" | "unknown")
                                {
                                    let key = loc.to_ascii_lowercase();
                                    if !seen_paths.contains(&key) {
                                        seen_paths.push(key);
                                        found.push(DetectedGame {
                                            fm_version: if ver == "unknown" { "27".into() } else { ver },
                                            name: name.to_string(),
                                            build_hint: read_build_hint(&game_dir),
                                            path: loc.to_string(),
                                            source: "epic".into(),
                                            app_id: format_epic_launch_id(&val),
                                            has_fm_exe: has_fm_executable(&game_dir),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Xbox / GamePass PC & standalone common roots across drives
    #[cfg(windows)]
    for letter in b'C'..=b'Z' {
        let drv = letter as char;
        for ver in ["27", "26"] {
            let candidates = [
                PathBuf::from(format!("{drv}:\\XboxGames\\Football Manager {ver}\\Content")),
                PathBuf::from(format!("{drv}:\\XboxGames\\Football Manager 2027\\Content")),
                PathBuf::from(format!("{drv}:\\Games\\Football Manager {ver}")),
                PathBuf::from(format!("{drv}:\\Games\\Football Manager 2027")),
                PathBuf::from(format!("{drv}:\\Oyunlar\\Football Manager {ver}")),
                PathBuf::from(format!("{drv}:\\Football Manager {ver}")),
            ];
            for game_dir in candidates {
                if game_dir.exists() && game_dir.join("fm.exe").exists() && is_unity_fm_dir(&game_dir) {
                    let canon = game_dir.to_string_lossy().to_string();
                    let key = canon.to_ascii_lowercase();
                    if !seen_paths.contains(&key) {
                        seen_paths.push(key);
                        found.push(DetectedGame {
                            fm_version: ver.to_string(),
                            name: format!("Football Manager {ver}"),
                            build_hint: read_build_hint(&game_dir),
                            path: canon,
                            source: if game_dir.to_string_lossy().contains("XboxGames") {
                                "xbox".into()
                            } else {
                                "custom".into()
                            },
                            app_id: None,
                            has_fm_exe: true,
                        });
                    }
                }
            }
        }
    }

    // Priority order: FM27 -> FM26 -> older, preferring folders with fm.exe
    found.sort_by(|a, b| {
        let a_is_27 = a.fm_version == "27";
        let b_is_27 = b.fm_version == "27";
        b_is_27
            .cmp(&a_is_27)
            .then_with(|| b.has_fm_exe.cmp(&a.has_fm_exe))
            .then_with(|| b.fm_version.cmp(&a.fm_version))
    });
    found
}

pub fn default_library_dir(game_dir: Option<&Path>) -> PathBuf {
    if let Ok(over) = std::env::var("FMREDUX_LIBRARY_DIR") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(windows)]
    {
        if let Some(dir) = game_dir {
            let s = dir.to_string_lossy();
            if s.len() >= 2 && s.as_bytes()[1] == b':' {
                let drive_char = (s.as_bytes()[0] as char).to_ascii_uppercase();
                if drive_char != 'C' && Path::new(&format!("{drive_char}:\\")).exists() {
                    return PathBuf::from(format!("{drive_char}:\\FMReduxLibrary"));
                }
            }
        }
        if Path::new("D:\\FMReduxLibrary").exists() {
            return PathBuf::from("D:\\FMReduxLibrary");
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("FMRedux").join("FMReduxLibrary");
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("FMRedux").join("FMReduxLibrary");
            }
        }
        return PathBuf::from("FMReduxLibrary");
    }
    #[cfg(target_os = "macos")]
    {
        let _ = game_dir;
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            return home.join("Library/Application Support/FMReduxLibrary");
        }
        return PathBuf::from("FMReduxLibrary");
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = game_dir;
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            return home.join(".local/share/FMReduxLibrary");
        }
        PathBuf::from("FMReduxLibrary")
    }
}

pub fn find_fm_save_dirs(fm_version: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(user_data) = default_fm_user_data_dir(fm_version) {
        let games = user_data.join("games");
        if games.exists() && fs::read_dir(&games).map(|mut it| it.next().is_some()).unwrap_or(false) {
            out.push(games);
        }
    }
    #[cfg(windows)]
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let cloud_games = PathBuf::from(local.trim())
            .join("Sports Interactive")
            .join(format!("Football Manager {fm_version}"))
            .join("cloud")
            .join("games");
        if cloud_games.exists()
            && fs::read_dir(&cloud_games)
                .map(|mut it| it.next().is_some())
                .unwrap_or(false)
            && !out.contains(&cloud_games)
        {
            out.push(cloud_games);
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let cloud_games = home
            .join("Library/Application Support/Sports Interactive")
            .join(format!("Football Manager {fm_version}"))
            .join("cloud")
            .join("games");
        if cloud_games.exists()
            && fs::read_dir(&cloud_games)
                .map(|mut it| it.next().is_some())
                .unwrap_or(false)
            && !out.contains(&cloud_games)
        {
            out.push(cloud_games);
        }
    }
    out
}

pub fn find_fm_save_dir(fm_version: &str) -> Option<PathBuf> {
    find_fm_save_dirs(fm_version).into_iter().next()
}

fn is_safe_epic_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn format_epic_launch_id(val: &serde_json::Value) -> Option<String> {
    let app_name = val.get("AppName").and_then(|v| v.as_str())?.trim();
    if !is_safe_epic_token(app_name) {
        return None;
    }
    let ns = val
        .get("CatalogNamespace")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| is_safe_epic_token(s));
    let item = val
        .get("CatalogItemId")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| is_safe_epic_token(s));
    match (ns, item) {
        (Some(n), Some(i)) => Some(format!("{n}:{i}:{app_name}")),
        _ => Some(app_name.to_string()),
    }
}

/// Resolves an official `com.epicgames.launcher://apps/...` URI for an Epic Games FM install
/// so Epic Online Services (EOS) passes the `-AUTH_PASSWORD` exchange token cleanly.
pub fn resolve_epic_launch_uri(game_dir: &Path, app_id_hint: Option<&str>) -> Option<String> {
    // 1. Prefer `.egstore/*.mancpn` inside the game folder (works even for manually picked paths)
    let egstore = game_dir.join(".egstore");
    if let Ok(entries) = fs::read_dir(&egstore) {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|s| s.to_str()) == Some("mancpn") {
                if let Ok(raw) = fs::read_to_string(entry.path()) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(id) = format_epic_launch_id(&val) {
                            let encoded = id.replace(':', "%3A");
                            return Some(format!(
                                "com.epicgames.launcher://apps/{encoded}?action=launch&silent=true"
                            ));
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback to Epic manifests matching `game_dir`
    let target_norm = game_dir
        .to_string_lossy()
        .trim_end_matches(&['\\', '/'][..])
        .to_ascii_lowercase();
    let mut epic_manifest_dirs: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        epic_manifest_dirs.push(PathBuf::from(
            "/Users/Shared/Epic Games/EpicGamesLauncher/Data/Manifests",
        ));
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            epic_manifest_dirs.push(
                home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests"),
            );
        }
    }
    for epic_dir in epic_manifest_dirs {
        if let Ok(entries) = fs::read_dir(epic_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|s| s.to_str()) != Some("item") {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(entry.path()) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let loc = val
                            .get("InstallLocation")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim_end_matches(&['\\', '/'][..])
                            .to_ascii_lowercase();
                        if !loc.is_empty() && loc == target_norm {
                            if let Some(id) = format_epic_launch_id(&val) {
                                let encoded = id.replace(':', "%3A");
                                return Some(format!(
                                    "com.epicgames.launcher://apps/{encoded}?action=launch&silent=true"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Fallback to hint collected during scan
    if let Some(hint) = app_id_hint.map(str::trim).filter(|s| !s.is_empty()) {
        if hint.split(':').all(is_safe_epic_token) {
            let encoded = hint.replace(':', "%3A");
            return Some(format!(
                "com.epicgames.launcher://apps/{encoded}?action=launch&silent=true"
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_vdf_and_acf() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}
"#;
        let roots = parse_library_folders_vdf(vdf);
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[1], PathBuf::from("D:\\SteamLibrary"));

        let acf = r#"
"AppState"
{
	"appid"		"2911000"
	"name"		"Football Manager 27"
	"installdir"		"Football Manager 27"
}
"#;
        let parsed = parse_appmanifest_acf(acf).unwrap();
        assert_eq!(parsed.0, "2911000");
        assert_eq!(parsed.1, "Football Manager 27");
        assert_eq!(parsed.2, "Football Manager 27");
    }

    #[test]
    fn distinguishes_fm24_from_fm27_by_year_and_unity_layout() {
        assert_eq!(infer_fm_version("Football Manager 2024"), "24");
        assert_eq!(infer_fm_version("Football Manager 2023"), "23");
        assert_eq!(infer_fm_version("Football Manager 27"), "27");
        assert_eq!(infer_fm_version("Football Manager 2027"), "27");
        assert_eq!(infer_fm_version("Football Manager 26"), "26");
        assert!(is_fm_utility_or_non_main_app("Football Manager 2024 Editor"));
        assert!(is_fm_utility_or_non_main_app("Football Manager 2024 Resource Archiver"));
        assert!(!is_fm_utility_or_non_main_app("Football Manager 27"));

        let tmp = tempfile::tempdir().unwrap();
        let fm24 = tmp.path().join("Football Manager 2024");
        fs::create_dir_all(&fm24).unwrap();
        fs::write(fm24.join("fm.exe"), b"OLD").unwrap();
        assert!(!is_unity_fm_dir(&fm24));

        let fm27 = tmp.path().join("Football Manager 27");
        fs::create_dir_all(fm27.join("fm_Data")).unwrap();
        fs::write(fm27.join("fm.exe"), b"NEW").unwrap();
        fs::write(fm27.join("GameAssembly.dll"), b"IL2CPP").unwrap();
        assert!(is_unity_fm_dir(&fm27));
    }

    #[test]
    fn resolves_multi_fm_launch_target_and_steam_app_ids() {
        assert_eq!(known_steam_app_id("fm24"), Some("2252570"));
        assert_eq!(known_steam_app_id("fm23"), Some("1904540"));
        assert_eq!(known_steam_app_id("fm22"), Some("1569040"));
        assert_eq!(
            normalize_fm_game_id("unknown", Some("2252570")),
            Some(("fm24", "24", "FM24"))
        );

        let games = vec![
            LaunchableFmGame {
                id: "fm27".into(),
                fm_version: "27".into(),
                label: "FM27".into(),
                name: "Football Manager 27".into(),
                path: "D:\\Games\\FM27".into(),
                source: "steam".into(),
                app_id: Some("2911000".into()),
                has_fm_exe: true,
            },
            LaunchableFmGame {
                id: "fm24".into(),
                fm_version: "24".into(),
                label: "FM24".into(),
                name: "Football Manager 2024".into(),
                path: "D:\\Games\\FM24".into(),
                source: "steam".into(),
                app_id: Some("2252570".into()),
                has_fm_exe: true,
            },
        ];

        // Explicit request wins over saved selection
        assert_eq!(
            resolve_launch_game(Some("fm24"), Some("fm27"), &games).unwrap().id,
            "fm24"
        );
        // Saved selection wins over default
        assert_eq!(
            resolve_launch_game(None, Some("fm24"), &games).unwrap().id,
            "fm24"
        );
        // Default prefers FM27 when available
        assert_eq!(resolve_launch_game(None, None, &games).unwrap().id, "fm27");
        // Falls back to newest installed when FM27 is absent
        let fm24_only = vec![games[1].clone()];
        assert_eq!(resolve_launch_game(None, None, &fm24_only).unwrap().id, "fm24");
    }

    #[test]
    fn resolves_epic_launch_uri_from_egstore_and_rejects_injection() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("FM27Epic");
        fs::create_dir_all(game.join(".egstore")).unwrap();
        fs::write(
            game.join(".egstore/item.mancpn"),
            r#"{"CatalogNamespace":"abc123","CatalogItemId":"item456","AppName":"FM27App"}"#,
        )
        .unwrap();

        let uri = resolve_epic_launch_uri(&game, None).unwrap();
        assert_eq!(
            uri,
            "com.epicgames.launcher://apps/abc123%3Aitem456%3AFM27App?action=launch&silent=true"
        );

        let empty = tmp.path().join("EmptyDir");
        fs::create_dir_all(&empty).unwrap();
        assert!(resolve_epic_launch_uri(&empty, Some("bad&cmd=calc.exe")).is_none());
        assert_eq!(
            resolve_epic_launch_uri(&empty, Some("ns1:item1:App1")).unwrap(),
            "com.epicgames.launcher://apps/ns1%3Aitem1%3AApp1?action=launch&silent=true"
        );
    }

    #[test]
    fn detects_macos_app_bundle_and_process_names() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Football Manager 27");
        let app = game.join("fm.app");
        fs::create_dir_all(app.join("Contents/Frameworks")).unwrap();
        fs::create_dir_all(app.join("Contents/Resources/Data")).unwrap();
        assert_eq!(find_macos_fm_app(&game).as_deref(), Some(app.as_path()));
        assert!(!is_macos_unity_app(&app));

        fs::write(app.join("Contents/Frameworks/GameAssembly.dylib"), b"DYLIB").unwrap();
        assert!(is_macos_unity_app(&app));
        assert!(is_unity_fm_dir(&game));

        assert!(is_fm_process_name_macos("fm"));
        assert!(is_fm_process_name_macos("Football Manager 27"));
        assert!(!is_fm_process_name_macos("Football Manager 27 Editor"));
        assert!(is_fm_process_name_windows("fm.exe"));
        assert!(!is_fm_process_name_windows("fm"));
    }

    #[test]
    fn detects_fm26_separately_from_fm27_in_targets_and_launch_ids() {
        assert_eq!(normalize_fm_game_id("26", None), Some(("fm26", "26", "FM26")));
        assert_eq!(normalize_fm_game_id("2026", None), Some(("fm26", "26", "FM26")));
        assert_eq!(normalize_fm_game_id("27", None), Some(("fm27", "27", "FM27")));

        let tmp = tempfile::tempdir().unwrap();
        let si_dir = tmp.path().join("Sports Interactive");
        fs::create_dir_all(si_dir.join("Football Manager 26")).unwrap();
        fs::create_dir_all(si_dir.join("Football Manager 2024")).unwrap();

        let targets = detect_fm_targets_in_si_dir(Some(&si_dir), None);
        let ids: Vec<&str> = targets.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["fm27", "fm26", "fm24"]);
        assert!(targets.iter().find(|t| t.id == "fm26").unwrap().detected);
    }

    #[test]
    fn manual_steamapps_common_path_preserves_steam_source() {
        let tmp = tempfile::tempdir().unwrap();
        let steam_game = tmp.path().join("steamapps/common/Football Manager 27");
        fs::create_dir_all(&steam_game).unwrap();
        let entry = build_custom_fm_launch_entry(&steam_game);
        assert_eq!(entry.id, "fm27");
        assert_eq!(entry.source, "steam");
        assert_eq!(entry.app_id.as_deref(), Some("4530370"));

        let custom_game = tmp.path().join("MyGames/Football Manager 27");
        fs::create_dir_all(&custom_game).unwrap();
        let c_entry = build_custom_fm_launch_entry(&custom_game);
        assert_eq!(c_entry.source, "custom");
        assert_eq!(c_entry.app_id, None);
    }
}
