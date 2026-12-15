use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const TELEMETRY_URL: &str = "https://fmredux.com/api/v1/launcher/telemetry";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DEDUPE_WINDOW: Duration = Duration::from_secs(10);
const MAX_DEDUPE_ENTRIES: usize = 64;
const MAX_ACTION_CHARS: usize = 120;
const MAX_MESSAGE_CHARS: usize = 1000;
const MAX_STACK_CHARS: usize = 4000;
#[cfg(not(test))]
const HEARTBEAT_INTERVAL_SECS: u64 = 300;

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
    out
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

pub fn build_error_event(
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

    TelemetryEvent {
        app_version: APP_VERSION.to_string(),
        event_type: "error".to_string(),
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
            os: normalize_os().to_string(),
        },
    }
}

fn should_send_deduped(event: &TelemetryEvent) -> bool {
    let key = format!(
        "{}|{}|{}",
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
    let client = reqwest::Client::builder()
        .user_agent(format!("FMReduxLauncher/{APP_VERSION}"))
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|_| ())?;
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
    let event = build_error_event("rust", action, message, stack);
    dispatch_error_event(event);
}

pub fn report_frontend_error(action: &str, message: &str, stack: Option<&str>) {
    let event = build_error_event("frontend", action, message, stack);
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
    obj.insert(
        "os".to_string(),
        serde_json::Value::String(normalize_os().to_string()),
    );

    TelemetryUsageEvent {
        app_version: APP_VERSION.to_string(),
        event_type: sanitize_event_type(event_type),
        payload: serde_json::Value::Object(obj),
    }
}

#[cfg(not(test))]
async fn post_usage_event_best_effort(url: &str, event: &TelemetryUsageEvent) -> Result<(), ()> {
    let client = reqwest::Client::builder()
        .user_agent(format!("FMReduxLauncher/{APP_VERSION}"))
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|_| ())?;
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
        let raw = "ZIP açılamadı: C:\\Users\\John Smith\\AppData\\Local\\Temp\\mod.zip ve D:/Users/Jane Doe/FM27 için kullanıcı test.user@example.com Bearer eyJhbGciOiJIUzI1NiJ9.abc fmredux_session=secret123 /home/alice/mods";
        let clean = sanitize_telemetry_text(raw);
        assert!(!clean.contains("John Smith"), "got: {clean}");
        assert!(!clean.contains("Jane Doe"), "got: {clean}");
        assert!(!clean.contains("test.user@example.com"), "got: {clean}");
        assert!(!clean.contains("eyJhbGciOiJIUzI1NiJ9"), "got: {clean}");
        assert!(!clean.contains("secret123"), "got: {clean}");
        assert!(!clean.contains("alice"), "got: {clean}");
        assert!(clean.contains("<USER_DIR>"), "got: {clean}");
        assert!(clean.contains("<EMAIL>"), "got: {clean}");
        assert!(clean.contains("<REDACTED>"), "got: {clean}");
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
}
