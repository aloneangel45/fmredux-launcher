use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use chrono::Utc;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use reqwest::header::COOKIE;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::auth::{current_device_hash, require_download_or_license_session};
use crate::crypto::FMREDUX_PUBLIC_KEY_B64;
use crate::security::{atomic_write_bytes, validate_trusted_api_base_url};

pub const MOD_LICENSE_FILENAME: &str = ".fmredux.lic";
const LICENSE_SCHEMA_VERSION: u32 = 1;
pub const PROACTIVE_REFRESH_DAYS: i64 = 3;
const PROACTIVE_REFRESH_SECS: i64 = PROACTIVE_REFRESH_DAYS * 86_400;

pub const KNOWN_LICENSED_MOD_IDS: &[&str] = &[
    "fmredux.superlig-stadyum-3d",
    "fmredux.superlig-atmosfer",
    "fmredux.english-commentary",
];

pub fn canonical_license_slug(mod_id: &str, raw_slug: &str) -> String {
    let candidate = if !raw_slug.trim().is_empty() {
        raw_slug.trim()
    } else {
        mod_id.trim()
    };
    let mut lower = candidate.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_prefix("fmredux.") {
        lower = stripped.to_string();
    }
    let normalized = lower
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    match normalized.as_str() {
        "broadcast-ui" | "fmredux-broadcast-ui" | "broadcast-ui-fm27" => "tv-yayin-paketi".into(),
        "fm24-skin" | "fmredux-fm24-skin" | "fm24-edition-skin" | "fm24-edition-skin-fm27" => {
            "fm24-skin-pack".into()
        }
        "cim-saha-yamasi" | "fmredux-pitch-weather" => "pitch-weather".into(),
        "turkce-spiker-fm27" | "fm27-turkce-spiker" => "turkce-spiker".into(),
        "modular-scoreboard"
        | "fmredux-modular-scoreboard"
        | "moduler-skorbord"
        | "superlig-skorbord"
        | "modular-superlig-scoreboard" => "moduler-superlig-skorbord".into(),
        "club-hud" | "fmredux-club-hud" | "clubhud" => "club-hud".into(),
        _ => normalized,
    }
}

pub fn mod_requires_device_license(
    mod_id: &str,
    channel: Option<&str>,
    min_tier: Option<&str>,
    requires_protected: Option<bool>,
) -> bool {
    if requires_protected == Some(true) {
        return true;
    }
    if matches!(
        channel.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("early_access")
    ) {
        return true;
    }
    if let Some(t) = min_tier {
        if crate::auth::normalize_plan_tier(t) != "free" {
            return true;
        }
    }
    let id_lower = mod_id.trim().to_ascii_lowercase();
    KNOWN_LICENSED_MOD_IDS.contains(&id_lower.as_str())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModLicenseFile {
    pub schema: u32,
    pub mod_id: String,
    pub device_hash: String,
    pub plan_tier: String,
    pub issued_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// Deterministic canonical JSON payload (signature field excluded) for Ed25519 signing/verification.
pub fn canonical_license_payload(lic: &ModLicenseFile) -> Result<Vec<u8>, String> {
    let mut unsigned = lic.clone();
    unsigned.signature = None;
    serde_json::to_vec(&unsigned).map_err(|e| format!("Lisans serileştirme hatası: {e}"))
}

/// Alphabetically sorted-key canonical JSON payload (signature field excluded),
/// matching the live `fmredux.com` `/api/v1/mods/[slug]/license` Ed25519 signing format.
pub fn sorted_canonical_license_payload(lic: &ModLicenseFile) -> Result<Vec<u8>, String> {
    let mut map = std::collections::BTreeMap::<&'static str, serde_json::Value>::new();
    map.insert("deviceHash", serde_json::Value::String(lic.device_hash.clone()));
    if let Some(ref exp) = lic.expires_at {
        map.insert("expiresAt", serde_json::Value::String(exp.clone()));
    }
    map.insert("issuedAt", serde_json::Value::String(lic.issued_at.clone()));
    map.insert("modId", serde_json::Value::String(lic.mod_id.clone()));
    map.insert("planTier", serde_json::Value::String(lic.plan_tier.clone()));
    map.insert("schema", serde_json::Value::Number(lic.schema.into()));
    serde_json::to_vec(&map).map_err(|e| format!("Lisans serileştirme hatası: {e}"))
}

pub fn sign_license_with_secret_b64(
    lic: &mut ModLicenseFile,
    secret_b64: &str,
) -> Result<(), String> {
    let bytes = B64
        .decode(secret_b64.trim())
        .map_err(|e| format!("Geçersiz imza anahtarı (base64): {e}"))?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "İmza anahtarı 32 bayt olmalı.".to_string())?;
    let signing = SigningKey::from_bytes(&arr);
    let payload = canonical_license_payload(lic)?;
    let sig: Signature = signing.sign(&payload);
    lic.signature = Some(format!("ed25519:{}", B64.encode(sig.to_bytes())));
    Ok(())
}

pub fn verify_mod_license_with_key(
    lic: &ModLicenseFile,
    expected_device_hash: &str,
    pubkey_b64: &str,
) -> bool {
    if lic.schema != LICENSE_SCHEMA_VERSION {
        return false;
    }
    if lic.device_hash.trim().to_ascii_lowercase()
        != expected_device_hash.trim().to_ascii_lowercase()
    {
        return false;
    }
    if let Some(ref exp) = lic.expires_at {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(exp) {
            if dt.with_timezone(&Utc) < Utc::now() {
                return false;
            }
        }
    }
    let Some(ref sig_str) = lic.signature else {
        return false;
    };
    let Some(sig_b64) = sig_str.strip_prefix("ed25519:") else {
        return false;
    };
    let Ok(pk_bytes) = B64.decode(pubkey_b64.trim()) else {
        return false;
    };
    let Ok(pk_arr) = <[u8; 32]>::try_from(pk_bytes.as_slice()) else {
        return false;
    };
    let Ok(verifying) = VerifyingKey::from_bytes(&pk_arr) else {
        return false;
    };
    let Ok(sig_bytes) = B64.decode(sig_b64.trim()) else {
        return false;
    };
    let Ok(sig_arr) = <[u8; 64]>::try_from(sig_bytes.as_slice()) else {
        return false;
    };
    let sig = Signature::from_bytes(&sig_arr);
    let Ok(payload) = canonical_license_payload(lic) else {
        return false;
    };
    let Ok(sorted_payload) = sorted_canonical_license_payload(lic) else {
        return false;
    };
    verifying.verify(&payload, &sig).is_ok() || verifying.verify(&sorted_payload, &sig).is_ok()
}

pub fn verify_mod_license_signature(lic: &ModLicenseFile, expected_device_hash: &str) -> bool {
    verify_mod_license_with_key(lic, expected_device_hash, FMREDUX_PUBLIC_KEY_B64)
}

/// Returns `true` when the license is invalid, bound to another device/mod, has an unparseable
/// expiry timestamp, or expires within `refresh_window_secs`.
pub fn license_needs_proactive_refresh_with_key(
    lic: &ModLicenseFile,
    expected_mod_id: &str,
    expected_device_hash: &str,
    refresh_window_secs: i64,
    pubkey_b64: &str,
) -> bool {
    if !verify_mod_license_with_key(lic, expected_device_hash, pubkey_b64) {
        return true;
    }
    let exp_mod = expected_mod_id.trim();
    if !exp_mod.is_empty() && !lic.mod_id.trim().eq_ignore_ascii_case(exp_mod) {
        return true;
    }
    if let Some(ref exp) = lic.expires_at {
        let Ok(dt) = chrono::DateTime::parse_from_rfc3339(exp) else {
            return true;
        };
        let remaining = dt.with_timezone(&Utc) - Utc::now();
        if remaining.num_seconds() < refresh_window_secs {
            return true;
        }
    }
    false
}

/// Checks whether a `.fmredux.lic` file on disk is missing, corrupt, invalid, bound to another
/// mod/device, or within the 3-day proactive refresh window.
pub fn license_file_needs_refresh(
    lic_path: &Path,
    expected_mod_id: &str,
    expected_device_hash: &str,
) -> bool {
    let Ok(raw) = std::fs::read_to_string(lic_path) else {
        return true;
    };
    let Ok(parsed) = serde_json::from_str::<ModLicenseFile>(&raw) else {
        return true;
    };
    license_needs_proactive_refresh_with_key(
        &parsed,
        expected_mod_id,
        expected_device_hash,
        PROACTIVE_REFRESH_SECS,
        FMREDUX_PUBLIC_KEY_B64,
    )
}

/// Reads raw `.fmredux.lic` JSON if it is currently cryptographically valid (not yet expired)
/// for the given mod and device — used for offline self-healing of deployed DLL directories.
pub fn read_valid_mod_license_json(
    lic_path: &Path,
    expected_mod_id: &str,
    expected_device_hash: &str,
) -> Option<String> {
    let raw = std::fs::read_to_string(lic_path).ok()?;
    let parsed = serde_json::from_str::<ModLicenseFile>(&raw).ok()?;
    let exp_mod = expected_mod_id.trim();
    if !exp_mod.is_empty() && !parsed.mod_id.trim().eq_ignore_ascii_case(exp_mod) {
        return None;
    }
    if verify_mod_license_signature(&parsed, expected_device_hash) {
        Some(raw)
    } else {
        None
    }
}

pub fn write_mod_license_file(target_dir: &Path, license_json: &str) -> Result<PathBuf, String> {
    let parsed: ModLicenseFile = serde_json::from_str(license_json)
        .map_err(|e| format!("Geçersiz lisans JSON verisi: {e}"))?;
    let expected = current_device_hash();
    if !verify_mod_license_signature(&parsed, &expected) {
        return Err("Lisans imzası veya cihaz eşleşmesi doğrulanamadı.".into());
    }
    let out_path = target_dir.join(MOD_LICENSE_FILENAME);
    let formatted = serde_json::to_vec_pretty(&parsed)
        .map_err(|e| format!("Lisans yazılamadı: {e}"))?;
    atomic_write_bytes(&out_path, &formatted)?;
    Ok(out_path)
}

/// Fetches a device-bound signed `.fmredux.lic` JSON from a personal custom-order endpoint
/// (`/api/me/custom-orders/<orderRef>/license`). Returns `Ok(None)` cleanly on `404`.
pub async fn fetch_custom_order_license_from_endpoint(
    endpoint_url: &str,
) -> Result<Option<String>, String> {
    let origin = crate::security::trusted_fmredux_custom_order_license_origin(endpoint_url)
        .ok_or_else(|| "Geçersiz veya güvenilmeyen özel sipariş lisans bağlantısı.".to_string())?;
    let sess = require_download_or_license_session(
        &origin,
        "Kişiye özel sipariş lisansı (.fmredux.lic) üretimi",
    )
    .await?;
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client(10, None, Some(15))?;
    let resp = client
        .post(endpoint_url)
        .header(COOKIE, format!("fmredux_session={}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .json(&serde_json::json!({ "deviceHash": device_hash }))
        .send()
        .await
        .map_err(|e| format!("Lisans sunucusuna bağlanılamadı: {e}"))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        let v: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
        let msg = v
            .get("error")
            .or_else(|| v.get("message"))
            .and_then(|x| x.as_str())
            .unwrap_or("Bu özel sipariş için cihaz lisansı alınamadı.");
        return Err(msg.to_string());
    }

    let raw = resp.text().await.map_err(|e| format!("Lisans yanıtı okunamadı: {e}"))?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
        if let Some(inner) = val.get("license") {
            return Ok(Some(inner.to_string()));
        }
    }
    Ok(Some(raw))
}

/// Fetches a device-bound signed `.fmredux.lic` JSON for an early-access mod from fmredux.com.
/// Requires a verified email account and returns `Ok(None)` cleanly if the server returns `404`.
pub async fn fetch_mod_license_from_site(
    api_base: &str,
    slug: &str,
) -> Result<Option<String>, String> {
    let clean_slug = canonical_license_slug("", slug);
    if clean_slug.is_empty()
        || !clean_slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("Geçersiz mod slug değeri.".into());
    }
    let safe_base = validate_trusted_api_base_url(api_base)?;
    if let Some(order_ref) = clean_slug.strip_prefix("custom-") {
        if !order_ref.is_empty() {
            let custom_url = format!(
                "{}/api/me/custom-orders/{order_ref}/license",
                safe_base.trim_end_matches('/')
            );
            if let Ok(Some(lic)) = fetch_custom_order_license_from_endpoint(&custom_url).await {
                return Ok(Some(lic));
            }
        }
    }
    let sess = require_download_or_license_session(
        api_base,
        "Erken erişim mod lisansı (.fmredux.lic) üretimi",
    )
    .await?;
    let url = format!(
        "{}/api/v1/mods/{clean_slug}/license",
        safe_base.trim_end_matches('/')
    );
    let device_hash = current_device_hash();
    let client = crate::security::build_resilient_http_client(10, None, Some(15))?;
    let resp = client
        .post(&url)
        .header(COOKIE, format!("fmredux_session={}", sess.token))
        .header("X-FMRedux-Device-Hash", &device_hash)
        .json(&serde_json::json!({ "deviceHash": device_hash }))
        .send()
        .await
        .map_err(|e| format!("Lisans sunucusuna bağlanılamadı: {e}"))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        let v: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
        let msg = v
            .get("error")
            .or_else(|| v.get("message"))
            .and_then(|x| x.as_str())
            .unwrap_or("Bu mod için cihaz lisansı alınamadı.");
        return Err(msg.to_string());
    }

    let raw = resp.text().await.map_err(|e| format!("Lisans yanıtı okunamadı: {e}"))?;
    // Accept either raw ModLicenseFile JSON or `{ "license": { ... } }` envelope.
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
        if let Some(inner) = val.get("license") {
            return Ok(Some(inner.to_string()));
        }
    }
    Ok(Some(raw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{generate_keypair_b64, pubkey_from_secret_b64};

    #[test]
    fn license_sign_verify_and_reject_other_pc_or_expiry() {
        let (priv_b64, pub_b64) = generate_keypair_b64();
        assert_eq!(pubkey_from_secret_b64(&priv_b64).unwrap(), pub_b64);

        let mut lic = ModLicenseFile {
            schema: 1,
            mod_id: "fmredux.superlig-stadyum-3d".into(),
            device_hash: "pc_0123456789abcdef0123456789abcdef".into(),
            plan_tier: "pro".into(),
            issued_at: Utc::now().to_rfc3339(),
            expires_at: Some((Utc::now() + chrono::Duration::days(30)).to_rfc3339()),
            signature: None,
        };
        sign_license_with_secret_b64(&mut lic, &priv_b64).unwrap();

        // Valid on matching PC
        assert!(verify_mod_license_with_key(
            &lic,
            "pc_0123456789abcdef0123456789abcdef",
            &pub_b64
        ));
        // Rejected when copied to another PC
        assert!(!verify_mod_license_with_key(
            &lic,
            "pc_fedcba9876543210fedcba9876543210",
            &pub_b64
        ));
        // Rejected if tampered
        let mut tampered = lic.clone();
        tampered.plan_tier = "vip".into();
        assert!(!verify_mod_license_with_key(
            &tampered,
            "pc_0123456789abcdef0123456789abcdef",
            &pub_b64
        ));
        // Rejected if expired
        let mut expired = lic.clone();
        expired.expires_at = Some((Utc::now() - chrono::Duration::minutes(5)).to_rfc3339());
        sign_license_with_secret_b64(&mut expired, &priv_b64).unwrap();
        assert!(!verify_mod_license_with_key(
            &expired,
            "pc_0123456789abcdef0123456789abcdef",
            &pub_b64
        ));
    }

    #[test]
    fn normalizes_license_slugs_and_detects_licensed_mods_even_on_beta() {
        assert_eq!(
            canonical_license_slug("fmredux.superlig-stadyum-3d", ""),
            "superlig-stadyum-3d"
        );
        assert_eq!(
            canonical_license_slug("fmredux.superlig-stadyum-3d", "fmredux.superlig-stadyum-3d"),
            "superlig-stadyum-3d"
        );
        assert_eq!(
            canonical_license_slug("fmredux.superlig-atmosfer", "superlig-atmosfer"),
            "superlig-atmosfer"
        );
        assert_eq!(
            canonical_license_slug("fmredux.broadcast-ui", ""),
            "tv-yayin-paketi"
        );
        assert_eq!(
            canonical_license_slug("fmredux.fm24-skin", "fm24-skin"),
            "fm24-skin-pack"
        );
        assert_eq!(
            canonical_license_slug("fmredux.pitch-weather", "cim-saha-yamasi"),
            "pitch-weather"
        );
        assert_eq!(
            canonical_license_slug("fmredux.turkce-spiker", "turkce-spiker-fm27"),
            "turkce-spiker"
        );
        assert!(mod_requires_device_license(
            "fmredux.superlig-stadyum-3d",
            Some("beta"),
            Some("free"),
            Some(false)
        ));
        assert!(mod_requires_device_license(
            "fmredux.custom-mod",
            Some("early_access"),
            None,
            None
        ));
        assert!(mod_requires_device_license(
            "fmredux.custom-mod",
            None,
            Some("supporter"),
            None
        ));
        assert!(!mod_requires_device_license(
            "fmredux.real-name-fix",
            Some("stable"),
            Some("free"),
            Some(false)
        ));
    }

    #[test]
    fn verifies_sorted_canonical_server_signed_license() {
        let (priv_b64, pub_b64) = generate_keypair_b64();
        let priv_bytes = B64.decode(priv_b64).unwrap();
        let priv_arr: [u8; 32] = priv_bytes.try_into().unwrap();
        let signing = SigningKey::from_bytes(&priv_arr);

        let mut lic = ModLicenseFile {
            schema: 1,
            mod_id: "fmredux.superlig-stadyum-3d".into(),
            device_hash: "pc_0123456789abcdef0123456789abcdef".into(),
            plan_tier: "vip".into(),
            issued_at: Utc::now().to_rfc3339(),
            expires_at: Some((Utc::now() + chrono::Duration::days(30)).to_rfc3339()),
            signature: None,
        };
        let sorted_payload = sorted_canonical_license_payload(&lic).unwrap();
        let sig: Signature = signing.sign(&sorted_payload);
        lic.signature = Some(format!("ed25519:{}", B64.encode(sig.to_bytes())));

        // Exact key order check
        let sorted_str = String::from_utf8(sorted_payload).unwrap();
        assert!(sorted_str.starts_with("{\"deviceHash\":"));
        assert!(sorted_str.ends_with(",\"schema\":1}"));

        // Valid on matching PC
        assert!(verify_mod_license_with_key(
            &lic,
            "pc_0123456789abcdef0123456789abcdef",
            &pub_b64
        ));
        // Rejected on wrong PC
        assert!(!verify_mod_license_with_key(
            &lic,
            "pc_fedcba9876543210fedcba9876543210",
            &pub_b64
        ));
        // Rejected if tampered
        let mut tampered = lic.clone();
        tampered.plan_tier = "free".into();
        assert!(!verify_mod_license_with_key(
            &tampered,
            "pc_0123456789abcdef0123456789abcdef",
            &pub_b64
        ));
    }

    #[test]
    fn proactive_refresh_triggers_within_3_days_or_wrong_mod_id() {
        let (priv_b64, pub_b64) = generate_keypair_b64();
        let dev = "pc_0123456789abcdef0123456789abcdef";
        let mod_id = "fmredux.superlig-stadyum-3d";

        // Fresh (+15 days): signature valid, no proactive refresh needed.
        let mut fresh = ModLicenseFile {
            schema: 1,
            mod_id: mod_id.into(),
            device_hash: dev.into(),
            plan_tier: "pro".into(),
            issued_at: Utc::now().to_rfc3339(),
            expires_at: Some((Utc::now() + chrono::Duration::days(15)).to_rfc3339()),
            signature: None,
        };
        sign_license_with_secret_b64(&mut fresh, &priv_b64).unwrap();
        assert!(!license_needs_proactive_refresh_with_key(
            &fresh,
            mod_id,
            dev,
            PROACTIVE_REFRESH_SECS,
            &pub_b64
        ));

        // Wrong mod_id: must refresh.
        assert!(license_needs_proactive_refresh_with_key(
            &fresh,
            "fmredux.superlig-atmosfer",
            dev,
            PROACTIVE_REFRESH_SECS,
            &pub_b64
        ));

        // Expiring soon (+2 days < 3 days): still valid now, but proactively refreshed.
        let mut soon = fresh.clone();
        soon.expires_at = Some((Utc::now() + chrono::Duration::days(2)).to_rfc3339());
        sign_license_with_secret_b64(&mut soon, &priv_b64).unwrap();
        assert!(verify_mod_license_with_key(&soon, dev, &pub_b64));
        assert!(license_needs_proactive_refresh_with_key(
            &soon,
            mod_id,
            dev,
            PROACTIVE_REFRESH_SECS,
            &pub_b64
        ));

        // Missing or corrupt file on disk -> needs refresh.
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join(MOD_LICENSE_FILENAME);
        assert!(license_file_needs_refresh(&missing, mod_id, dev));
        std::fs::write(&missing, "{not valid json").unwrap();
        assert!(license_file_needs_refresh(&missing, mod_id, dev));
        assert!(read_valid_mod_license_json(&missing, mod_id, dev).is_none());
    }
}
