use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::manifest::validate_rel_no_traversal;

/// Builds a resilient HTTP client tailored for Turkish ISPs, GoodbyeDPI/Zapret,
/// Cloudflare Edge, and antivirus HTTPS inspection (Windows native roots + HTTP/1.1 + IPv4).
pub fn build_resilient_http_client(
    connect_timeout_secs: u64,
    read_timeout_secs: Option<u64>,
    total_timeout_secs: Option<u64>,
) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder()
        .user_agent(concat!("FMReduxLauncher/", env!("CARGO_PKG_VERSION")))
        .http1_only()
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .tcp_keepalive(Duration::from_secs(20))
        .tcp_nodelay(true)
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(connect_timeout_secs));
    if let Some(rt) = read_timeout_secs {
        b = b.read_timeout(Duration::from_secs(rt));
    }
    if let Some(tt) = total_timeout_secs {
        b = b.timeout(Duration::from_secs(tt));
    }
    b.build()
        .map_err(|e| format!("HTTP istemcisi kurulamadı: {e}"))
}

/// Same resilient HTTP client as [`build_resilient_http_client`], but disables automatic
/// redirect following so authenticated `Cookie` headers are never forwarded across origins.
pub fn build_resilient_http_client_no_redirect(
    connect_timeout_secs: u64,
    read_timeout_secs: Option<u64>,
    total_timeout_secs: Option<u64>,
) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder()
        .user_agent(concat!("FMReduxLauncher/", env!("CARGO_PKG_VERSION")))
        .http1_only()
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .tcp_keepalive(Duration::from_secs(20))
        .tcp_nodelay(true)
        .pool_max_idle_per_host(0)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(connect_timeout_secs));
    if let Some(rt) = read_timeout_secs {
        b = b.read_timeout(Duration::from_secs(rt));
    }
    if let Some(tt) = total_timeout_secs {
        b = b.timeout(Duration::from_secs(tt));
    }
    b.build()
        .map_err(|e| format!("HTTP istemcisi kurulamadı: {e}"))
}

/// Formats a `reqwest::Error` with its root cause and an actionable GoodbyeDPI/DNS/AV hint.
pub fn format_network_error(prefix: &str, err: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut details = Vec::new();
    let mut cur: Option<&(dyn std::error::Error + 'static)> = err.source();
    let mut depth = 0;
    while let Some(src) = cur {
        let s = src.to_string();
        if !s.is_empty() && !details.iter().any(|d| d == &s) {
            details.push(s);
        }
        cur = src.source();
        depth += 1;
        if depth >= 4 {
            break;
        }
    }
    let root = if details.is_empty() {
        err.to_string()
    } else {
        format!("{err} ({})", details.join(" -> "))
    };
    let hint = if err.is_connect() || err.is_timeout() || root.to_ascii_lowercase().contains("tls") || root.to_ascii_lowercase().contains("cert") {
        " — GoodbyeDPI/VPN, DNS veya antivirüs HTTPS taraması bağlantıyı kesiyor olabilir; DNS'i 1.1.1.1 yapıp veya GoodbyeDPI'ı geçici kapatıp tekrar deneyin."
    } else {
        ""
    };
    format!("{prefix}: {root}{hint}")
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

const LNC_NATIONAL_TEAMS: &[u8] = include_bytes!("../assets/real_name_fix/fmredux_national_teams.lnc");
const LNC_REAL_CLUBS: &[u8] = include_bytes!("../assets/real_name_fix/fmredux_real_clubs.lnc");
const LNC_REAL_COMPETITIONS: &[u8] =
    include_bytes!("../assets/real_name_fix/fmredux_real_competitions.lnc");

const STOCK_FAKE_FILES: &[&str] = &[
    "edt/permanent/fake.edt",
    "lnc/all/fake.lnc",
    "dbc/fv_licensing_changes.dbc",
    "dbc/permanent/licensing_fm27.dbc",
];

#[derive(Debug, Clone, Copy)]
pub struct ZipExtractLimits {
    pub max_files: usize,
    pub max_single_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ZipExtractLimits {
    fn default() -> Self {
        Self {
            max_files: 300_000,
            max_single_file_bytes: 4 * 1024 * 1024 * 1024,
            max_total_bytes: 12 * 1024 * 1024 * 1024,
        }
    }
}

/// Writes `data` atomically using a unique sibling temporary file + `sync_all` + retry-safe rename
/// to survive transient Windows Defender or search indexer locks.
pub fn atomic_write_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;

    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("fmredux_file");
    let tmp_path = parent.join(format!(".{fname}.tmp-{pid}-{seq}"));

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("Geçici dosya açılamadı: {e}"))?;
        f.write_all(data).map_err(|e| format!("Geçici dosya yazılamadı: {e}"))?;
        f.sync_all().map_err(|e| format!("Disk senkronizasyonu başarısız: {e}"))?;
    }

    let mut last_err = None;
    for attempt in 0..6 {
        match fs::rename(&tmp_path, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 5 {
                    std::thread::sleep(Duration::from_millis(40));
                }
            }
        }
    }

    let _ = fs::remove_file(&tmp_path);
    Err(format!(
        "Dosya atomik olarak kaydedilemedi ({}): {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

/// Writes sensitive data (such as `session.json`) atomically with owner-only `0o600` permissions
/// on Unix (`0o700` parent directory best-effort).
pub fn atomic_write_private_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    #[cfg(not(unix))]
    {
        atomic_write_bytes(path, data)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
        if let Ok(meta) = fs::metadata(parent) {
            let mut perms = meta.permissions();
            perms.set_mode(0o700);
            let _ = fs::set_permissions(parent, perms);
        }

        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("fmredux_private");
        let tmp_path = parent.join(format!(".{fname}.tmp-{pid}-{seq}"));
        {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp_path)
                .map_err(|e| format!("Özel geçici dosya açılamadı: {e}"))?;
            f.write_all(data)
                .map_err(|e| format!("Özel geçici dosya yazılamadı: {e}"))?;
            f.sync_all()
                .map_err(|e| format!("Disk senkronizasyonu başarısız: {e}"))?;
        }
        if let Err(e) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "Özel dosya atomik olarak kaydedilemedi ({}): {e}",
                path.display()
            ));
        }
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = fs::set_permissions(path, perms);
        }
        Ok(())
    }
}

/// Strictly validates external or API URLs to prevent RCE via custom URI schemes or SSRF.
pub fn validate_https_url(raw: &str, allow_local_dev: bool) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL boş olamaz.".into());
    }
    if trimmed.len() > 4096 {
        return Err("URL çok uzun.".into());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL geçersiz boşluk veya kontrol karakteri içeriyor.".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    let after_scheme = if lower.starts_with("https://") {
        &trimmed["https://".len()..]
    } else if allow_local_dev
        && (lower.starts_with("http://localhost:")
            || lower.starts_with("http://localhost/")
            || lower == "http://localhost"
            || lower.starts_with("http://127.0.0.1:")
            || lower.starts_with("http://127.0.0.1/")
            || lower == "http://127.0.0.1")
    {
        &trimmed["http://".len()..]
    } else {
        return Err(format!("Yalnızca güvenli HTTPS bağlantıları kabul edilir: {trimmed}"));
    };

    let authority = after_scheme.split(&['/', '?', '#'][..]).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(format!("Geçersiz veya güvensiz URL adresi: {trimmed}"));
    }

    let host_only = authority.split(':').next().unwrap_or("");
    if host_only.is_empty()
        || host_only.starts_with('.')
        || host_only.ends_with('.')
        || host_only.contains("..")
    {
        return Err(format!("Geçersiz alan adı: {trimmed}"));
    }

    let is_local_name = host_only.eq_ignore_ascii_case("localhost") || host_only == "127.0.0.1";
    if !allow_local_dev {
        if authority.starts_with('[') || host_only.eq_ignore_ascii_case("localhost") {
            return Err(format!("Güvenlik reddi: Yerel veya IPv6 adrese izin verilmez: {trimmed}"));
        }
        if let Ok(ip) = host_only.parse::<Ipv4Addr>() {
            let octets = ip.octets();
            let blocked = ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || octets[0] == 0
                || octets[0] == 100 && (64..=127).contains(&octets[1]);
            if blocked {
                return Err(format!(
                    "Güvenlik reddi: Özel veya yerel IP adresi engellendi: {trimmed}"
                ));
            }
        }
    }
    if !is_local_name && !host_only.contains('.') {
        return Err(format!("Geçerli bir alan adı belirtilmeli: {trimmed}"));
    }

    Ok(trimmed.to_string())
}

/// Pins `apiBaseUrl` strictly to official FMRedux origins so a tampered `state.json`
/// can never exfiltrate `fmredux_session` cookies or activation codes.
pub fn validate_trusted_api_base_url(raw: &str) -> Result<String, String> {
    let allow_local = cfg!(any(debug_assertions, test));
    let safe = validate_https_url(raw, allow_local)?;
    let trimmed = safe.trim_end_matches('/');
    let lower = trimmed.to_ascii_lowercase();

    if let Some(after) = lower.strip_prefix("https://") {
        let host_and_path = after;
        let (authority, rest) = match host_and_path.find('/') {
            Some(i) => (&host_and_path[..i], &host_and_path[i..]),
            None => (host_and_path, ""),
        };
        if (authority == "fmredux.com" || authority == "www.fmredux.com")
            && (rest.is_empty() || rest == "/")
        {
            return Ok(trimmed.to_string());
        }
        return Err(
            "Güvenlik reddi: API sunucusu yalnızca resmi https://fmredux.com olabilir.".into(),
        );
    }

    if allow_local {
        if let Some(after) = lower.strip_prefix("http://") {
            let authority = after.split('/').next().unwrap_or("");
            let host = authority.split(':').next().unwrap_or("");
            if host == "localhost" || host == "127.0.0.1" {
                return Ok(trimmed.to_string());
            }
        }
    }

    Err("Güvenlik reddi: API sunucusu yalnızca resmi https://fmredux.com olabilir.".into())
}

/// Pins self-update installer downloads strictly to official FMRedux CDN / site / GitHub release hosts.
pub fn validate_trusted_self_update_url(raw: &str) -> Result<String, String> {
    let safe = validate_https_url(raw, false)?;
    let lower = safe.to_ascii_lowercase();
    let after = lower
        .strip_prefix("https://")
        .ok_or_else(|| "Güvenlik reddi: Güncelleme bağlantısı HTTPS olmalıdır.".to_string())?;
    let (authority, rest) = match after.find('/') {
        Some(i) => (&after[..i], &after[i..]),
        None => (after, ""),
    };
    let host = authority.split(':').next().unwrap_or("");
    let trusted = match host {
        "fmredux.com" | "www.fmredux.com" | "cdn.fmredux.com" | "objects.githubusercontent.com" => {
            true
        }
        "github.com" => rest.starts_with("/aloneangel45/"),
        _ => false,
    };
    if !trusted {
        return Err(format!(
            "Güvenlik reddi: Güvenilmeyen güncelleme kaynağı engellendi ({host})."
        ));
    }
    Ok(safe)
}

/// Returns `Some(safe_origin)` when `raw` points to a trusted FMRedux authenticated mod download
/// ticket endpoint (`/api/v1/mods/<slug>/download` or `/api/me/custom-orders/<orderRef>/download`,
/// with optional `?version=...`).
pub fn trusted_fmredux_mod_download_origin(raw: &str) -> Option<String> {
    let allow_local = cfg!(any(debug_assertions, test));
    let safe = validate_https_url(raw, allow_local).ok()?;
    let (scheme, after_scheme) = safe.split_once("://")?;
    let slash_idx = after_scheme.find('/')?;
    let authority = &after_scheme[..slash_idx];
    let origin = format!("{scheme}://{authority}");
    let safe_origin = validate_trusted_api_base_url(&origin).ok()?;

    let path_and_query = &after_scheme[slash_idx..];
    let path_no_frag = path_and_query.split('#').next().unwrap_or(path_and_query);
    let path_only = path_no_frag.split('?').next().unwrap_or(path_no_frag);
    let trimmed_path = path_only.trim_end_matches('/');
    let lower_path = trimmed_path.to_ascii_lowercase();

    let (rest, allow_underscore) = if lower_path.starts_with("/api/v1/mods/") {
        (&trimmed_path["/api/v1/mods/".len()..], false)
    } else if lower_path.starts_with("/api/me/custom-orders/") {
        (&trimmed_path["/api/me/custom-orders/".len()..], true)
    } else {
        return None;
    };

    let lower_rest = rest.to_ascii_lowercase();
    if !lower_rest.ends_with("/download") {
        return None;
    }
    let ident = &rest[..rest.len() - "/download".len()];
    if ident.is_empty()
        || !ident
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || (allow_underscore && b == b'_'))
    {
        return None;
    }
    Some(safe_origin)
}

/// Returns `Some(safe_origin)` when `raw` points to a trusted FMRedux personal custom-order
/// license endpoint (`/api/me/custom-orders/<orderRef>/license`).
pub fn trusted_fmredux_custom_order_license_origin(raw: &str) -> Option<String> {
    let allow_local = cfg!(any(debug_assertions, test));
    let safe = validate_https_url(raw, allow_local).ok()?;
    let (scheme, after_scheme) = safe.split_once("://")?;
    let slash_idx = after_scheme.find('/')?;
    let authority = &after_scheme[..slash_idx];
    let origin = format!("{scheme}://{authority}");
    let safe_origin = validate_trusted_api_base_url(&origin).ok()?;

    let path_and_query = &after_scheme[slash_idx..];
    let path_no_frag = path_and_query.split('#').next().unwrap_or(path_and_query);
    let path_only = path_no_frag.split('?').next().unwrap_or(path_no_frag);
    let trimmed_path = path_only.trim_end_matches('/');
    let lower_path = trimmed_path.to_ascii_lowercase();

    if !lower_path.starts_with("/api/me/custom-orders/") || !lower_path.ends_with("/license") {
        return None;
    }
    let order_ref = &trimmed_path
        ["/api/me/custom-orders/".len()..trimmed_path.len() - "/license".len()];
    if order_ref.is_empty()
        || !order_ref
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some(safe_origin)
}

/// Convenience wrapper for [`trusted_fmredux_mod_download_origin`].
pub fn is_trusted_fmredux_mod_download_api_url(raw: &str) -> bool {
    trusted_fmredux_mod_download_origin(raw).is_some()
}

/// Validates that `raw` points to a real directory on disk (never an executable, script, or regular file).
pub fn validate_existing_directory_for_opener(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(|c| c.is_control())
        || trimmed.starts_with("\\\\.\\")
        || trimmed.starts_with("//./")
    {
        return Err("Geçersiz klasör yolu.".into());
    }
    let pb = PathBuf::from(trimmed);
    let meta = fs::symlink_metadata(&pb).map_err(|_| "Klasör bulunamadı.".to_string())?;
    if !meta.file_type().is_dir() && !pb.is_dir() {
        return Err("Güvenlik uyarısı: Yalnızca klasörler açılabilir, dosya/uygulama açılamaz.".into());
    }
    let canon = fs::canonicalize(&pb).map_err(|_| "Klasör yolu çözümlenemedi.".to_string())?;
    if !canon.is_dir() {
        return Err("Güvenlik uyarısı: Hedef bir klasör değil.".into());
    }
    Ok(canon)
}

/// Produces a clear, user-actionable Turkish error when a file fails to open as a ZIP archive,
/// inspecting magic bytes to distinguish RAR, 7Z, GZIP, HTML error pages, empty files, and truncated ZIPs.
pub fn diagnose_invalid_zip_header(header: &[u8], raw_err: &dyn std::fmt::Display) -> String {
    if header.is_empty() {
        return "Seçilen ZIP dosyası boş (0 bayt). İndirme tamamlanmamış olabilir; dosyayı tekrar indirin."
            .to_string();
    }
    if header.starts_with(b"Rar!\x1a\x07") {
        return "Bu dosya bir RAR arşivi (ZIP değil). Lütfen WinRAR veya 7-Zip ile klasöre çıkarıp klasör olarak seçin ya da .zip formatında paketleyin."
            .to_string();
    }
    if header.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return "Bu dosya bir 7Z arşivi (ZIP değil). Lütfen 7-Zip veya WinRAR ile klasöre çıkarıp klasör olarak seçin ya da .zip formatında paketleyin."
            .to_string();
    }
    if header.starts_with(&[0x1F, 0x8B]) {
        return "Bu dosya bir GZIP/TAR arşivi (ZIP değil). Lütfen önce klasöre çıkarıp klasör olarak seçin."
            .to_string();
    }
    let trimmed_ascii = std::str::from_utf8(header)
        .unwrap_or("")
        .trim_start()
        .to_ascii_lowercase();
    if trimmed_ascii.starts_with("<!doctype") || trimmed_ascii.starts_with("<html") {
        return "Bu dosya geçerli bir ZIP değil (tarayıcıdan indirme sayfası/HTML inmiş). Mod dosyasını tekrar indirin."
            .to_string();
    }
    if header.starts_with(b"PK\x03\x04")
        || header.starts_with(b"PK\x05\x06")
        || header.starts_with(b"PK\x07\x08")
    {
        return "ZIP dosyası eksik veya bozuk (indirme yarıda kalmış olabilir). Dosyayı yeniden indirip tekrar deneyin."
            .to_string();
    }
    format!(
        "Geçersiz ZIP arşivi: {raw_err} — Dosyanın bozuk olmadığından veya .rar/.7z olmadığından emin olun."
    )
}

fn peek_header_and_rewind<R: Read + Seek>(reader: &mut R) -> Vec<u8> {
    let mut buf = [0u8; 32];
    let n = reader.read(&mut buf).unwrap_or(0);
    let _ = reader.seek(SeekFrom::Start(0));
    buf[..n].to_vec()
}

/// Opens a ZIP archive from disk with magic-byte diagnostics (RAR/7Z/HTML/truncated ZIP detection).
pub fn open_zip_archive_checked(path: &Path) -> Result<zip::ZipArchive<File>, String> {
    let mut file = File::open(path).map_err(|e| format!("ZIP açılamadı: {e}"))?;
    let header = peek_header_and_rewind(&mut file);
    zip::ZipArchive::new(file).map_err(|e| diagnose_invalid_zip_header(&header, &e))
}

/// Extracts a ZIP archive into `dest_dir` while blocking zip-slip traversal, symlinks, and zip bombs.
pub fn extract_zip_safely<R: Read + Seek>(
    mut reader: R,
    dest_dir: &Path,
    limits: ZipExtractLimits,
    path_filter: Option<fn(&str) -> Result<(), String>>,
) -> Result<usize, String> {
    let header = peek_header_and_rewind(&mut reader);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|e| diagnose_invalid_zip_header(&header, &e))?;
    if archive.len() > limits.max_files {
        return Err(format!(
            "Zip arşivi çok fazla dosya içeriyor ({} > {}).",
            archive.len(),
            limits.max_files
        ));
    }

    fs::create_dir_all(dest_dir).map_err(|e| {
        if matches!(e.raw_os_error(), Some(2) | Some(5)) {
            format!(
                "Hedef klasör oluşturulamadı: {e} — Windows Güvenliği (Denetimli Klasör Erişimi / Fidye Yazılımı Koruması) veya antivirüs klasör oluşturmayı engelliyor olabilir; FMReduxLauncher.exe'ye izin verip tekrar deneyin."
            )
        } else {
            format!("Hedef klasör oluşturulamadı: {e}")
        }
    })?;
    let mut total_written: u64 = 0;
    let mut extracted_files = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Zip girişi okunamadı: {e}"))?;
        if entry.is_symlink() {
            return Err(format!(
                "Güvenlik uyarısı: Zip içindeki sembolik link reddedildi ({}).",
                entry.name()
            ));
        }

        let norm = entry.name().replace('\\', "/");
        if norm.is_empty() || norm.ends_with('/') || entry.is_dir() {
            continue;
        }

        let clean_rel = validate_rel_no_traversal(&norm)?;
        let clean_str = clean_rel.to_string_lossy().replace('\\', "/");
        if let Some(filter) = path_filter {
            filter(&clean_str)?;
        }

        if entry.size() > limits.max_single_file_bytes {
            return Err(format!(
                "Zip içindeki dosya izin verilen boyutu aşıyor ({clean_str})."
            ));
        }

        let out_path = dest_dir.join(&clean_rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Alt klasör açılamadı: {e}"))?;
        }

        let mut out_file =
            File::create(&out_path).map_err(|e| format!("Dosya yazılamadı ({clean_str}): {e}"))?;
        let mut limited = (&mut entry).take(limits.max_single_file_bytes + 1);
        let copied = std::io::copy(&mut limited, &mut out_file)
            .map_err(|e| format!("Dosya çıkarılamadı ({clean_str}): {e}"))?;
        if copied > limits.max_single_file_bytes {
            drop(out_file);
            let _ = fs::remove_file(&out_path);
            return Err(format!(
                "Güvenlik uyarısı: Zip bomba / boyut limiti aşıldı ({clean_str})."
            ));
        }
        total_written = total_written.saturating_add(copied);
        if total_written > limits.max_total_bytes {
            drop(out_file);
            let _ = fs::remove_file(&out_path);
            return Err("Güvenlik uyarısı: Toplam çıkarılan arşiv boyutu limiti aşıldı.".into());
        }
        extracted_files += 1;
    }

    Ok(extracted_files)
}

fn find_fm27_db_dirs(game_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let candidates = [
        game_dir.join("shared").join("data").join("database").join("db"),
        game_dir
            .join("fm.app")
            .join("Contents")
            .join("PlugIns")
            .join("game_plugin.bundle")
            .join("Contents")
            .join("Resources")
            .join("shared")
            .join("data")
            .join("database")
            .join("db"),
        game_dir
            .join("fm.app")
            .join("Contents")
            .join("Resources")
            .join("shared")
            .join("data")
            .join("database")
            .join("db"),
        game_dir
            .join("fm.app")
            .join("Contents")
            .join("shared")
            .join("data")
            .join("database")
            .join("db"),
        game_dir
            .join("fm.app")
            .join("Contents")
            .join("PlugIns")
            .join("shared")
            .join("data")
            .join("database")
            .join("db"),
        game_dir.join("data").join("database").join("db"),
    ];

    let mut found_root: Option<PathBuf> = None;
    let mut out = Vec::new();
    for db_root in &candidates {
        if !db_root.exists() {
            continue;
        }
        if found_root.is_none() {
            found_root = Some(db_root.clone());
        }
        let Ok(entries) = fs::read_dir(db_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.len() == 4 && name.starts_with("27") && name.chars().all(|c| c.is_ascii_digit()) {
                out.push(p);
            }
        }
        if !out.is_empty() {
            break;
        }
    }

    let Some(root_ref) = found_root else {
        return Err(format!(
            "FM27 veritabanı klasörü bulunamadı: {}",
            candidates[0].display()
        ));
    };
    out.sort();
    if out.is_empty() {
        return Err(format!(
            "27xx veritabanı alt klasörü bulunamadı: {}",
            root_ref.display()
        ));
    }
    Ok(out)
}

/// Checks whether FMRedux Real Name Fix LNC files are present inside any `27xx/lnc/all` folder.
pub fn real_name_fix_status(game_dir: &Path) -> bool {
    let Ok(dbs) = find_fm27_db_dirs(game_dir) else {
        return false;
    };
    dbs.iter()
        .any(|db| db.join("lnc").join("all").join("fmredux_real_clubs.lnc").exists())
}

/// Installs or cleanly uninstalls FMRedux Real Name Fix in pure Rust without spawning PowerShell.
pub fn apply_real_name_fix(
    game_dir: &Path,
    enable: bool,
    fm_running: bool,
) -> Result<String, String> {
    if fm_running {
        return Err(
            "Football Manager şu an açık! Real Name Fix işlemi için lütfen önce oyunu kapatın."
                .into(),
        );
    }
    let dbs = find_fm27_db_dirs(game_dir)?;

    if enable {
        for db in &dbs {
            let backup_root = db.join("_fmredux_rnf_backup");
            fs::create_dir_all(&backup_root)
                .map_err(|e| format!("Yedek klasörü oluşturulamadı: {e}"))?;

            for rel in STOCK_FAKE_FILES {
                let src = db.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                if src.exists() {
                    let dst = backup_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                    if !dst.exists() {
                        if let Some(p) = dst.parent() {
                            fs::create_dir_all(p).map_err(|e| e.to_string())?;
                        }
                        fs::copy(&src, &dst)
                            .map_err(|e| format!("Orijinal dosya yedeklenemedi ({rel}): {e}"))?;
                    }
                    fs::remove_file(&src)
                        .map_err(|e| format!("Lisans engelleyici dosya kaldırılamadı ({rel}): {e}"))?;
                }
            }

            let lnc_dest = db.join("lnc").join("all");
            fs::create_dir_all(&lnc_dest).map_err(|e| e.to_string())?;
            atomic_write_bytes(&lnc_dest.join("fmredux_national_teams.lnc"), LNC_NATIONAL_TEAMS)?;
            atomic_write_bytes(&lnc_dest.join("fmredux_real_clubs.lnc"), LNC_REAL_CLUBS)?;
            atomic_write_bytes(
                &lnc_dest.join("fmredux_real_competitions.lnc"),
                LNC_REAL_COMPETITIONS,
            )?;
        }
        Ok(format!(
            "FMRedux Real Name Fix v1.0.0 kuruldu ({} veritabanı güncellendi)!",
            dbs.len()
        ))
    } else {
        for db in &dbs {
            let lnc_dir = db.join("lnc").join("all");
            for fname in [
                "fmredux_national_teams.lnc",
                "fmredux_real_clubs.lnc",
                "fmredux_real_competitions.lnc",
            ] {
                let target = lnc_dir.join(fname);
                if target.exists() {
                    let _ = fs::remove_file(&target);
                }
            }

            let backup_root = db.join("_fmredux_rnf_backup");
            if backup_root.exists() {
                for rel in STOCK_FAKE_FILES {
                    let bak = backup_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                    if bak.exists() {
                        let dst = db.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                        if let Some(p) = dst.parent() {
                            fs::create_dir_all(p).map_err(|e| e.to_string())?;
                        }
                        fs::copy(&bak, &dst)
                            .map_err(|e| format!("Orijinal dosya geri yüklenemedi ({rel}): {e}"))?;
                    }
                }
                let _ = fs::remove_dir_all(&backup_root);
            }
        }
        Ok("FMRedux Real Name Fix geri alındı (orijinal dosyalar yüklendi).".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn validates_urls_strictly() {
        assert!(validate_https_url("https://fmredux.com/modlar/test", false).is_ok());
        assert!(validate_https_url("http://localhost:3000", true).is_ok());
        assert!(validate_https_url("http://127.0.0.1:8080/api", true).is_ok());
        assert!(validate_https_url("http://fmredux.com", false).is_err());
        assert!(validate_https_url("http://localhost:3000", false).is_err());
        assert!(validate_https_url("https://localhost/secret", false).is_err());
        assert!(validate_https_url("https://127.0.0.1/x", false).is_err());
        assert!(validate_https_url("https://192.168.1.10/x", false).is_err());
        assert!(validate_https_url("https://10.0.0.1/x", false).is_err());
        assert!(validate_https_url("https://172.16.5.4/x", false).is_err());
        assert!(validate_https_url("https://169.254.169.254/latest/meta-data", false).is_err());
        assert!(validate_https_url("https://[::1]/x", false).is_err());
        assert!(validate_https_url("file:///C:/Windows/System32/cmd.exe", false).is_err());
        assert!(validate_https_url("javascript:alert(1)", false).is_err());
        assert!(validate_https_url("https://fmredux.com@evil.com/payload.exe", false).is_err());
        assert!(validate_https_url("https://fmredux.com\n/evil", false).is_err());
    }

    #[test]
    fn validates_trusted_api_base_and_self_update_urls() {
        assert_eq!(
            validate_trusted_api_base_url("https://fmredux.com/").unwrap(),
            "https://fmredux.com"
        );
        assert!(validate_trusted_api_base_url("https://www.fmredux.com").is_ok());
        assert!(validate_trusted_api_base_url("https://evil.com").is_err());
        assert!(validate_trusted_api_base_url("https://fmredux.com.evil.com").is_err());
        assert!(validate_trusted_api_base_url("https://fmredux.com/api").is_err());
        assert!(validate_trusted_api_base_url("https://fmredux.com@evil.com").is_err());

        assert!(validate_trusted_self_update_url("https://cdn.fmredux.com/launcher/setup.exe").is_ok());
        assert!(validate_trusted_self_update_url("https://fmredux.com/downloads/setup.exe").is_ok());
        assert!(validate_trusted_self_update_url("https://github.com/aloneangel45/fmredux-launcher/releases/download/v0.1.7/setup.exe").is_ok());
        assert!(validate_trusted_self_update_url("https://objects.githubusercontent.com/abc/setup.exe").is_ok());
        assert!(validate_trusted_self_update_url("https://github.com/evil/repo/releases/download/v1/setup.exe").is_err());
        assert!(validate_trusted_self_update_url("https://evil.com/setup.exe").is_err());
        assert!(validate_trusted_self_update_url("http://cdn.fmredux.com/launcher/setup.exe").is_err());
    }

    #[test]
    fn opener_rejects_executables_and_files() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("mods");
        fs::create_dir_all(&dir).unwrap();
        let bat = dir.join("run.bat");
        fs::write(&bat, b"@echo hi").unwrap();

        assert!(validate_existing_directory_for_opener(&dir.to_string_lossy()).is_ok());
        assert!(validate_existing_directory_for_opener(&bat.to_string_lossy()).is_err());
        assert!(validate_existing_directory_for_opener(&dir.join("missing").to_string_lossy()).is_err());
    }

    #[test]
    fn zip_extraction_blocks_zip_slip_and_size_bombs() {
        // 1. Zip-slip attempt
        let mut buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut buf));
            zw.start_file("../evil.dll", SimpleFileOptions::default()).unwrap();
            zw.write_all(b"MZ").unwrap();
            zw.finish().unwrap();
        }
        let tmp = tempdir().unwrap();
        assert!(
            extract_zip_safely(
                Cursor::new(&buf),
                tmp.path(),
                ZipExtractLimits::default(),
                None
            )
            .is_err()
        );

        // 2. Size-limit enforcement
        let mut bomb_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut bomb_buf));
            zw.start_file("big.bin", SimpleFileOptions::default()).unwrap();
            zw.write_all(&vec![0x41u8; 2048]).unwrap();
            zw.finish().unwrap();
        }
        let tight = ZipExtractLimits {
            max_files: 10,
            max_single_file_bytes: 512,
            max_total_bytes: 1024,
        };
        let out = tmp.path().join("out");
        assert!(extract_zip_safely(Cursor::new(&bomb_buf), &out, tight, None).is_err());
        assert!(!out.join("big.bin").exists());
    }

    #[test]
    fn real_name_fix_install_backup_and_restore_cycle() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let db = game.join("shared/data/database/db/2720");
        fs::create_dir_all(db.join("lnc/all")).unwrap();
        fs::create_dir_all(db.join("edt/permanent")).unwrap();
        fs::write(db.join("lnc/all/fake.lnc"), b"ORIG_FAKE_LNC").unwrap();
        fs::write(db.join("edt/permanent/fake.edt"), b"ORIG_FAKE_EDT").unwrap();

        assert!(!real_name_fix_status(&game));
        assert!(apply_real_name_fix(&game, true, true).is_err());
        apply_real_name_fix(&game, true, false).unwrap();

        assert!(real_name_fix_status(&game));
        assert!(db.join("lnc/all/fmredux_real_clubs.lnc").exists());
        assert!(!db.join("lnc/all/fake.lnc").exists());
        assert!(!db.join("edt/permanent/fake.edt").exists());

        apply_real_name_fix(&game, false, false).unwrap();
        assert!(!real_name_fix_status(&game));
        assert_eq!(fs::read(db.join("lnc/all/fake.lnc")).unwrap(), b"ORIG_FAKE_LNC");
        assert_eq!(
            fs::read(db.join("edt/permanent/fake.edt")).unwrap(),
            b"ORIG_FAKE_EDT"
        );
    }

    #[test]
    fn diagnoses_rar_7z_html_empty_and_truncated_zip_headers() {
        let tmp = tempdir().unwrap();
        let out = tmp.path().join("out");

        let rar_err = extract_zip_safely(
            Cursor::new(b"Rar!\x1a\x07\x01\x00dummy".as_slice()),
            &out,
            ZipExtractLimits::default(),
            None,
        )
        .unwrap_err();
        assert!(rar_err.contains("RAR arşivi"), "unexpected: {rar_err}");

        let z7_err = extract_zip_safely(
            Cursor::new(&[0x37u8, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0x00, 0x04][..]),
            &out,
            ZipExtractLimits::default(),
            None,
        )
        .unwrap_err();
        assert!(z7_err.contains("7Z arşivi"), "unexpected: {z7_err}");

        let html_err = extract_zip_safely(
            Cursor::new(b"<!DOCTYPE html><html><body>404</body></html>".as_slice()),
            &out,
            ZipExtractLimits::default(),
            None,
        )
        .unwrap_err();
        assert!(html_err.contains("HTML"), "unexpected: {html_err}");

        let empty_err = extract_zip_safely(
            Cursor::new(b"".as_slice()),
            &out,
            ZipExtractLimits::default(),
            None,
        )
        .unwrap_err();
        assert!(empty_err.contains("boş"), "unexpected: {empty_err}");

        let trunc_err = extract_zip_safely(
            Cursor::new(b"PK\x03\x04truncated-zip-without-eocd".as_slice()),
            &out,
            ZipExtractLimits::default(),
            None,
        )
        .unwrap_err();
        assert!(trunc_err.contains("eksik veya bozuk"), "unexpected: {trunc_err}");
    }

    #[test]
    fn real_name_fix_discovers_macos_bundle_database_dirs() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("Football Manager 27");
        let db = game.join("fm.app/Contents/Resources/shared/data/database/db/2700");
        fs::create_dir_all(db.join("lnc/all")).unwrap();
        fs::write(db.join("lnc/all/fake.lnc"), b"FAKE").unwrap();

        assert!(!real_name_fix_status(&game));
        let msg = apply_real_name_fix(&game, true, false).unwrap();
        assert!(msg.contains("kuruldu"));
        assert!(real_name_fix_status(&game));
        assert!(!db.join("lnc/all/fake.lnc").exists());
        assert!(db.join("lnc/all/fmredux_real_clubs.lnc").is_file());

        apply_real_name_fix(&game, false, false).unwrap();
        assert!(!real_name_fix_status(&game));
        assert!(db.join("lnc/all/fake.lnc").is_file());
    }

    #[test]
    fn detects_trusted_fmredux_mod_download_endpoints_and_allows_long_presigned_urls() {
        assert_eq!(
            trusted_fmredux_mod_download_origin(
                "https://fmredux.com/api/v1/mods/tv-yayin-paketi/download?version=5.4.0-beta.2"
            )
            .as_deref(),
            Some("https://fmredux.com")
        );
        assert_eq!(
            trusted_fmredux_mod_download_origin(
                "https://www.fmredux.com/api/v1/mods/superlig-stadyum-3d/download"
            )
            .as_deref(),
            Some("https://www.fmredux.com")
        );
        assert!(is_trusted_fmredux_mod_download_api_url(
            "https://fmredux.com/api/v1/mods/fm24-skin-pack/download?version=27.2.5-beta.3"
        ));
        assert!(!is_trusted_fmredux_mod_download_api_url(
            "https://cdn.fmredux.com/mods/tv-yayin-paketi/FMRedux_Broadcast_UI_v5.1.4_FM27.zip"
        ));
        assert!(!is_trusted_fmredux_mod_download_api_url(
            "https://evil.example.com/api/v1/mods/tv-yayin-paketi/download"
        ));
        assert!(!is_trusted_fmredux_mod_download_api_url(
            "https://fmredux.com/api/v1/mods/tv-yayin-paketi/license"
        ));
        assert!(!is_trusted_fmredux_mod_download_api_url(
            "https://fmredux.com/api/v1/mods/../admin/download"
        ));
        assert!(!is_trusted_fmredux_mod_download_api_url(
            "https://fmredux.com/api/v1/mods//download"
        ));

        let long_sig = "a".repeat(1200);
        let presigned = format!(
            "https://5b44416ca3d9e1bb4aa958282d4a8ee8.r2.cloudflarestorage.com/fmredux-releases/mods/tv-yayin-paketi/pkg.zip?X-Amz-Signature={long_sig}"
        );
        assert!(presigned.len() > 1024);
        assert!(validate_https_url(&presigned, false).is_ok());

        assert_eq!(
            trusted_fmredux_mod_download_origin(
                "https://fmredux.com/api/me/custom-orders/ORD_2026-001/download"
            )
            .as_deref(),
            Some("https://fmredux.com")
        );
        assert_eq!(
            trusted_fmredux_custom_order_license_origin(
                "https://fmredux.com/api/me/custom-orders/ORD_2026-001/license"
            )
            .as_deref(),
            Some("https://fmredux.com")
        );
        assert!(trusted_fmredux_custom_order_license_origin(
            "https://evil.example.com/api/me/custom-orders/ORD_2026-001/license"
        )
        .is_none());
        assert!(trusted_fmredux_custom_order_license_origin(
            "https://fmredux.com/api/me/custom-orders/../admin/license"
        )
        .is_none());
    }

    #[test]
    fn atomic_write_private_bytes_sets_0600_on_unix() {
        let tmp = tempdir().unwrap();
        let p = tmp.path().join("private_dir").join("session.json");
        atomic_write_private_bytes(&p, br#"{"token":"secret"}"#).unwrap();
        assert_eq!(fs::read(&p).unwrap(), br#"{"token":"secret"}"#);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "expected 0600 mode, got {:o}", mode);
        }
    }
}
