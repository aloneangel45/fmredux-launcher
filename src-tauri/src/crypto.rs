use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::manifest::ModManifest;

// Embedded FMRedux Ed25519 public key (base64, 32 bytes).
// Generated via `fmredux-pack keygen --out D:\FMRedux\.secrets\fmredux_ed25519.key`.
pub const FMREDUX_PUBLIC_KEY_B64: &str = "iTQc0n1X+s+KRD0nWkeeBqIh6j8llXYbIpWeA/3tc+Y=";

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open {:?}: {e}", path))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed reading {:?}: {e}", path))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn canonical_payload_bytes(manifest: &ModManifest) -> Result<Vec<u8>, String> {
    let mut unsigned = manifest.clone();
    unsigned.signature = None;
    serde_json::to_vec(&unsigned).map_err(|e| format!("Serialize error: {e}"))
}

pub fn generate_keypair_b64() -> (String, String) {
    let mut csprng = OsRng;
    let signing = SigningKey::generate(&mut csprng);
    let verifying = signing.verifying_key();
    (B64.encode(signing.to_bytes()), B64.encode(verifying.to_bytes()))
}

pub fn pubkey_from_secret_b64(secret_b64: &str) -> Result<String, String> {
    let bytes = B64
        .decode(secret_b64.trim())
        .map_err(|e| format!("Invalid secret key base64: {e}"))?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Secret key must be 32 bytes".to_string())?;
    let signing = SigningKey::from_bytes(&arr);
    Ok(B64.encode(signing.verifying_key().to_bytes()))
}

pub fn sign_manifest_with_secret_b64(
    manifest: &mut ModManifest,
    secret_b64: &str,
) -> Result<(), String> {
    let bytes = B64
        .decode(secret_b64.trim())
        .map_err(|e| format!("Invalid secret key base64: {e}"))?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Secret key must be 32 bytes".to_string())?;
    let signing = SigningKey::from_bytes(&arr);
    let payload = canonical_payload_bytes(manifest)?;
    let sig: Signature = signing.sign(&payload);
    manifest.signature = Some(format!("ed25519:{}", B64.encode(sig.to_bytes())));
    Ok(())
}

pub fn verify_manifest_signature_with_key(manifest: &ModManifest, pubkey_b64: &str) -> bool {
    let Some(sig_str) = &manifest.signature else {
        return false;
    };
    let Some(sig_b64) = sig_str.strip_prefix("ed25519:") else {
        return false;
    };
    let Ok(pk_bytes) = B64.decode(pubkey_b64.trim()) else {
        return false;
    };
    let Ok(pk_arr): Result<[u8; 32], _> = pk_bytes.try_into() else {
        return false;
    };
    let Ok(verifying) = VerifyingKey::from_bytes(&pk_arr) else {
        return false;
    };
    let Ok(sig_bytes) = B64.decode(sig_b64.trim()) else {
        return false;
    };
    let Ok(sig_arr): Result<[u8; 64], _> = sig_bytes.try_into() else {
        return false;
    };
    let signature = Signature::from_bytes(&sig_arr);
    let Ok(payload) = canonical_payload_bytes(manifest) else {
        return false;
    };
    verifying.verify(&payload, &signature).is_ok()
}

pub fn verify_manifest_signature(manifest: &ModManifest) -> bool {
    verify_manifest_signature_with_key(manifest, FMREDUX_PUBLIC_KEY_B64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::*;

    fn sample_manifest() -> ModManifest {
        ModManifest {
            schema: 1,
            id: "fmredux.test-mod".into(),
            name: "Test Mod".into(),
            summary: Some("Summary".into()),
            version: "1.0.0".into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            game: GameCompat {
                fm: "27".into(),
                build_min: None,
                build_max: None,
            },
            requires: ModRequires::default(),
            conflicts: vec![],
            install: vec![InstallRule {
                from: "".into(),
                to: "BepInEx/plugins/Test/".into(),
                overwrite: OverwriteMode::Always,
            }],
            config_file: None,
            config_schema: None,
            license: "free".into(),
            access: AccessTier::Public,
            contains_licensed_assets: false,
            executes_code: true,
            support_url: None,
            homepage_url: None,
            changelog: None,
            files: vec![ManifestFile {
                path: "Test.dll".into(),
                sha256: "b".repeat(64),
                size: 42,
            }],
            signature: None,
        }
    }

    #[test]
    fn sign_verify_and_tamper_detection() {
        let (sec, pubk) = generate_keypair_b64();
        let mut m = sample_manifest();
        sign_manifest_with_secret_b64(&mut m, &sec).expect("sign");
        assert!(verify_manifest_signature_with_key(&m, &pubk));

        // Tamper 1 field
        m.files[0].size = 43;
        assert!(!verify_manifest_signature_with_key(&m, &pubk));
    }

    #[test]
    fn verifies_real_signed_spiker_manifest_if_present() {
        let p = Path::new("D:\\FMRedux\\turkce_spiker\\release_v4.6.0\\fmredux.json");
        if p.exists() {
            let raw = std::fs::read_to_string(p).unwrap();
            let m: ModManifest = serde_json::from_str(&raw).unwrap();
            assert!(verify_manifest_signature(&m), "Real Spiker manifest signature failed!");
        }
    }
}
