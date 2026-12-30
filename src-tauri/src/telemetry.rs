use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const TELEMETRY_URL: &str = "https://fmredux.com/api/v1/launcher/telemetry";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DEDUPE_WINDOW: Duration = Duration::from_secs(10);
const MAX_DEDUPE_ENTRIES: usize = 64;
const MAX_ACTION_CHARS: usize = 120;
const MAX_MESSAGE_CHARS: usize = 1000;
const MAX_STACK_CHARS: usize = 3200;
const MAX_LOG_FILE_BYTES: u64 = 1_048_576;
const MAX_LOG_DETAIL_CHARS: usize = 800;
#[cfg(not(test))]
const HEARTBEAT_INTERVAL_SECS: u64 = 300;

static LOG_FILE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static OS_ENV_CACHE: OnceLock<OsEnvInfo> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OsEnvInfo {
    pub os: String,
    pub arch: String,
    pub os_version: Option<String>,
    pub os_build: Option<String>,
    pub apple_silicon: bool,
    pub rosetta: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryUsageEvent {
    pub app_version: String,
    pub event_type: String,
    pub payload: serde_json::Value,
}

#[cfg(not(test))]
static HEARTBEAT_STARTED: OnceLock<()> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryEvent {
    pub app_version: String,
    pub event_type: String,
    pub payload: TelemetryErrorPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryErrorPayload {
    pub source: String,
    pub action: String,
    pub message: String,
    pub stack: String,
    pub os: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_detail: Option<String>,
}

fn dedupe_cache() -> &'static Mutex<HashMap<String, Instant>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    if !hay_lower.contains(&needle_lower) {
        return haystack.to_string();
    }
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0usize;
    let hay_bytes = haystack.as_bytes();
    let lower_bytes = hay_lower.as_bytes();
    let n_len = needle_lower.len();
    while i < hay_bytes.len() {
        if i + n_len <= lower_bytes.len() && &lower_bytes[i..i + n_len] == needle_lower.as_bytes() {
            out.push_str(replacement);
            i += n_len;
        } else {
            let ch = haystack[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn mask_windows_user_paths(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;

    while i < bytes.len() {
        if i + 9 <= bytes.len()
            && bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
            && input[i + 3..].len() >= 6
            && input[i + 3..i + 8].eq_ignore_ascii_case("users")
            && (bytes[i + 8] == b'\\' || bytes[i + 8] == b'/')
        {
            let sep = bytes[i + 2] as char;
            let mut j = i + 9;
            while j < bytes.len() {
                let b = bytes[j];
                if b == b'\\' || b == b'/' || b == b'\r' || b == b'\n' || b == b'"' || b == b'\'' || b == b')' {
                    break;
                }
                j += 1;
            }
            if j > i + 9 {
                out.push_str("<USER_DIR>");
                if j < bytes.len() && (bytes[j] == b'\\' || bytes[j] == b'/') {
                    out.push(sep);
                    i = j + 1;
                } else {
                    i = j;
                }
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn mask_unix_user_paths(input: &str) -> String {
    let mut out = input.to_string();
    for prefix in ["/Users/", "/home/"] {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(prefix) {
            rebuilt.push_str(&rest[..pos]);
            let after = &rest[pos + prefix.len()..];
            let end = after
                .find(|c: char| c == '/' || c.is_whitespace() || c == '"' || c == '\'' || c == ')')
                .unwrap_or(after.len());
            if end > 0 {
                rebuilt.push_str("<USER_DIR>");
                rest = &after[end..];
            } else {
                rebuilt.push_str(prefix);
                rest = after;
            }
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    out
}

fn mask_emails(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_word = false;

    for ch in input.chars() {
        let is_email_char = ch.is_ascii_alphanumeric()
            || matches!(ch, '.' | '_' | '%' | '+' | '-' | '@');
        if is_email_char {
            if !in_word && !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            in_word = true;
            current.push(ch);
        } else {
            if in_word && !current.is_empty() {
                tokens.push(mask_single_email_token(&std::mem::take(&mut current)));
            }
            in_word = false;
            current.push(ch);
        }
    }
    if !current.is_empty() {
        if in_word {
            tokens.push(mask_single_email_token(&current));
        } else {
            tokens.push(current);
        }
    }
    tokens.concat()
}

fn mask_single_email_token(tok: &str) -> String {
    if let Some((local, domain)) = tok.split_once('@') {
        if !local.is_empty()
            && !domain.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
        {
            return "<EMAIL>".to_string();
        }
    }
    tok.to_string()
}

fn mask_sensitive_tokens(input: &str) -> String {
    let mut out = input.to_string();
    for marker in [
        "Bearer ",
        "bearer ",
        "fmredux_session=",
        "token=",
        "password=",
        "authorization=",
        "ed25519:",
    ] {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(marker) {
            rebuilt.push_str(&rest[..pos + marker.len()]);
            let after = &rest[pos + marker.len()..];
            let end = after
                .find(|c: char| c.is_whitespace() || matches!(c, '&' | ';' | '"' | '\'' | ',' | '}'))
                .unwrap_or(after.len());
            rebuilt.push_str("<REDACTED>");
            rest = &after[end..];
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    // Redact JSON-quoted secret fields (`"token": "..."`, `"password": "..."`, etc.).
    for key in ["\"token\":", "\"password\":", "\"signature\":", "\"x-upload-secret\":"] {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(key) {
            rebuilt.push_str(&rest[..pos + key.len()]);
            let after = &rest[pos + key.len()..];
            let ws_len = after.len() - after.trim_start().len();
            rebuilt.push_str(&after[..ws_len]);
            let trimmed = &after[ws_len..];
            if let Some(quoted) = trimmed.strip_prefix('"') {
                let end = quoted.find('"').unwrap_or(quoted.len());
                rebuilt.push_str("\"<REDACTED>\"");
                rest = if end < quoted.len() {
                    &quoted[end + 1..]
                } else {
                    ""
                };
            } else {
                let end = trimmed
                    .find(|c: char| c.is_whitespace() || matches!(c, ',' | '}' | ']'))
                    .unwrap_or(trimmed.len());
                rebuilt.push_str("<REDACTED>");
                rest = &trimmed[end..];
            }
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    // Redact common API token prefixes at word boundaries.
    for prefix in ["github_pat_", "ghp_", "sk_"] {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(prefix) {
            let at_boundary = if pos == 0 {
                rebuilt
                    .chars()
                    .last()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(true)
            } else {
                rest[..pos]
                    .chars()
                    .last()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(true)
            };
            if !at_boundary {
                rebuilt.push_str(&rest[..pos + prefix.len()]);
                rest = &rest[pos + prefix.len()..];
                continue;
            }
            rebuilt.push_str(&rest[..pos]);
            let after = &rest[pos + prefix.len()..];
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(after.len());
            if end >= 4 {
                rebuilt.push_str("<REDACTED>");
                rest = &after[end..];
            } else {
                rebuilt.push_str(prefix);
                rest = after;
            }
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    // Redact FMRX-XXXX-XXXX activation codes anywhere in telemetry text.
    let bytes = out.as_bytes();
    let mut cleaned = String::with_capacity(out.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 14 <= bytes.len()
            && bytes[i..i + 5].eq_ignore_ascii_case(b"FMRX-")
            && bytes[i + 9] == b'-'
            && bytes[i + 5..i + 9].iter().all(|b| b.is_ascii_alphanumeric())
            && bytes[i + 10..i + 14].iter().all(|b| b.is_ascii_alphanumeric())
        {
            cleaned.push_str("FMRX-<REDACTED>");
            i += 14;
            continue;
        }
        let ch = out[i..].chars().next().unwrap();
        cleaned.push(ch);
        i += ch.len_utf8();
    }
    cleaned
}

pub fn sanitize_telemetry_text(input: &str) -> String {
    let mut s = input.to_string();

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let trimmed = profile.trim();
        if trimmed.len() >= 4 {
            s = replace_case_insensitive(&s, trimmed, "<USER_DIR>");
            let fwd = trimmed.replace('\\', "/");
            s = replace_case_insensitive(&s, &fwd, "<USER_DIR>");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if trimmed.len() >= 4 {
            s = replace_case_insensitive(&s, trimmed, "<USER_DIR>");
        }
    }

    s = mask_windows_user_paths(&s);
    s = mask_unix_user_paths(&s);
    s = mask_emails(&s);
    s = mask_sensitive_tokens(&s);
    s
}

pub fn normalize_os() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "macos",
        "linux" => "linux",
        other => other,
    }
}

#[cfg(target_os = "macos")]
fn read_cmd_stdout_trimmed(bin: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if val.is_empty() { None } else { Some(val) }
}

pub fn current_os_env() -> &'static OsEnvInfo {
    OS_ENV_CACHE.get_or_init(|| {
        let os = normalize_os().to_string();
        let arch = std::env::consts::ARCH.to_string();
        #[cfg(target_os = "macos")]
        {
            let os_version = read_cmd_stdout_trimmed("sw_vers", &["-productVersion"]);
            let os_build = read_cmd_stdout_trimmed("sw_vers", &["-buildVersion"]);
            let hw_arm64 = read_cmd_stdout_trimmed("sysctl", &["-n", "hw.optional.arm64"])
                .map(|v| v == "1")
                .unwrap_or(false);
            let rosetta = read_cmd_stdout_trimmed("sysctl", &["-n", "sysctl.proc_translated"])
                .map(|v| v == "1")
                .unwrap_or(false);
            let apple_silicon = hw_arm64 || arch == "aarch64";
            return OsEnvInfo {
                os,
                arch,
                os_version,
                os_build,
                apple_silicon,
                rosetta,
            };
        }
        #[cfg(not(target_os = "macos"))]
        {
            OsEnvInfo {
                os,
                arch,
                os_version: None,
                os_build: None,
                apple_silicon: false,
                rosetta: false,
            }
        }
    })
}

pub fn os_env_summary() -> String {
    let env = current_os_env();
    if let Some(ref ver) = env.os_version {
        let build_part = env
            .os_build
            .as_deref()
            .map(|b| format!("build {b}, "))
            .unwrap_or_default();
        format!(
            "{} {ver} ({build_part}{}, appleSilicon={}, rosetta={})",
            env.os, env.arch, env.apple_silicon, env.rosetta
        )
    } else {
        format!("{} ({})", env.os, env.arch)
    }
}

pub fn launcher_logs_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        return Some(
            home.join("Library")
                .join("Application Support")
                .join("FMReduxLauncher")
                .join("logs"),
        );
    }
    #[cfg(windows)]
    {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
        return Some(appdata.join("FMReduxLauncher").join("logs"));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        return Some(
            home.join(".local")
                .join("share")
                .join("FMReduxLauncher")
                .join("logs"),
        );
    }
}

pub fn append_launcher_log_to_path(log_path: &Path, level: &str, action: &str, detail: &str) {
    let _guard = LOG_FILE_LOCK.get_or_init(|| Mutex::new(())).lock();
    if let Some(parent) = log_path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    if let Ok(meta) = fs::metadata(log_path) {
        if meta.len() > MAX_LOG_FILE_BYTES {
            let prev_path = log_path
                .parent()
                .map(|p| p.join("launcher.prev.log"))
                .unwrap_or_else(|| PathBuf::from("launcher.prev.log"));
            let _ = fs::remove_file(&prev_path);
            let _ = fs::rename(log_path, &prev_path);
        }
    }
    let clean_level = level
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(12)
        .collect::<String>()
        .to_ascii_uppercase();
    let lvl = if clean_level.is_empty() {
        "INFO".to_string()
    } else {
        clean_level
    };
    let clean_action = truncate_chars(&sanitize_telemetry_text(action.trim()), 80)
        .replace(['\r', '\n'], " ");
    let clean_detail = truncate_chars(
        &sanitize_telemetry_text(&detail.trim().replace(['\r', '\n'], " ")),
        MAX_LOG_DETAIL_CHARS,
    );
    let line = format!(
        "[{}] [{}] [{}] {}\n",
        Utc::now().to_rfc3339(),
        lvl,
        if clean_action.is_empty() { "app" } else { &clean_action },
        clean_detail
    );
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn append_launcher_log(level: &str, action: &str, detail: &str) {
    #[cfg(test)]
    {
        let _ = (level, action, detail);
        return;
    }
    #[cfg(not(test))]
    {
        if let Some(dir) = launcher_logs_dir() {
            append_launcher_log_to_path(&dir.join("launcher.log"), level, action, detail);
        }
    }
}

pub fn read_launcher_log_tail_from_path(log_path: &Path, max_lines: usize) -> Vec<String> {
    if max_lines == 0 {
        return Vec::new();
    }
    let Ok(mut file) = fs::File::open(log_path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let max_bytes: u64 = 128 * 1024;
    if len > max_bytes {
        let _ = file.seek(SeekFrom::Start(len - max_bytes));
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| truncate_chars(&sanitize_telemetry_text(l), 320))
        .collect();
    if lines.len() > max_lines {
        let start = lines.len() - max_lines;
        lines = lines.split_off(start);
    }
    lines
}

pub fn read_launcher_log_tail(max_lines: usize) -> Vec<String> {
    let Some(dir) = launcher_logs_dir() else {
        return Vec::new();
    };
    read_launcher_log_tail_from_path(&dir.join("launcher.log"), max_lines)
}

fn build_issue_event(
    event_type: &str,
    source: &str,
    action: &str,
    message: &str,
    stack: Option<&str>,
) -> TelemetryEvent {
    let safe_source = if source == "frontend" {
        "frontend"
    } else {
        "rust"
    };
    let safe_action = truncate_chars(action.trim(), MAX_ACTION_CHARS);
    let safe_message = truncate_chars(&sanitize_telemetry_text(message.trim()), MAX_MESSAGE_CHARS);
    let safe_stack = stack
        .map(|st| truncate_chars(&sanitize_telemetry_text(st.trim()), MAX_STACK_CHARS))
        .unwrap_or_default();
    let env = current_os_env();

    TelemetryEvent {
        app_version: APP_VERSION.to_string(),
        event_type: event_type.to_string(),
        payload: TelemetryErrorPayload {
            source: safe_source.to_string(),
            action: if safe_action.is_empty() {
                "unknown".to_string()
            } else {
                safe_action
            },
            message: if safe_message.is_empty() {
                "Unknown error".to_string()
            } else {
                safe_message
            },
            stack: safe_stack,
            os: env.os.clone(),
            arch: Some(env.arch.clone()),
            os_detail: Some(os_env_summary()),
        },
    }
}

pub fn build_error_event(
    source: &str,
    action: &str,
    message: &str,
    stack: Option<&str>,
) -> TelemetryEvent {
    build_issue_event("error", source, action, message, stack)
}

pub fn build_crash_event(
    source: &str,
    action: &str,
    message: &str,
    stack: Option<&str>,
) -> TelemetryEvent {
    build_issue_event("crash", source, action, message, stack)
}

fn should_send_deduped(event: &TelemetryEvent) -> bool {
    let key = format!(
        "{}|{}|{}|{}",
        event.event_type,
        event.payload.source,
        event.payload.action,
        truncate_chars(&event.payload.message, 160)
    );
    let Ok(mut cache) = dedupe_cache().lock() else {
        return true;
    };
    let now = Instant::now();
    if let Some(last) = cache.get(&key) {
        if now.duration_since(*last) < DEDUPE_WINDOW {
            return false;
        }
    }
    if cache.len() >= MAX_DEDUPE_ENTRIES {
        cache.retain(|_, ts| now.duration_since(*ts) < DEDUPE_WINDOW);
    }
    cache.insert(key, now);
    true
}

/// Best-effort, fire-and-forget telemetry dispatch. Never blocks the caller or UI.
pub fn dispatch_error_event(event: TelemetryEvent) {
    if !should_send_deduped(&event) {
        return;
    }

    #[cfg(not(test))]
    {
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = post_event_best_effort(&event).await;
            });
        } else {
            let _ = std::thread::Builder::new()
                .name("fmredux-telemetry".into())
                .spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        let _ = rt.block_on(post_event_best_effort(&event));
                    }
                });
        }
    }
}

#[cfg(not(test))]
async fn post_event_best_effort(event: &TelemetryEvent) -> Result<(), ()> {
    let client = crate::security::build_resilient_http_client(5, None, Some(6)).map_err(|_| ())?;
    let _ = client
        .post(TELEMETRY_URL)
        .header("Content-Type", "application/json")
        .json(event)
        .send()
        .await;
    Ok(())
}

pub fn is_expected_user_validation(message: &str) -> bool {
    let lower = message.to_lowercase();
    [
        "oyun klasörü bulunamadı",
        "football manager şu an açık",
        "football manager zaten çalışıyor",
        "önce oyunu kapatın",
        "bepinex kurulumu zaten devam ediyor",
        "başka bir mod kurulumu devam ediyor",
        "oyun açıkken mod kaldırılamaz",
        "sürüm değiştirmek için lütfen önce",
        "fm27 klasörünü seçin",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

pub fn report_rust_error(action: &str, message: &str, stack: Option<&str>) {
    if is_expected_user_validation(message) {
        return;
    }
    append_launcher_log("ERROR", action, message);
    let event = build_error_event("rust", action, message, stack);
    dispatch_error_event(event);
}

pub fn report_frontend_error(action: &str, message: &str, stack: Option<&str>) {
    append_launcher_log("ERROR", action, message);
    let event = build_error_event("frontend", action, message, stack);
    dispatch_error_event(event);
}

pub fn report_crash_event(source: &str, action: &str, message: &str, stack: Option<&str>) {
    append_launcher_log("CRASH", action, message);
    let event = build_crash_event(source, action, message, stack);
    dispatch_error_event(event);
}

pub fn resolve_telemetry_url(api_base: &str) -> String {
    let trimmed = api_base.trim().trim_end_matches('/');
    if trimmed.starts_with("https://") || trimmed.starts_with("http://localhost") || trimmed.starts_with("http://127.0.0.1") {
        format!("{trimmed}/api/v1/launcher/telemetry")
    } else {
        TELEMETRY_URL.to_string()
    }
}

fn sanitize_event_type(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "usage".to_string()
    } else {
        cleaned
    }
}

fn sanitize_json_value(val: serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::String(s) => {
            serde_json::Value::String(truncate_chars(&sanitize_telemetry_text(s.trim()), 256))
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().take(24).map(sanitize_json_value).collect())
        }
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map.into_iter().take(32) {
                out.insert(k, sanitize_json_value(v));
            }
            serde_json::Value::Object(out)
        }
        other => other,
    }
}

pub fn build_usage_event(
    install_id: &str,
    event_type: &str,
    extra: serde_json::Value,
) -> TelemetryUsageEvent {
    let mut obj = match sanitize_json_value(extra) {
        serde_json::Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    let clean_install_id = truncate_chars(install_id.trim(), 64);
    if !clean_install_id.is_empty() {
        obj.insert(
            "installId".to_string(),
            serde_json::Value::String(clean_install_id),
        );
    }
    let env = current_os_env();
    obj.insert(
        "os".to_string(),
        serde_json::Value::String(env.os.clone()),
    );
    obj.insert(
        "arch".to_string(),
        serde_json::Value::String(env.arch.clone()),
    );
    if let Some(ref ver) = env.os_version {
        obj.insert(
            "osVersion".to_string(),
            serde_json::Value::String(ver.clone()),
        );
        obj.insert(
            "appleSilicon".to_string(),
            serde_json::Value::Bool(env.apple_silicon),
        );
        obj.insert(
            "rosetta".to_string(),
            serde_json::Value::Bool(env.rosetta),
        );
    }

    TelemetryUsageEvent {
        app_version: APP_VERSION.to_string(),
        event_type: sanitize_event_type(event_type),
        payload: serde_json::Value::Object(obj),
    }
}

#[cfg(not(test))]
async fn post_usage_event_best_effort(url: &str, event: &TelemetryUsageEvent) -> Result<(), ()> {
    let client = crate::security::build_resilient_http_client(5, None, Some(6)).map_err(|_| ())?;
    let _ = client
        .post(url)
        .header("Content-Type", "application/json")
        .json(event)
        .send()
        .await;
    Ok(())
}

/// Best-effort, non-blocking usage telemetry dispatch (app_open, heartbeat, mod_install_ok, game_launch).
pub fn report_usage_event(
    api_base: &str,
    install_id: &str,
    event_type: &str,
    extra: serde_json::Value,
) {
    let event = build_usage_event(install_id, event_type, extra);
    let url = resolve_telemetry_url(api_base);

    #[cfg(not(test))]
    {
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = post_usage_event_best_effort(&url, &event).await;
            });
        } else {
            let _ = std::thread::Builder::new()
                .name("fmredux-usage-telemetry".into())
                .spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        let _ = rt.block_on(post_usage_event_best_effort(&url, &event));
                    }
                });
        }
    }
    #[cfg(test)]
    {
        let _ = (url, event);
    }
}

/// Spawns a single lightweight 5-minute heartbeat thread per Launcher process.
pub fn start_heartbeat_loop(api_base: String, install_id: String) {
    #[cfg(test)]
    {
        let _ = (api_base, install_id);
        return;
    }

    #[cfg(not(test))]
    {
        if HEARTBEAT_STARTED.set(()).is_err() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("fmredux-heartbeat".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                let url = resolve_telemetry_url(&api_base);
                loop {
                    std::thread::sleep(Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
                    let game_running = crate::game_detect::is_fm_running();
                    let ev = build_usage_event(
                        &install_id,
                        "heartbeat",
                        serde_json::json!({ "gameRunning": game_running }),
                    );
                    let _ = rt.block_on(post_usage_event_best_effort(&url, &ev));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_windows_and_unix_user_paths_emails_and_tokens() {
        let raw = "ZIP açılamadı: C:\\Users\\John Smith\\AppData\\Local\\Temp\\mod.zip ve D:/Users/Jane Doe/FM27 için kullanıcı test.user@example.com Bearer eyJhbGciOiJIUzI1NiJ9.abc fmredux_session=secret123 /home/alice/mods kod FMRX-AB12-CD34 sig ed25519:dGVzdHNpZ25hdHVyZQ==";
        let clean = sanitize_telemetry_text(raw);
        assert!(!clean.contains("John Smith"), "got: {clean}");
        assert!(!clean.contains("Jane Doe"), "got: {clean}");
        assert!(!clean.contains("test.user@example.com"), "got: {clean}");
        assert!(!clean.contains("eyJhbGciOiJIUzI1NiJ9"), "got: {clean}");
        assert!(!clean.contains("secret123"), "got: {clean}");
        assert!(!clean.contains("alice"), "got: {clean}");
        assert!(!clean.contains("AB12-CD34"), "got: {clean}");
        assert!(!clean.contains("dGVzdHNpZ25hdHVyZQ"), "got: {clean}");
        assert!(clean.contains("<USER_DIR>"), "got: {clean}");
        assert!(clean.contains("<EMAIL>"), "got: {clean}");
        assert!(clean.contains("<REDACTED>"), "got: {clean}");
        assert!(clean.contains("FMRX-<REDACTED>"), "got: {clean}");
        assert!(clean.contains("ed25519:<REDACTED>"), "got: {clean}");

        let json_raw = r#"{"token":"secret_val","signature":"sig123","password":"pw9","x-upload-secret":"up7"} ghp_abc123456 sk_test_xyz disk_cache"#;
        let json_clean = sanitize_telemetry_text(json_raw);
        for leaked in ["secret_val", "sig123", "pw9", "up7", "ghp_abc123456", "sk_test_xyz"] {
            assert!(!json_clean.contains(leaked), "leaked {leaked} in: {json_clean}");
        }
        assert!(json_clean.contains("disk_cache"), "false positive on disk_cache: {json_clean}");
    }

    #[test]
    fn serializes_exact_expected_telemetry_schema() {
        let ev = build_error_event(
            "rust",
            "mod.download",
            "SHA-256 uyuşmuyor: C:\\Users\\Admin\\Desktop\\a.zip",
            Some("at installer::install_from_url"),
        );
        let val = serde_json::to_value(&ev).unwrap();
        assert_eq!(val["appVersion"], APP_VERSION);
        assert_eq!(val["eventType"], "error");
        assert_eq!(val["payload"]["source"], "rust");
        assert_eq!(val["payload"]["action"], "mod.download");
        assert_eq!(val["payload"]["os"], normalize_os());
        assert!(val["payload"]["message"]
            .as_str()
            .unwrap()
            .contains("<USER_DIR>\\Desktop\\a.zip"));
        assert_eq!(val["payload"]["stack"], "at installer::install_from_url");
    }

    #[test]
    fn filters_expected_user_validation_prompts_from_error_telemetry() {
        assert!(is_expected_user_validation("Oyun klasörü bulunamadı. Önce Ayarlar'dan FM27 klasörünü seçin."));
        assert!(is_expected_user_validation("Football Manager şu an açık! BepInEx kurulumu için lütfen önce oyunu kapatın."));
        assert!(is_expected_user_validation("BepInEx kurulumu zaten devam ediyor, lütfen tamamlanmasını bekleyin."));
        assert!(!is_expected_user_validation("Dosya çıkarılamadı (dotnet/coreclr.dll): incomplete deflate stream"));
        assert!(!is_expected_user_validation("BepInEx zip açılamadı: Sistem belirtilen dosyayı bulamıyor."));
        assert!(!is_expected_user_validation("SHA-256 uyuşmuyor"));
    }

    #[test]
    fn builds_and_sanitizes_usage_event_payload() {
        let ev = build_usage_event(
            "inst_0123456789abcdef0123456789abcdef",
            "mod_install_ok",
            serde_json::json!({
                "modId": "fmredux.turkce-spiker",
                "version": "5.5.0",
                "source": "catalog",
                "debugNote": "C:\\Users\\John Smith\\secret.zip user@example.com"
            }),
        );
        let val = serde_json::to_value(&ev).unwrap();
        assert_eq!(val["appVersion"], APP_VERSION);
        assert_eq!(val["eventType"], "mod_install_ok");
        assert_eq!(
            val["payload"]["installId"],
            "inst_0123456789abcdef0123456789abcdef"
        );
        assert_eq!(val["payload"]["os"], normalize_os());
        assert_eq!(val["payload"]["modId"], "fmredux.turkce-spiker");
        let note = val["payload"]["debugNote"].as_str().unwrap();
        assert!(!note.contains("John Smith"), "got: {note}");
        assert!(!note.contains("user@example.com"), "got: {note}");
        assert!(note.contains("<USER_DIR>"), "got: {note}");
        assert!(note.contains("<EMAIL>"), "got: {note}");
    }

    #[test]
    fn resolves_telemetry_url_safely() {
        assert_eq!(
            resolve_telemetry_url("https://fmredux.com/"),
            "https://fmredux.com/api/v1/launcher/telemetry"
        );
        assert_eq!(
            resolve_telemetry_url("http://evil.example.com"),
            TELEMETRY_URL
        );
        assert_eq!(resolve_telemetry_url(""), TELEMETRY_URL);
    }

    #[test]
    fn builds_crash_event_masked_and_under_server_size_limit() {
        let huge_stack = format!(
            "EXC_BAD_ACCESS /Users/alice/FM27 email=bob@example.com code=FMRX-ABCD-1234 token=secret999\n{}",
            "frame_line_0x1234567890abcdef\n".repeat(700)
        );
        let ev = build_crash_event(
            "rust",
            "macos.ips_crash",
            "Football Manager 27 crashed for alice@example.com with FMRX-ZZ99-AA11",
            Some(&huge_stack),
        );
        let json_str = serde_json::to_string(&ev).unwrap();
        assert!(
            json_str.len() < 6500,
            "telemetry payload too large: {} bytes",
            json_str.len()
        );
        let val: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(val["eventType"], "crash");
        assert_eq!(val["payload"]["os"], normalize_os());
        assert!(val["payload"]["arch"].as_str().is_some());
        assert!(val["payload"]["osDetail"].as_str().unwrap().contains(normalize_os()));
        let msg = val["payload"]["message"].as_str().unwrap();
        assert!(!msg.contains("alice@example.com"));
        assert!(!msg.contains("ZZ99-AA11"));
        assert!(msg.contains("<EMAIL>"));
        assert!(msg.contains("FMRX-<REDACTED>"));
        let st = val["payload"]["stack"].as_str().unwrap();
        assert!(!st.contains("/Users/alice"));
        assert!(!st.contains("bob@example.com"));
        assert!(!st.contains("ABCD-1234"));
        assert!(!st.contains("secret999"));
        assert!(st.contains("<USER_DIR>"));
    }

    #[test]
    fn appends_masked_local_log_and_rotates_past_1mb() {
        let tmp = tempfile::tempdir().unwrap();
        let log_path = tmp.path().join("launcher.log");
        let prev_path = tmp.path().join("launcher.prev.log");

        // Pre-fill just over 1 MB so next append triggers rotation.
        fs::write(&log_path, vec![b'A'; (MAX_LOG_FILE_BYTES + 16) as usize]).unwrap();
        append_launcher_log_to_path(
            &log_path,
            "info",
            "redeem",
            "Activated FMRX-1234-5678 for /Users/murat/Desktop user=murat@example.com",
        );

        assert!(prev_path.is_file(), "expected rotated launcher.prev.log");
        assert!(fs::metadata(&prev_path).unwrap().len() > MAX_LOG_FILE_BYTES);

        let lines = read_launcher_log_tail_from_path(&log_path, 10);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("[INFO]"));
        assert!(lines[0].contains("[redeem]"));
        assert!(!lines[0].contains("1234-5678"));
        assert!(!lines[0].contains("murat@example.com"));
        assert!(!lines[0].contains("/Users/murat"));
        assert!(lines[0].contains("FMRX-<REDACTED>"));
        assert!(lines[0].contains("<EMAIL>"));
        assert!(lines[0].contains("<USER_DIR>"));
    }
}
