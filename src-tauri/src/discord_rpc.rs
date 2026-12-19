use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
#[cfg(not(test))]
use std::fs;
#[cfg(not(test))]
use std::path::Path;
#[cfg(not(test))]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(not(test))]
use crate::game_detect::find_fm_save_dirs;
use crate::state::LauncherState;

pub const DISCORD_APP_ID: &str = "1579933503280251113";
pub const DISCORD_LARGE_IMAGE_URL: &str = "https://fmredux.com/brand/01_avatar_dark_1024.png";
pub const DOWNLOAD_URL: &str = "https://fmredux.com/indir";
pub const DISCORD_INVITE_URL: &str = "https://discord.gg/x3CUgEbPNm";

#[cfg(not(test))]
const RPC_POLL_INTERVAL_SECS: u64 = 15;
#[cfg(not(test))]
const LIVE_PRESENCE_MAX_AGE_SECS: u64 = 120;

#[derive(Debug, Clone, Default)]
pub struct RpcContext {
    pub enabled: bool,
    pub language: String,
    pub game_dir: String,
    pub enabled_mod_ids: Vec<String>,
}

fn shared_ctx() -> &'static Mutex<RpcContext> {
    static CTX: OnceLock<Mutex<RpcContext>> = OnceLock::new();
    CTX.get_or_init(|| {
        Mutex::new(RpcContext {
            enabled: true,
            language: "tr".into(),
            game_dir: String::new(),
            enabled_mod_ids: vec![],
        })
    })
}

pub fn update_rpc_context(state: &LauncherState) {
    let enabled_mods = state
        .active_profile()
        .map(|p| p.enabled_mods.clone())
        .unwrap_or_default();
    if let Ok(mut guard) = shared_ctx().lock() {
        guard.enabled = state.settings.discord_rpc_enabled;
        guard.language = state.settings.language.clone();
        guard.game_dir = state.game_dir.clone();
        guard.enabled_mod_ids = enabled_mods;
    }
}

pub fn encode_ipc_frame(op: u32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(8 + bytes.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

pub fn clean_career_name_from_save(file_name: &str) -> Option<String> {
    let trimmed = file_name.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("last save overwrite backup") {
        return None;
    }
    let stem = trimmed
        .strip_suffix(".fm")
        .or_else(|| trimmed.strip_suffix(".FM"))
        .unwrap_or(trimmed)
        .trim();
    if stem.is_empty() {
        return None;
    }

    // Strip common FM rolling/auto-save suffixes like "(v02)", "(v03)", "_autosave"
    let mut s = stem.to_string();
    if let Some(idx) = s.rfind('(') {
        let tail = s[idx..].trim().to_ascii_lowercase();
        if tail.starts_with("(v") && tail.ends_with(')') {
            s = s[..idx].trim().to_string();
        }
    }
    for suffix in ["_autosave", "-autosave", " autosave", "_backup", "-backup"] {
        if s.to_ascii_lowercase().ends_with(suffix) {
            let keep = s.len().saturating_sub(suffix.len());
            s = s[..keep].trim().to_string();
        }
    }

    let cleaned = s.replace(['_', '-'], " ");
    let normalized: String = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.len() < 2 {
        return None;
    }

    let mut chars = normalized.chars();
    let truncated: String = chars.by_ref().take(48).collect();
    if chars.next().is_some() {
        Some(format!("{truncated}..."))
    } else {
        Some(truncated)
    }
}

#[cfg(not(test))]
fn detect_latest_career_name() -> Option<String> {
    let mut dirs = find_fm_save_dirs("27");
    if dirs.is_empty() {
        dirs = find_fm_save_dirs("26");
    }
    let mut best: Option<(SystemTime, String)> = None;
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let is_fm = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("fm"))
                .unwrap_or(false);
            if !is_fm {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(clean) = clean_career_name_from_save(fname) else {
                continue;
            };
            let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let replace = best
                .as_ref()
                .map(|(prev_t, _)| mtime > *prev_t)
                .unwrap_or(true);
            if replace {
                best = Some((mtime, clean));
            }
        }
    }
    best.map(|(_, name)| name)
}

#[cfg(not(test))]
fn read_live_plugin_presence(game_dir: &str) -> Option<(Option<String>, Option<String>)> {
    if game_dir.trim().is_empty() {
        return None;
    }
    let path = Path::new(game_dir)
        .join("BepInEx")
        .join("config")
        .join("fmredux_presence.json");
    let meta = fs::metadata(&path).ok()?;
    let mtime = meta.modified().ok()?;
    if SystemTime::now().duration_since(mtime).ok()? > Duration::from_secs(LIVE_PRESENCE_MAX_AGE_SECS)
    {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let details = val
        .get("details")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let state = val
        .get("state")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if details.is_none() && state.is_none() {
        return None;
    }
    Some((details, state))
}

fn summarize_active_mods(enabled_mod_ids: &[String], en: bool) -> String {
    let has_spiker = enabled_mod_ids
        .iter()
        .any(|id| id == "fmredux.turkce-spiker");
    let has_bui = enabled_mod_ids
        .iter()
        .any(|id| id == "fmredux.broadcast-ui");

    if has_spiker && has_bui {
        return if en {
            "Turkish Commentary & TV Broadcast Active".into()
        } else {
            "Türkçe Spiker & TV Yayını Aktif".into()
        };
    }
    if has_spiker {
        return if en {
            "Turkish Live Commentary Active".into()
        } else {
            "Türkçe Canlı Spiker Aktif".into()
        };
    }
    if has_bui {
        return if en {
            "4K TV Broadcast UI Active".into()
        } else {
            "4K TV Yayın Paketi Aktif".into()
        };
    }
    if !enabled_mod_ids.is_empty() {
        return if en {
            format!("{} FMRedux Mod(s) Active", enabled_mod_ids.len())
        } else {
            format!("{} FMRedux Modu Aktif", enabled_mod_ids.len())
        };
    }
    if en {
        "Playing FM27 with FMRedux".into()
    } else {
        "FMRedux ile FM27".into()
    }
}

pub fn build_activity_payload(
    ctx: &RpcContext,
    fm_running: bool,
    career_name: Option<&str>,
    live_override: Option<(Option<String>, Option<String>)>,
    session_start_unix: u64,
    nonce: u64,
) -> serde_json::Value {
    let en = !ctx.language.eq_ignore_ascii_case("tr");

    let (details, state_text) = if fm_running {
        let default_details = match career_name {
            Some(name) if en => format!("FM27 · {name} Career"),
            Some(name) => format!("FM27 · {name} Kariyeri"),
            None if en => "Playing Football Manager 27".into(),
            None => "Football Manager 27 Oynuyor".into(),
        };
        let default_state = summarize_active_mods(&ctx.enabled_mod_ids, en);
        if let Some((ov_details, ov_state)) = live_override {
            (
                ov_details.unwrap_or(default_details),
                ov_state.unwrap_or(default_state),
            )
        } else {
            (default_details, default_state)
        }
    } else if en {
        ("FMRedux Launcher".into(), "Managing FM27 Mods".into())
    } else {
        ("FMRedux Launcher".into(), "FM27 Modlarını Yönetiyor".into())
    };

    let btn_download = if en {
        "Download FMRedux"
    } else {
        "FMRedux'u İndir"
    };
    let btn_discord = if en {
        "Join Discord"
    } else {
        "Discord'a Katıl"
    };

    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": {
                "details": details,
                "state": state_text,
                "timestamps": {
                    "start": session_start_unix
                },
                "assets": {
                    "large_image": DISCORD_LARGE_IMAGE_URL,
                    "large_text": "FMRedux · fmredux.com"
                },
                "buttons": [
                    { "label": btn_download, "url": DOWNLOAD_URL },
                    { "label": btn_discord, "url": DISCORD_INVITE_URL }
                ]
            }
        },
        "nonce": format!("fmredux-{nonce}")
    })
}

#[cfg(not(test))]
fn build_clear_activity_payload(nonce: u64) -> serde_json::Value {
    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": serde_json::Value::Null
        },
        "nonce": format!("fmredux-clear-{nonce}")
    })
}

#[cfg(all(windows, not(test)))]
struct DiscordIpcClient {
    pipe: fs::File,
}

#[cfg(all(windows, not(test)))]
impl DiscordIpcClient {
    fn connect() -> Option<Self> {
        use std::io::{Read, Write};

        for idx in 0..10 {
            let pipe_path = format!(r"\\.\pipe\discord-ipc-{idx}");
            let Ok(mut pipe) = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&pipe_path)
            else {
                continue;
            };
            let handshake = serde_json::json!({
                "v": 1,
                "client_id": DISCORD_APP_ID
            })
            .to_string();
            if pipe.write_all(&encode_ipc_frame(0, &handshake)).is_err() {
                continue;
            }
            let _ = pipe.flush();
            let mut hdr = [0u8; 8];
            if pipe.read_exact(&mut hdr).is_err() {
                continue;
            }
            let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            if len > 0 && len <= 65536 {
                let mut resp = vec![0u8; len];
                let _ = pipe.read_exact(&mut resp);
            }
            return Some(Self { pipe });
        }
        None
    }

    fn send_json(&mut self, payload: &serde_json::Value) -> bool {
        use std::io::{Read, Write};

        let raw = payload.to_string();
        if self.pipe.write_all(&encode_ipc_frame(1, &raw)).is_err() {
            return false;
        }
        let _ = self.pipe.flush();
        let mut hdr = [0u8; 8];
        if self.pipe.read_exact(&mut hdr).is_err() {
            return false;
        }
        let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if len > 0 && len <= 65536 {
            let mut resp = vec![0u8; len];
            let _ = self.pipe.read_exact(&mut resp);
        }
        true
    }
}

pub fn collect_unix_discord_ipc_paths(env_dirs: &[Option<String>]) -> Vec<PathBuf> {
    let mut dirs: Vec<String> = Vec::new();
    for dir_opt in env_dirs {
        if let Some(raw) = dir_opt {
            let trimmed = raw.trim().trim_end_matches('/');
            if !trimmed.is_empty() && !dirs.iter().any(|d| d == trimmed) {
                dirs.push(trimmed.to_string());
            }
        }
    }
    if !dirs.iter().any(|d| d == "/tmp") {
        dirs.push("/tmp".to_string());
    }
    let mut out = Vec::with_capacity(dirs.len() * 10);
    for dir in dirs {
        for idx in 0..10 {
            out.push(PathBuf::from(format!("{dir}/discord-ipc-{idx}")));
        }
    }
    out
}

#[cfg(all(unix, not(test)))]
struct DiscordIpcClient {
    stream: std::os::unix::net::UnixStream,
}

#[cfg(all(unix, not(test)))]
impl DiscordIpcClient {
    fn connect() -> Option<Self> {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;

        let env_dirs = [
            std::env::var("TMPDIR").ok(),
            std::env::var("XDG_RUNTIME_DIR").ok(),
            std::env::var("TMP").ok(),
            std::env::var("TEMP").ok(),
        ];
        for sock_path in collect_unix_discord_ipc_paths(&env_dirs) {
            let Ok(mut stream) = UnixStream::connect(&sock_path) else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
            let handshake = serde_json::json!({
                "v": 1,
                "client_id": DISCORD_APP_ID
            })
            .to_string();
            if stream.write_all(&encode_ipc_frame(0, &handshake)).is_err() {
                continue;
            }
            let _ = stream.flush();
            let mut hdr = [0u8; 8];
            if stream.read_exact(&mut hdr).is_err() {
                continue;
            }
            let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            if len > 0 && len <= 65536 {
                let mut resp = vec![0u8; len];
                let _ = stream.read_exact(&mut resp);
            }
            return Some(Self { stream });
        }
        None
    }

    fn send_json(&mut self, payload: &serde_json::Value) -> bool {
        use std::io::{Read, Write};

        let raw = payload.to_string();
        if self.stream.write_all(&encode_ipc_frame(1, &raw)).is_err() {
            return false;
        }
        let _ = self.stream.flush();
        let mut hdr = [0u8; 8];
        if self.stream.read_exact(&mut hdr).is_err() {
            return false;
        }
        let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if len > 0 && len <= 65536 {
            let mut resp = vec![0u8; len];
            let _ = self.stream.read_exact(&mut resp);
        }
        true
    }
}

#[cfg(not(test))]
static RPC_STARTED: OnceLock<()> = OnceLock::new();

#[cfg(not(test))]
fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn start_discord_rpc_loop(state: &LauncherState) {
    update_rpc_context(state);

    #[cfg(test)]
    {
        return;
    }

    #[cfg(all(any(windows, unix), not(test)))]
    {
        if RPC_STARTED.set(()).is_err() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("fmredux-discord-rpc".into())
            .spawn(move || {
                let mut client: Option<DiscordIpcClient> = None;
                let mut nonce: u64 = 1;
                let mut last_fm_running = false;
                let mut session_start = unix_now_secs();

                loop {
                    let ctx = shared_ctx()
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();

                    if !ctx.enabled {
                        if let Some(mut c) = client.take() {
                            nonce = nonce.wrapping_add(1);
                            let _ = c.send_json(&build_clear_activity_payload(nonce));
                        }
                        std::thread::sleep(Duration::from_secs(RPC_POLL_INTERVAL_SECS));
                        continue;
                    }

                    if client.is_none() {
                        client = DiscordIpcClient::connect();
                    }

                    if let Some(ref mut c) = client {
                        let fm_running = crate::game_detect::is_fm_running();
                        if fm_running != last_fm_running {
                            last_fm_running = fm_running;
                            session_start = unix_now_secs();
                        }
                        let career = if fm_running {
                            detect_latest_career_name()
                        } else {
                            None
                        };
                        let live_ov = if fm_running {
                            read_live_plugin_presence(&ctx.game_dir)
                        } else {
                            None
                        };
                        nonce = nonce.wrapping_add(1);
                        let payload = build_activity_payload(
                            &ctx,
                            fm_running,
                            career.as_deref(),
                            live_ov,
                            session_start,
                            nonce,
                        );
                        if !c.send_json(&payload) {
                            client = None;
                        }
                    }

                    std::thread::sleep(Duration::from_secs(RPC_POLL_INTERVAL_SECS));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_discord_ipc_frame_with_little_endian_header() {
        let body = r#"{"v":1}"#;
        let frame = encode_ipc_frame(0, body);
        assert_eq!(&frame[0..4], &0u32.to_le_bytes());
        assert_eq!(&frame[4..8], &(body.len() as u32).to_le_bytes());
        assert_eq!(&frame[8..], body.as_bytes());
    }

    #[test]
    fn cleans_fm_save_filenames_into_career_labels() {
        assert_eq!(
            clean_career_name_from_save("Fenerbahce_2027 (v02).fm").as_deref(),
            Some("Fenerbahce 2027")
        );
        assert_eq!(
            clean_career_name_from_save("Galatasaray-autosave.fm").as_deref(),
            Some("Galatasaray")
        );
        assert_eq!(
            clean_career_name_from_save("last save overwrite backup.fm"),
            None
        );
    }

    #[test]
    fn builds_localized_discord_presence_payloads() {
        let ctx_tr = RpcContext {
            enabled: true,
            language: "tr".into(),
            game_dir: String::new(),
            enabled_mod_ids: vec![
                "fmredux.turkce-spiker".into(),
                "fmredux.broadcast-ui".into(),
            ],
        };
        let running = build_activity_payload(&ctx_tr, true, Some("Fenerbahçe"), None, 1700000000, 7);
        assert_eq!(running["cmd"], "SET_ACTIVITY");
        assert_eq!(running["args"]["activity"]["details"], "FM27 · Fenerbahçe Kariyeri");
        assert_eq!(
            running["args"]["activity"]["state"],
            "Türkçe Spiker & TV Yayını Aktif"
        );
        assert_eq!(
            running["args"]["activity"]["assets"]["large_image"],
            DISCORD_LARGE_IMAGE_URL
        );
        assert_eq!(
            running["args"]["activity"]["buttons"][0]["url"],
            DOWNLOAD_URL
        );

        let idle_en = build_activity_payload(
            &RpcContext {
                enabled: true,
                language: "en".into(),
                game_dir: String::new(),
                enabled_mod_ids: vec![],
            },
            false,
            None,
            None,
            1700000000,
            8,
        );
        assert_eq!(idle_en["args"]["activity"]["details"], "FMRedux Launcher");
        assert_eq!(idle_en["args"]["activity"]["state"], "Managing FM27 Mods");
        assert_eq!(
            idle_en["args"]["activity"]["buttons"][0]["label"],
            "Download FMRedux"
        );
    }

    #[test]
    fn collects_unix_discord_ipc_paths_deduped() {
        let paths = collect_unix_discord_ipc_paths(&[
            Some("/var/folders/xx/T/".into()),
            None,
            Some("/tmp/".into()),
        ]);
        assert_eq!(paths.len(), 20);
        assert_eq!(
            paths[0],
            PathBuf::from("/var/folders/xx/T/discord-ipc-0")
        );
        assert_eq!(
            paths[9],
            PathBuf::from("/var/folders/xx/T/discord-ipc-9")
        );
        assert_eq!(paths[10], PathBuf::from("/tmp/discord-ipc-0"));
        assert_eq!(paths[19], PathBuf::from("/tmp/discord-ipc-9"));
    }
}
