use chrono::Utc;
use reqwest::header::{COOKIE, HeaderMap, SET_COOKIE};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::security::{atomic_write_bytes, validate_https_url};

const SESSION_COOKIE_PREFIX: &str = "fmredux_session=";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_locale: Option<String>,
    #[serde(default)]
    pub email_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSessionStatus {
    pub authenticated: bool,
    pub offline_cached: bool,
    pub user: Option<AuthUser>,
    #[serde(default)]
    pub verification_required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSession {
    token: String,
    user: AuthUser,
    verified_at: String,
}

pub fn session_file_path() -> PathBuf {
    if let Ok(over) = std::env::var("FMREDUX_BOOTSTRAP_DIR") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("session.json");
        }
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("FMReduxLauncher")
                .join("session.json");
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home
            .join("Library/Application Support/FMReduxLauncher")
            .join("session.json");
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home
            .join(".local/share/FMReduxLauncher")
            .join("session.json");
    }
    PathBuf::from("session.json")
}

fn load_stored_session() -> Option<StoredSession> {
    let p = session_file_path();
    let raw = fs::read_to_string(p).ok()?;
    serde_json::from_str::<StoredSession>(&raw).ok()
}

fn save_stored_session(sess: &StoredSession) -> Result<(), String> {
    let p = session_file_path();
    let json = serde_json::to_string_pretty(sess).map_err(|e| e.to_string())?;
    atomic_write_bytes(&p, json.as_bytes())
}

pub fn clear_stored_session() {
    let p = session_file_path();
    if p.exists() {
        let _ = fs::remove_file(p);
    }
}

pub fn is_tester_role(role: &str) -> bool {
    matches!(role.trim().to_ascii_lowercase().as_str(), "tester" | "admin")
}

/// Roles eligible for uncapped high-speed downloads (Patreon, Shopier, staff, testers).
/// Standard/free users download at `FREE_DOWNLOAD_LIMIT_BYTES_PER_SEC` (2 MB/s) on both Windows and macOS.
pub fn is_fast_download_role(role: &str) -> bool {
    matches!(
        role.trim().to_ascii_lowercase().as_str(),
        "admin" | "tester" | "supporter" | "patron" | "pro" | "vip" | "sponsor" | "donor" | "shopier"
    )
}

pub fn current_download_limit_bps() -> Option<u64> {
    if std::env::var("FMREDUX_ISOLATED_TEST").as_deref() == Ok("1") {
        return None;
    }
    match load_stored_session() {
        Some(s) if is_fast_download_role(&s.user.role) => None,
        _ => Some(crate::installer::FREE_DOWNLOAD_LIMIT_BYTES_PER_SEC),
    }
}

pub fn stored_session_cookie_and_tester() -> (Option<String>, bool) {
    match load_stored_session() {
        Some(s) => {
            let tester = is_tester_role(&s.user.role);
            (Some(format!("{SESSION_COOKIE_PREFIX}{}", s.token)), tester)
        }
        None => (None, false),
    }
}

pub fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    for val in headers.get_all(SET_COOKIE).iter() {
        let Ok(raw) = val.to_str() else {
            continue;
        };
        let first_part = raw.split(';').next().unwrap_or("").trim();
        if let Some(tok) = first_part.strip_prefix(SESSION_COOKIE_PREFIX) {
            let clean = tok.trim();
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

fn parse_user_value(v: &serde_json::Value) -> Option<AuthUser> {
    let id = v.get("id")?.as_i64()?;
    let email = v.get("email")?.as_str()?.to_string();
    let display_name = v
        .get("displayName")
        .and_then(|x| x.as_str())
        .unwrap_or(&email)
        .to_string();
    let role = v
        .get("role")
        .and_then(|x| x.as_str())
        .unwrap_or("user")
        .to_string();
    let discord_username = v
        .get("discordUsername")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let discord_avatar = v
        .get("discordAvatar")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let preferred_locale = v
        .get("preferredLocale")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let email_verified = v
        .get("emailVerified")
        .and_then(|x| x.as_bool())
        .unwrap_or(false)
        || v.get("emailVerifiedAt")
            .map(|x| !x.is_null())
            .unwrap_or(false);

    Some(AuthUser {
        id,
        email,
        display_name,
        role,
        discord_username,
        discord_avatar,
        preferred_locale,
        email_verified,
    })
}

fn build_auth_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    crate::security::build_resilient_http_client(10, None, Some(timeout_secs.max(8)))
}

async fn fetch_me_with_token(client: &reqwest::Client, base: &str, token: &str) -> Result<Option<AuthUser>, u16> {
    let me_url = format!("{base}/api/auth/me");
    let resp = client
        .get(&me_url)
        .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{token}"))
        .send()
        .await
        .map_err(|_| 0u16)?;
    let status = resp.status().as_u16();
    if status == 200 {
        let json: serde_json::Value = resp.json().await.map_err(|_| 500u16)?;
        Ok(json.get("user").and_then(parse_user_value))
    } else {
        Err(status)
    }
}

pub async fn login_with_site(
    api_base: &str,
    email: &str,
    password: &str,
) -> Result<AuthSessionStatus, String> {
    let base = validate_https_url(api_base, true)?;
    let base = base.trim_end_matches('/');
    let clean_email = email.trim();
    if clean_email.is_empty() || password.is_empty() {
        return Err("E-posta ve şifre gerekli.".into());
    }

    let client = build_auth_client(12)?;
    let url = format!("{base}/api/auth/login");
    let resp = client
        .post(&url)
        .json(&serde_json::json!({
            "email": clean_email,
            "password": password,
        }))
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna bağlanılamadı: {e}"))?;

    let status = resp.status();
    let token_opt = extract_session_cookie(resp.headers());
    let json: serde_json::Value = resp
        .json()
        .await
        .unwrap_or_else(|_| serde_json::json!({}));

    if !status.is_success() {
        let err_msg = json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Giriş başarısız.");
        return Err(err_msg.to_string());
    }

    let token = token_opt.ok_or_else(|| {
        "Oturum çerezi (fmredux_session) sunucudan alınamadı.".to_string()
    })?;

    let fallback_user = json.get("user").and_then(parse_user_value);
    let user = match fetch_me_with_token(&client, base, &token).await {
        Ok(Some(u)) => u,
        _ => fallback_user.ok_or_else(|| "Kullanıcı bilgisi alınamadı.".to_string())?,
    };

    save_stored_session(&StoredSession {
        token,
        user: user.clone(),
        verified_at: Utc::now().to_rfc3339(),
    })?;

    Ok(AuthSessionStatus {
        authenticated: true,
        offline_cached: false,
        user: Some(user),
        verification_required: false,
        pending_email: None,
    })
}

pub async fn register_with_site(
    api_base: &str,
    display_name: &str,
    email: &str,
    password: &str,
    locale: &str,
) -> Result<AuthSessionStatus, String> {
    let base = validate_https_url(api_base, true)?;
    let base = base.trim_end_matches('/');
    let clean_name = display_name.trim();
    let clean_email = email.trim();
    if clean_name.len() < 2 {
        return Err("Kullanıcı adı en az 2 karakter olmalıdır.".into());
    }
    if clean_email.is_empty() || password.len() < 8 {
        return Err("Geçerli bir e-posta ve en az 8 karakterli şifre girin.".into());
    }

    let clean_locale = if locale == "en" { "en" } else { "tr" };
    let client = build_auth_client(12)?;
    let url = format!("{base}/api/auth/register");
    let resp = client
        .post(&url)
        .json(&serde_json::json!({
            "displayName": clean_name,
            "email": clean_email,
            "password": password,
            "locale": clean_locale,
        }))
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna bağlanılamadı: {e}"))?;

    let status = resp.status();
    let token_opt = extract_session_cookie(resp.headers());
    let json: serde_json::Value = resp
        .json()
        .await
        .unwrap_or_else(|_| serde_json::json!({}));

    if !status.is_success() {
        let err_msg = json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Kayıt tamamlanamadı.");
        return Err(err_msg.to_string());
    }

    if json
        .get("verificationRequired")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let pending = json
            .get("email")
            .and_then(|v| v.as_str())
            .unwrap_or(clean_email)
            .to_string();
        return Ok(AuthSessionStatus {
            authenticated: false,
            offline_cached: false,
            user: None,
            verification_required: true,
            pending_email: Some(pending),
        });
    }

    let token = token_opt.ok_or_else(|| {
        "Kayıt oldu ancak oturum çerezi (fmredux_session) alınamadı.".to_string()
    })?;

    let fallback_user = json.get("user").and_then(parse_user_value);
    let user = match fetch_me_with_token(&client, base, &token).await {
        Ok(Some(u)) => u,
        _ => fallback_user.ok_or_else(|| "Kullanıcı bilgisi alınamadı.".to_string())?,
    };

    save_stored_session(&StoredSession {
        token,
        user: user.clone(),
        verified_at: Utc::now().to_rfc3339(),
    })?;

    Ok(AuthSessionStatus {
        authenticated: true,
        offline_cached: false,
        user: Some(user),
        verification_required: false,
        pending_email: None,
    })
}

pub async fn resend_verification_email(api_base: &str, email: &str) -> Result<(), String> {
    let base = validate_https_url(api_base, true)?;
    let base = base.trim_end_matches('/');
    let clean_email = email.trim();
    if clean_email.is_empty() || !clean_email.contains('@') {
        return Err("Geçerli bir e-posta adresi gerekli.".into());
    }
    let client = build_auth_client(12)?;
    let resp = client
        .post(format!("{base}/api/auth/resend-verification"))
        .json(&serde_json::json!({ "email": clean_email }))
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna bağlanılamadı: {e}"))?;
    if !resp.status().is_success() {
        let json: serde_json::Value = resp
            .json()
            .await
            .unwrap_or_else(|_| serde_json::json!({}));
        let msg = json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Doğrulama e-postası gönderilemedi.");
        return Err(msg.to_string());
    }
    Ok(())
}

pub async fn verify_stored_session(api_base: &str) -> AuthSessionStatus {
    let Some(stored) = load_stored_session() else {
        return AuthSessionStatus {
            authenticated: false,
            offline_cached: false,
            user: None,
            verification_required: false,
            pending_email: None,
        };
    };

    let Ok(safe_base) = validate_https_url(api_base, true) else {
        return AuthSessionStatus {
            authenticated: true,
            offline_cached: true,
            user: Some(stored.user),
            verification_required: false,
            pending_email: None,
        };
    };
    let base = safe_base.trim_end_matches('/');

    let Ok(client) = build_auth_client(5) else {
        return AuthSessionStatus {
            authenticated: true,
            offline_cached: true,
            user: Some(stored.user),
            verification_required: false,
            pending_email: None,
        };
    };

    match fetch_me_with_token(&client, base, &stored.token).await {
        Ok(Some(fresh_user)) => {
            let _ = save_stored_session(&StoredSession {
                token: stored.token,
                user: fresh_user.clone(),
                verified_at: Utc::now().to_rfc3339(),
            });
            AuthSessionStatus {
                authenticated: true,
                offline_cached: false,
                user: Some(fresh_user),
                verification_required: false,
                pending_email: None,
            }
        }
        Ok(None) | Err(401) | Err(403) => {
            clear_stored_session();
            AuthSessionStatus {
                authenticated: false,
                offline_cached: false,
                user: None,
                verification_required: false,
                pending_email: None,
            }
        }
        Err(_) => AuthSessionStatus {
            authenticated: true,
            offline_cached: true,
            user: Some(stored.user),
            verification_required: false,
            pending_email: None,
        },
    }
}

pub async fn logout_from_site(api_base: &str) -> Result<(), String> {
    if let Some(stored) = load_stored_session() {
        if let Ok(safe_base) = validate_https_url(api_base, true) {
            let base = safe_base.trim_end_matches('/');
            if let Ok(client) = build_auth_client(4) {
                let _ = client
                    .post(format!("{base}/api/auth/logout"))
                    .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", stored.token))
                    .send()
                    .await;
            }
        }
    }
    clear_stored_session();
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorApplicationInput {
    pub creator_name: String,
    pub category: String,
    pub contact_email: String,
    pub social_handle: String,
    pub portfolio_url: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorApplicationResult {
    pub id: i64,
    pub status: String,
    pub created_at: String,
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

pub fn build_creator_application_payload(
    input: &CreatorApplicationInput,
    fallback_email: Option<&str>,
) -> Result<serde_json::Value, String> {
    let creator_name = input.creator_name.trim();
    if creator_name.chars().count() < 2 || creator_name.chars().count() > 80 {
        return Err("Yapımcı / stüdyo adı 2 ile 80 karakter arasında olmalı.".into());
    }
    let category = input.category.trim();
    let clean_category = if category.is_empty() {
        "Genel Mod"
    } else {
        category
    };
    let description = input.description.trim();
    if description.chars().count() < 10 || description.chars().count() > 2400 {
        return Err("Proje açıklaması en az 10, en fazla 2400 karakter olmalı.".into());
    }
    let social_handle = input.social_handle.trim();
    if social_handle.chars().count() > 120 {
        return Err("Discord / X kullanıcı adı 120 karakteri aşamaz.".into());
    }
    let portfolio_url = input.portfolio_url.trim();
    if portfolio_url.chars().count() > 300 {
        return Err("Portföy / mod bağlantısı 300 karakteri aşamaz.".into());
    }
    if !portfolio_url.is_empty() {
        validate_https_url(portfolio_url, false)?;
    }

    let raw_email = input.contact_email.trim();
    let final_email = if !raw_email.is_empty() {
        raw_email
    } else {
        fallback_email.unwrap_or("").trim()
    };
    if !final_email.is_empty()
        && (!final_email.contains('@') || !final_email.contains('.') || final_email.len() > 160)
    {
        return Err("Geçerli bir iletişim e-posta adresi girin.".into());
    }

    let title = truncate_chars(
        &format!("[Yapımcı Başvurusu] {creator_name} — {clean_category}"),
        140,
    );
    let mut lines = vec![
        format!("Yapımcı / Stüdyo: {creator_name}"),
        format!("Mod Kategorisi: {clean_category}"),
    ];
    if !social_handle.is_empty() {
        lines.push(format!("Discord / X: {social_handle}"));
    }
    if !portfolio_url.is_empty() {
        lines.push(format!("Portföy / Mod Linki: {portfolio_url}"));
    }
    lines.push(String::new());
    lines.push(description.to_string());
    let message = truncate_chars(&lines.join("\n"), 3000);

    let mut note_parts = Vec::new();
    if !social_handle.is_empty() {
        note_parts.push(format!("Social: {social_handle}"));
    }
    if !portfolio_url.is_empty() {
        note_parts.push(format!("URL: {portfolio_url}"));
    }
    note_parts.push(format!("Category: {clean_category}"));
    note_parts.push(concat!("Source: FMReduxLauncher/", env!("CARGO_PKG_VERSION")).into());
    let attachment_note = truncate_chars(&note_parts.join(" | "), 1000);

    let resolved_discord = if !social_handle.is_empty() {
        truncate_chars(social_handle, 64)
    } else {
        "Belirtilmedi (Launcher)".to_string()
    };

    Ok(serde_json::json!({
        "type": "mod_submission",
        "title": title,
        "message": message,
        "senderName": truncate_chars(creator_name, 80),
        "discordHandle": resolved_discord,
        "contactEmail": final_email,
        "gamePlatform": concat!("FMReduxLauncher/", env!("CARGO_PKG_VERSION")),
        "attachmentNote": attachment_note,
    }))
}

async fn post_feedback_payload(
    api_base: &str,
    payload: serde_json::Value,
    stored: Option<&StoredSession>,
    fallback_err: &str,
) -> Result<CreatorApplicationResult, String> {
    let safe_base = validate_https_url(api_base, true)?;
    let base = safe_base.trim_end_matches('/');

    let client = build_auth_client(25)?;
    let mut req = client.post(format!("{base}/api/v1/feedback")).json(&payload);
    if let Some(sess) = stored {
        req = req.header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", sess.token));
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna ulaşılamadı: {e}"))?;
    let status = resp.status();
    let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);

    if !status.is_success() {
        let msg = body
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or(fallback_err);
        return Err(msg.to_string());
    }

    let item = body.get("item").unwrap_or(&body);
    let id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
    let item_status = item
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("open")
        .to_string();
    let created_at = item
        .get("createdAt")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    Ok(CreatorApplicationResult {
        id,
        status: item_status,
        created_at,
    })
}

pub async fn submit_creator_application(
    api_base: &str,
    input: CreatorApplicationInput,
) -> Result<CreatorApplicationResult, String> {
    let stored = load_stored_session();
    let fallback_email = stored.as_ref().map(|s| s.user.email.as_str());
    let payload = build_creator_application_payload(&input, fallback_email)?;
    post_feedback_payload(api_base, payload, stored.as_ref(), "Başvuru gönderilemedi.").await
}

const MAX_SCREENSHOT_DATA_URL_LEN: usize = 4_200_000; // ~3 MB raw image

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BugReportInput {
    pub report_type: String,
    pub title: String,
    pub message: String,
    #[serde(default)]
    pub sender_name: String,
    #[serde(default)]
    pub discord_handle: String,
    pub contact_email: String,
    pub diagnostics_summary: String,
    #[serde(default)]
    pub screenshot_data_url: Option<String>,
    #[serde(default)]
    pub screenshot_filename: Option<String>,
}

fn validate_screenshot_data_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let allowed = trimmed.starts_with("data:image/png;base64,")
        || trimmed.starts_with("data:image/jpeg;base64,")
        || trimmed.starts_with("data:image/webp;base64,");
    if !allowed {
        return Err("Yalnızca PNG, JPG veya WebP ekran görüntüsü eklenebilir.".into());
    }
    if trimmed.len() > MAX_SCREENSHOT_DATA_URL_LEN {
        return Err("Ekran görüntüsü boyutu çok büyük (maks. 3 MB).".into());
    }
    let Some((_, b64)) = trimmed.split_once(";base64,") else {
        return Err("Geçersiz görsel verisi.".into());
    };
    if b64.trim().len() < 16 {
        return Err("Görsel verisi boş veya bozuk.".into());
    }
    Ok(trimmed.to_string())
}

pub fn build_bug_report_payload(
    input: &BugReportInput,
    fallback_email: Option<&str>,
    fallback_name: Option<&str>,
    fallback_discord: Option<&str>,
) -> Result<serde_json::Value, String> {
    let clean_type = match input.report_type.trim() {
        "bug" | "player_request" | "suggestion" => input.report_type.trim(),
        _ => "bug",
    };
    let title = input.title.trim();
    let title_len = title.chars().count();
    if title_len < 3 || title_len > 140 {
        return Err("Bildirim başlığı 3 ile 140 karakter arasında olmalı.".into());
    }
    let message = input.message.trim();
    let msg_len = message.chars().count();
    if msg_len < 5 || msg_len > 3000 {
        return Err("Detay açıklaması en az 5, en fazla 3000 karakter olmalı.".into());
    }
    let raw_email = input.contact_email.trim();
    let final_email = if !raw_email.is_empty() {
        raw_email
    } else {
        fallback_email.unwrap_or("").trim()
    };
    if !final_email.is_empty()
        && (!final_email.contains('@') || !final_email.contains('.') || final_email.len() > 160)
    {
        return Err("Geçerli bir iletişim e-posta adresi girin.".into());
    }

    let raw_name = input.sender_name.trim();
    let resolved_name = if !raw_name.is_empty() {
        truncate_chars(raw_name, 80)
    } else if let Some(fb) = fallback_name.map(str::trim).filter(|s| !s.is_empty()) {
        truncate_chars(fb, 80)
    } else {
        "FMRedux Kullanıcı".to_string()
    };

    let raw_discord = input.discord_handle.trim();
    let resolved_discord = if !raw_discord.is_empty() {
        truncate_chars(raw_discord, 64)
    } else if let Some(fb) = fallback_discord.map(str::trim).filter(|s| !s.is_empty()) {
        truncate_chars(fb, 64)
    } else {
        "Belirtilmedi (Launcher)".to_string()
    };

    let attachment_note = truncate_chars(input.diagnostics_summary.trim(), 1000);
    let mut payload = serde_json::json!({
        "type": clean_type,
        "title": title,
        "message": message,
        "senderName": resolved_name,
        "discordHandle": resolved_discord,
        "contactEmail": final_email,
        "gamePlatform": concat!("FMReduxLauncher/", env!("CARGO_PKG_VERSION")),
        "attachmentNote": attachment_note,
    });

    if let Some(ref raw_img) = input.screenshot_data_url {
        if !raw_img.trim().is_empty() {
            let clean_img = validate_screenshot_data_url(raw_img)?;
            if let Some(obj) = payload.as_object_mut() {
                obj.insert("screenshotDataUrl".into(), serde_json::Value::String(clean_img));
                if let Some(ref fname) = input.screenshot_filename {
                    let clean_name = truncate_chars(fname.trim(), 120);
                    if !clean_name.is_empty() {
                        obj.insert(
                            "screenshotFilename".into(),
                            serde_json::Value::String(clean_name),
                        );
                    }
                }
            }
        }
    }

    Ok(payload)
}

pub async fn submit_bug_report(
    api_base: &str,
    input: BugReportInput,
) -> Result<CreatorApplicationResult, String> {
    let stored = load_stored_session();
    let fallback_email = stored.as_ref().map(|s| s.user.email.as_str());
    let fallback_name = stored.as_ref().map(|s| s.user.display_name.as_str());
    let fallback_discord = stored
        .as_ref()
        .and_then(|s| s.user.discord_username.as_deref());
    let payload =
        build_bug_report_payload(&input, fallback_email, fallback_name, fallback_discord)?;
    post_feedback_payload(api_base, payload, stored.as_ref(), "Hata bildirimi gönderilemedi.").await
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;
    use tempfile::tempdir;

    #[test]
    fn builds_and_validates_bug_report_payload() {
        let short_title = BugReportInput {
            report_type: "bug".into(),
            title: "ab".into(),
            message: "Detay yeterli uzunlukta.".into(),
            sender_name: "".into(),
            discord_handle: "".into(),
            contact_email: "a@b.com".into(),
            diagnostics_summary: "".into(),
            screenshot_data_url: None,
            screenshot_filename: None,
        };
        assert!(build_bug_report_payload(&short_title, None, None, None).is_err());

        let short_msg = BugReportInput {
            report_type: "bug".into(),
            title: "BepInEx acilmiyor".into(),
            message: "kisa".into(),
            sender_name: "".into(),
            discord_handle: "".into(),
            contact_email: "".into(),
            diagnostics_summary: "".into(),
            screenshot_data_url: None,
            screenshot_filename: None,
        };
        assert!(build_bug_report_payload(&short_msg, None, None, None).is_err());

        let bad_img = BugReportInput {
            report_type: "bug".into(),
            title: "SVG denemesi".into(),
            message: "Guvenlik testi icin svg gonderimi reddedilmeli.".into(),
            sender_name: "Tester".into(),
            discord_handle: "aloneangel20".into(),
            contact_email: "".into(),
            diagnostics_summary: "".into(),
            screenshot_data_url: Some("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=".into()),
            screenshot_filename: Some("xss.svg".into()),
        };
        assert!(build_bug_report_payload(&bad_img, None, None, None).is_err());

        let valid = BugReportInput {
            report_type: "unknown_falls_back_to_bug".into(),
            title: "Kupa macinda skorboard kayiyor".into(),
            message: "Ziraat Turkiye Kupasi macinda ust bar biraz yukarida kaliyor.".into(),
            sender_name: "".into(),
            discord_handle: "@aloneangel20".into(),
            contact_email: "".into(),
            diagnostics_summary: "v0.0.1 | BepInEx: true | FMRunning: false".into(),
            screenshot_data_url: Some("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB".into()),
            screenshot_filename: Some("skorboard.png".into()),
        };
        let payload = build_bug_report_payload(
            &valid,
            Some("oyuncu@fmredux.com"),
            Some("Aloneangel"),
            None,
        )
        .unwrap();
        assert_eq!(payload["type"], "bug");
        assert_eq!(payload["senderName"], "Aloneangel");
        assert_eq!(payload["discordHandle"], "@aloneangel20");
        assert_eq!(payload["contactEmail"], "oyuncu@fmredux.com");
        assert!(payload["attachmentNote"].as_str().unwrap().contains("v0.0.1"));
        assert_eq!(payload["screenshotFilename"], "skorboard.png");
    }

    #[test]
    fn builds_and_validates_creator_application_payload() {
        let bad = CreatorApplicationInput {
            creator_name: "A".into(),
            category: "Skin".into(),
            contact_email: "test@fmredux.com".into(),
            social_handle: "@dev".into(),
            portfolio_url: "".into(),
            description: "Kısa".into(),
        };
        assert!(build_creator_application_payload(&bad, None).is_err());

        let bad_url = CreatorApplicationInput {
            creator_name: "Studio FM".into(),
            category: "Skin".into(),
            contact_email: "test@fmredux.com".into(),
            social_handle: "@dev".into(),
            portfolio_url: "javascript:alert(1)".into(),
            description: "FM27 için sıfırdan koyu tema skin paketi geliştiriyorum.".into(),
        };
        assert!(build_creator_application_payload(&bad_url, None).is_err());

        let ok = CreatorApplicationInput {
            creator_name: "Anatolia Mod Studio".into(),
            category: "Skin / UI".into(),
            contact_email: "".into(),
            social_handle: "discord:anatolia#01".into(),
            portfolio_url: "https://github.com/anatolia/fm27-skin".into(),
            description: "Süper Lig yayın temalı FM27 arayüz ve kupa paketi üretiyorum.".into(),
        };
        let payload =
            build_creator_application_payload(&ok, Some("owner@fmredux.com")).unwrap();
        assert_eq!(payload["type"], "mod_submission");
        assert_eq!(payload["contactEmail"], "owner@fmredux.com");
        assert!(payload["title"]
            .as_str()
            .unwrap()
            .contains("Anatolia Mod Studio"));
        assert!(payload["attachmentNote"]
            .as_str()
            .unwrap()
            .contains("https://github.com/anatolia/fm27-skin"));
    }

    #[test]
    fn extracts_session_cookie_from_set_cookie_headers() {
        let mut headers = HeaderMap::new();
        headers.append(SET_COOKIE, HeaderValue::from_static("other=123; Path=/"));
        headers.append(
            SET_COOKIE,
            HeaderValue::from_static(
                "fmredux_session=abcDEF012345; Path=/; HttpOnly; SameSite=Lax; Secure",
            ),
        );
        assert_eq!(
            extract_session_cookie(&headers).as_deref(),
            Some("abcDEF012345")
        );
    }

    #[test]
    fn session_store_save_load_and_clear_isolated() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("session.json");
        let sess = StoredSession {
            token: "tok123".into(),
            user: AuthUser {
                id: 7,
                email: "arda@fmredux.com".into(),
                display_name: "AloneAngel".into(),
                role: "admin".into(),
                discord_username: Some("aloneangel".into()),
                discord_avatar: None,
                preferred_locale: Some("tr".into()),
                email_verified: true,
            },
            verified_at: "2026-12-10T20:00:00Z".into(),
        };
        let raw = serde_json::to_string_pretty(&sess).unwrap();
        atomic_write_bytes(&path, raw.as_bytes()).unwrap();
        let decoded: StoredSession =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(decoded.token, "tok123");
        assert_eq!(decoded.user.display_name, "AloneAngel");
        fs::remove_file(&path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn is_fast_download_role_matches_supporter_and_staff_tiers() {
        for r in ["admin", "tester", "supporter", "patron", "pro", "vip", "shopier", "PATRON"] {
            assert!(is_fast_download_role(r), "expected fast tier for {r}");
        }
        for r in ["", "user", "member", "guest"] {
            assert!(!is_fast_download_role(r), "expected free tier for {r}");
        }
    }
}
