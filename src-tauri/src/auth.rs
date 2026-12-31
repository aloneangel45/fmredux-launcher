use chrono::Utc;
use reqwest::header::{COOKIE, HeaderMap, SET_COOKIE};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::security::{validate_https_url, validate_trusted_api_base_url};
#[cfg(test)]
use crate::security::atomic_write_bytes;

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
pub struct StoredSession {
    pub token: String,
    pub user: AuthUser,
    pub verified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedDownloadInfo {
    pub download_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

pub fn check_verified_email_policy(user: &AuthUser, action_label: &str) -> Result<(), String> {
    if user.email_verified || user.role.trim().eq_ignore_ascii_case("admin") {
        return Ok(());
    }
    Err(format!(
        "{action_label} için önce e-posta adresini ({}) doğrulamalısın. Gelen kutundaki doğrulama bağlantısına tıklayıp 'Doğruladım, Kontrol Et' butonuna bas.",
        user.email
    ))
}

pub fn check_download_and_license_session_policy(
    user: &AuthUser,
    action_label: &str,
) -> Result<(), String> {
    if user.email_verified || is_tester_role(&user.role) {
        return Ok(());
    }
    Err(format!(
        "{action_label} için önce e-posta adresini ({}) doğrulamalısın. Gelen kutundaki doğrulama bağlantısına tıklayıp 'Doğruladım, Kontrol Et' butonuna bas.",
        user.email
    ))
}

async fn load_and_maybe_refresh_session(api_base: &str, action_label: &str) -> Result<StoredSession, String> {
    let mut sess = load_stored_session().ok_or_else(|| {
        format!("{action_label} için önce FMRedux hesabına giriş yapmalısın.")
    })?;
    if !sess.user.email_verified && !sess.user.role.trim().eq_ignore_ascii_case("admin") {
        if let Ok(safe_base) = validate_trusted_api_base_url(api_base) {
            if let Ok(client) = build_auth_client(8) {
                if let Ok(Some(fresh)) = fetch_me_with_token(&client, &safe_base, &sess.token).await {
                    sess.user = fresh;
                    sess.verified_at = Utc::now().to_rfc3339();
                    let _ = save_stored_session(&sess);
                }
            }
        }
    }
    Ok(sess)
}

pub async fn require_verified_session(
    api_base: &str,
    action_label: &str,
) -> Result<StoredSession, String> {
    let sess = load_and_maybe_refresh_session(api_base, action_label).await?;
    check_verified_email_policy(&sess.user, action_label)?;
    Ok(sess)
}

pub async fn require_download_or_license_session(
    api_base: &str,
    action_label: &str,
) -> Result<StoredSession, String> {
    let sess = load_and_maybe_refresh_session(api_base, action_label).await?;
    check_download_and_license_session_policy(&sess.user, action_label)?;
    Ok(sess)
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

pub fn has_stored_session() -> bool {
    load_stored_session().is_some()
}

fn save_stored_session(sess: &StoredSession) -> Result<(), String> {
    let p = session_file_path();
    let json = serde_json::to_string_pretty(sess).map_err(|e| e.to_string())?;
    crate::security::atomic_write_private_bytes(&p, json.as_bytes())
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

/// All FMRedux mods download at full uncapped speed (V2 Monetization Plan — 2 MB/s cap removed).
pub fn is_fast_download_role(role: &str) -> bool {
    let _ = role;
    true
}

pub fn current_download_limit_bps() -> Option<u64> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomOrderItem {
    pub id: u64,
    pub order_ref: String,
    pub order_type: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub status: String, // "pending" | "in_progress" | "delivered"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_endpoint: Option<String>,
    #[serde(default)]
    pub requires_license: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<String>,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserEntitlements {
    pub plan_tier: String, // "free" | "supporter" | "pro" | "vip"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_plan_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_expires_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_source: Option<String>,
    #[serde(default)]
    pub vip_free_voice_used: bool,
    #[serde(default)]
    pub vip_slots_used: u32,
    #[serde(default = "default_vip_slots_max")]
    pub vip_slots_max: u32,
    #[serde(default)]
    pub authorized_channels: Vec<String>,
}

fn default_vip_slots_max() -> u32 {
    20
}

impl UserEntitlements {
    pub fn free_default() -> Self {
        Self {
            plan_tier: "free".into(),
            raw_plan_tier: None,
            plan_expires_at: None,
            plan_source: None,
            vip_free_voice_used: false,
            vip_slots_used: 0,
            vip_slots_max: 20,
            authorized_channels: vec!["stable".into()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedeemCodeResult {
    pub ok: bool,
    pub tier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_expires_at: Option<String>,
    #[serde(default)]
    pub duration_days: u32,
    pub message: String,
}

pub fn normalize_plan_tier(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "vip" | "studio_vip" | "studio-vip" => "vip",
        "pro" | "founder" => "pro",
        "supporter" | "patron" | "donor" | "sponsor" => "supporter",
        _ => "free",
    }
}

pub fn plan_tier_rank(raw: &str) -> u8 {
    match normalize_plan_tier(raw) {
        "vip" => 3,
        "pro" => 2,
        "supporter" => 1,
        _ => 0,
    }
}

pub fn tier_allows_access(user_tier: &str, min_tier: &str, role: &str) -> bool {
    if matches!(role.trim().to_ascii_lowercase().as_str(), "admin" | "tester") {
        return true;
    }
    plan_tier_rank(user_tier) >= plan_tier_rank(min_tier)
}

pub fn current_device_hash() -> String {
    static DEVICE_HASH_CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DEVICE_HASH_CACHE
        .get_or_init(|| {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            #[cfg(windows)]
            {
                use winreg::RegKey;
                use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
                if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
                    r"SOFTWARE\Microsoft\Cryptography",
                    KEY_READ | KEY_WOW64_64KEY,
                ) {
                    if let Ok(guid) = key.get_value::<String, _>("MachineGuid") {
                        let val = guid.trim();
                        if !val.is_empty() {
                            hasher.update(val.as_bytes());
                        }
                    }
                }
            }
            #[cfg(target_os = "macos")]
            {
                if let Ok(out) = std::process::Command::new("ioreg")
                    .args(["-rd1", "-c", "IOPlatformExpertDevice"])
                    .output()
                {
                    if out.status.success() {
                        let s = String::from_utf8_lossy(&out.stdout);
                        for line in s.lines() {
                            if line.contains("IOPlatformUUID") {
                                hasher.update(line.trim().as_bytes());
                                break;
                            }
                        }
                    }
                }
            }
            if let Ok(host) = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")) {
                hasher.update(host.trim().to_ascii_lowercase().as_bytes());
            }
            let digest = hasher.finalize();
            format!("pc_{}", hex::encode(&digest[..16]))
        })
        .clone()
}

pub fn parse_cloudflare_trace_country(body: &str) -> Option<String> {
    for line in body.lines() {
        if let Some(code) = line.trim().strip_prefix("loc=") {
            let clean = code.trim().to_ascii_uppercase();
            if clean.len() == 2 && clean.chars().all(|c| c.is_ascii_uppercase()) {
                return Some(clean);
            }
        }
    }
    None
}

fn detect_os_country_fallback() -> String {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Control Panel\International\Geo")
        {
            if let Ok(name) = key.get_value::<String, _>("Name") {
                let val = name.trim().to_ascii_uppercase();
                if val.len() == 2 && val.chars().all(|c| c.is_ascii_uppercase()) {
                    return val;
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for key in ["LC_ALL", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                let base = val.split('.').next().unwrap_or(&val);
                if let Some((_, region)) = base.split_once('_') {
                    let clean = region.trim().to_ascii_uppercase();
                    if clean.len() == 2 && clean.chars().all(|c| c.is_ascii_uppercase()) {
                        return clean;
                    }
                }
            }
        }
        if let Ok(out) = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleLocale"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some((_, region)) = s.trim().split_once('_') {
                    let clean = region.trim().chars().take(2).collect::<String>().to_ascii_uppercase();
                    if clean.len() == 2 && clean.chars().all(|c| c.is_ascii_uppercase()) {
                        return clean;
                    }
                }
            }
        }
    }
    String::new()
}

/// Detects the user's 2-letter ISO country code using our own Cloudflare CDN trace endpoint
/// (zero third-party services), falling back to OS region settings when offline.
pub async fn detect_user_country() -> String {
    if let Ok(client) = crate::security::build_resilient_http_client(3, None, Some(4)) {
        if let Ok(resp) = client.get("https://cdn.fmredux.com/cdn-cgi/trace").send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Some(code) = parse_cloudflare_trace_country(&body) {
                        return code;
                    }
                }
            }
        }
    }
    detect_os_country_fallback()
}

pub async fn fetch_entitlements(api_base: &str) -> Result<UserEntitlements, String> {
    let Some(sess) = load_stored_session() else {
        return Ok(UserEntitlements::free_default());
    };
    let safe_base = validate_trusted_api_base_url(api_base)?;
    let url = format!("{}/api/me/entitlements", safe_base.trim_end_matches('/'));
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client(8, None, Some(10))?;
    let resp = client
        .get(&url)
        .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna bağlanılamadı: {e}"))?;

    if !resp.status().is_success() {
        return Ok(UserEntitlements::free_default());
    }
    let v: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
    let tier = normalize_plan_tier(
        v.get("planTier")
            .or_else(|| v.get("tier"))
            .and_then(|x| x.as_str())
            .unwrap_or("free"),
    )
    .to_string();
    let channels = v
        .get("authorizedChannels")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| {
            if tier == "free" {
                vec!["stable".into()]
            } else {
                vec!["stable".into(), "early_access".into()]
            }
        });
    let raw_tier = v
        .get("rawPlanTier")
        .and_then(|x| x.as_str())
        .map(|s| normalize_plan_tier(s).to_string());
    Ok(UserEntitlements {
        plan_tier: tier,
        raw_plan_tier: raw_tier,
        plan_expires_at: v
            .get("planExpiresAt")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        plan_source: v
            .get("planSource")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        vip_free_voice_used: v
            .get("vipFreeVoiceUsed")
            .and_then(|x| x.as_bool())
            .unwrap_or(false),
        vip_slots_used: v
            .get("vipSlotsUsed")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32,
        vip_slots_max: v
            .get("vipSlotsLimit")
            .or_else(|| v.get("vipSlotsMax"))
            .and_then(|x| x.as_u64())
            .unwrap_or(20) as u32,
        authorized_channels: channels,
    })
}

pub async fn redeem_pro_code(api_base: &str, code: &str) -> Result<RedeemCodeResult, String> {
    let cleaned = code.trim().to_ascii_uppercase();
    if cleaned.len() < 6 || cleaned.len() > 40 {
        return Err("Geçerli bir aktivasyon kodu girin (örn. FMRX-XXXX-XXXX).".into());
    }
    let sess = require_verified_session(
        api_base,
        "Ücretli üyelik ve aktivasyon kodu kullanımı",
    )
    .await?;
    let safe_base = validate_trusted_api_base_url(api_base)?;
    let url = format!("{}/api/pro/redeem", safe_base.trim_end_matches('/'));
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client(10, None, Some(15))?;
    let resp = client
        .post(&url)
        .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .json(&serde_json::json!({ "code": cleaned, "deviceHash": device_hash }))
        .send()
        .await
        .map_err(|e| format!("fmredux.com sunucusuna bağlanılamadı: {e}"))?;

    let status = resp.status();
    let v: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
    if !status.is_success() {
        let msg = v
            .get("error")
            .or_else(|| v.get("message"))
            .and_then(|x| x.as_str())
            .unwrap_or("Aktivasyon kodu doğrulanamadı veya zaten kullanılmış.");
        return Err(msg.to_string());
    }
    let tier = normalize_plan_tier(
        v.get("tier")
            .or_else(|| v.get("planTier"))
            .and_then(|x| x.as_str())
            .unwrap_or("pro"),
    )
    .to_string();
    Ok(RedeemCodeResult {
        ok: true,
        tier: tier.clone(),
        plan_expires_at: v
            .get("planExpiresAt")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        duration_days: v
            .get("durationDays")
            .and_then(|x| x.as_u64())
            .unwrap_or(30) as u32,
        message: v
            .get("message")
            .and_then(|x| x.as_str())
            .unwrap_or(&format!("Kod aktive edildi! Yeni kademe: {}", tier.to_ascii_uppercase()))
            .to_string(),
    })
}

pub async fn resolve_protected_download_endpoint_url(
    endpoint_url: &str,
) -> Result<ProtectedDownloadInfo, String> {
    let origin = crate::security::trusted_fmredux_mod_download_origin(endpoint_url)
        .ok_or_else(|| "Geçersiz veya güvenilmeyen mod indirme bağlantısı.".to_string())?;
    let sess = require_download_or_license_session(&origin, "Mod indirmesi").await?;
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client_no_redirect(10, None, Some(15))?;
    let resp = client
        .get(endpoint_url)
        .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .send()
        .await
        .map_err(|e| format!("İndirme yetkisi doğrulanamadı: {e}"))?;

    let status = resp.status();
    if status.is_redirection() {
        let loc = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| "Sunucudan geçerli yönlendirme bağlantısı alınamadı.".to_string())?;
        let safe_loc = validate_https_url(loc, cfg!(any(debug_assertions, test)))?;
        return Ok(ProtectedDownloadInfo {
            download_url: safe_loc,
            sha256: None,
            version: None,
        });
    }

    let v: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
    if !status.is_success() {
        let server_msg = v
            .get("error")
            .or_else(|| v.get("message"))
            .and_then(|x| x.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let msg = if let Some(m) = server_msg {
            m
        } else if status == reqwest::StatusCode::UNAUTHORIZED {
            "Oturum süresi dolmuş veya giriş yapılmamış. Lütfen sağ üstten hesabınızı yenileyip tekrar deneyin."
        } else {
            "Bu erken erişim sürümü için aktif Supporter / Pro / VIP üyeliği gerekli."
        };
        return Err(msg.to_string());
    }
    let dl = v
        .get("downloadUrl")
        .or_else(|| v.get("url"))
        .and_then(|x| x.as_str())
        .ok_or_else(|| "Sunucudan geçerli indirme bağlantısı alınamadı.".to_string())?;
    let safe_dl = validate_https_url(dl, false)?;
    let sha256 = v
        .get("sha256")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(ProtectedDownloadInfo {
        download_url: safe_dl,
        sha256,
        version,
    })
}

pub async fn resolve_protected_download_url_info(
    api_base: &str,
    slug: &str,
    version: Option<&str>,
) -> Result<ProtectedDownloadInfo, String> {
    let clean_slug = crate::license::canonical_license_slug("", slug);
    if clean_slug.is_empty()
        || !clean_slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("Geçersiz mod slug değeri.".into());
    }
    let safe_base = validate_trusted_api_base_url(api_base)?;
    let mut url = format!(
        "{}/api/v1/mods/{clean_slug}/download",
        safe_base.trim_end_matches('/')
    );
    if let Some(ver) = version.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if !ver
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
        {
            return Err("Geçersiz mod sürüm değeri.".into());
        }
        url.push_str("?version=");
        url.push_str(ver);
    }
    resolve_protected_download_endpoint_url(&url).await
}

pub async fn resolve_protected_download_url(
    api_base: &str,
    slug: &str,
    version: Option<&str>,
) -> Result<String, String> {
    resolve_protected_download_url_info(api_base, slug, version)
        .await
        .map(|info| info.download_url)
}

fn resolve_trusted_order_endpoint(raw: Option<&str>, safe_base: &str, is_license: bool) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let full = if trimmed.starts_with('/') {
        format!("{}{trimmed}", safe_base.trim_end_matches('/'))
    } else {
        trimmed.to_string()
    };
    let ok = if is_license {
        crate::security::trusted_fmredux_custom_order_license_origin(&full).is_some()
    } else {
        crate::security::trusted_fmredux_mod_download_origin(&full).is_some()
    };
    if ok { Some(full) } else { None }
}

pub fn parse_custom_orders_json(val: &serde_json::Value, safe_base: &str) -> Vec<CustomOrderItem> {
    let arr = val
        .get("orders")
        .or_else(|| val.get("items"))
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array());
    let Some(list) = arr else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in list {
        let order_ref = item
            .get("orderRef")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .trim()
            .to_string();
        if order_ref.is_empty()
            || !order_ref
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            continue;
        }
        let id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let order_type = item
            .get("orderType")
            .and_then(|v| v.as_str())
            .unwrap_or("custom")
            .trim()
            .to_ascii_lowercase();
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(&order_ref)
            .to_string();
        let summary = item
            .get("summary")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let status = item
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("pending")
            .trim()
            .to_ascii_lowercase();
        let mod_id = item
            .get("modId")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| crate::manifest::validate_mod_id(s).is_ok());
        let version = item
            .get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let file_size_bytes = item.get("fileSizeBytes").and_then(|v| v.as_u64());
        let sha256 = item
            .get("sha256")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));
        let requires_license = item
            .get("requiresLicense")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let default_dl = if status == "delivered" {
            Some(format!(
                "{}/api/me/custom-orders/{order_ref}/download",
                safe_base.trim_end_matches('/')
            ))
        } else {
            None
        };
        let default_lic = if status == "delivered" && requires_license {
            Some(format!(
                "{}/api/me/custom-orders/{order_ref}/license",
                safe_base.trim_end_matches('/')
            ))
        } else {
            None
        };
        let download_endpoint = resolve_trusted_order_endpoint(
            item.get("downloadEndpoint")
                .or_else(|| item.get("downloadUrl"))
                .and_then(|v| v.as_str()),
            safe_base,
            false,
        )
        .or(default_dl);
        let license_endpoint = resolve_trusted_order_endpoint(
            item.get("licenseEndpoint").and_then(|v| v.as_str()),
            safe_base,
            true,
        )
        .or(default_lic);
        let delivered_at = item
            .get("deliveredAt")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let created_at = item
            .get("createdAt")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let notes = item
            .get("notes")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        out.push(CustomOrderItem {
            id,
            order_ref,
            order_type,
            title,
            summary,
            status,
            mod_id,
            version,
            file_size_bytes,
            sha256,
            download_endpoint,
            license_endpoint,
            requires_license,
            delivered_at,
            created_at,
            notes,
        });
    }
    out
}

pub async fn fetch_my_custom_orders(api_base: &str) -> Result<Vec<CustomOrderItem>, String> {
    let Some(sess) = load_stored_session() else {
        return Ok(Vec::new());
    };
    let safe_base = validate_trusted_api_base_url(api_base)?;
    let url = format!("{}/api/me/custom-orders", safe_base.trim_end_matches('/'));
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client(8, None, Some(12))?;
    let resp = match client
        .get(&url)
        .header(COOKIE, format!("{SESSION_COOKIE_PREFIX}{}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(Vec::new()),
    };
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND
        || status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
    {
        return Ok(Vec::new());
    }
    if !status.is_success() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        Err(_) => return Ok(Vec::new()),
    };
    Ok(parse_custom_orders_json(&val, &safe_base))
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
    let base = validate_trusted_api_base_url(api_base)?;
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
    let base = validate_trusted_api_base_url(api_base)?;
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
    let base = validate_trusted_api_base_url(api_base)?;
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

    let Ok(safe_base) = validate_trusted_api_base_url(api_base) else {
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
        if let Ok(safe_base) = validate_trusted_api_base_url(api_base) {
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
    let safe_base = validate_trusted_api_base_url(api_base)?;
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
    fn plan_tier_ranking_and_access_checks() {
        assert_eq!(normalize_plan_tier("studio_vip"), "vip");
        assert_eq!(normalize_plan_tier("founder"), "pro");
        assert_eq!(normalize_plan_tier("patron"), "supporter");
        assert_eq!(normalize_plan_tier("unknown"), "free");
        assert!(!tier_allows_access("free", "supporter", "user"));
        assert!(tier_allows_access("supporter", "supporter", "user"));
        assert!(!tier_allows_access("supporter", "pro", "user"));
        assert!(tier_allows_access("pro", "pro", "user"));
        assert!(tier_allows_access("vip", "pro", "user"));
        assert!(tier_allows_access("free", "vip", "admin"));
        assert!(tier_allows_access("free", "pro", "tester"));
        assert!(current_download_limit_bps().is_none());
    }

    #[test]
    fn enforces_verified_email_for_purchases_and_early_access() {
        let unverified = AuthUser {
            id: 42,
            email: "newuser@example.com".into(),
            display_name: "NewUser".into(),
            role: "user".into(),
            discord_username: None,
            discord_avatar: None,
            preferred_locale: Some("tr".into()),
            email_verified: false,
        };
        let err = check_verified_email_policy(&unverified, "Kod aktivasyonu").unwrap_err();
        assert!(err.contains("newuser@example.com"));
        assert!(err.contains("doğrulamalısın"));

        let mut verified = unverified.clone();
        verified.email_verified = true;
        assert!(check_verified_email_policy(&verified, "Kod aktivasyonu").is_ok());

        let mut admin_unverified = unverified.clone();
        admin_unverified.role = "admin".into();
        assert!(check_verified_email_policy(&admin_unverified, "Kod aktivasyonu").is_ok());

        // Download & license policy allows testers and admins even if email isn't verified yet,
        // while keeping regular unverified users blocked.
        assert!(check_download_and_license_session_policy(&unverified, "Mod indirmesi").is_err());
        assert!(check_download_and_license_session_policy(&verified, "Mod indirmesi").is_ok());
        assert!(check_download_and_license_session_policy(&admin_unverified, "Mod indirmesi").is_ok());
        let mut tester_unverified = unverified;
        tester_unverified.role = "tester".into();
        assert!(check_verified_email_policy(&tester_unverified, "Kod aktivasyonu").is_err());
        assert!(check_download_and_license_session_policy(&tester_unverified, "Mod indirmesi").is_ok());
    }

    #[test]
    fn parses_cloudflare_trace_country_codes() {
        let tr = "fl=520f186\nh=cdn.fmredux.com\nloc=TR\ntls=TLSv1.3\n";
        assert_eq!(parse_cloudflare_trace_country(tr).as_deref(), Some("TR"));
        let de = "loc=de\n";
        assert_eq!(parse_cloudflare_trace_country(de).as_deref(), Some("DE"));
        assert!(parse_cloudflare_trace_country("loc=INVALID\n").is_none());
        assert!(parse_cloudflare_trace_country("h=cdn.fmredux.com\n").is_none());
    }

    #[test]
    fn device_hash_reads_winreg_without_subprocess() {
        let h = current_device_hash();
        assert!(h.starts_with("pc_") && h.len() == 35, "bad hash: {h}");
        assert_eq!(h, current_device_hash());
        println!("device_hash={h}");
    }

    #[test]
    fn parses_custom_orders_and_blocks_untrusted_endpoints() {
        let payload = serde_json::json!({
            "orders": [
                {
                    "id": 101,
                    "orderRef": "ORD-2026-STRM01",
                    "orderType": "streamer",
                    "title": "Yayıncı Özel Stüdyo Paketi — ArdaTV",
                    "summary": "Özel sağ üst logo + maç önü jenerik + spiker girişi",
                    "status": "delivered",
                    "modId": "fmredux.custom-ord-2026-strm01",
                    "version": "1.0.0",
                    "fileSizeBytes": 12456789,
                    "sha256": "a".repeat(64),
                    "downloadEndpoint": "/api/me/custom-orders/ORD-2026-STRM01/download",
                    "licenseEndpoint": "/api/me/custom-orders/ORD-2026-STRM01/license",
                    "requiresLicense": true,
                    "deliveredAt": "2026-12-30T00:00:00Z",
                    "createdAt": "2026-12-29T18:00:00Z"
                },
                {
                    "id": 102,
                    "orderRef": "ORD-EVIL",
                    "orderType": "voice",
                    "title": "Untrusted Override Test",
                    "status": "delivered",
                    "downloadEndpoint": "https://evil.example.com/api/me/custom-orders/ORD-EVIL/download",
                    "licenseEndpoint": "https://evil.example.com/api/me/custom-orders/ORD-EVIL/license",
                    "requiresLicense": true,
                    "createdAt": "2026-12-29T18:00:00Z"
                },
                {
                    "id": 103,
                    "orderRef": "../traversal",
                    "orderType": "voice",
                    "title": "Should Be Skipped",
                    "status": "delivered",
                    "createdAt": "2026-12-29T18:00:00Z"
                }
            ]
        });

        let parsed = parse_custom_orders_json(&payload, "https://fmredux.com");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].order_ref, "ORD-2026-STRM01");
        assert_eq!(
            parsed[0].download_endpoint.as_deref(),
            Some("https://fmredux.com/api/me/custom-orders/ORD-2026-STRM01/download")
        );
        assert_eq!(
            parsed[0].license_endpoint.as_deref(),
            Some("https://fmredux.com/api/me/custom-orders/ORD-2026-STRM01/license")
        );
        // Untrusted evil host gets ignored and falls back strictly to trusted fmredux.com
        assert_eq!(
            parsed[1].download_endpoint.as_deref(),
            Some("https://fmredux.com/api/me/custom-orders/ORD-EVIL/download")
        );
        assert_eq!(
            parsed[1].license_endpoint.as_deref(),
            Some("https://fmredux.com/api/me/custom-orders/ORD-EVIL/license")
        );
    }
}
