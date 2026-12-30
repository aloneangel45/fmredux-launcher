use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_opener::OpenerExt;
use walkdir::WalkDir;

use crate::crypto::{sha256_file, verify_manifest_signature};
use crate::game_detect::{find_fm_save_dirs, is_fm_running};
use crate::manifest::{
    AccessTier, GameCompat, InstallRule, ManifestFile, ModCategory, ModManifest, ModRequires,
    OverwriteMode, TrustLevel, detect_executes_code, normalize_rel_slashes, validate_manifest,
    validate_rel_no_traversal,
};
use crate::security::{ZipExtractLimits, atomic_write_bytes, extract_zip_safely, validate_https_url};
use crate::state::{
    DeployedLink, InstalledMod, InstalledModVersion, LauncherState, LinkMethod, PendingAction,
};
use crate::vfs::{SyncResult, sync_active_profile};

pub const CDN_MODS_CATALOG_URL: &str = "https://cdn.fmredux.com/catalog/mods.json";
pub const CDN_GRAPHICS_CATALOG_URL: &str = "https://cdn.fmredux.com/catalog/graphics.json";

const MAX_MOD_DOWNLOAD_BYTES: u64 = 10 * 1024 * 1024 * 1024; // 10 GB

struct TempExtractGuard(Option<PathBuf>);
impl Drop for TempExtractGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = fs::remove_dir_all(p);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub author: String,
    pub version: String,
    pub category: String,
    pub game_target: String,
    pub executes_code: bool,
    pub trust: TrustLevel,
    pub size_bytes: u64,
    pub download_url: Option<String>,
    pub local_source_dir: Option<String>,
    pub sha256: Option<String>,
    pub support_url: Option<String>,
    pub homepage_url: Option<String>,
    pub status: String, // "available" | "coming_soon"
    pub screenshots: Vec<String>,
    pub audio_demos: Vec<AudioDemo>,
    pub changelog: Option<String>,
    pub hero_url: Option<String>,
    pub icon_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default)]
    pub multi_fm_graphics: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supporter_release_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_release_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_protected_download: Option<bool>,
}

pub fn is_multi_fm_graphics_catalog(id: &str, category: &str) -> bool {
    let cat = match category.to_ascii_lowercase().as_str() {
        "logopack" => ModCategory::Logopack,
        "facepack" => ModCategory::Facepack,
        "kitpack" => ModCategory::Kitpack,
        "skin" => ModCategory::Skin,
        "ui" => ModCategory::Ui,
        "tactic" => ModCategory::Tactic,
        _ => ModCategory::Plugin,
    };
    crate::state::is_multi_fm_graphics_mod(id, &cat)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDemo {
    pub title: String,
    pub src: String,
}

pub const FREE_DOWNLOAD_LIMIT_BYTES_PER_SEC: u64 = 2 * 1024 * 1024; // 2.0 MB/s for free tier

/// Pure pacing calculation: given bytes downloaded in the current stream session,
/// elapsed milliseconds since session start, and an optional byte/sec cap, returns how many
/// milliseconds to sleep to stay at the target rate (0 if uncapped or already below cap).
pub fn compute_throttle_sleep_ms(session_bytes: u64, elapsed_ms: u64, limit_bps: Option<u64>) -> u64 {
    let Some(limit) = limit_bps.filter(|&v| v > 0) else {
        return 0;
    };
    let expected_ms = (session_bytes as u128).saturating_mul(1000) / (limit as u128);
    let expected_u64 = expected_ms.min(u64::MAX as u128) as u64;
    expected_u64.saturating_sub(elapsed_ms)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub mod_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
    pub speed_mbps: f64,
    pub stage: String,
    #[serde(default)]
    pub speed_limited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleResult {
    pub queued: bool,
    pub enabled: bool,
    pub sync: Option<SyncResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_disabled_mod: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalModInspection {
    pub name: String,
    pub executes_code: bool,
    pub verified: bool,
}

pub const DEFAULT_SPIKER_DIR: &str = "D:\\FMRedux\\releases\\FMRedux_Turkce_Spiker_v5.5.0_FM27.zip";

fn local_release_zip_if_exists(filename: &str) -> Option<String> {
    let p = Path::new("D:\\FMRedux\\releases").join(filename);
    if p.is_file() {
        Some(p.to_string_lossy().to_string())
    } else {
        None
    }
}

pub fn builtin_catalog_items() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            id: "fmredux.turkce-spiker".into(),
            slug: "turkce-spiker".into(),
            name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)".into(),
            summary: "4.559 şifreli ses klibi, 781 futbolcu ismi, oyun içi F9 ayar menüsü ve hazırlık/yeni transfer paketi. · İlk ses isimlendirme şeması credit: boka (newbieboka — sortitoutsi.net/content/78090)".into(),
            author: "FMRedux".into(),
            version: "5.5.0".into(),
            category: "plugin".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 278_613_526,
            download_url: Some("https://cdn.fmredux.com/mods/turkce-spiker/FMRedux_Turkce_Spiker_v5.5.0_FM27.zip".into()),
            local_source_dir: local_release_zip_if_exists("FMRedux_Turkce_Spiker_v5.5.0_FM27.zip"),
            sha256: Some("6ed7813b6f0df87a6d9ef16fda5e09d98796076223ec37ac65b21a1ae3aad7ca".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/turkce-spiker".into()),
            status: "available".into(),
            screenshots: vec![
                "/media/screenshots/stadium-hero.jpg".into(),
                "/media/screenshots/tv-intro.jpg".into(),
                "/media/screenshots/kante-goal.jpg".into(),
                "/media/screenshots/ederson-save.jpg".into(),
                "/media/screenshots/var-penalty.jpg".into(),
                "/media/screenshots/fulltime-broadcast.jpg".into(),
            ],
            audio_demos: vec![
                AudioDemo { title: "Maç Önü Stüdyo Açılışı".into(), src: "/media/demos/live_prematch.mp3".into() },
                AudioDemo { title: "Kanté Gol Anlatımı".into(), src: "/media/demos/live_kante_goal.mp3".into() },
                AudioDemo { title: "Ederson Kritik Kurtarış".into(), src: "/media/demos/live_ederson_save.mp3".into() },
                AudioDemo { title: "VAR Penaltı Gerilimi".into(), src: "/media/demos/live_var_penalty.mp3".into() },
                AudioDemo { title: "Nihat Kahveci Gol Analizi".into(), src: "/media/demos/live_nihat_replay.mp3".into() },
                AudioDemo { title: "90+2' Muriqi Direk".into(), src: "/media/demos/live_muriqi_post.mp3".into() },
                AudioDemo { title: "Maç Sonu Kapanış".into(), src: "/media/demos/live_fulltime.mp3".into() },
            ],
            changelog: Some("v5.5.0: Oyun içi F9 ayar penceresi + canlı ses testi, 38 yeni hazırlık & yeni transfer klibi, rakip TD doğrulaması, sahte yağmur/Nihat kesilme/faul/top sürme/santra düzeltmeleri.".into()),
            hero_url: Some("/art/spiker_hero.jpg".into()),
            icon_url: Some("/art/spiker_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.broadcast-ui".into(),
            slug: "tv-yayin-paketi".into(),
            name: "FMRedux TV Yayın Paketi — Süper Lig & Avrupa Skorbord".into(),
            summary: "8 turnuva (Süper Lig, 1. Lig, 2. Lig, 3. Lig, BAL, ZTK, Süper Kupa, Hazırlık) için 4K TV skorbordları, sağ üst kanal logoları, diğer sahalardan canlı gol haberleri, 4 Büyükler gece drone stadyum girişi ve Modüler Skorbord köprüsü.".into(),
            author: "FMRedux".into(),
            version: "5.1.0".into(),
            category: "ui".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 26_390_765,
            download_url: Some("https://cdn.fmredux.com/mods/tv-yayin-paketi/FMRedux_Broadcast_UI_v5.1.0_FM27.zip".into()),
            local_source_dir: local_release_zip_if_exists("FMRedux_Broadcast_UI_v5.1.0_FM27.zip"),
            sha256: Some("6bae7566c82fabed29f0a2a8e1eba3e5f6612ee3d21f8b953ce9111fec74d7fc".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/tv-yayin-paketi".into()),
            status: "available".into(),
            screenshots: vec![
                "/media/screenshots/tv-intro.jpg".into(),
                "/media/screenshots/fulltime-broadcast.jpg".into(),
            ],
            audio_demos: vec![],
            changelog: Some("v5.4.0+: 8 turnuva skorbordu, sağ üst kanal logoları, diğer sahalardan canlı gol haberleri ve Modüler Süper Lig Skorbord köprüsü (BroadcastScorebugEventBus).".into()),
            hero_url: Some("/art/broadcast_ui_hero.jpg".into()),
            icon_url: Some("/art/broadcast_ui_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.modular-scoreboard".into(),
            slug: "moduler-superlig-skorbord".into(),
            name: "FMRedux Modüler Süper Lig Skorbord Eklentisi".into(),
            summary: "Trendyol Süper Lig maçlarına özel 11 yerleşimli (V0–V10), cam dokulu, 60 fps stinger animasyonlu ücretsiz modüler skorbord eklentisi. Diğer turnuvalarda TV Yayın Paketi skorbordu çalışmaya devam eder.".into(),
            author: "FMRedux".into(),
            version: "1.0.0".into(),
            category: "ui".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/moduler-superlig-skorbord".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/broadcast_ui_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("11 yerleşim şablonu (V0–V10), canlı gol/VAR/penaltı/istatistik modülleri ve TV Yayın Paketi v5.4.0+ canlı olay köprüsü. Yakında FMRedux Launcher'da.".into()),
            hero_url: Some("/art/broadcast_ui_hero.jpg".into()),
            icon_url: Some("/art/broadcast_ui_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.real-name-fix".into(),
            slug: "real-name-fix".into(),
            name: "FMRedux Real Name Fix (Otomatik Lisans & Gerçek İsimler)".into(),
            summary: "Avrupa, Süper Lig ve milli takım lisans/gerçek kulüp-turnuva isimlerini oyun açılışında kendi kendini onararak uygular (BepInEx eklentisi).".into(),
            author: "FMRedux".into(),
            version: "1.0.0".into(),
            category: "tactic".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 12_394,
            download_url: Some("https://cdn.fmredux.com/mods/real-name-fix/FMRedux_Real_Name_Fix_v1.0.0_FM27.zip".into()),
            local_source_dir: local_release_zip_if_exists("FMRedux_Real_Name_Fix_v1.0.0_FM27.zip"),
            sha256: Some("14ca328f1666e49f91254a539fc3eca3a44bcb68c0532a220bd306fd4e57b682".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/real-name-fix".into()),
            status: "available".into(),
            screenshots: vec!["/art/real_name_fix_hero.jpg".into(), "/media/screenshots/stadium-hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v1.0.0: Kendi kendini onaran (self-healing) BepInEx 6 Real Name Fix eklentisi — FM27 güncellemelerinden etkilenmez.".into()),
            hero_url: Some("/art/real_name_fix_hero.jpg".into()),
            icon_url: Some("/art/real_name_fix_hero.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.world-trophy-pack".into(),
            slug: "world-trophy-pack".into(),
            name: "FMRedux World Trophy Pack (Dünya Kupaları HD Paketi)".into(),
            summary: "Süper Lig, Şampiyonlar Ligi ve dünya genelindeki tüm turnuvalar için yüksek çözünürlüklü gerçek kupa görselleri. BepInEx gerektirmez.".into(),
            author: "FMRedux".into(),
            version: "1.0.0".into(),
            category: "facepack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 203_729_319,
            download_url: Some("https://cdn.fmredux.com/mods/world-trophy-pack/FMRedux_World_Trophy_Pack_v1.0.0_FM27.zip".into()),
            local_source_dir: local_release_zip_if_exists("FMRedux_World_Trophy_Pack_v1.0.0_FM27.zip"),
            sha256: Some("7d1f891e941db747c1799154a98f4323ae99881b9f5b561468b5c25ffedc2477".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/world-trophy-pack".into()),
            status: "available".into(),
            screenshots: vec!["/art/world_trophy_pack_hero.jpg".into(), "/art/pack_logos_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v1.0.0: 2.600+ yüksek çözünürlüklü gerçek turnuva kupası — doğrudan Belgeler/graphics/trophies klasörüne tek tıkla kurulur.".into()),
            hero_url: Some("/art/world_trophy_pack_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_trophies_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.manager-portrait".into(),
            slug: "manager-portrait".into(),
            name: "FMRedux Manager Portrait (Oyun İçi Global Menajer Portresi)".into(),
            summary: "Profil, üst bar, gelen kutusu, haberler, basın toplantısı, kulüp ve kadro ekranlarında kendi menajer fotoğrafını 2 sn canlı yenileme ile gösterir.".into(),
            author: "FMRedux".into(),
            version: "1.0.1".into(),
            category: "ui".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/manager-portrait".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/manager_portrait_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("Oyun içi global menajer portresi — Büyük Güncelleme ile yakında herkese açılıyor.".into()),
            hero_url: Some("/art/manager_portrait_hero.jpg".into()),
            icon_url: Some("/art/manager_portrait_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.fm24-skin".into(),
            slug: "fm24-skin".into(),
            name: "FMRedux FM24 Klasik Tema Paketi".into(),
            summary: "Football Manager 24 klasik arayüz deneyimini FM27'ye taşıyan yenilenmiş koyu tema ve sade ekran yerleşimi.".into(),
            author: "FMRedux".into(),
            version: "27.2.4".into(),
            category: "skin".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/fm24-skin".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/fm24_skin_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("FM27 27.2.1+ uyumlu klasik tema paketi — tester doğrulaması sonrası yakında herkese açılıyor.".into()),
            hero_url: Some("/art/fm24_skin_hero.jpg".into()),
            icon_url: Some("/art/fm24_skin_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.superlig-stadyum-3d".into(),
            slug: "superlig-stadyum-3d".into(),
            name: "FMRedux 3D Stadyum Yaması (Süper Lig)".into(),
            summary: "4 Büyükler (FB, GS, BJK, TS) özel 3D stadyum modelleri, 59 tribün koreografisi, F1 oyun içi canlı stadyum kontrol paneli, yarışmaya duyarlı LED panolar ve Özel Stadyum Eşleştirme (hot-reload).".into(),
            author: "FMRedux".into(),
            version: "1.0.0".into(),
            category: "stadium".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/superlig_stadyum_3d_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("4 Büyükler (FB, GS, BJK, TS) 3D stadyum, 59 koreografi, F1 canlı panel ve özel stadyum eşleştirme paketi.".into()),
            hero_url: Some("/art/superlig_stadyum_3d_hero.jpg".into()),
            icon_url: Some("/art/superlig_stadyum_3d_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.pitch-weather".into(),
            slug: "pitch-weather".into(),
            name: "FMRedux Real Pitch & Weather (Fotoğrafik Çim & Dinamik Hava)".into(),
            summary: "Fotoğrafik stadyum çimi, 12 biçim deseni, 7 yayın 3D LUT renk profili, canlı oyuncu/kar ayak izleri, dinamik yağmur/kar/sis, F2 canlı panel, Shift+F2 anında A/B kıyas ve F4 sinematik tur.".into(),
            author: "FMRedux".into(),
            version: "2.0.0".into(),
            category: "plugin".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/pitch-weather".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/cim_saha_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("12 biçim deseni, 7 3D LUT, canlı ayak izleri, dinamik hava, F2 panel, Shift+F2 kıyas ve F4 sinematik tur.".into()),
            hero_url: Some("/art/cim_saha_hero.jpg".into()),
            icon_url: Some("/art/cim_saha_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.superlig-atmosfer".into(),
            slug: "superlig-atmosfer".into(),
            name: "FMRedux 3D Maç Günü Atmosfer Yaması".into(),
            summary: "Kulübe özel tribün tezahüratları, 4 Büyükler maç önü seremonisi ve İstiklal Marşı, derbi ıslığı, gol müzikleri, F3 canlı ses mikseri ve spiker konuşurken otomatik -12 dB ses dengeleme.".into(),
            author: "FMRedux".into(),
            version: "1.0.0".into(),
            category: "plugin".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/superlig_atmosfer_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("4 Büyükler seremonisi, İstiklal Marşı, tribün tezahüratları, F3 canlı mikser ve otomatik ses dengeleme.".into()),
            hero_url: Some("/art/superlig_atmosfer_hero.jpg".into()),
            icon_url: Some("/art/superlig_atmosfer_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.english-commentary".into(),
            slug: "english-commentary".into(),
            name: "FM27 Canlı İngilizce Spiker Paketi (Peter Drury + Ally McCoist)".into(),
            summary: "3.670+ stüdyo kalitesinde ses klibi, ikili yayın kabini diyalogları, 1.850 futbolcu ismi ve yıldız oyunculara özel canlı spotlight yorumları.".into(),
            author: "FMRedux".into(),
            version: "7.0.0".into(),
            category: "plugin".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/english-commentary".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/english_commentary_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("Peter Drury + Ally McCoist çift kabin canlı İngilizce spiker paketi. Yakında FMRedux Launcher'da.".into()),
            hero_url: Some("/art/english_commentary_hero.jpg".into()),
            icon_url: Some("/art/english_commentary_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.club-hud".into(),
            slug: "club-hud".into(),
            name: "FMRedux Club HUD (Transfer Bütçesi, Kupa Görselleri & Takvim)".into(),
            summary: "Transfer ve gözlemcilik ekranlarında canlı bütçe HUD'ı, kupa odasında gerçek FM24 kupa görselleri ve F10 ile Akıllı / Her Zaman / Kapalı görünüm geçişi.".into(),
            author: "FMRedux".into(),
            version: "1.5.2".into(),
            category: "ui".into(),
            game_target: "FM27".into(),
            executes_code: true,
            trust: TrustLevel::Verified,
            size_bytes: 0,
            download_url: None,
            local_source_dir: None,
            sha256: None,
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar/club-hud".into()),
            status: "coming_soon".into(),
            screenshots: vec!["/art/world_trophy_pack_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v1.5.2: Transfer bütçesi HUD, gerçek kupa görselleri, takvim tatil kısayolu ve F10 görünüm modu geçişi.".into()),
            hero_url: Some("/art/world_trophy_pack_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_trophies_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
    ]
}

pub fn matches_builtin_slug(builtin_slug: &str, remote_slug: &str) -> bool {
    let b = builtin_slug.trim().to_ascii_lowercase();
    let r = remote_slug.trim().to_ascii_lowercase();
    if b == r {
        return true;
    }
    matches!(
        (b.as_str(), r.as_str()),
        ("turkce-spiker", "turkce-spiker-fm27")
            | ("turkce-spiker", "fm27-turkce-spiker")
            | ("tv-yayin-paketi", "fmredux-broadcast-ui")
            | ("tv-yayin-paketi", "broadcast-ui")
            | ("tv-yayin-paketi", "broadcast-ui-fm27")
            | ("real-name-fix", "fmredux-real-name-fix")
            | ("world-trophy-pack", "fmredux-world-trophy-pack")
            | ("manager-portrait", "fmredux-manager-portrait")
            | ("pitch-weather", "cim-saha-yamasi" | "fmredux-pitch-weather")
            | ("fm24-skin", "fm24-skin-pack" | "fmredux-fm24-skin" | "fm24-edition-skin" | "fm24-edition-skin-fm27")
            | ("moduler-superlig-skorbord", "modular-scoreboard" | "moduler-skorbord" | "fmredux-modular-scoreboard" | "superlig-skorbord" | "modular-superlig-scoreboard")
            | ("club-hud", "fmredux-club-hud" | "clubhud")
    )
}

pub fn remote_slug_matches_mod_id(mod_id: &str, remote_slug: &str) -> bool {
    let id_lower = mod_id.trim().to_ascii_lowercase();
    let slug_clean = slugify_id(remote_slug);
    let slug_lower = remote_slug.trim().to_ascii_lowercase();
    if id_lower == slug_lower || id_lower == format!("fmredux.{slug_clean}") {
        return true;
    }
    matches!(
        (id_lower.as_str(), slug_clean.as_str()),
        ("fmredux.turkce-spiker", "turkce-spiker" | "turkce-spiker-fm27" | "fm27-turkce-spiker")
            | ("fmredux.broadcast-ui", "tv-yayin-paketi" | "broadcast-ui" | "fmredux-broadcast-ui" | "broadcast-ui-fm27")
            | ("fmredux.pitch-weather", "pitch-weather" | "cim-saha-yamasi" | "fmredux-pitch-weather")
            | ("fmredux.fm24-skin", "fm24-edition-skin" | "fm24-edition-skin-fm27" | "fm24-skin" | "fmredux-fm24-skin" | "fm24-skin-pack")
            | ("fmredux.modular-scoreboard", "moduler-superlig-skorbord" | "modular-scoreboard" | "moduler-skorbord" | "fmredux-modular-scoreboard" | "superlig-skorbord" | "modular-superlig-scoreboard")
            | ("fmredux.club-hud", "club-hud" | "fmredux-club-hud" | "clubhud")
    )
}

fn map_remote_category(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "broadcast" | "ui" | "scoreboard" => "ui".into(),
        "skin" | "skins" | "theme" => "skin".into(),
        "facepack" | "logopack" | "kitpack" | "graphics" => "facepack".into(),
        "tactic" | "tactics" | "database" | "data" | "stadium" => "tactic".into(),
        _ => "plugin".into(),
    }
}

fn resolve_remote_asset_url(raw: &str, safe_base: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') {
        let joined = format!("{}{}", safe_base.trim_end_matches('/'), trimmed);
        return validate_https_url(&joined, true).ok();
    }
    validate_https_url(trimmed, true).ok()
}

pub fn merge_remote_catalog_json(
    items: &mut Vec<CatalogItem>,
    json: &serde_json::Value,
    safe_base: &str,
) {
    let Some(arr) = json.get("mods").and_then(|v| v.as_array()) else {
        return;
    };

    for m in arr {
        let slug = m.get("slug").and_then(|v| v.as_str()).unwrap_or_default().trim();
        if slug.is_empty() {
            continue;
        }
        let clean_slug = slugify_id(slug);
        let candidate_id = format!("fmredux.{clean_slug}");
        if crate::manifest::validate_mod_id(&candidate_id).is_err() {
            continue;
        }
        let latest = m.get("latestRelease");
        let dl_url = latest
            .and_then(|r| r.get("downloadUrl"))
            .and_then(|v| v.as_str())
            .and_then(|u| validate_https_url(u, false).ok());
        let sha = latest
            .and_then(|r| r.get("sha256"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));
        let size = latest
            .and_then(|r| r.get("fileSizeBytes"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let ver = latest
            .and_then(|r| r.get("version"))
            .and_then(|v| v.as_str())
            .or_else(|| m.get("currentVersion").and_then(|v| v.as_str()))
            .unwrap_or("1.0.0")
            .to_string();

        let title = m
            .get("titleTr")
            .or_else(|| m.get("titleEn"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let summary = m
            .get("summaryTr")
            .or_else(|| m.get("taglineTr"))
            .or_else(|| m.get("summaryEn"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let author = m
            .get("authorName")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let category = m
            .get("category")
            .and_then(|v| v.as_str())
            .map(map_remote_category);
        let cover_url = m
            .get("coverImageUrl")
            .and_then(|v| v.as_str())
            .and_then(|u| resolve_remote_asset_url(u, safe_base));
        let support_url = m
            .get("supportUrl")
            .and_then(|v| v.as_str())
            .and_then(|u| validate_https_url(u, false).ok());
        let changelog = latest
            .and_then(|r| r.get("changelogTr").or_else(|| r.get("changelogEn")))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let remote_status = m
            .get("status")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let release_channel = latest
            .and_then(|r| r.get("channel"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let channel_tag = if release_channel == "early_access" {
            Some("early_access".to_string())
        } else if remote_status == "tester" || release_channel == "beta" || release_channel == "tester" {
            Some("beta".to_string())
        } else {
            None
        };
        let min_tier = latest
            .and_then(|r| r.get("minTier"))
            .or_else(|| m.get("minTier"))
            .and_then(|v| v.as_str())
            .map(|s| crate::auth::normalize_plan_tier(s).to_string());
        let supporter_release_at = latest
            .and_then(|r| r.get("supporterReleaseAt"))
            .or_else(|| m.get("supporterReleaseAt"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let public_release_at = latest
            .and_then(|r| r.get("publicReleaseAt"))
            .or_else(|| m.get("publicReleaseAt"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let requires_protected_dl = channel_tag.as_deref() == Some("early_access")
            || min_tier.as_deref().is_some_and(|t| t != "free")
            || dl_url
                .as_deref()
                .is_some_and(crate::security::is_trusted_fmredux_mod_download_api_url);

        if let Some(existing) = items.iter_mut().find(|x| matches_builtin_slug(&x.slug, slug)) {
            existing.slug = clean_slug.clone();
            if dl_url.is_some() {
                existing.download_url = dl_url;
                existing.status = "available".into();
            } else if requires_protected_dl {
                existing.status = "available".into();
            }
            if sha.is_some() {
                existing.sha256 = sha;
            }
            if size > 0 {
                existing.size_bytes = size;
            }
            if existing.version != ver && crate::manifest::validate_mod_version(&ver).is_ok() {
                existing.version = ver;
            }
            if let Some(ch) = changelog {
                existing.changelog = Some(ch);
            }
            if channel_tag.is_some() {
                existing.channel = channel_tag;
            }
            if min_tier.is_some() {
                existing.min_tier = min_tier;
            }
            if supporter_release_at.is_some() {
                existing.supporter_release_at = supporter_release_at;
            }
            if public_release_at.is_some() {
                existing.public_release_at = public_release_at;
            }
            existing.requires_protected_download = Some(requires_protected_dl);
            if let Some(sup) = support_url {
                existing.support_url = Some(sup);
            }
            existing.homepage_url = Some(format!(
                "{}/modlar/{}",
                safe_base.trim_end_matches('/'),
                clean_slug
            ));
        } else {
            let cat = category.unwrap_or_else(|| "plugin".into());
            let exec_code = matches!(cat.as_str(), "plugin" | "ui");
            let hero = cover_url.clone().unwrap_or_else(|| "/art/cat_graphics.jpg".into());
            let screenshots = if let Some(ref c) = cover_url {
                vec![c.clone()]
            } else {
                vec!["/media/screenshots/stadium-hero.jpg".into()]
            };
            let is_official_fmredux = author
                .map(|a| a.to_ascii_lowercase().contains("fmredux"))
                .unwrap_or(false)
                || dl_url
                    .as_deref()
                    .map(|u| u.starts_with("https://cdn.fmredux.com/"))
                    .unwrap_or(false);
            items.push(CatalogItem {
                id: candidate_id,
                slug: clean_slug.clone(),
                name: title
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| slug.replace('-', " ")),
                summary: summary
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "fmredux.com topluluk modu".into()),
                author: author
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "FMRedux Community".into()),
                version: if crate::manifest::validate_mod_version(&ver).is_ok() {
                    ver
                } else {
                    "1.0.0".into()
                },
                category: cat,
                game_target: m
                    .get("gameTarget")
                    .and_then(|v| v.as_str())
                    .unwrap_or("FM27")
                    .to_string(),
                executes_code: exec_code,
                trust: if is_official_fmredux {
                    TrustLevel::Verified
                } else {
                    TrustLevel::Community
                },
                size_bytes: size,
                download_url: dl_url.clone(),
                local_source_dir: None,
                sha256: sha,
                support_url: support_url.or_else(|| Some("https://fmredux.com/destek".into())),
                homepage_url: Some(format!(
                    "{}/modlar/{}",
                    safe_base.trim_end_matches('/'),
                    clean_slug
                )),
                status: if dl_url.is_some() || requires_protected_dl {
                    "available".into()
                } else {
                    "coming_soon".into()
                },
                screenshots,
                audio_demos: vec![],
                changelog,
                hero_url: Some(hero),
                icon_url: Some(cover_url.unwrap_or_else(|| "/brand/app-icon.png".into())),
                channel: channel_tag,
                multi_fm_graphics: false,
                min_tier,
                supporter_release_at,
                public_release_at,
                requires_protected_download: Some(requires_protected_dl),
            });
        }
    }
}

pub async fn fetch_catalog(api_base: &str, beta_enabled: bool) -> Vec<CatalogItem> {
    let mut items = builtin_catalog_items();
    let Ok(safe_base) = crate::security::validate_trusted_api_base_url(api_base) else {
        return items;
    };
    let client = match crate::security::build_resilient_http_client(6, None, Some(8)) {
        Ok(c) => c,
        Err(_) => return items,
    };

    let (cookie_opt, is_tester) = crate::auth::stored_session_cookie_and_tester();
    let want_beta = is_tester && beta_enabled;
    let url = if want_beta {
        format!(
            "{}/api/v1/launcher/manifest?channel=beta",
            safe_base.trim_end_matches('/')
        )
    } else {
        format!("{}/api/v1/launcher/manifest", safe_base.trim_end_matches('/'))
    };
    let mut req = client.get(&url);
    if let Some(ref cookie) = cookie_opt {
        req = req.header(reqwest::header::COOKIE, cookie);
    }
    if let Ok(resp) = req.send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                merge_remote_catalog_json(&mut items, &json, &safe_base);
            }
        }
    }
    if let Ok(resp) = client.get(CDN_MODS_CATALOG_URL).send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                merge_cdn_catalog_json(&mut items, &json);
            }
        }
    }
    // Always load FMRedux Graphics Packs (PUBLIC release — Logos, 2D Kits, 3D Kits, Faces)
    let _ = want_beta;
    let mut gfx_items = beta_graphics_catalog_items();
    if let Ok(resp) = client.get(CDN_GRAPHICS_CATALOG_URL).send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                apply_remote_graphics_catalog(&mut gfx_items, &json);
            }
        }
    }
    for g in gfx_items {
        if let Some(existing) = items.iter_mut().find(|it| it.id == g.id) {
            *existing = g;
        } else {
            items.push(g);
        }
    }
    for it in &mut items {
        it.multi_fm_graphics = is_multi_fm_graphics_catalog(&it.id, &it.category);
    }
    items
}

pub fn beta_graphics_catalog_items() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            id: "fmredux.logos-full".into(),
            slug: "fmredux-logos-full".into(),
            name: "FMRedux Logo Megapack (Tüm Dünya · 91.360 Arma)".into(),
            summary: "Kulüpler, turnuvalar, federasyonlar ve milli takımlar için 256px + otomatik 20px küçük ikonlar. 5.27 GB yerine sadece 1.36 GB indirme (.fmrpack).".into(),
            author: "FMRedux".into(),
            version: "2027.00".into(),
            category: "logopack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 1_465_512_564,
            download_url: Some("https://cdn.fmredux.com/graphics/logos/FMRedux_Logos_Full_v2027.00.fmrpack".into()),
            local_source_dir: None,
            sha256: Some("ad3df8946a615822068f24acc555b1906dacefab1c0aef0ac12fb13617e29e59".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "available".into(),
            screenshots: vec!["/art/fmrpack_logos_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v2027.00: 91.360 kulüp, turnuva ve federasyon arması — .fmrpack ile %74 daha hafif indirme ve 1 ms NTFS kurulum.".into()),
            hero_url: Some("/art/fmrpack_logos_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_logos_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.kits-2d-full".into(),
            slug: "fmredux-kits-2d-full".into(),
            name: "FMRedux 2D Forma Paketi (26/27 · 4.147 Forma)".into(),
            summary: "26/27 sezon yüksek çözünürlüklü 2D formalar. 2.26 GB yerine sadece 168 MB indirme (.fmrpack).".into(),
            author: "FMRedux".into(),
            version: "2027.01".into(),
            category: "kitpack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 176_434_612,
            download_url: Some("https://cdn.fmredux.com/graphics/kits-2d/FMRedux_2D_Kits_Full_v2027.01.fmrpack".into()),
            local_source_dir: None,
            sha256: Some("8063ec31e496373f29393ca3d3bda4b792a63432ea1e38074805ec8889a915d1".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "available".into(),
            screenshots: vec!["/art/fmrpack_kits_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v2027.01: 4.147 adet 26/27 sezon 2D forma — %92.7 boyut tasarrufu.".into()),
            hero_url: Some("/art/fmrpack_kits_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_kits_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.kits-3d-full".into(),
            slug: "fmredux-kits-3d-full".into(),
            name: "FMRedux 3D Forma Paketi (FM27 Unity · 7.634 Forma)".into(),
            summary: "FM27 Unity 3D maç motoruna özel 1024x1024 26/27 sezon formaları. 4.43 GB yerine sadece 433 MB indirme (.fmrpack).".into(),
            author: "FMRedux".into(),
            version: "2027.03".into(),
            category: "kitpack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 454_500_968,
            download_url: Some("https://cdn.fmredux.com/graphics/kits-3d/FMRedux_3D_Kits_Full_v2027.03.fmrpack".into()),
            local_source_dir: None,
            sha256: Some("34a6e23d15f0efb3d5a9e95ceca492d31f1abaf4cbf6ce442050f67074aa1393".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "available".into(),
            screenshots: vec!["/art/fmrpack_kits_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v2027.03: 7.634 adet FM27 Unity 3D maç forması — %90.5 boyut tasarrufu.".into()),
            hero_url: Some("/art/fmrpack_kits_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_kits_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.faces-full".into(),
            slug: "fmredux-faces-full".into(),
            name: "FMRedux Oyuncu Yüz Paketi (26/27 Stüdyo · 190.167 Yüz)".into(),
            summary: "190.167 şeffaf arka planlı oyuncu ve personel portresi + Süper Lig 4 Büyükler, Başakşehir ve Avrupa 4 büyük lig 26/27 resmi stüdyo kesimleri. 7 GB yerine sadece 1.81 GB (.fmrpack).".into(),
            author: "FMRedux".into(),
            version: "2027.05".into(),
            category: "facepack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 1_943_148_110,
            download_url: Some("https://cdn.fmredux.com/graphics/faces/FMRedux_Faces_Studio_Full_v2027.05.fmrpack".into()),
            local_source_dir: None,
            sha256: Some("be1880c56f14f6406fa77fd83f3e410c04bc47c5159c1c791c1ddb99fae1fd51".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "available".into(),
            screenshots: vec!["/art/fmrpack_faces_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v2027.05: 190.167 oyuncu portresi + 83 kulüp 26/27 resmi HD stüdyo kesimi (Süper Lig 4 Büyükler + Başakşehir + Premier League + Serie A + Bundesliga + LaLiga).".into()),
            hero_url: Some("/art/fmrpack_faces_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_faces_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: true,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
        CatalogItem {
            id: "fmredux.faces-cutout-full".into(),
            slug: "fmredux-faces-cutout-full".into(),
            name: "FMRedux Cut-Out Yüz Paketi (Klasik Kesim · 566.668 Yüz)".into(),
            summary: "Omuzsuz klasik kesim, sıfır arka planlı 566.668 oyuncu ve personel portresi (250x250). 14.8 GB yerine 4.76 GB — FM27, FM24 ve tüm FM sürümleriyle uyumlu (.fmrpack).".into(),
            author: "FMRedux".into(),
            version: "2027.00".into(),
            category: "facepack".into(),
            game_target: "FM27".into(),
            executes_code: false,
            trust: TrustLevel::Verified,
            size_bytes: 5_108_292_737,
            download_url: Some("https://cdn.fmredux.com/graphics/faces/FMRedux_Faces_CutOut_Full_v2027.00.fmrpack".into()),
            local_source_dir: None,
            sha256: Some("45077def712b15141dd582b0e55ba5e76e32ecf26c205d4bdd68d28b76ad68ab".into()),
            support_url: Some("https://fmredux.com/destek".into()),
            homepage_url: Some("https://fmredux.com/modlar".into()),
            status: "available".into(),
            screenshots: vec!["/art/fmrpack_faces_cutout_hero.jpg".into()],
            audio_demos: vec![],
            changelog: Some("v2027.00: 566.668 omuzsuz klasik kesim 250x250 oyuncu ve personel portresi (14.8 GB -> 4.76 GB) — FM27, FM24 ve tüm FM sürümleriyle uyumlu.".into()),
            hero_url: Some("/art/fmrpack_faces_cutout_hero.jpg".into()),
            icon_url: Some("/art/fmrpack_faces_cutout_icon.jpg".into()),
            channel: None,
            multi_fm_graphics: true,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
        },
    ]
}

fn apply_remote_graphics_catalog(items: &mut [CatalogItem], val: &serde_json::Value) {
    let Some(packs) = val.get("packs").and_then(|v| v.as_array()) else {
        return;
    };
    for p in packs {
        let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if let Some(target) = items.iter_mut().find(|it| it.id == id) {
            if let Some(ver) = p.get("version").and_then(|v| v.as_str()) {
                target.version = ver.to_string();
            }
            if let Some(sz) = p.get("packBytes").and_then(|v| v.as_u64()) {
                target.size_bytes = sz;
            }
            if let Some(url) = p.get("downloadUrl").and_then(|v| v.as_str()) {
                if validate_https_url(url, false).is_ok() {
                    target.download_url = Some(url.to_string());
                }
            }
            if let Some(sha) = p.get("sha256").and_then(|v| v.as_str()) {
                target.sha256 = Some(sha.to_string());
            }
        }
    }
}

pub fn merge_cdn_catalog_json(items: &mut Vec<CatalogItem>, val: &serde_json::Value) {
    let arr_opt = val
        .as_array()
        .or_else(|| val.get("mods").and_then(|v| v.as_array()));
    let Some(arr) = arr_opt else {
        return;
    };

    for m in arr {
        let ver = m
            .get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .unwrap_or("");
        if crate::manifest::validate_mod_version(ver).is_err() {
            continue;
        }
        let Some(dl_url) = m
            .get("downloadUrl")
            .and_then(|v| v.as_str())
            .and_then(|u| validate_https_url(u, false).ok())
        else {
            continue;
        };
        let Some(sha) = m
            .get("sha256")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        else {
            continue;
        };
        let size = m.get("sizeBytes").and_then(|v| v.as_u64()).unwrap_or(0);
        let changelog = m
            .get("changelog")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let raw_id = m.get("id").and_then(|v| v.as_str()).map(|s| s.trim());
        let raw_slug = m.get("slug").and_then(|v| v.as_str()).map(|s| s.trim());

        let existing = items.iter_mut().find(|x| {
            raw_id.map(|id| x.id.eq_ignore_ascii_case(id)).unwrap_or(false)
                || raw_slug
                    .map(|sl| matches_builtin_slug(&x.slug, sl))
                    .unwrap_or(false)
        });

        if let Some(ex) = existing {
            let should_apply = ex.download_url.is_none()
                || crate::updater::compare_semver(ver, &ex.version) != std::cmp::Ordering::Less;
            if should_apply {
                ex.version = ver.to_string();
                ex.download_url = Some(dl_url);
                ex.sha256 = Some(sha);
                if size > 0 {
                    ex.size_bytes = size;
                }
                ex.status = "available".into();
                if let Some(ch) = changelog {
                    ex.changelog = Some(ch);
                }
            }
        } else if let (Some(id), Some(slug)) = (raw_id, raw_slug) {
            if crate::manifest::validate_mod_id(id).is_err() {
                continue;
            }
            let clean_slug = slugify_id(slug);
            let name = m
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| clean_slug.replace('-', " "));
            let summary = m
                .get("summary")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "FMRedux doğrulamalı paketi".into());
            let author = m
                .get("author")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "FMRedux".into());
            let cat = m
                .get("category")
                .and_then(|v| v.as_str())
                .map(map_remote_category)
                .unwrap_or_else(|| "plugin".into());
            let exec_code = m
                .get("executesCode")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| matches!(cat.as_str(), "plugin" | "ui"));
            items.push(CatalogItem {
                id: id.to_string(),
                slug: clean_slug.clone(),
                name,
                summary,
                author,
                version: ver.to_string(),
                category: cat,
                game_target: "FM27".into(),
                executes_code: exec_code,
                trust: TrustLevel::Verified,
                size_bytes: size,
                download_url: Some(dl_url),
                local_source_dir: None,
                sha256: Some(sha),
                support_url: Some("https://fmredux.com/destek".into()),
                homepage_url: Some(format!("https://fmredux.com/modlar/{clean_slug}")),
                status: "available".into(),
                screenshots: vec!["/media/screenshots/stadium-hero.jpg".into()],
                audio_demos: vec![],
                changelog,
                hero_url: Some("/art/cat_graphics.jpg".into()),
                icon_url: Some("/brand/app-icon.png".into()),
                channel: None,
            multi_fm_graphics: false,
            min_tier: None,
            supporter_release_at: None,
            public_release_at: None,
            requires_protected_download: None,
            });
        }
    }
}

struct PreinstalledModSpec {
    id: &'static str,
    name: &'static str,
    category: ModCategory,
    active_rel: &'static str,
    disabled_rel: &'static str,
    target: &'static str,
    marker_dll: Option<&'static str>,
    config_file: Option<&'static str>,
    log_hint: &'static str,
    executes_code: bool,
    fallback_version: &'static str,
}

const KNOWN_FMREDUX_MODS: &[PreinstalledModSpec] = &[
    PreinstalledModSpec {
        id: "fmredux.turkce-spiker",
        name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)",
        category: ModCategory::Plugin,
        active_rel: "BepInEx/plugins/FM27TurkishCommentary",
        disabled_rel: "BepInEx/plugins_disabled/FM27TurkishCommentary",
        target: "BepInEx/plugins/FM27TurkishCommentary",
        marker_dll: Some("FM27TurkishCommentary.dll"),
        config_file: Some("BepInEx/config/tr.fm27.turkishcommentary.cfg"),
        log_hint: "FM27 Turkish Broadcast Commentary",
        executes_code: true,
        fallback_version: "5.5.0",
    },
    PreinstalledModSpec {
        id: "fmredux.broadcast-ui",
        name: "FMRedux TV Yayın Paketi — Süper Lig & Avrupa Skorbord",
        category: ModCategory::Ui,
        active_rel: "BepInEx/plugins/FMReduxBroadcastUI",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxBroadcastUI",
        target: "BepInEx/plugins/FMReduxBroadcastUI",
        marker_dll: Some("FMReduxBroadcastUI.dll"),
        config_file: Some("BepInEx/config/tr.fmredux.broadcastui.cfg"),
        log_hint: "FMRedux Broadcast UI",
        executes_code: true,
        fallback_version: "5.1.0",
    },
    PreinstalledModSpec {
        id: "fmredux.real-name-fix",
        name: "FMRedux Real Name Fix (Otomatik Lisans & Gerçek İsimler)",
        category: ModCategory::Tactic,
        active_rel: "BepInEx/plugins/FMReduxRealNameFix",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxRealNameFix",
        target: "BepInEx/plugins/FMReduxRealNameFix",
        marker_dll: Some("FMReduxRealNameFix.dll"),
        config_file: None,
        log_hint: "FMRedux Real Name Fix",
        executes_code: true,
        fallback_version: "1.0.0",
    },
    PreinstalledModSpec {
        id: "fmredux.world-trophy-pack",
        name: "FMRedux World Trophy Pack (Dünya Kupaları HD Paketi)",
        category: ModCategory::Facepack,
        active_rel: "$docs/graphics/trophies/FMRedux_Trophy_Pack",
        disabled_rel: "$docs/graphics_disabled/trophies/FMRedux_Trophy_Pack",
        target: "$docs/graphics/trophies/FMRedux_Trophy_Pack",
        marker_dll: None,
        config_file: None,
        log_hint: "",
        executes_code: false,
        fallback_version: "1.0.0",
    },
    PreinstalledModSpec {
        id: "fmredux.modular-scoreboard",
        name: "FMRedux Modüler Süper Lig Skorbord Eklentisi",
        category: ModCategory::Ui,
        active_rel: "BepInEx/plugins/FMReduxModularScoreboard",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxModularScoreboard",
        target: "BepInEx/plugins/FMReduxModularScoreboard",
        marker_dll: Some("FMReduxModularScoreboard.dll"),
        config_file: Some("BepInEx/config/tr.fmredux.modularscoreboard.cfg"),
        log_hint: "FMRedux Moduler Super Lig Skorbord",
        executes_code: true,
        fallback_version: "1.0.0",
    },
    PreinstalledModSpec {
        id: "fmredux.superlig-stadyum-3d",
        name: "FMRedux 3D Stadyum Yaması (Süper Lig)",
        category: ModCategory::Stadium,
        active_rel: "BepInEx/plugins/FMReduxStadiums",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxStadiums",
        target: "BepInEx/plugins/FMReduxStadiums",
        marker_dll: Some("FMReduxStadiums.dll"),
        config_file: Some("BepInEx/config/tr.fmredux.stadiums.cfg"),
        log_hint: "FMRedux Super Lig 3D Stadiums",
        executes_code: true,
        fallback_version: "5.6.4",
    },
    PreinstalledModSpec {
        id: "fmredux.superlig-atmosfer",
        name: "FMRedux 3D Maç Günü Atmosfer Yaması",
        category: ModCategory::Plugin,
        active_rel: "BepInEx/plugins/FMReduxAtmosfer",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxAtmosfer",
        target: "BepInEx/plugins/FMReduxAtmosfer",
        marker_dll: Some("FMReduxAtmosfer.dll"),
        config_file: Some("BepInEx/config/tr.fm27.superligatmosfer.cfg"),
        log_hint: "FMRedux Super Lig Atmosfer",
        executes_code: true,
        fallback_version: "1.1.0",
    },
    PreinstalledModSpec {
        id: "fmredux.pitch-weather",
        name: "FMRedux Real Pitch & Weather (Fotoğrafik Çim & Dinamik Hava)",
        category: ModCategory::Plugin,
        active_rel: "BepInEx/plugins/FMReduxPitchWeather",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxPitchWeather",
        target: "BepInEx/plugins/FMReduxPitchWeather",
        marker_dll: Some("FMReduxPitchWeather.dll"),
        config_file: None,
        log_hint: "FMRedux Real Pitch",
        executes_code: true,
        fallback_version: "4.3.0",
    },
    PreinstalledModSpec {
        id: "fmredux.manager-portrait",
        name: "FMRedux Manager Portrait (Oyun İçi Global Menajer Portresi)",
        category: ModCategory::Ui,
        active_rel: "BepInEx/plugins/FMReduxManagerPortrait",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxManagerPortrait",
        target: "BepInEx/plugins/FMReduxManagerPortrait",
        marker_dll: Some("FMReduxManagerPortrait.dll"),
        config_file: None,
        log_hint: "FMRedux Manager Portrait",
        executes_code: true,
        fallback_version: "1.0.1",
    },
    PreinstalledModSpec {
        id: "fmredux.english-commentary",
        name: "FM27 Canlı İngilizce Spiker Paketi (Peter Drury + Ally McCoist)",
        category: ModCategory::Plugin,
        active_rel: "BepInEx/plugins/FM27EnglishCommentary",
        disabled_rel: "BepInEx/plugins_disabled/FM27EnglishCommentary",
        target: "BepInEx/plugins/FM27EnglishCommentary",
        marker_dll: Some("FM27EnglishCommentary.dll"),
        config_file: Some("BepInEx/config/tr.fm27.turkishcommentary.cfg"),
        log_hint: "FM27 English Broadcast Commentary",
        executes_code: true,
        fallback_version: "7.0.0",
    },
    PreinstalledModSpec {
        id: "fmredux.club-hud",
        name: "FMRedux Club HUD",
        category: ModCategory::Ui,
        active_rel: "BepInEx/plugins/FMReduxClubHUD",
        disabled_rel: "BepInEx/plugins_disabled/FMReduxClubHUD",
        target: "BepInEx/plugins/FMReduxClubHUD",
        marker_dll: Some("FMReduxClubHUD.dll"),
        config_file: Some("BepInEx/config/tr.fmredux.clubhud.cfg"),
        log_hint: "FMRedux Club HUD",
        executes_code: true,
        fallback_version: "1.5.2",
    },
];

fn resolve_spec_dir(state: &LauncherState, rel: &str) -> Option<PathBuf> {
    if let Some(sub) = rel.strip_prefix("$docs/") {
        return Some(state.effective_fm_docs_dir().join(sub.replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
    if state.game_dir.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(&state.game_dir).join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)))
}

fn dir_has_regular_file(dir: &Path) -> bool {
    WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_map(|e| e.ok())
        .any(|e| !e.file_type().is_symlink() && e.file_type().is_file())
}

fn detect_version_from_bepinex_log(game_dir: &Path, log_hint: &str) -> Option<String> {
    if log_hint.is_empty() {
        return None;
    }
    let log_path = game_dir.join("BepInEx").join("LogOutput.log");
    let content = fs::read_to_string(log_path).ok()?;
    for line in content.lines() {
        if line.contains("Loading [") && line.contains(log_hint) {
            if let (Some(start), Some(end)) = (line.find("Loading ["), line.rfind(']')) {
                if end > start + 9 {
                    let inner = &line[start + 9..end];
                    if let Some(last_tok) = inner.split_whitespace().last() {
                        if crate::manifest::validate_mod_version(last_tok).is_ok() {
                            return Some(last_tok.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

fn detect_version_from_library(library_dir: &Path, mod_id: &str) -> Option<String> {
    let mod_pkg_root = library_dir.join("packages").join(mod_id);
    let entries = fs::read_dir(&mod_pkg_root).ok()?;
    let mut best: Option<String> = None;
    for entry in entries.flatten() {
        let mf_path = entry.path().join("fmredux.json");
        if mf_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&mf_path) {
                if let Ok(mf) = serde_json::from_str::<ModManifest>(&raw) {
                    if crate::manifest::validate_mod_version(&mf.version).is_ok() {
                        let replace = best
                            .as_ref()
                            .map(|b| {
                                crate::updater::compare_semver(&mf.version, b)
                                    == std::cmp::Ordering::Greater
                            })
                            .unwrap_or(true);
                        if replace {
                            best = Some(mf.version);
                        }
                    }
                }
            }
        }
    }
    best
}

pub fn reconcile_preinstalled_fmredux_mods(state: &mut LauncherState) -> bool {
    if state.library_dir.trim().is_empty() {
        return false;
    }
    let game_path = PathBuf::from(&state.game_dir);
    let lib_path = PathBuf::from(&state.library_dir);
    let mut changed = false;

    for spec in KNOWN_FMREDUX_MODS {
        if state.installed_mods.iter().any(|m| m.id == spec.id) {
            continue;
        }
        let Some(active_dir) = resolve_spec_dir(state, spec.active_rel) else {
            continue;
        };
        let disabled_dir = resolve_spec_dir(state, spec.disabled_rel);

        let detected: Option<(PathBuf, bool)> = if active_dir.is_dir() {
            if let Some(dll_name) = spec.marker_dll {
                if active_dir.join(dll_name).is_file() {
                    Some((active_dir.clone(), true))
                } else {
                    let dis_prefix = format!("{dll_name}.disabled");
                    let has_dis_dll = fs::read_dir(&active_dir)
                        .ok()
                        .into_iter()
                        .flatten()
                        .flatten()
                        .any(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .starts_with(&dis_prefix.to_ascii_lowercase())
                        });
                    if has_dis_dll {
                        Some((active_dir.clone(), false))
                    } else {
                        None
                    }
                }
            } else if dir_has_regular_file(&active_dir) {
                Some((active_dir.clone(), true))
            } else {
                None
            }
        } else if let Some(ref ddir) = disabled_dir {
            if ddir.is_dir() && dir_has_regular_file(ddir) {
                Some((ddir.clone(), false))
            } else {
                None
            }
        } else {
            None
        };

        let Some((src_dir, enabled)) = detected else {
            continue;
        };

        let existing_mf = fs::read_to_string(src_dir.join("fmredux.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<ModManifest>(&raw).ok())
            .filter(|mf| mf.id == spec.id && crate::manifest::validate_mod_version(&mf.version).is_ok());

        let version = existing_mf
            .as_ref()
            .map(|mf| mf.version.clone())
            .or_else(|| detect_version_from_library(&lib_path, spec.id))
            .or_else(|| {
                if !state.game_dir.trim().is_empty() {
                    detect_version_from_bepinex_log(&game_path, spec.log_hint)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| spec.fallback_version.to_string());

        let pkg_dir = lib_path.join("packages").join(spec.id).join(&version);
        if fs::create_dir_all(&pkg_dir).is_err() {
            continue;
        }

        let mut manifest_files: Vec<ManifestFile> = Vec::new();
        let mut new_links: Vec<DeployedLink> = Vec::new();
        let mut copy_ok = true;

        for entry in WalkDir::new(&src_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.path_is_symlink() || !entry.file_type().is_file() {
                continue;
            }
            let src_file = entry.path();
            let Ok(rel) = src_file.strip_prefix(&src_dir) else {
                continue;
            };
            let rel_norm = normalize_rel_slashes(&rel.to_string_lossy());
            if rel_norm.eq_ignore_ascii_case("fmredux.json") || validate_rel_no_traversal(&rel_norm).is_err() {
                continue;
            }
            let dst_file = pkg_dir.join(&rel_norm.replace('/', std::path::MAIN_SEPARATOR_STR));
            if let Some(parent) = dst_file.parent() {
                if fs::create_dir_all(parent).is_err() {
                    copy_ok = false;
                    break;
                }
            }
            let mut method = LinkMethod::CopyFallback;
            if !dst_file.exists() {
                if fs::hard_link(src_file, &dst_file).is_ok() {
                    method = LinkMethod::Hardlink;
                } else if fs::copy(src_file, &dst_file).is_err() {
                    copy_ok = false;
                    break;
                }
            }
            let size = fs::metadata(&dst_file).map(|m| m.len()).unwrap_or(0);
            manifest_files.push(ManifestFile {
                path: rel_norm.clone(),
                sha256: String::new(),
                size,
            });
            if enabled {
                let target_rel = format!("{}/{}", spec.target, rel_norm);
                new_links.push(DeployedLink {
                    mod_id: spec.id.to_string(),
                    version: version.clone(),
                    target_rel,
                    source_abs: dst_file.to_string_lossy().to_string(),
                    method,
                    backed_up_original: false,
                });
            }
        }

        if !copy_ok || manifest_files.is_empty() {
            continue;
        }

        let manifest = if let Some(mut mf) = existing_mf {
            if mf.files.is_empty() {
                mf.files = manifest_files;
            }
            mf
        } else {
            ModManifest {
                schema: 1,
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                summary: None,
                version: version.clone(),
                author: "FMRedux".to_string(),
                category: spec.category.clone(),
                game: GameCompat {
                    fm: "27".to_string(),
                    build_min: None,
                    build_max: None,
                },
                install: vec![InstallRule {
                    from: ".".to_string(),
                    to: spec.target.to_string(),
                    overwrite: OverwriteMode::Always,
                }],
                requires: ModRequires {
                    bepinex: spec.marker_dll.map(|_| ">=6.0.0-be.738".to_string()),
                    mods: if spec.id == "fmredux.modular-scoreboard" {
                        vec![crate::manifest::ModDep {
                            id: "fmredux.broadcast-ui".to_string(),
                            version: Some(">=5.4.0-beta.6".to_string()),
                        }]
                    } else {
                        vec![]
                    },
                },
                conflicts: vec![],
                config_file: spec.config_file.map(|s| s.to_string()),
                config_schema: None,
                license: "MIT".to_string(),
                access: AccessTier::Public,
                contains_licensed_assets: false,
                executes_code: spec.executes_code,
                support_url: Some("https://fmredux.com/destek".to_string()),
                homepage_url: Some("https://fmredux.com".to_string()),
                changelog: None,
                files: manifest_files,
                signature: None,
            }
        };

        if let Ok(mf_bytes) = serde_json::to_vec_pretty(&manifest) {
            let _ = atomic_write_bytes(&pkg_dir.join("fmredux.json"), &mf_bytes);
        }

        state.installed_mods.push(InstalledMod {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            author: "FMRedux".to_string(),
            category: spec.category.clone(),
            active_version: version.clone(),
            versions: vec![InstalledModVersion {
                version,
                package_dir: pkg_dir.to_string_lossy().to_string(),
                manifest,
                trust: TrustLevel::Verified,
                installed_at: Utc::now().to_rfc3339(),
            }],
            auto_update: true,
            support_url: Some("https://fmredux.com/destek".to_string()),
            multi_fm_graphics: crate::state::is_multi_fm_graphics_mod(spec.id, &spec.category),
            enabled_targets: vec!["fm27".into()],
        });

        if enabled {
            if let Some(prof) = state.active_profile_mut() {
                if !prof.enabled_mods.iter().any(|x| x == spec.id) {
                    prof.enabled_mods.push(spec.id.to_string());
                }
            }
            for link in new_links {
                if !state
                    .active_links
                    .iter()
                    .any(|l| l.target_rel.eq_ignore_ascii_case(&link.target_rel))
                {
                    state.active_links.push(link);
                }
            }
        }
        changed = true;
    }

    // Backfill manifest file sizes for already-installed .fmrpack / graphics packs whose
    // manifest.files was previously empty (prevents "0.0 MB" display in Library).
    let known_catalog_sizes: Vec<(String, u64)> = beta_graphics_catalog_items()
        .into_iter()
        .chain(builtin_catalog_items())
        .filter(|c| c.size_bytes > 0)
        .map(|c| (c.id, c.size_bytes))
        .collect();
    for m in &mut state.installed_mods {
        let fallback_size = known_catalog_sizes
            .iter()
            .find(|(id, _)| id == &m.id)
            .map(|(_, sz)| *sz)
            .unwrap_or(0);
        if fallback_size == 0 {
            continue;
        }
        for ver in &mut m.versions {
            let total: u64 = ver.manifest.files.iter().map(|f| f.size).sum();
            if total == 0 {
                ver.manifest.files = vec![ManifestFile {
                    path: "content/config.xml".into(),
                    sha256: String::new(),
                    size: fallback_size,
                }];
                changed = true;
            }
        }
    }

    if changed {
        if let Some((pid, mods)) = state
            .active_profile()
            .map(|p| (p.id.clone(), p.enabled_mods.clone()))
        {
            state.last_synced_profile_id = pid;
            state.last_synced_enabled_mods = mods;
        }
        let _ = state.save();
    }
    changed
}

fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == ' ' || ch == '-' || ch == '_') && !out.ends_with('-') {
            out.push('-');
        }
    }
    let clean = out.trim_matches('-').to_string();
    if clean.is_empty() {
        "custom-mod".into()
    } else {
        clean
    }
}

fn is_executable_mod_entry(lower_path: &str) -> bool {
    lower_path.ends_with(".dll")
        || lower_path.ends_with(".exe")
        || lower_path.ends_with(".asi")
        || lower_path.ends_with(".bat")
        || lower_path.ends_with(".cmd")
        || lower_path.ends_with(".ps1")
}

fn is_supported_single_mod_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "zip" | "fmf" | "tac" | "bundle" | "dll"))
        .unwrap_or(false)
}

fn is_structural_mod_root_dir(dir_name: &str) -> bool {
    matches!(
        dir_name.to_ascii_lowercase().as_str(),
        "bepinex"
            | "fm_data"
            | "graphics"
            | "skins"
            | "editor data"
            | "tactics"
            | "faces"
            | "logos"
            | "kits"
            | "trophies"
            | "plugins"
    )
}

pub fn inspect_local_mod_source(source_path: &Path) -> Result<LocalModInspection, String> {
    if !source_path.exists() {
        return Err(format!("Kaynak bulunamadı: {}", source_path.display()));
    }

    let fallback_name = source_path
        .file_stem()
        .or_else(|| source_path.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "CustomMod".into());

    if source_path.is_file() {
        if crate::fmrpack::is_fmrpack_archive(source_path) {
            let fm_m = crate::fmrpack::inspect_fmrpack(source_path)?;
            let built = crate::fmrpack::build_mod_manifest_for_fmrpack(&fm_m);
            return Ok(LocalModInspection {
                name: built.name,
                executes_code: false,
                verified: true,
            });
        }
        let ext = source_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        if ext == "zip" {
            let mut archive = crate::security::open_zip_archive_checked(source_path)?;
            let mut has_exec = false;
            let mut manifest_idx: Option<usize> = None;

            for i in 0..archive.len() {
                let entry = archive.by_index(i).map_err(|e| format!("ZIP okunamadı: {e}"))?;
                if entry.is_dir() {
                    continue;
                }
                let norm = normalize_rel_slashes(entry.name());
                let lower = norm.to_ascii_lowercase();
                if lower == "fmredux.json" || (lower.ends_with("/fmredux.json") && lower.matches('/').count() == 1) {
                    if manifest_idx.is_none() || lower == "fmredux.json" {
                        manifest_idx = Some(i);
                    }
                }
                if is_executable_mod_entry(&lower) {
                    has_exec = true;
                }
            }

            if let Some(idx) = manifest_idx {
                if let Ok(mut entry) = archive.by_index(idx) {
                    let mut raw = String::new();
                    if std::io::Read::read_to_string(&mut entry, &mut raw).is_ok() {
                        if let Ok(m) = serde_json::from_str::<ModManifest>(&raw) {
                            let verified = verify_manifest_signature(&m);
                            let exec = m.executes_code || detect_executes_code(&m.files);
                            return Ok(LocalModInspection {
                                name: m.name,
                                executes_code: exec,
                                verified,
                            });
                        }
                    }
                }
            }

            return Ok(LocalModInspection {
                name: fallback_name,
                executes_code: has_exec,
                verified: false,
            });
        }

        return match ext.as_str() {
            "fmf" | "tac" | "bundle" => Ok(LocalModInspection {
                name: fallback_name,
                executes_code: false,
                verified: false,
            }),
            "dll" | "exe" | "asi" | "bat" | "cmd" | "ps1" => Ok(LocalModInspection {
                name: fallback_name,
                executes_code: true,
                verified: false,
            }),
            "rar" | "7z" => Err(
                "RAR / 7Z arşivleri doğrudan açılamaz. Lütfen WinRAR veya 7-Zip ile klasöre çıkarıp klasör olarak ekleyin."
                    .into(),
            ),
            _ => Err(
                "Desteklenmeyen dosya türü. Yalnızca klasör veya .zip, .fmf, .tac, .bundle, .dll dosyası seçilebilir."
                    .into(),
            ),
        };
    }

    if source_path.is_dir() {
        let mf_path = source_path.join("fmredux.json");
        if mf_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&mf_path) {
                if let Ok(m) = serde_json::from_str::<ModManifest>(&raw) {
                    let verified = verify_manifest_signature(&m);
                    let exec = m.executes_code || detect_executes_code(&m.files);
                    return Ok(LocalModInspection {
                        name: m.name,
                        executes_code: exec,
                        verified,
                    });
                }
            }
        }
        let mut has_exec = false;
        for entry in WalkDir::new(source_path)
            .max_depth(6)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.path_is_symlink() || !entry.file_type().is_file() {
                continue;
            }
            let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if is_executable_mod_entry(&lower) {
                has_exec = true;
                break;
            }
        }
        return Ok(LocalModInspection {
            name: fallback_name,
            executes_code: has_exec,
            verified: false,
        });
    }

    Err("Yalnızca klasör veya desteklenen mod dosyası seçilebilir.".into())
}

fn find_exact_top_dir(rel_paths: &[String], target_lower: &str) -> Option<String> {
    for rel in rel_paths {
        if let Some((first, _)) = rel.split_once('/') {
            if first.eq_ignore_ascii_case(target_lower) {
                return Some(first.to_string());
            }
        }
    }
    None
}

fn find_exact_subpath_prefix(rel_paths: &[String], segs_lower: &[&str]) -> Option<String> {
    for rel in rel_paths {
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() > segs_lower.len()
            && parts[..segs_lower.len()]
                .iter()
                .zip(segs_lower.iter())
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return Some(parts[..segs_lower.len()].join("/"));
        }
    }
    None
}

fn all_structural_files_under(rel_paths: &[String], target_lower: &str) -> bool {
    let mut matched_any = false;
    for rel in rel_paths {
        let lower = rel.to_ascii_lowercase();
        if !rel.contains('/') && (lower.ends_with(".txt") || lower.ends_with(".md")) {
            continue;
        }
        if let Some((first, _)) = rel.split_once('/') {
            if first.eq_ignore_ascii_case(target_lower) {
                matched_any = true;
                continue;
            }
        }
        return false;
    }
    matched_any
}

fn infer_raw_folder_manifest(dir: &Path, fallback_name: &str) -> Result<ModManifest, String> {
    let mut files = Vec::new();
    let mut rel_paths = Vec::new();
    let mut bundle_rels = Vec::new();
    let mut has_dll = false;
    let mut has_fmf = false;
    let mut has_tactics = false;
    let mut has_skin_hint = false;
    let mut has_bundle = false;
    let has_dual_skins = dir.join("1_SKINS_BELGELER_ICINE").is_dir();
    let has_dual_bundles = dir.join("2_BUNDLES_OYUN_DIZININE").is_dir();

    for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.path_is_symlink() || !entry.file_type().is_file() {
            continue;
        }
        let abs = entry.path();
        let rel = abs.strip_prefix(dir).map_err(|e| e.to_string())?;
        let rel_str = normalize_rel_slashes(&rel.to_string_lossy());
        let lower = rel_str.to_ascii_lowercase();
        if lower.ends_with(".bat")
            || lower.ends_with(".cmd")
            || lower.ends_with(".ps1")
            || lower == "fmredux.json"
            || lower == "kurulum.md"
        {
            continue;
        }
        if lower.ends_with(".dll") {
            has_dll = true;
        } else if lower.ends_with(".fmf") {
            has_fmf = true;
        } else if lower.ends_with(".tac") {
            has_tactics = true;
        } else if lower.ends_with(".bundle") {
            has_bundle = true;
            bundle_rels.push(rel_str.clone());
        } else if lower.contains("skin_config.xml")
            || lower.contains("skin")
            || lower.ends_with(".ut")
        {
            has_skin_hint = true;
        }
        let meta = fs::metadata(abs).map_err(|e| e.to_string())?;
        let hash = sha256_file(abs)?;
        rel_paths.push(rel_str.clone());
        files.push(ManifestFile {
            path: rel_str,
            sha256: hash,
            size: meta.len(),
        });
    }

    if files.is_empty() {
        return Err("Seçilen kaynakta kurulabilir dosya bulunamadı.".into());
    }

    let slug = slugify_id(fallback_name);
    let bepinex_dir = find_exact_top_dir(&rel_paths, "bepinex");
    let fm_data_dir = find_exact_top_dir(&rel_paths, "fm_data");
    let plugins_dir = find_exact_top_dir(&rel_paths, "plugins");
    let skins_dir = find_exact_top_dir(&rel_paths, "skins");

    let mut requires = ModRequires::default();

    let (category, install_rules) = if has_dual_skins || has_dual_bundles {
        let mut rules = Vec::new();
        if has_dual_skins {
            rules.push(InstallRule {
                from: "1_SKINS_BELGELER_ICINE".into(),
                to: "$docs/skins/".into(),
                overwrite: OverwriteMode::Always,
            });
        }
        if has_dual_bundles {
            rules.push(InstallRule {
                from: "2_BUNDLES_OYUN_DIZININE".into(),
                to: "fm_Data/StreamingAssets/aa/StandaloneWindows64/".into(),
                overwrite: OverwriteMode::Always,
            });
        }
        (ModCategory::Skin, rules)
    } else if bepinex_dir.is_some() || fm_data_dir.is_some() {
        let mut rules = Vec::new();
        if bepinex_dir.is_some() {
            if let Some(sub) = find_exact_subpath_prefix(&rel_paths, &["bepinex", "plugins"]) {
                rules.push(InstallRule {
                    from: sub,
                    to: "BepInEx/plugins/".into(),
                    overwrite: OverwriteMode::Always,
                });
            }
            if let Some(sub) = find_exact_subpath_prefix(&rel_paths, &["bepinex", "config"]) {
                rules.push(InstallRule {
                    from: sub,
                    to: "BepInEx/config/".into(),
                    overwrite: OverwriteMode::Always,
                });
            }
            if let Some(sub) = find_exact_subpath_prefix(&rel_paths, &["bepinex", "patchers"]) {
                rules.push(InstallRule {
                    from: sub,
                    to: "BepInEx/patchers/".into(),
                    overwrite: OverwriteMode::Always,
                });
            }
            if rules.is_empty() && has_dll {
                if let Some(ref b_dir) = bepinex_dir {
                    rules.push(InstallRule {
                        from: b_dir.clone(),
                        to: format!("BepInEx/plugins/{slug}/"),
                        overwrite: OverwriteMode::Always,
                    });
                }
            }
        }
        if fm_data_dir.is_some() {
            if let Some(sub) = find_exact_subpath_prefix(
                &rel_paths,
                &["fm_data", "streamingassets", "aa", "standalonewindows64"],
            ) {
                rules.push(InstallRule {
                    from: sub,
                    to: "fm_Data/StreamingAssets/aa/StandaloneWindows64/".into(),
                    overwrite: OverwriteMode::Always,
                });
            } else {
                for b_rel in &bundle_rels {
                    rules.push(InstallRule {
                        from: b_rel.clone(),
                        to: "fm_Data/StreamingAssets/aa/StandaloneWindows64/".into(),
                        overwrite: OverwriteMode::Always,
                    });
                }
            }
        }
        if let Some(ref s_dir) = skins_dir {
            rules.push(InstallRule {
                from: s_dir.clone(),
                to: "$docs/skins/".into(),
                overwrite: OverwriteMode::Always,
            });
        }
        if rules.is_empty() {
            return Err("BepInEx/fm_Data yapısında kurulabilir mod dosyası bulunamadı.".into());
        }
        if bepinex_dir.is_some() || has_dll {
            requires.bepinex = Some(">=6.0.0-be.738".into());
        }
        let cat = if has_dll {
            ModCategory::Plugin
        } else if has_bundle || skins_dir.is_some() {
            ModCategory::Skin
        } else {
            ModCategory::Ui
        };
        (cat, rules)
    } else if let Some(p_dir) = plugins_dir.filter(|_| has_dll) {
        requires.bepinex = Some(">=6.0.0-be.738".into());
        (
            ModCategory::Plugin,
            vec![InstallRule {
                from: p_dir,
                to: "BepInEx/plugins/".into(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if has_dll {
        requires.bepinex = Some(">=6.0.0-be.738".into());
        (
            ModCategory::Plugin,
            vec![InstallRule {
                from: "".into(),
                to: format!("BepInEx/plugins/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if has_bundle {
        let mut rules = Vec::new();
        if let Some(ref s_dir) = skins_dir {
            rules.push(InstallRule {
                from: s_dir.clone(),
                to: "$docs/skins/".into(),
                overwrite: OverwriteMode::Always,
            });
        }
        for b_rel in &bundle_rels {
            rules.push(InstallRule {
                from: b_rel.clone(),
                to: "fm_Data/StreamingAssets/aa/StandaloneWindows64/".into(),
                overwrite: OverwriteMode::Always,
            });
        }
        (ModCategory::Skin, rules)
    } else if all_structural_files_under(&rel_paths, "graphics") {
        let top = find_exact_top_dir(&rel_paths, "graphics").unwrap_or_else(|| "graphics".into());
        (
            ModCategory::Facepack,
            vec![InstallRule {
                from: top,
                to: "$docs/graphics/".into(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "skins") {
        let top = skins_dir.unwrap_or_else(|| "skins".into());
        (
            ModCategory::Skin,
            vec![InstallRule {
                from: top,
                to: "$docs/skins/".into(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "editor data") {
        let top = find_exact_top_dir(&rel_paths, "editor data").unwrap_or_else(|| "editor data".into());
        (
            ModCategory::Data,
            vec![InstallRule {
                from: top,
                to: "$docs/editor data/".into(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "tactics") {
        let top = find_exact_top_dir(&rel_paths, "tactics").unwrap_or_else(|| "tactics".into());
        (
            ModCategory::Tactic,
            vec![InstallRule {
                from: top,
                to: "$docs/tactics/".into(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "faces") {
        let top = find_exact_top_dir(&rel_paths, "faces").unwrap_or_else(|| "faces".into());
        (
            ModCategory::Facepack,
            vec![InstallRule {
                from: top,
                to: format!("$docs/graphics/faces/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "logos") {
        let top = find_exact_top_dir(&rel_paths, "logos").unwrap_or_else(|| "logos".into());
        (
            ModCategory::Logopack,
            vec![InstallRule {
                from: top,
                to: format!("$docs/graphics/logos/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "kits") {
        let top = find_exact_top_dir(&rel_paths, "kits").unwrap_or_else(|| "kits".into());
        (
            ModCategory::Kitpack,
            vec![InstallRule {
                from: top,
                to: format!("$docs/graphics/kits/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if all_structural_files_under(&rel_paths, "trophies") {
        let top = find_exact_top_dir(&rel_paths, "trophies").unwrap_or_else(|| "trophies".into());
        (
            ModCategory::Facepack,
            vec![InstallRule {
                from: top,
                to: format!("$docs/graphics/trophies/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if has_fmf {
        (
            ModCategory::Data,
            vec![InstallRule {
                from: "".into(),
                to: "$docs/editor data/".to_string(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if has_tactics {
        (
            ModCategory::Tactic,
            vec![InstallRule {
                from: "".into(),
                to: "$docs/tactics/".to_string(),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else if has_skin_hint {
        (
            ModCategory::Skin,
            vec![InstallRule {
                from: "".into(),
                to: format!("$docs/skins/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    } else {
        (
            ModCategory::Facepack,
            vec![InstallRule {
                from: "".into(),
                to: format!("$docs/graphics/{slug}/"),
                overwrite: OverwriteMode::Always,
            }],
        )
    };

    let m = ModManifest {
        schema: 1,
        id: format!("local.{slug}"),
        name: fallback_name.to_string(),
        summary: Some("Yerel dosya veya arşivden eklenen mod.".into()),
        version: "1.0.0".into(),
        author: "Yerel Mod".into(),
        category,
        game: GameCompat {
            fm: "27".into(),
            build_min: None,
            build_max: None,
        },
        requires,
        conflicts: vec![],
        install: install_rules,
        config_file: None,
        config_schema: None,
        license: "local".into(),
        access: AccessTier::Public,
        contains_licensed_assets: false,
        executes_code: detect_executes_code(&files),
        support_url: None,
        homepage_url: None,
        changelog: None,
        files,
        signature: None,
    };
    validate_manifest(&m)?;
    Ok(m)
}

fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        if entry.path_is_symlink() {
            continue;
        }
        let p = entry.path();
        let rel = p.strip_prefix(src).map_err(|e| e.to_string())?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if fs::hard_link(p, &target).is_err() {
                fs::copy(p, &target)
                    .map_err(|e| format!("Dosya kopyalanamadı {:?}: {e}", p))?;
            }
        }
    }
    Ok(())
}

pub fn apply_fmrpack_delta_patch_chain(
    state: &mut LauncherState,
    mod_id: &str,
    patch_files: &[(PathBuf, String)],
    fm_running: bool,
    progress_cb: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<(InstalledMod, crate::fmrpack::FmrPackPatchReport), String> {
    if fm_running {
        return Err(
            "Oyun açıkken grafik paketi güncellenemez. Lütfen önce Football Manager'ı kapatın."
                .into(),
        );
    }
    if patch_files.is_empty() {
        return Err("Uygulanacak delta patch adımı bulunamadı.".into());
    }

    let (old_pkg_dir, was_enabled) = {
        let m = state
            .installed_mods
            .iter()
            .find(|x| x.id == mod_id)
            .ok_or_else(|| format!("Kurulu mod bulunamadı: {mod_id}"))?;
        let ver = m
            .versions
            .iter()
            .find(|v| v.version == m.active_version)
            .ok_or_else(|| format!("Aktif sürüm bulunamadı: {}", m.active_version))?;
        let enabled = state
            .active_profile()
            .map(|p| p.enabled_mods.iter().any(|x| x == mod_id))
            .unwrap_or(false);
        (PathBuf::from(&ver.package_dir), enabled)
    };

    if !old_pkg_dir.join(".fmrpack_mount").exists() {
        return Err("Mevcut kurulum .fmrpack junction formatında değil; tam kurulum gerekli.".into());
    }
    let old_content_dir = old_pkg_dir.join("content");
    if !old_content_dir.is_dir() {
        return Err("Mevcut içerik klasörü eksik; tam kurulum gerekli.".into());
    }

    let mut total_decoded = 0usize;
    let mut total_small = 0usize;
    let mut total_deleted = 0usize;
    let mut total_skipped = 0usize;
    let mut total_output_bytes = 0u64;
    let mut last_report: Option<crate::fmrpack::FmrPackPatchReport> = None;

    for (patch_path, _to_ver) in patch_files {
        let rep = crate::fmrpack::apply_fmrpack_patch_to_dir(
            patch_path,
            &old_content_dir,
            progress_cb,
        )?;
        total_decoded += rep.decoded_images;
        total_small += rep.small_icons_generated;
        total_deleted += rep.deleted_entries;
        total_skipped += rep.skipped_errors;
        total_output_bytes = total_output_bytes.saturating_add(rep.output_bytes);
        last_report = Some(rep);
    }

    let mut agg_report = last_report.ok_or("Delta patch raporu oluşturulamadı")?;
    agg_report.decoded_images = total_decoded;
    agg_report.small_icons_generated = total_small;
    agg_report.deleted_entries = total_deleted;
    agg_report.skipped_errors = total_skipped;
    agg_report.output_bytes = total_output_bytes;

    let target_version = patch_files
        .last()
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| agg_report.manifest.version.clone());

    let new_pkg_dir = PathBuf::from(&state.library_dir)
        .join("packages")
        .join(mod_id)
        .join(&target_version);

    let final_pkg_dir = if new_pkg_dir != old_pkg_dir {
        // Safely detach existing junction(s) pointing to old_pkg_dir before renaming version folder
        let mod_links: Vec<_> = state
            .active_links
            .iter()
            .filter(|l| l.mod_id == mod_id)
            .cloned()
            .collect();
        for link in &mod_links {
            if let Ok(target_abs) = state.resolve_validated_target_path(&link.target_rel) {
                let _ = crate::vfs::unmount_junction_only(&target_abs);
            }
        }
        state.active_links.retain(|l| l.mod_id != mod_id);

        if new_pkg_dir.exists() {
            let _ = fs::remove_dir_all(&new_pkg_dir);
        }
        match fs::rename(&old_pkg_dir, &new_pkg_dir) {
            Ok(()) => new_pkg_dir,
            Err(_) => old_pkg_dir,
        }
    } else {
        old_pkg_dir
    };

    if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == mod_id) {
        let old_active = m.active_version.clone();
        if let Some(ver) = m.versions.iter_mut().find(|v| v.version == old_active) {
            ver.version = target_version.clone();
            ver.package_dir = final_pkg_dir.to_string_lossy().to_string();
            ver.manifest.version = target_version.clone();
            ver.installed_at = Utc::now().to_rfc3339();
            let prev_size: u64 = ver.manifest.files.iter().map(|f| f.size).sum();
            let updated_size = prev_size.saturating_add(total_output_bytes);
            if updated_size > 0 {
                ver.manifest.files = vec![ManifestFile {
                    path: "content/config.xml".into(),
                    sha256: String::new(),
                    size: updated_size,
                }];
            }
            if let Ok(mf_json) = serde_json::to_string_pretty(&ver.manifest) {
                let _ = fs::write(final_pkg_dir.join("fmredux.json"), mf_json.as_bytes());
            }
        }
        m.active_version = target_version.clone();
    }

    if was_enabled {
        sync_active_profile(state, &format!("delta patch {mod_id} -> {target_version}"))?;
    } else {
        state.save()?;
    }
    let _ = relink_secondary_fm_targets_for_mod(state, mod_id);

    let installed = state
        .installed_mods
        .iter()
        .find(|m| m.id == mod_id)
        .cloned()
        .ok_or("Güncellenen mod bulunamadı")?;

    Ok((installed, agg_report))
}

fn resolve_mod_graphics_mount_source(
    installed: &InstalledMod,
) -> Result<(PathBuf, String), String> {
    let ver = installed
        .versions
        .iter()
        .find(|v| v.version == installed.active_version)
        .or_else(|| installed.versions.first())
        .ok_or_else(|| format!("Aktif sürüm bulunamadı: {}", installed.id))?;
    let pkg_dir = PathBuf::from(&ver.package_dir);
    for rule in &ver.manifest.install {
        let to_norm = normalize_rel_slashes(&rule.to);
        let to_lower = to_norm.to_ascii_lowercase();
        if let Some(after_docs) = to_lower.strip_prefix("$docs/") {
            if after_docs.starts_with("graphics/") {
                let orig_sub = to_norm["$docs/".len()..].trim_end_matches('/').to_string();
                let from_norm = normalize_rel_slashes(&rule.from);
                let src_dir = if from_norm.is_empty() || from_norm == "." {
                    pkg_dir.clone()
                } else {
                    pkg_dir.join(&from_norm)
                };
                if src_dir.is_dir() {
                    return Ok((src_dir, orig_sub));
                }
            }
        }
    }
    Err(format!(
        "Bu modda paylaşılabilir grafik klasörü bulunamadı: {}",
        installed.id
    ))
}

pub fn relink_secondary_fm_targets_for_mod(
    state: &LauncherState,
    mod_id: &str,
) -> Result<usize, String> {
    let Some(m) = state.installed_mods.iter().find(|x| x.id == mod_id) else {
        return Ok(0);
    };
    if !m.multi_fm_graphics {
        return Ok(0);
    }
    let secondary: Vec<String> = m
        .enabled_targets
        .iter()
        .filter(|t| t.as_str() != "fm27")
        .cloned()
        .collect();
    if secondary.is_empty() {
        return Ok(0);
    }
    let (src_dir, graphics_sub) = resolve_mod_graphics_mount_source(m)?;
    let mut linked = 0usize;
    for tid in secondary {
        if let Some(target) = state.fm_targets.iter().find(|t| t.id == tid) {
            let dst = PathBuf::from(&target.docs_dir).join(&graphics_sub);
            if crate::vfs::mount_junction(&src_dir, &dst).is_ok() {
                linked += 1;
            }
        }
    }
    Ok(linked)
}

pub fn unmount_secondary_fm_targets_for_mod(state: &LauncherState, mod_id: &str) -> usize {
    let Some(m) = state.installed_mods.iter().find(|x| x.id == mod_id) else {
        return 0;
    };
    let Ok((_, graphics_sub)) = resolve_mod_graphics_mount_source(m) else {
        return 0;
    };
    let mut removed = 0usize;
    for target in &state.fm_targets {
        if target.id == "fm27" {
            continue;
        }
        let dst = PathBuf::from(&target.docs_dir).join(&graphics_sub);
        if crate::vfs::unmount_junction_only(&dst).unwrap_or(false) {
            removed += 1;
        }
    }
    removed
}

pub fn conflicting_facepack_sibling(mod_id: &str) -> Option<&'static str> {
    match mod_id {
        "fmredux.faces-full" => Some("fmredux.faces-cutout-full"),
        "fmredux.faces-cutout-full" => Some("fmredux.faces-full"),
        "fmredux.turkce-spiker" => Some("fmredux.english-commentary"),
        "fmredux.english-commentary" => Some("fmredux.turkce-spiker"),
        _ => None,
    }
}

/// Ensures mutually exclusive sibling mods (`faces-full` ↔ `faces-cutout-full`,
/// `turkce-spiker` ↔ `english-commentary`) are never active at the same time.
/// Automatically disables the sibling on FM27 and unmounts any secondary FM target junctions.
pub fn enforce_facepack_mutual_exclusion(
    state: &mut LauncherState,
    enabling_mod_id: &str,
) -> Option<String> {
    let sibling_id = conflicting_facepack_sibling(enabling_mod_id)?;
    let sibling_name = state
        .installed_mods
        .iter()
        .find(|m| m.id == sibling_id)
        .map(|m| m.name.clone())?;

    let was_enabled_fm27 = state
        .active_profile()
        .map(|p| p.enabled_mods.iter().any(|x| x == sibling_id))
        .unwrap_or(false);
    let had_secondary = state
        .installed_mods
        .iter()
        .find(|m| m.id == sibling_id)
        .map(|m| m.enabled_targets.iter().any(|t| t != "fm27"))
        .unwrap_or(false);

    if !was_enabled_fm27 && !had_secondary {
        return None;
    }

    if let Some(prof) = state.active_profile_mut() {
        prof.enabled_mods.retain(|x| x != sibling_id);
    }
    unmount_secondary_fm_targets_for_mod(state, sibling_id);
    if let Some(sib) = state.installed_mods.iter_mut().find(|m| m.id == sibling_id) {
        sib.enabled_targets.clear();
    }
    Some(sibling_name)
}

/// Toggles a multi-FM graphics pack on a specific FM target (`fm27`, `fm24`, `fm23`, `fm22`, custom)
/// using a 0-byte 1ms NTFS Directory Junction without touching other FM versions or Library files.
pub fn toggle_mod_fm_target_inner(
    state: &mut LauncherState,
    mod_id: &str,
    target_id: &str,
    enabled: bool,
    fm_running: bool,
) -> Result<(bool, Option<String>), String> {
    if target_id == "fm27" {
        let res = set_mod_enabled_with_fm_check(state, mod_id, enabled, fm_running)?;
        if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == mod_id) {
            if enabled {
                if !m.enabled_targets.iter().any(|x| x == "fm27") {
                    m.enabled_targets.push("fm27".into());
                }
            } else {
                m.enabled_targets.retain(|x| x != "fm27");
            }
        }
        let _ = state.save();
        return Ok((res.enabled, res.auto_disabled_mod));
    }

    if fm_running {
        return Err(
            "Football Manager şu an açık! Grafik hedefini değiştirmek için lütfen önce oyunu kapatın."
                .into(),
        );
    }

    let (src_dir, graphics_sub) = {
        let m = state
            .installed_mods
            .iter()
            .find(|x| x.id == mod_id)
            .ok_or_else(|| format!("Mod kurulu değil: {mod_id}"))?;
        if !m.multi_fm_graphics {
            return Err("Bu mod yalnızca FM27 ile uyumludur.".into());
        }
        resolve_mod_graphics_mount_source(m)?
    };

    let target = state
        .fm_targets
        .iter()
        .find(|t| t.id == target_id)
        .cloned()
        .ok_or_else(|| format!("Hedef FM sürümü bulunamadı: {target_id}"))?;

    let mut auto_disabled: Option<String> = None;
    let dst_junction = PathBuf::from(&target.docs_dir).join(&graphics_sub);
    if enabled {
        auto_disabled = enforce_facepack_mutual_exclusion(state, mod_id);
        if auto_disabled.is_some() {
            let _ = sync_active_profile(state, &format!("mutual exclusion for {mod_id}"));
        }
        crate::vfs::mount_junction(&src_dir, &dst_junction)?;
    } else {
        crate::vfs::unmount_junction_only(&dst_junction)?;
    }

    if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == mod_id) {
        if enabled {
            if !m.enabled_targets.iter().any(|x| x == target_id) {
                m.enabled_targets.push(target_id.to_string());
            }
        } else {
            m.enabled_targets.retain(|x| x != target_id);
        }
    }
    state.save()?;
    Ok((enabled, auto_disabled))
}

/// Mounts all installed multi-FM graphics packs to the given target FM version in one click (0 bytes, ~1ms each).
pub fn sync_all_graphics_to_target_inner(
    state: &mut LauncherState,
    target_id: &str,
    fm_running: bool,
) -> Result<usize, String> {
    if fm_running {
        return Err(
            "Football Manager şu an açık! Tüm grafikleri bağlamak için lütfen önce oyunu kapatın."
                .into(),
        );
    }
    if !state.fm_targets.iter().any(|t| t.id == target_id) {
        return Err(format!("Hedef FM sürümü bulunamadı: {target_id}"));
    }
    let eligible_ids: Vec<String> = state
        .installed_mods
        .iter()
        .filter(|m| m.multi_fm_graphics)
        .map(|m| m.id.clone())
        .collect();
    let mut linked = 0usize;
    for mid in eligible_ids {
        toggle_mod_fm_target_inner(state, &mid, target_id, true, false)?;
        linked += 1;
    }
    Ok(linked)
}

fn auto_link_detected_secondary_targets_if_no_fm27(
    state: &mut LauncherState,
    mod_id: &str,
    fm_running: bool,
) {
    if fm_running {
        return;
    }
    let has_fm27 = !state.game_dir.trim().is_empty() && PathBuf::from(&state.game_dir).exists();
    if has_fm27 {
        return;
    }
    let is_multi_fm = state
        .installed_mods
        .iter()
        .find(|m| m.id == mod_id)
        .map(|m| m.multi_fm_graphics)
        .unwrap_or(false);
    if !is_multi_fm {
        return;
    }
    let target_ids: Vec<String> = state
        .fm_targets
        .iter()
        .filter(|t| t.id != "fm27" && t.detected && PathBuf::from(&t.docs_dir).is_dir())
        .map(|t| t.id.clone())
        .collect();
    for tid in target_ids {
        let _ = toggle_mod_fm_target_inner(state, mod_id, &tid, true, false);
    }
}

pub fn install_from_source_with_fm_check(
    state: &mut LauncherState,
    source_path: &Path,
    auto_enable: bool,
    fm_running: bool,
) -> Result<(InstalledMod, ToggleResult), String> {
    install_from_source_with_progress(state, source_path, auto_enable, fm_running, None)
}

pub fn install_from_source_with_progress(
    state: &mut LauncherState,
    source_path: &Path,
    auto_enable: bool,
    fm_running: bool,
    progress_cb: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<(InstalledMod, ToggleResult), String> {
    install_from_source_with_expected_id(
        state,
        source_path,
        auto_enable,
        fm_running,
        progress_cb,
        None,
    )
}

pub fn install_from_source_with_expected_id(
    state: &mut LauncherState,
    source_path: &Path,
    auto_enable: bool,
    fm_running: bool,
    progress_cb: Option<&(dyn Fn(usize, usize) + Sync)>,
    expected_mod_id: Option<&str>,
) -> Result<(InstalledMod, ToggleResult), String> {
    if !source_path.exists() {
        return Err(format!("Kaynak bulunamadı: {}", source_path.display()));
    }

    if crate::fmrpack::is_fmrpack_archive(source_path) {
        let fm_m = crate::fmrpack::inspect_fmrpack(source_path)?;
        let mut manifest = crate::fmrpack::build_mod_manifest_for_fmrpack(&fm_m);
        let pkg_dest = PathBuf::from(&state.library_dir)
            .join("packages")
            .join(&manifest.id)
            .join(&manifest.version);
        if pkg_dest.exists() {
            let _ = fs::remove_dir_all(&pkg_dest);
        }
        let content_dir = pkg_dest.join("content");
        let report = crate::fmrpack::unpack_fmrpack_to_dir(source_path, &content_dir, progress_cb)?;
        manifest.files = vec![ManifestFile {
            path: "content/config.xml".into(),
            sha256: String::new(),
            size: report.output_bytes.max(fm_m.pack_bytes),
        }];
        fs::write(pkg_dest.join(".fmrpack_mount"), b"1")
            .map_err(|e| format!(".fmrpack_mount yazılamadı: {e}"))?;
        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("fmredux.json serileştirilemedi: {e}"))?;
        fs::write(pkg_dest.join("fmredux.json"), manifest_json.as_bytes())
            .map_err(|e| format!("fmredux.json yazılamadı: {e}"))?;

        let now = Utc::now().to_rfc3339();
        let ver_entry = InstalledModVersion {
            version: manifest.version.clone(),
            package_dir: pkg_dest.to_string_lossy().to_string(),
            manifest: manifest.clone(),
            trust: TrustLevel::Verified,
            installed_at: now,
        };
        if let Some(existing) = state.installed_mods.iter_mut().find(|m| m.id == manifest.id) {
            existing.name = manifest.name.clone();
            existing.author = manifest.author.clone();
            existing.category = manifest.category.clone();
            existing.support_url = manifest.support_url.clone();
            existing.multi_fm_graphics =
                crate::state::is_multi_fm_graphics_mod(&manifest.id, &manifest.category);
            existing.versions.retain(|v| v.version != manifest.version);
            existing.versions.insert(0, ver_entry);
            existing.active_version = manifest.version.clone();
            while existing.versions.len() > 2 {
                if let Some(dropped) = existing.versions.pop() {
                    let p = PathBuf::from(&dropped.package_dir);
                    if p.exists() {
                        let _ = fs::remove_dir_all(p);
                    }
                }
            }
        } else {
            state.installed_mods.push(InstalledMod {
                id: manifest.id.clone(),
                name: manifest.name.clone(),
                author: manifest.author.clone(),
                category: manifest.category.clone(),
                active_version: manifest.version.clone(),
                versions: vec![ver_entry],
                auto_update: true,
                support_url: manifest.support_url.clone(),
                multi_fm_graphics: crate::state::is_multi_fm_graphics_mod(
                    &manifest.id,
                    &manifest.category,
                ),
                enabled_targets: vec!["fm27".into()],
            });
        }
        let mod_id = manifest.id.clone();
        let toggle_res = if auto_enable {
            let res = set_mod_enabled_with_fm_check(state, &mod_id, true, fm_running)?;
            auto_link_detected_secondary_targets_if_no_fm27(state, &mod_id, fm_running);
            res
        } else {
            state.save()?;
            ToggleResult {
                queued: false,
                enabled: false,
                sync: None,
                auto_disabled_mod: None,
            }
        };
        let installed = state
            .installed_mods
            .iter()
            .find(|m| m.id == mod_id)
            .cloned()
            .ok_or("Kurulan fmrpack modu bulunamadı")?;
        return Ok((installed, toggle_res));
    }

    let mut temp_guard = TempExtractGuard(None);
    let resolved_dir: PathBuf = if source_path.is_file() {
        let ext = source_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "zip" {
            let tmp = PathBuf::from(&state.library_dir)
                .join("tmp_extract")
                .join(format!("ext-{}", Utc::now().timestamp_millis()));
            temp_guard.0 = Some(tmp.clone());
            let file = File::open(source_path).map_err(|e| format!("Zip açılamadı: {e}"))?;
            extract_zip_safely(file, &tmp, ZipExtractLimits::default(), None)?;

            let direct = tmp.join("fmredux.json");
            if direct.exists()
                || tmp.join("1_SKINS_BELGELER_ICINE").is_dir()
                || tmp.join("2_BUNDLES_OYUN_DIZININE").is_dir()
            {
                tmp
            } else {
                let entries: Vec<PathBuf> = fs::read_dir(&tmp)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .collect();
                let top_files = entries.iter().filter(|p| p.is_file()).count();
                let subdirs: Vec<PathBuf> = entries.into_iter().filter(|p| p.is_dir()).collect();
                if subdirs.len() == 1 {
                    let sub_name = subdirs[0]
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let has_marker = subdirs[0].join("fmredux.json").exists()
                        || subdirs[0].join("1_SKINS_BELGELER_ICINE").is_dir()
                        || subdirs[0].join("2_BUNDLES_OYUN_DIZININE").is_dir();
                    if has_marker || (top_files == 0 && !is_structural_mod_root_dir(sub_name)) {
                        subdirs[0].clone()
                    } else {
                        tmp
                    }
                } else {
                    tmp
                }
            }
        } else if is_supported_single_mod_file(source_path) {
            let tmp = PathBuf::from(&state.library_dir)
                .join("tmp_extract")
                .join(format!("ext-{}", Utc::now().timestamp_millis()));
            fs::create_dir_all(&tmp).map_err(|e| format!("Geçici klasör oluşturulamadı: {e}"))?;
            temp_guard.0 = Some(tmp.clone());
            let fname = source_path
                .file_name()
                .ok_or("Dosya adı okunamadı")?;
            fs::copy(source_path, tmp.join(fname))
                .map_err(|e| format!("Mod dosyası hazırlanamadı: {e}"))?;
            tmp
        } else {
            return Err("Yalnızca klasör veya .zip, .fmf, .tac, .bundle, .dll mod dosyası seçilebilir.".into());
        }
    } else if source_path.is_dir() {
        source_path.to_path_buf()
    } else {
        return Err("Yalnızca klasör veya .zip, .fmf, .tac, .bundle, .dll mod paketi seçilebilir.".into());
    };

    let manifest_path = resolved_dir.join("fmredux.json");
    let (manifest, trust) = if manifest_path.exists() {
        let raw = fs::read_to_string(&manifest_path)
            .map_err(|e| format!("fmredux.json okunamadı: {e}"))?;
        let m: ModManifest =
            serde_json::from_str(&raw).map_err(|e| format!("fmredux.json hatalı: {e}"))?;
        validate_manifest(&m)?;

        for f in &m.files {
            let safe_rel = validate_rel_no_traversal(&f.path)?;
            let fp = resolved_dir.join(safe_rel);
            if !fp.exists() {
                return Err(format!("Eksik paket dosyası: {}", f.path));
            }
            let actual = sha256_file(&fp)?;
            if !actual.eq_ignore_ascii_case(&f.sha256) {
                return Err(format!(
                    "SHA-256 uyuşmazlığı ({}): beklenen {}, gerçek {}",
                    f.path, f.sha256, actual
                ));
            }
        }

        let trust = if verify_manifest_signature(&m) {
            TrustLevel::Verified
        } else {
            TrustLevel::LocalUnsigned
        };
        (m, trust)
    } else {
        let fallback_name = source_path
            .file_stem()
            .or_else(|| source_path.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "CustomMod".into());
        let m = infer_raw_folder_manifest(&resolved_dir, &fallback_name)?;
        (m, TrustLevel::LocalUnsigned)
    };

    if let Some(exp_id) = expected_mod_id.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let exp_slug = exp_id.strip_prefix("fmredux.").unwrap_or(exp_id);
        let id_matches = manifest.id.eq_ignore_ascii_case(exp_id)
            || remote_slug_matches_mod_id(&manifest.id, exp_slug);
        let safe_new_signed_mod = trust == TrustLevel::Verified
            && !state.installed_mods.iter().any(|m| m.id.eq_ignore_ascii_case(exp_id))
            && !state
                .installed_mods
                .iter()
                .any(|m| m.id.eq_ignore_ascii_case(&manifest.id))
            && !builtin_catalog_items()
                .iter()
                .any(|b| b.id.eq_ignore_ascii_case(&manifest.id) && !b.id.eq_ignore_ascii_case(exp_id));
        if !id_matches && !safe_new_signed_mod {
            return Err(format!(
                "Paket kimliği uyuşmazlığı: beklenen '{}', arşiv içindeki '{}'. Bozuk paket kurulumu diğer modunuzu korumak için engellendi.",
                exp_id, manifest.id
            ));
        }
    }

    let pkg_dest = PathBuf::from(&state.library_dir)
        .join("packages")
        .join(&manifest.id)
        .join(&manifest.version);
    if pkg_dest.exists() {
        let _ = fs::remove_dir_all(&pkg_dest);
    }
    copy_dir_filtered(&resolved_dir, &pkg_dest)?;
    drop(temp_guard);

    let now = Utc::now().to_rfc3339();
    let ver_entry = InstalledModVersion {
        version: manifest.version.clone(),
        package_dir: pkg_dest.to_string_lossy().to_string(),
        manifest: manifest.clone(),
        trust,
        installed_at: now,
    };

    if let Some(existing) = state.installed_mods.iter_mut().find(|m| m.id == manifest.id) {
        existing.name = manifest.name.clone();
        existing.author = manifest.author.clone();
        existing.category = manifest.category.clone();
        existing.support_url = manifest.support_url.clone();
        existing.versions.retain(|v| v.version != manifest.version);
        existing.versions.insert(0, ver_entry);
        existing.active_version = manifest.version.clone();
        // Retain max 3 versions
        while existing.versions.len() > 3 {
            if let Some(dropped) = existing.versions.pop() {
                let p = PathBuf::from(&dropped.package_dir);
                if p.exists() {
                    let _ = fs::remove_dir_all(p);
                }
            }
        }
    } else {
        state.installed_mods.push(InstalledMod {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            author: manifest.author.clone(),
            category: manifest.category.clone(),
            active_version: manifest.version.clone(),
            versions: vec![ver_entry],
            auto_update: true,
            support_url: manifest.support_url.clone(),
            multi_fm_graphics: crate::state::is_multi_fm_graphics_mod(
                &manifest.id,
                &manifest.category,
            ),
            enabled_targets: vec!["fm27".into()],
        });
    }

    let mod_id = manifest.id.clone();
    let toggle_res = if auto_enable {
        let res = set_mod_enabled_with_fm_check(state, &mod_id, true, fm_running)?;
        auto_link_detected_secondary_targets_if_no_fm27(state, &mod_id, fm_running);
        res
    } else {
        state.save()?;
        ToggleResult {
            queued: false,
            enabled: false,
            sync: None,
            auto_disabled_mod: None,
        }
    };

    let installed = state
        .installed_mods
        .iter()
        .find(|m| m.id == mod_id)
        .cloned()
        .ok_or("Kurulan mod bulunamadı")?;

    Ok((installed, toggle_res))
}

pub fn satisfies_mod_version_req(installed_ver: &str, req_opt: Option<&str>) -> bool {
    let Some(raw) = req_opt.map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "*") else {
        return true;
    };
    let (op, target) = if let Some(rest) = raw.strip_prefix(">=") {
        (">=", rest.trim())
    } else if let Some(rest) = raw.strip_prefix('>') {
        (">", rest.trim())
    } else if let Some(rest) = raw.strip_prefix("==") {
        ("=", rest.trim())
    } else if let Some(rest) = raw.strip_prefix('=') {
        ("=", rest.trim())
    } else if let Some(rest) = raw.strip_prefix('^') {
        (">=", rest.trim())
    } else if let Some(rest) = raw.strip_prefix('~') {
        (">=", rest.trim())
    } else {
        (">=", raw)
    };
    if target.is_empty() {
        return true;
    }
    let ord = crate::updater::compare_semver(installed_ver, target);
    match op {
        ">" => ord == std::cmp::Ordering::Greater,
        "=" => ord == std::cmp::Ordering::Equal,
        _ => ord != std::cmp::Ordering::Less,
    }
}

pub fn set_mod_enabled_with_fm_check(
    state: &mut LauncherState,
    mod_id: &str,
    enabled: bool,
    fm_running: bool,
) -> Result<ToggleResult, String> {
    if !state.installed_mods.iter().any(|m| m.id == mod_id) {
        return Err(format!("Mod kurulu değil: {mod_id}"));
    }

    let mut auto_disabled: Option<String> = None;
    let mut dep_ids_to_enable: Vec<String> = Vec::new();
    let mut dependent_ids_to_disable: Vec<(String, String)> = Vec::new();

    if enabled && !fm_running {
        auto_disabled = enforce_facepack_mutual_exclusion(state, mod_id);
        if let Some(m) = state.installed_mods.iter().find(|x| x.id == mod_id) {
            if let Some(ver) = m.versions.iter().find(|v| v.version == m.active_version) {
                for dep in &ver.manifest.requires.mods {
                    if !dep.id.eq_ignore_ascii_case(mod_id)
                        && state
                            .installed_mods
                            .iter()
                            .any(|x| x.id.eq_ignore_ascii_case(&dep.id))
                    {
                        if let Some(real_dep) = state
                            .installed_mods
                            .iter()
                            .find(|x| x.id.eq_ignore_ascii_case(&dep.id))
                        {
                            dep_ids_to_enable.push(real_dep.id.clone());
                        }
                    }
                }
            }
        }
    } else if !enabled && !fm_running {
        let enabled_now: Vec<String> = state
            .active_profile()
            .map(|p| p.enabled_mods.clone())
            .unwrap_or_default();
        for other in &state.installed_mods {
            if other.id.eq_ignore_ascii_case(mod_id) || !enabled_now.contains(&other.id) {
                continue;
            }
            if let Some(ver) = other
                .versions
                .iter()
                .find(|v| v.version == other.active_version)
            {
                if ver
                    .manifest
                    .requires
                    .mods
                    .iter()
                    .any(|d| d.id.eq_ignore_ascii_case(mod_id))
                {
                    dependent_ids_to_disable.push((other.id.clone(), other.name.clone()));
                }
            }
        }
        if let Some((_, first_name)) = dependent_ids_to_disable.first() {
            auto_disabled = Some(first_name.clone());
        }
    }

    if let Some(prof) = state.active_profile_mut() {
        if enabled {
            if !prof.enabled_mods.iter().any(|x| x == mod_id) {
                prof.enabled_mods.push(mod_id.to_string());
            }
            for dep_id in &dep_ids_to_enable {
                if !prof.enabled_mods.iter().any(|x| x == dep_id) {
                    prof.enabled_mods.push(dep_id.clone());
                }
            }
        } else {
            prof.enabled_mods.retain(|x| x != mod_id);
            for (dep_id, _) in &dependent_ids_to_disable {
                prof.enabled_mods.retain(|x| x != dep_id);
            }
        }
    }

    if fm_running {
        state.pending_queue.retain(|q| q.mod_id != mod_id);
        state.pending_queue.push(PendingAction {
            action: if enabled { "enable".into() } else { "disable".into() },
            mod_id: mod_id.to_string(),
            version: None,
            profile_id: Some(state.active_profile_id.clone()),
            created_at: Utc::now().to_rfc3339(),
        });
        state.save()?;
        return Ok(ToggleResult {
            queued: true,
            enabled,
            sync: None,
            auto_disabled_mod: None,
        });
    }

    if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == mod_id) {
        if enabled {
            if !m.enabled_targets.iter().any(|x| x == "fm27") {
                m.enabled_targets.push("fm27".into());
            }
        } else {
            m.enabled_targets.retain(|x| x != "fm27");
        }
    }
    for dep_id in &dep_ids_to_enable {
        if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == *dep_id) {
            if !m.enabled_targets.iter().any(|x| x == "fm27") {
                m.enabled_targets.push("fm27".into());
            }
        }
    }
    for (dep_id, _) in &dependent_ids_to_disable {
        if let Some(m) = state.installed_mods.iter_mut().find(|x| x.id == *dep_id) {
            m.enabled_targets.retain(|x| x != "fm27");
        }
    }

    state.pending_queue.clear();
    let sync = sync_active_profile(
        state,
        &format!("{} {mod_id}", if enabled { "enable" } else { "disable" }),
    )?;
    Ok(ToggleResult {
        queued: false,
        enabled,
        sync: Some(sync),
        auto_disabled_mod: auto_disabled,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadAbortReason {
    Paused,
    Cancelled,
}

static DOWNLOAD_ABORTS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, DownloadAbortReason>>,
> = std::sync::OnceLock::new();

fn download_aborts() -> &'static std::sync::Mutex<std::collections::HashMap<String, DownloadAbortReason>> {
    DOWNLOAD_ABORTS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

pub fn request_download_abort(mod_id: &str, reason: DownloadAbortReason) {
    if let Ok(mut map) = download_aborts().lock() {
        map.insert(mod_id.to_string(), reason);
    }
}

fn clear_download_abort(mod_id: &str) {
    if let Ok(mut map) = download_aborts().lock() {
        map.remove(mod_id);
    }
}

fn take_download_abort(mod_id: &str) -> Option<DownloadAbortReason> {
    download_aborts()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(mod_id))
}

pub fn cleanup_partial_download(library_dir: &str, mod_id: &str) {
    let tmp_dir = PathBuf::from(library_dir).join("tmp_downloads");
    let clean_name = slugify_id(mod_id);
    for ext in ["fmrpack", "zip"] {
        let _ = fs::remove_file(tmp_dir.join(format!("{clean_name}.{ext}.part")));
        let _ = fs::remove_file(tmp_dir.join(format!("{clean_name}.{ext}.part.meta")));
    }
}

fn parse_content_range_total(header_val: &str) -> Option<u64> {
    let (_, total_str) = header_val.rsplit_once('/')?;
    let trimmed = total_str.trim();
    if trimmed == "*" {
        return None;
    }
    trimmed.parse::<u64>().ok()
}

pub async fn install_from_url(
    app: &AppHandle,
    mod_id: &str,
    url: &str,
    expected_sha256: Option<&str>,
    library_dir: &str,
) -> Result<PathBuf, String> {
    let safe_url = validate_https_url(url, false)?;
    clear_download_abort(mod_id);
    let mut expected_norm = if let Some(expected) = expected_sha256 {
        let trimmed = expected.trim();
        if trimmed.len() != 64 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Geçersiz beklenen SHA-256 imza biçimi.".into());
        }
        Some(trimmed.to_ascii_lowercase())
    } else {
        None
    };

    // If `safe_url` is an authenticated fmredux.com `/api/v1/mods/<slug>/download` ticket
    // endpoint, resolve it into a short-lived R2 presigned / redirect URL using our session
    // cookie + device hash without ever forwarding `Cookie` to the storage/CDN host.
    let ticket_url = if crate::security::is_trusted_fmredux_mod_download_api_url(&safe_url) {
        Some(safe_url.clone())
    } else {
        None
    };
    let mut active_download_url = if let Some(ref ticket) = ticket_url {
        let resolved = crate::auth::resolve_protected_download_endpoint_url(ticket).await?;
        if expected_norm.is_none() {
            expected_norm = resolved.sha256;
        }
        resolved.download_url
    } else {
        safe_url.clone()
    };

    // Use connect + read idle timeouts (NO total request timeout!) so 1.8 GB packs never abort at 10 min on slower connections.
    let client = crate::security::build_resilient_http_client(25, Some(45), None)?;

    let tmp_dir = PathBuf::from(library_dir).join("tmp_downloads");
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let clean_name = slugify_id(mod_id);
    let active_no_query = active_download_url
        .split('?')
        .next()
        .unwrap_or(&active_download_url);
    let archive_ext = if active_no_query.to_ascii_lowercase().contains(".fmrpack") {
        "fmrpack"
    } else {
        "zip"
    };
    let part_path = tmp_dir.join(format!("{clean_name}.{archive_ext}.part"));
    let meta_path = tmp_dir.join(format!("{clean_name}.{archive_ext}.part.meta"));
    let zip_path = tmp_dir.join(format!("{clean_name}.{archive_ext}"));

    // Resume from an existing .part file if it matches the exact same SHA-256 (so refreshed
    // presigned URLs for early-access downloads never restart from 0%) or base URL.
    let base_url_no_query = safe_url.split('?').next().unwrap_or(&safe_url);
    let legacy_meta_sig = format!("{}|{}", safe_url, expected_norm.as_deref().unwrap_or(""));
    let meta_sig = if let Some(ref sha) = expected_norm {
        format!("sha256:{sha}")
    } else {
        format!("url:{base_url_no_query}")
    };
    let mut downloaded: u64 = 0;
    let mut total: u64 = 0;
    if part_path.is_file() {
        if let Ok(raw_meta) = fs::read_to_string(&meta_path) {
            let mut lines = raw_meta.lines();
            let saved_sig = lines.next().unwrap_or("");
            let saved_total = lines.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            if saved_sig == meta_sig || saved_sig == legacy_meta_sig {
                let existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                if existing_len > 0 && (saved_total == 0 || existing_len <= saved_total) {
                    downloaded = existing_len;
                    total = saved_total;
                }
            }
        }
        if downloaded == 0 {
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&meta_path);
        }
    }

    const MAX_ATTEMPTS: usize = 10;
    let mut attempt: usize = 0;
    let mut last_err = String::new();

    loop {
        if let Some(reason) = take_download_abort(mod_id) {
            if reason == DownloadAbortReason::Cancelled {
                let _ = fs::remove_file(&part_path);
                let _ = fs::remove_file(&meta_path);
                return Err("__DOWNLOAD_CANCELLED__".into());
            }
            return Err("__DOWNLOAD_PAUSED__".into());
        }
        if total > 0 && downloaded >= total {
            break;
        }
        attempt += 1;

        let mut req = client.get(&active_download_url);
        if downloaded > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={downloaded}-"));
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = crate::security::format_network_error("İndirme başlatılamadı", &e);
                if attempt >= MAX_ATTEMPTS {
                    return Err(last_err);
                }
                tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(5))).await;
                continue;
            }
        };

        let status = resp.status();
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            if total > 0 && downloaded >= total {
                break;
            }
            downloaded = 0;
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&meta_path);
            if attempt >= MAX_ATTEMPTS {
                return Err("Sunucu indirme aralığını reddetti (HTTP 416).".into());
            }
            continue;
        }
        if !status.is_success() {
            // Refresh short-lived R2 presigned URLs automatically if they expire mid-download.
            if (status == reqwest::StatusCode::UNAUTHORIZED
                || status == reqwest::StatusCode::FORBIDDEN)
                && attempt < MAX_ATTEMPTS
            {
                if let Some(ref ticket) = ticket_url {
                    if let Ok(refreshed) =
                        crate::auth::resolve_protected_download_endpoint_url(ticket).await
                    {
                        active_download_url = refreshed.download_url;
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                        continue;
                    }
                }
            }
            last_err = format!("Sunucu hatası: HTTP {status}");
            if status.is_server_error() && attempt < MAX_ATTEMPTS {
                tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(5))).await;
                continue;
            }
            return Err(last_err);
        }

        let is_partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
        if is_partial {
            if let Some(cr) = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range_total)
            {
                total = cr;
            } else if let Some(cl) = resp.content_length() {
                total = downloaded.saturating_add(cl);
            }
        } else {
            downloaded = 0;
            total = resp.content_length().unwrap_or(0);
        }

        if total > MAX_MOD_DOWNLOAD_BYTES {
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&meta_path);
            return Err("Mod arşivi izin verilen boyut sınırını (10 GB) aşıyor.".into());
        }

        let _ = fs::write(&meta_path, format!("{meta_sig}\n{total}\n"));

        let mut file = if is_partial && downloaded > 0 {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part_path)
                .map_err(|e| e.to_string())?
        } else {
            File::create(&part_path).map_err(|e| e.to_string())?
        };

        let mut stream = resp.bytes_stream();
        let limit_bps: Option<u64> = None;
        let speed_limited = false;
        let session_started = std::time::Instant::now();
        let mut session_bytes: u64 = 0;
        let mut last_emit = std::time::Instant::now();
        let mut stream_failed = false;

        while let Some(chunk) = stream.next().await {
            if let Some(reason) = take_download_abort(mod_id) {
                let _ = file.flush();
                drop(file);
                if reason == DownloadAbortReason::Cancelled {
                    let _ = fs::remove_file(&part_path);
                    let _ = fs::remove_file(&meta_path);
                    return Err("__DOWNLOAD_CANCELLED__".into());
                }
                return Err("__DOWNLOAD_PAUSED__".into());
            }
            let data = match chunk {
                Ok(d) => d,
                Err(e) => {
                    last_err = format!("İndirme akışı kesildi: {e}");
                    stream_failed = true;
                    break;
                }
            };
            downloaded = downloaded.saturating_add(data.len() as u64);
            session_bytes = session_bytes.saturating_add(data.len() as u64);
            if downloaded > MAX_MOD_DOWNLOAD_BYTES {
                drop(file);
                let _ = fs::remove_file(&part_path);
                let _ = fs::remove_file(&meta_path);
                return Err("Mod indirme boyutu güvenlik sınırını aştı.".into());
            }
            if let Err(e) = file.write_all(&data) {
                drop(file);
                return Err(e.to_string());
            }
            if speed_limited {
                let elapsed_ms = session_started.elapsed().as_millis() as u64;
                let mut wait_ms = compute_throttle_sleep_ms(session_bytes, elapsed_ms, limit_bps);
                while wait_ms > 0 {
                    if let Some(reason) = take_download_abort(mod_id) {
                        let _ = file.flush();
                        drop(file);
                        if reason == DownloadAbortReason::Cancelled {
                            let _ = fs::remove_file(&part_path);
                            let _ = fs::remove_file(&meta_path);
                            return Err("__DOWNLOAD_CANCELLED__".into());
                        }
                        return Err("__DOWNLOAD_PAUSED__".into());
                    }
                    let slice = wait_ms.min(200);
                    tokio::time::sleep(std::time::Duration::from_millis(slice)).await;
                    wait_ms = wait_ms.saturating_sub(slice);
                }
            }
            if last_emit.elapsed().as_millis() >= 120 || (total > 0 && downloaded == total) {
                let secs = session_started.elapsed().as_secs_f64().max(0.05);
                let mbps = (session_bytes as f64 / (1024.0 * 1024.0)) / secs;
                let pct = if total > 0 {
                    (downloaded as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
                let _ = app.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        mod_id: mod_id.to_string(),
                        downloaded,
                        total,
                        percent: pct,
                        speed_mbps: mbps,
                        stage: "downloading".into(),
                        speed_limited,
                    },
                );
                last_emit = std::time::Instant::now();
            }
        }
        let _ = file.flush();
        drop(file);

        let incomplete = total > 0 && downloaded < total;
        if !stream_failed && !incomplete {
            break;
        }
        if attempt >= MAX_ATTEMPTS {
            return Err(if last_err.is_empty() {
                "İndirme tamamlanamadı (bağlantı kesildi). Tekrar deneyince kaldığı yerden devam eder."
                    .into()
            } else {
                format!("{last_err} (Kaldığı yer kaydedildi; tekrar deneyebilirsiniz)")
            });
        }
        // Keep .part file intact and resume automatically after a short pause!
        if let Some(reason) = take_download_abort(mod_id) {
            if reason == DownloadAbortReason::Cancelled {
                let _ = fs::remove_file(&part_path);
                let _ = fs::remove_file(&meta_path);
                return Err("__DOWNLOAD_CANCELLED__".into());
            }
            return Err("__DOWNLOAD_PAUSED__".into());
        }
        tokio::time::sleep(std::time::Duration::from_secs((attempt as u64).min(5))).await;
    }

    if let Some(expected) = expected_norm.as_deref() {
        let _ = app.emit(
            "download-progress",
            DownloadProgressEvent {
                mod_id: mod_id.to_string(),
                downloaded,
                total,
                percent: 100.0,
                speed_mbps: 0.0,
                stage: "verifying".into(),
                speed_limited: false,
            },
        );
        let actual = sha256_file(&part_path)?;
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&meta_path);
            return Err("İndirilen dosya SHA-256 doğrulamasından geçemedi.".into());
        }
    }

    let _ = fs::remove_file(&meta_path);
    if zip_path.exists() {
        let _ = fs::remove_file(&zip_path);
    }
    fs::rename(&part_path, &zip_path).map_err(|e| e.to_string())?;
    Ok(zip_path)
}

pub fn launch_fm_game(
    app: &AppHandle,
    state: &mut LauncherState,
    requested_target_id: Option<&str>,
) -> Result<String, String> {
    if is_fm_running() {
        return Err("Football Manager zaten çalışıyor.".into());
    }

    let fm27_custom = if state.game_dir.trim().is_empty() {
        None
    } else {
        Some(PathBuf::from(&state.game_dir))
    };
    let all_games = crate::game_detect::detect_all_fm_games(fm27_custom.as_deref());
    let chosen = crate::game_detect::resolve_launch_game(
        requested_target_id,
        state.active_launch_game_id.as_deref(),
        &all_games,
    )
    .cloned();

    let Some(game) = chosen else {
        return Err(
            "Önce Ayarlar'dan Football Manager klasörünü seçin (kurulu FM bulunamadı).".into(),
        );
    };

    if state.active_launch_game_id.as_deref() != Some(game.id.as_str()) {
        state.active_launch_game_id = Some(game.id.clone());
        let _ = state.save();
    }

    let target_dir = PathBuf::from(&game.path);
    if game.id == "fm27" {
        if !state.pending_queue.is_empty() {
            state.pending_queue.clear();
            sync_active_profile(state, "launch sync")?;
        }
        if target_dir.join("BepInEx").is_dir() {
            let _ = crate::bepinex::set_bepinex_console_visibility(
                &target_dir,
                state.settings.hide_bepinex_console,
            );
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = app;
        if game.source == "steam" {
            let app_id_opt = game
                .app_id
                .clone()
                .or_else(|| crate::game_detect::known_steam_app_id(&game.id).map(String::from));
            if let Some(app_id) = app_id_opt {
                let uri = format!("steam://rungameid/{app_id}");
                std::process::Command::new("open")
                    .arg(&uri)
                    .spawn()
                    .map_err(|e| format!("Steam başlatılamadı: {e}"))?;
                return Ok(format!(
                    "{} Steam üzerinden başlatılıyor (AppID {app_id})",
                    game.label
                ));
            }
        }

        if game.source == "epic" || target_dir.join(".egstore").is_dir() {
            if let Some(uri) =
                crate::game_detect::resolve_epic_launch_uri(&target_dir, game.app_id.as_deref())
            {
                std::process::Command::new("open")
                    .arg(&uri)
                    .spawn()
                    .map_err(|e| format!("Epic Games başlatılamadı: {e}"))?;
                return Ok(format!("{} Epic Games üzerinden başlatılıyor.", game.label));
            }
        }

        let run_sh = target_dir.join("run_bepinex.sh");
        if run_sh.is_file() && target_dir.join("BepInEx").is_dir() {
            std::process::Command::new("/bin/sh")
                .arg(&run_sh)
                .current_dir(&target_dir)
                .spawn()
                .map_err(|e| format!("run_bepinex.sh başlatılamadı: {e}"))?;
            return Ok(format!("{} BepInEx ile başlatıldı.", game.label));
        }

        let Some(fm_app) = crate::game_detect::find_macos_fm_app(&target_dir) else {
            return Err(format!("{} için fm.app bulunamadı.", game.label));
        };
        std::process::Command::new("open")
            .arg(&fm_app)
            .spawn()
            .map_err(|e| format!("fm.app başlatılamadı: {e}"))?;
        return Ok(format!("{} başlatıldı.", game.label));
    }

    #[cfg(not(target_os = "macos"))]
    {
        if game.source == "steam" {
            let app_id_opt = game
                .app_id
                .clone()
                .or_else(|| crate::game_detect::known_steam_app_id(&game.id).map(String::from));
            if let Some(app_id) = app_id_opt {
                let uri = format!("steam://rungameid/{app_id}");
                app.opener()
                    .open_url(&uri, None::<&str>)
                    .map_err(|e| format!("Steam başlatılamadı: {e}"))?;
                return Ok(format!(
                    "{} Steam üzerinden başlatılıyor (AppID {app_id})",
                    game.label
                ));
            }
        }

        if game.source == "epic" || target_dir.join(".egstore").is_dir() {
            if let Some(uri) =
                crate::game_detect::resolve_epic_launch_uri(&target_dir, game.app_id.as_deref())
            {
                app.opener()
                    .open_url(&uri, None::<&str>)
                    .map_err(|e| format!("Epic Games başlatılamadı: {e}"))?;
                return Ok(format!("{} Epic Games üzerinden başlatılıyor.", game.label));
            }
        }

        let fm_exe = target_dir.join("fm.exe");
        if !fm_exe.exists() {
            return Err(format!("{} için fm.exe bulunamadı.", game.label));
        }
        app.opener()
            .open_path(fm_exe.to_string_lossy().to_string(), None::<&str>)
            .map_err(|e| format!("fm.exe başlatılamadı: {e}"))?;
        Ok(format!("{} başlatıldı.", game.label))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackupResult {
    pub count: usize,
    pub skipped: usize,
    pub zip_path: String,
    pub backup_dir: String,
    pub size_bytes: u64,
}

pub fn backup_fm_saves_from_dirs(
    save_dirs: &[(String, PathBuf)],
    library_dir: &str,
) -> Result<SaveBackupResult, String> {
    if save_dirs.is_empty() {
        #[cfg(target_os = "macos")]
        return Err(
            "~/Library/Application Support/Sports Interactive/Football Manager 27/games klasörü bulunamadı."
                .to_string(),
        );
        #[cfg(not(target_os = "macos"))]
        return Err(
            "Belgeler\\Sports Interactive\\Football Manager 27\\games klasörü bulunamadı."
                .to_string(),
        );
    }

    let dest_dir = PathBuf::from(library_dir).join("save_backups");
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Yedek klasörü açılamadı: {e}"))?;
    let stamp = Utc::now().format("%Y%m%d_%H%M%S");
    let part_path = dest_dir.join(format!("saves_{stamp}.zip.part"));
    let zip_path = dest_dir.join(format!("saves_{stamp}.zip"));

    let file = File::create(&part_path).map_err(|e| format!("Yedek dosyası oluşturulamadı: {e}"))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);

    let mut count = 0usize;
    let mut skipped = 0usize;

    for (prefix, save_dir) in save_dirs {
        for entry in WalkDir::new(save_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.path_is_symlink() || !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            let Ok(rel) = p.strip_prefix(save_dir) else {
                skipped += 1;
                continue;
            };
            let rel_clean = normalize_rel_slashes(&rel.to_string_lossy());
            let entry_name = if prefix.is_empty() {
                rel_clean
            } else {
                format!("{prefix}/{rel_clean}")
            };
            let Ok(mut f) = File::open(p) else {
                skipped += 1;
                continue;
            };
            if zip.start_file(&entry_name, opts).is_err() {
                skipped += 1;
                continue;
            }
            if std::io::copy(&mut f, &mut zip).is_err() {
                skipped += 1;
                continue;
            }
            count += 1;
        }
    }

    if count == 0 {
        drop(zip);
        let _ = fs::remove_file(&part_path);
        return Err(
            "Yedeklenecek save (.fm) dosyası bulunamadı veya dosyalar oyun tarafından kilitli."
                .to_string(),
        );
    }

    zip.finish().map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("Yedek arşivi tamamlanamadı: {e}")
    })?;

    if zip_path.exists() {
        let _ = fs::remove_file(&zip_path);
    }
    fs::rename(&part_path, &zip_path).map_err(|e| format!("Yedek dosyası kaydedilemedi: {e}"))?;
    let size_bytes = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);

    Ok(SaveBackupResult {
        count,
        skipped,
        zip_path: zip_path.to_string_lossy().to_string(),
        backup_dir: dest_dir.to_string_lossy().to_string(),
        size_bytes,
    })
}

pub fn backup_fm_saves(library_dir: &str) -> Result<SaveBackupResult, String> {
    let mut dirs = Vec::new();
    let v27 = find_fm_save_dirs("27");
    if !v27.is_empty() {
        for d in v27 {
            let label = if d.to_string_lossy().to_ascii_lowercase().contains("cloud") {
                "cloud".to_string()
            } else {
                "local".to_string()
            };
            dirs.push((label, d));
        }
    } else {
        for d in find_fm_save_dirs("26") {
            let label = if d.to_string_lossy().to_ascii_lowercase().contains("cloud") {
                "cloud".to_string()
            } else {
                "local".to_string()
            };
            dirs.push((label, d));
        }
    }
    backup_fm_saves_from_dirs(&dirs, library_dir)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoSaveBackupEntry {
    pub id: String,
    pub file_name: String,
    pub career_name: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub source_mtime_secs: u64,
    pub original_dir: String,
    pub backup_path: String,
}

fn auto_backup_dir(library_dir: &Path) -> PathBuf {
    library_dir.join("auto_save_backups")
}

/// Lists all saved Auto-Save Guardian career backups, newest first.
pub fn list_auto_save_backups(library_dir: &Path) -> Vec<AutoSaveBackupEntry> {
    let dir = auto_backup_dir(library_dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let p = ent.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(meta) = serde_json::from_str::<AutoSaveBackupEntry>(&raw) {
                if Path::new(&meta.backup_path).is_file() {
                    out.push(meta);
                }
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    out
}

/// Finds the most recently modified `.fm` save file across `save_dirs`, skips if unchanged
/// since the latest backup, copies it safely into `FMReduxLibrary/auto_save_backups`,
/// and rotates old backups to keep at most `max_keep` (default 5).
pub fn auto_backup_latest_save(
    library_dir: &Path,
    save_dirs: &[PathBuf],
    max_keep: usize,
) -> Result<Option<AutoSaveBackupEntry>, String> {
    let mut newest: Option<(PathBuf, u64, u64)> = None;
    for dir in save_dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for ent in entries.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let ext_ok = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("fm"))
                .unwrap_or(false);
            if !ext_ok {
                continue;
            }
            let Ok(meta) = ent.metadata() else {
                continue;
            };
            let len = meta.len();
            if len == 0 {
                continue;
            }
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if newest.as_ref().map(|(_, best_m, _)| mtime > *best_m).unwrap_or(true) {
                newest = Some((p, mtime, len));
            }
        }
    }

    let Some((src_path, mtime_secs, size_bytes)) = newest else {
        return Ok(None);
    };

    let file_name = src_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Geçersiz save dosya adı")?
        .to_string();
    let career_name = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Kariyer")
        .to_string();
    let original_dir = src_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let existing = list_auto_save_backups(library_dir);
    if let Some(latest) = existing.first() {
        if latest.file_name == file_name
            && latest.size_bytes == size_bytes
            && latest.source_mtime_secs == mtime_secs
        {
            return Ok(None);
        }
    }

    let dst_dir = auto_backup_dir(library_dir);
    fs::create_dir_all(&dst_dir)
        .map_err(|e| format!("Otomatik yedek klasörü açılamadı: {e}"))?;

    let now = Utc::now();
    let id = format!(
        "autosave-{}-{}",
        now.format("%Y%m%d-%H%M%S-%3f"),
        mtime_secs % 10_000
    );
    let safe_stem: String = career_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(48)
        .collect();
    let backup_file = dst_dir.join(format!("{id}__{safe_stem}.fm"));
    let meta_file = dst_dir.join(format!("{id}.meta.json"));

    fs::copy(&src_path, &backup_file)
        .map_err(|e| format!("Kariyer save kopyalanamadı: {e}"))?;

    let entry = AutoSaveBackupEntry {
        id: id.clone(),
        file_name,
        career_name,
        created_at: now.to_rfc3339(),
        size_bytes,
        source_mtime_secs: mtime_secs,
        original_dir,
        backup_path: backup_file.to_string_lossy().to_string(),
    };
    let json = serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())?;
    crate::security::atomic_write_bytes(&meta_file, json.as_bytes())?;

    // Rotate older backups beyond max_keep
    let keep = max_keep.max(1);
    let all = list_auto_save_backups(library_dir);
    for old in all.into_iter().skip(keep) {
        let _ = fs::remove_file(&old.backup_path);
        let _ = fs::remove_file(dst_dir.join(format!("{}.meta.json", old.id)));
    }

    Ok(Some(entry))
}

/// Restores a previously captured Auto-Save Guardian backup back into the FM save folder.
/// Refuses to run while Football Manager is open; saves a safety `.before_restore.bak` first.
pub fn restore_auto_save_backup(
    library_dir: &Path,
    backup_id: &str,
    fm_running: bool,
) -> Result<String, String> {
    if fm_running {
        return Err("Save geri yüklemek için lütfen önce Football Manager'ı kapatın.".into());
    }
    let clean_id = backup_id.trim();
    if clean_id.is_empty()
        || clean_id.contains("..")
        || clean_id.contains('/')
        || clean_id.contains('\\')
    {
        return Err("Geçersiz yedek kimliği.".into());
    }
    let all = list_auto_save_backups(library_dir);
    let Some(entry) = all.into_iter().find(|e| e.id == clean_id) else {
        return Err("Seçilen kariyer yedeği bulunamadı.".into());
    };
    let src = PathBuf::from(&entry.backup_path);
    if !src.is_file() {
        return Err("Yedek dosyası diskte bulunamadı.".into());
    }
    let dst_dir = PathBuf::from(&entry.original_dir);
    fs::create_dir_all(&dst_dir)
        .map_err(|e| format!("Hedef save klasörü açılamadı: {e}"))?;
    let dst = dst_dir.join(&entry.file_name);
    if dst.is_file() {
        let safety = dst_dir.join(format!("{}.before_restore.bak", entry.file_name));
        let _ = fs::copy(&dst, &safety);
    }
    // Atomic restore via sibling temp file + sync_all so a power cut mid-copy can never corrupt the live save.
    let tmp_dst = dst_dir.join(format!(".{}.restore.tmp", entry.file_name));
    {
        let mut reader = File::open(&src).map_err(|e| format!("Yedek dosyası okunamadı: {e}"))?;
        let mut writer = File::create(&tmp_dst)
            .map_err(|e| format!("Geçici geri yükleme dosyası açılamadı: {e}"))?;
        std::io::copy(&mut reader, &mut writer)
            .map_err(|e| format!("Kariyer save kopyalanamadı: {e}"))?;
        writer
            .sync_all()
            .map_err(|e| format!("Disk senkronizasyonu başarısız: {e}"))?;
    }
    if let Err(e) = fs::rename(&tmp_dst, &dst) {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!("Kariyer save geri yüklenemedi: {e}"));
    }
    Ok(format!(
        "{} başarıyla geri yüklendi ({})",
        entry.career_name, entry.file_name
    ))
}

pub fn trigger_fm27_auto_save_backup(library_dir: &str) -> Result<Option<AutoSaveBackupEntry>, String> {
    let dirs = crate::game_detect::find_fm_save_dirs("27");
    if dirs.is_empty() {
        return Ok(None);
    }
    auto_backup_latest_save(Path::new(library_dir), &dirs, 5)
}

/// Steam-style clean uninstall: unmounts all FMRedux VFS links/junctions across FM27
/// and secondary FM targets (restoring any backed-up stock files), then removes `library_dir`
/// if and only if it is a verified FMRedux library folder (never a drive root or home folder).
pub fn cleanup_all_for_uninstall(library_dir: &Path) -> Result<usize, String> {
    let state_path = library_dir.join("state.json");
    if !state_path.is_file() {
        return Ok(0);
    }
    let raw = fs::read_to_string(&state_path)
        .map_err(|e| format!("state.json okunamadı: {e}"))?;
    let state: LauncherState =
        serde_json::from_str(&raw).map_err(|e| format!("state.json çözümlenemedi: {e}"))?;

    let mut removed = crate::vfs::unmount_all_deployed_links(&state);
    for m in &state.installed_mods {
        removed += unmount_secondary_fm_targets_for_mod(&state, &m.id);
    }

    // Safety guard: never remove a drive root or non-FMRedux directory.
    let dir_name = library_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let looks_like_fmredux_lib = dir_name == "fmreduxlibrary"
        || (state_path.is_file() && library_dir.join("packages").is_dir());
    let has_parent = library_dir.parent().is_some();

    if has_parent && looks_like_fmredux_lib {
        let _ = fs::remove_dir_all(library_dir);
    }

    Ok(removed)
}

/// Headless CLI entry point invoked by the NSIS uninstaller hook (`--uninstall-cleanup`)
/// strictly on real user uninstalls (never during in-place launcher updates).
pub fn run_uninstall_cleanup_cli() {
    let mut candidate_libs: Vec<PathBuf> = Vec::new();
    if let Some(ptr) = crate::state::load_bootstrap() {
        if !ptr.library_dir.trim().is_empty() {
            candidate_libs.push(PathBuf::from(ptr.library_dir.trim()));
        }
    }
    let def_lib = crate::game_detect::default_library_dir(None);
    if !candidate_libs.iter().any(|p| p == &def_lib) {
        candidate_libs.push(def_lib);
    }

    for lib in candidate_libs {
        let _ = cleanup_all_for_uninstall(&lib);
    }
    crate::state::clear_bootstrap();
    crate::auth::clear_stored_session();
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn queued_toggle_when_fm_running_touches_zero_files() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        let src_mod = tmp.path().join("MyMod");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&src_mod).unwrap();
        fs::write(src_mod.join("Cool.dll"), b"DLL_BYTES").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        let (_, res) = install_from_source_with_fm_check(&mut st, &src_mod, true, true).unwrap();
        assert!(res.queued);
        assert_eq!(st.pending_queue.len(), 1);
        assert!(!game_dir.join("BepInEx/plugins/MyMod/Cool.dll").exists());

        // Now flush when FM is closed
        st.pending_queue.clear();
        let res2 = set_mod_enabled_with_fm_check(&mut st, "local.mymod", true, false).unwrap();
        assert!(!res2.queued);
        assert!(game_dir.join("BepInEx/plugins/mymod/Cool.dll").exists());
    }

    #[test]
    fn zero_state_full_lifecycle_dual_skin_cfg_and_rollback() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        // Prepare stock FM27 directory with bundle + db
        let bundles_dir = game_dir.join("fm_Data/StreamingAssets/aa/StandaloneWindows64");
        fs::create_dir_all(&bundles_dir).unwrap();
        fs::write(bundles_dir.join("ui-tactics.bundle"), b"STOCK_BUNDLE_BYTES").unwrap();

        let db_dir = game_dir.join("shared/data/database/db/2720");
        fs::create_dir_all(db_dir.join("lnc/all")).unwrap();
        fs::write(db_dir.join("lnc/all/fake.lnc"), b"STOCK_FAKE").unwrap();
        fs::write(game_dir.join("fm.exe"), b"FM_EXE").unwrap();

        // Build dual skin pack ZIP (like FMRedux_FM24_Skin_Pack_FM27_27.2.0.zip)
        let skin_zip = tmp.path().join("FM24_Skin_Pack.zip");
        {
            let f = File::create(&skin_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("FM24_Pack/1_SKINS_BELGELER_ICINE/fmredux-crimson/skin_config.xml", opts).unwrap();
            zw.write_all(b"<skin/>").unwrap();
            zw.start_file("FM24_Pack/2_BUNDLES_OYUN_DIZININE/ui-tactics.bundle", opts).unwrap();
            zw.write_all(b"MODDED_FM24_BUNDLE").unwrap();
            zw.start_file("FM24_Pack/OTOMATIK_KURULUM.bat", opts).unwrap();
            zw.write_all(b"@echo skip me").unwrap();
            zw.finish().unwrap();
        }

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        // 1. Install skin pack ZIP
        let (skin_mod, _) = install_from_source_with_fm_check(&mut st, &skin_zip, true, false).unwrap();
        assert_eq!(
            fs::read(docs_dir.join("skins/fmredux-crimson/skin_config.xml")).unwrap(),
            b"<skin/>"
        );
        assert_eq!(
            fs::read(bundles_dir.join("ui-tactics.bundle")).unwrap(),
            b"MODDED_FM24_BUNDLE"
        );
        assert!(!game_dir.join("OTOMATIK_KURULUM.bat").exists());

        // 2. Toggle skin OFF -> restores stock bundle & removes skin
        set_mod_enabled_with_fm_check(&mut st, &skin_mod.id, false, false).unwrap();
        assert_eq!(
            fs::read(bundles_dir.join("ui-tactics.bundle")).unwrap(),
            b"STOCK_BUNDLE_BYTES"
        );
        assert!(!docs_dir.join("skins/fmredux-crimson/skin_config.xml").exists());

        // 3. Rollback restores skin mod cleanly
        crate::vfs::rollback_last_snapshot(&mut st).unwrap();
        assert_eq!(
            fs::read(bundles_dir.join("ui-tactics.bundle")).unwrap(),
            b"MODDED_FM24_BUNDLE"
        );
        assert_eq!(
            fs::read(docs_dir.join("skins/fmredux-crimson/skin_config.xml")).unwrap(),
            b"<skin/>"
        );
    }

    #[test]
    fn backup_fm_saves_isolated_fast_stored_zip() {
        let tmp = tempdir().unwrap();
        let games = tmp.path().join("games");
        let cloud = tmp.path().join("cloud/games");
        let lib = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(&games).unwrap();
        fs::create_dir_all(&cloud).unwrap();
        fs::write(games.join("Arda Çetinkaya - Fenerbahçe.fm"), vec![0x5Au8; 65536]).unwrap();
        fs::write(cloud.join("cloud_save.fm"), vec![0xA5u8; 4096]).unwrap();

        let dirs = vec![
            ("local".to_string(), games),
            ("cloud".to_string(), cloud),
        ];
        let res = backup_fm_saves_from_dirs(&dirs, &lib.to_string_lossy()).unwrap();
        assert_eq!(res.count, 2);
        assert_eq!(res.skipped, 0);
        assert!(Path::new(&res.zip_path).exists());
        let zf = File::open(&res.zip_path).unwrap();
        let arch = zip::ZipArchive::new(zf).unwrap();
        assert_eq!(arch.len(), 2);
    }

    #[test]
    fn merges_live_db_slugs_without_duplicates_and_adds_dynamic_remote_mods() {
        let mut items = builtin_catalog_items();
        let initial_len = items.len();
        let sha_a = "a".repeat(64);
        let sha_b = "b".repeat(64);
        let manifest_json = serde_json::json!({
            "schemaVersion": 1,
            "mods": [
                {
                    "slug": "turkce-spiker",
                    "gameTarget": "FM27",
                    "currentVersion": "4.7.0",
                    "latestRelease": {
                        "version": "4.7.0",
                        "downloadUrl": "https://cdn.fmredux.com/mods/turkce-spiker/turkce-spiker-4.7.0.zip",
                        "sha256": sha_a,
                        "fileSizeBytes": 260000000u64,
                        "changelogTr": "Yeni v4.7.0 optimizasyonları"
                    }
                },
                {
                    "slug": "tv-yayin-paketi",
                    "gameTarget": "FM27",
                    "currentVersion": "1.0.0",
                    "latestRelease": {
                        "version": "1.0.0",
                        "downloadUrl": "https://cdn.fmredux.com/mods/tv-yayin-paketi/tv-yayin-1.0.0.zip",
                        "sha256": sha_b,
                        "fileSizeBytes": 52000000u64
                    }
                },
                {
                    "slug": "super-lig-2026-taktikler",
                    "titleTr": "Süper Lig 2026 Taktik Koleksiyonu",
                    "summaryTr": "18 takım için gerçekçi dizilişler.",
                    "authorName": "Anatolia Tactics",
                    "category": "database",
                    "coverImageUrl": "/media/covers/tactics.jpg",
                    "gameTarget": "FM27",
                    "latestRelease": {
                        "version": "1.2.0",
                        "downloadUrl": "https://cdn.fmredux.com/mods/super-lig-2026-taktikler/pack-1.2.0.zip",
                        "sha256": sha_b,
                        "fileSizeBytes": 4200000u64
                    }
                }
            ]
        });

        merge_remote_catalog_json(&mut items, &manifest_json, "https://fmredux.com");

        // Exactly +1 brand-new dynamic mod (no duplicates for turkce-spiker or tv-yayin-paketi)
        assert_eq!(items.len(), initial_len + 1);

        let spiker = items.iter().find(|x| x.id == "fmredux.turkce-spiker").unwrap();
        assert_eq!(spiker.version, "4.7.0");
        assert_eq!(spiker.status, "available");
        assert_eq!(
            spiker.download_url.as_deref(),
            Some("https://cdn.fmredux.com/mods/turkce-spiker/turkce-spiker-4.7.0.zip")
        );

        let broadcast = items.iter().find(|x| x.id == "fmredux.broadcast-ui").unwrap();
        assert_eq!(broadcast.version, "1.0.0");
        assert_eq!(broadcast.status, "available");

        let dynamic = items
            .iter()
            .find(|x| x.slug == "super-lig-2026-taktikler")
            .unwrap();
        assert_eq!(dynamic.name, "Süper Lig 2026 Taktik Koleksiyonu");
        assert_eq!(dynamic.author, "Anatolia Tactics");
        assert_eq!(dynamic.category, "tactic");
        assert!(!dynamic.executes_code);
        assert_eq!(
            dynamic.hero_url.as_deref(),
            Some("https://fmredux.com/media/covers/tactics.jpg")
        );
    }

    #[test]
    fn verifies_and_installs_real_signed_launch_zips_isolated() {
        let release_dir = Path::new("D:\\FMRedux\\releases");
        let zips = [
            "FMRedux_Turkce_Spiker_v5.4.0_FM27.zip",
            "FMRedux_Broadcast_UI_v5.0.0_FM27.zip",
            "FMRedux_Real_Name_Fix_v1.0.0_FM27.zip",
            "FMRedux_World_Trophy_Pack_v1.0.0_FM27.zip",
        ];
        if !zips.iter().all(|z| release_dir.join(z).is_file()) {
            return;
        }
        // 1. Verify Ed25519 manifest signature on all 4 launch zips
        for z in &zips {
            let f = File::open(release_dir.join(z)).unwrap();
            let mut arch = zip::ZipArchive::new(f).unwrap();
            let mut mf_entry = arch.by_name("fmredux.json").unwrap();
            let mut raw = String::new();
            std::io::Read::read_to_string(&mut mf_entry, &mut raw).unwrap();
            let manifest: ModManifest = serde_json::from_str(&raw).unwrap();
            validate_manifest(&manifest).unwrap();
            assert!(
                verify_manifest_signature(&manifest),
                "Ed25519 signature failed for {z}"
            );
        }

        // 2. Full isolated install + VFS deploy + toggle OFF test on Real Name Fix & Broadcast UI
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(game_dir.join("BepInEx/plugins")).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();
        fs::write(game_dir.join("fm.exe"), b"FM_EXE").unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        let (rnf, _) = install_from_source_with_fm_check(
            &mut st,
            &release_dir.join("FMRedux_Real_Name_Fix_v1.0.0_FM27.zip"),
            true,
            false,
        )
        .unwrap();
        assert_eq!(rnf.id, "fmredux.real-name-fix");
        assert_eq!(rnf.versions[0].trust, TrustLevel::Verified);
        assert!(game_dir
            .join("BepInEx/plugins/FMReduxRealNameFix/FMReduxRealNameFix.dll")
            .exists());

        let (bui, _) = install_from_source_with_fm_check(
            &mut st,
            &release_dir.join("FMRedux_Broadcast_UI_v5.0.0_FM27.zip"),
            true,
            false,
        )
        .unwrap();
        assert_eq!(bui.id, "fmredux.broadcast-ui");
        assert_eq!(bui.versions[0].trust, TrustLevel::Verified);
        assert!(game_dir
            .join("BepInEx/plugins/FMReduxBroadcastUI/FMReduxBroadcastUI.dll")
            .exists());
    }

    #[test]
    fn merges_live_cdn_mods_json_updates_existing_and_adds_new() {
        let mut items = builtin_catalog_items();
        let sha_a = "c".repeat(64);
        let sha_b = "d".repeat(64);
        let json = serde_json::json!([
            {
                "id": "fmredux.turkce-spiker",
                "slug": "turkce-spiker",
                "version": "5.5.1",
                "sizeBytes": 280000000u64,
                "sha256": sha_a,
                "downloadUrl": "https://cdn.fmredux.com/mods/turkce-spiker/FMRedux_Turkce_Spiker_v5.5.1_FM27.zip",
                "changelog": "Hotfix 5.5.1"
            },
            {
                "id": "fmredux.new-pack",
                "slug": "new-pack",
                "name": "FMRedux New Pack",
                "version": "1.0.0",
                "category": "plugin",
                "sizeBytes": 12345u64,
                "sha256": sha_b,
                "downloadUrl": "https://cdn.fmredux.com/mods/new-pack/FMRedux_New_Pack_v1.0.0.zip",
                "executesCode": true
            }
        ]);
        merge_cdn_catalog_json(&mut items, &json);
        let spiker = items.iter().find(|i| i.id == "fmredux.turkce-spiker").unwrap();
        assert_eq!(spiker.version, "5.5.1");
        assert_eq!(spiker.sha256.as_deref(), Some(sha_a.as_str()));
        assert_eq!(spiker.changelog.as_deref(), Some("Hotfix 5.5.1"));

        let added = items.iter().find(|i| i.id == "fmredux.new-pack").unwrap();
        assert_eq!(added.name, "FMRedux New Pack");
        assert_eq!(added.trust, TrustLevel::Verified);
        assert_eq!(added.status, "available");
    }

    #[test]
    fn adopts_preinstalled_fmredux_mods_and_excludes_them_from_external() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");

        fs::create_dir_all(game_dir.join("BepInEx/plugins/FM27TurkishCommentary")).unwrap();
        fs::write(
            game_dir.join("BepInEx/plugins/FM27TurkishCommentary/FM27TurkishCommentary.dll"),
            b"SPK",
        )
        .unwrap();
        fs::create_dir_all(game_dir.join("BepInEx/plugins/FMReduxBroadcastUI")).unwrap();
        fs::write(
            game_dir.join("BepInEx/plugins/FMReduxBroadcastUI/FMReduxBroadcastUI.dll"),
            b"BUI",
        )
        .unwrap();
        fs::create_dir_all(game_dir.join("BepInEx/plugins/FMReduxRealNameFix")).unwrap();
        fs::write(
            game_dir.join("BepInEx/plugins/FMReduxRealNameFix/FMReduxRealNameFix.dll"),
            b"RNF",
        )
        .unwrap();
        fs::create_dir_all(game_dir.join("BepInEx/plugins/ManualMod")).unwrap();
        fs::write(
            game_dir.join("BepInEx/plugins/ManualMod/ManualMod.dll"),
            b"MAN",
        )
        .unwrap();
        fs::create_dir_all(docs_dir.join("graphics/trophies/FMRedux_Trophy_Pack")).unwrap();
        fs::write(
            docs_dir.join("graphics/trophies/FMRedux_Trophy_Pack/config.xml"),
            b"<record/>",
        )
        .unwrap();
        fs::write(
            game_dir.join("BepInEx/LogOutput.log"),
            "[Info   :   BepInEx] Loading [FM27 Turkish Broadcast Commentary (Yalcin Cetin + Nihat Kahveci) 5.4.0]\n[Info   :   BepInEx] Loading [FMRedux Broadcast UI (4K TV Yayin Paketi) 5.0.0]\n",
        )
        .unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        assert!(reconcile_preinstalled_fmredux_mods(&mut st));
        assert_eq!(st.installed_mods.len(), 4);
        let spiker = st
            .installed_mods
            .iter()
            .find(|m| m.id == "fmredux.turkce-spiker")
            .unwrap();
        assert_eq!(spiker.active_version, "5.4.0");
        let bui = st
            .installed_mods
            .iter()
            .find(|m| m.id == "fmredux.broadcast-ui")
            .unwrap();
        assert_eq!(bui.active_version, "5.0.0");

        let ext = crate::external_mods::scan_external_mods(&st);
        assert_eq!(ext.len(), 1);
        assert_eq!(ext[0].display_name, "ManualMod");

        // Toggling adopted Real Name Fix OFF and ON works cleanly
        set_mod_enabled_with_fm_check(&mut st, "fmredux.real-name-fix", false, false).unwrap();
        assert!(!game_dir
            .join("BepInEx/plugins/FMReduxRealNameFix/FMReduxRealNameFix.dll")
            .exists());
        set_mod_enabled_with_fm_check(&mut st, "fmredux.real-name-fix", true, false).unwrap();
        assert!(game_dir
            .join("BepInEx/plugins/FMReduxRealNameFix/FMReduxRealNameFix.dll")
            .exists());
    }

    #[test]
    fn supports_manual_fmf_bundle_and_wrapped_bepinex_zips() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        // 1) Single .fmf file -> inspects safe, installs to $docs/editor data/
        let fmf_file = tmp.path().join("Turkiye_Alt_Ligler.fmf");
        fs::write(&fmf_file, b"FMF_DATA").unwrap();
        let fmf_insp = inspect_local_mod_source(&fmf_file).unwrap();
        assert!(!fmf_insp.executes_code);
        assert!(!fmf_insp.verified);

        let (fmf_mod, _) = install_from_source_with_fm_check(&mut st, &fmf_file, true, false).unwrap();
        assert_eq!(fmf_mod.category, ModCategory::Data);
        assert!(docs_dir.join("editor data/Turkiye_Alt_Ligler.fmf").is_file());

        // 2) Single .bundle file -> inspects safe, installs to StreamingAssets/aa/StandaloneWindows64/
        let bundle_file = tmp.path().join("custom_hud.bundle");
        fs::write(&bundle_file, b"UNITYFS").unwrap();
        let bnd_insp = inspect_local_mod_source(&bundle_file).unwrap();
        assert!(!bnd_insp.executes_code);

        let (bnd_mod, _) = install_from_source_with_fm_check(&mut st, &bundle_file, true, false).unwrap();
        assert_eq!(bnd_mod.category, ModCategory::Skin);
        assert!(game_dir
            .join("fm_Data/StreamingAssets/aa/StandaloneWindows64/custom_hud.bundle")
            .is_file());

        // 3) Wrapped community .bundle zip (with wrapper folder) -> unwraps & routes cleanly
        let wrapped_bundle_zip = tmp.path().join("ScoreboardTheme.zip");
        {
            let f = File::create(&wrapped_bundle_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("ScoreboardTheme_v2/ui-panel.bundle", opts).unwrap();
            zw.write_all(b"BUNDLE_V2").unwrap();
            zw.finish().unwrap();
        }
        let wb_insp = inspect_local_mod_source(&wrapped_bundle_zip).unwrap();
        assert!(!wb_insp.executes_code);
        install_from_source_with_fm_check(&mut st, &wrapped_bundle_zip, true, false).unwrap();
        assert!(game_dir
            .join("fm_Data/StreamingAssets/aa/StandaloneWindows64/ui-panel.bundle")
            .is_file());

        // 4) Wrapped community BepInEx zip -> detects code execution & avoids double BepInEx nesting
        let wrapped_bep_zip = tmp.path().join("CommunityPlugin.zip");
        {
            let f = File::create(&wrapped_bep_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("SomeMod_v1/BepInEx/plugins/SomeMod/SomeMod.dll", opts)
                .unwrap();
            zw.write_all(b"MZ_FAKE_DLL").unwrap();
            zw.finish().unwrap();
        }
        let bep_insp = inspect_local_mod_source(&wrapped_bep_zip).unwrap();
        assert!(bep_insp.executes_code);
        assert!(!bep_insp.verified);

        let (bep_mod, _) =
            install_from_source_with_fm_check(&mut st, &wrapped_bep_zip, true, false).unwrap();
        assert_eq!(bep_mod.category, ModCategory::Plugin);
        assert!(game_dir
            .join("BepInEx/plugins/SomeMod/SomeMod.dll")
            .is_file());
        assert!(!game_dir
            .join("BepInEx/plugins/communityplugin")
            .exists());
    }

    #[test]
    fn uninstall_cleanup_unmounts_vfs_links_and_removes_library_safely() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(game_dir.join("BepInEx/plugins/TestMod")).unwrap();
        fs::create_dir_all(game_dir.join("BepInEx/plugins/UserOtherMod")).unwrap();
        fs::create_dir_all(lib_dir.join("packages/fmredux.test/1.0.0")).unwrap();

        let deployed_file = game_dir.join("BepInEx/plugins/TestMod/mod.dll");
        let user_other_file = game_dir.join("BepInEx/plugins/UserOtherMod/keep.dll");
        fs::write(&deployed_file, b"fmredux_mod").unwrap();
        fs::write(&user_other_file, b"user_keep").unwrap();

        let mut st = LauncherState::load_or_create(&game_dir, &lib_dir).unwrap();
        st.active_links.push(crate::state::DeployedLink {
            mod_id: "fmredux.test".into(),
            version: "1.0.0".into(),
            source_abs: lib_dir
                .join("packages/fmredux.test/1.0.0/mod.dll")
                .to_string_lossy()
                .to_string(),
            target_rel: "BepInEx/plugins/TestMod/mod.dll".into(),
            method: crate::state::LinkMethod::CopyFallback,
            backed_up_original: false,
        });
        st.save().unwrap();

        let removed = cleanup_all_for_uninstall(&lib_dir).unwrap();
        assert_eq!(removed, 1);
        assert!(!deployed_file.exists(), "FMRedux mod file must be unmounted");
        assert!(user_other_file.is_file(), "User's own non-FMRedux mod must stay untouched");
        assert!(!lib_dir.exists(), "FMReduxLibrary must be removed cleanly");
    }

    #[test]
    fn auto_save_backup_dedupes_rotates_to_5_and_restores_safely() {
        let tmp = tempdir().unwrap();
        let save_dir = tmp.path().join("games");
        let lib_dir = tmp.path().join("FMReduxLibrary");
        fs::create_dir_all(&save_dir).unwrap();
        fs::create_dir_all(&lib_dir).unwrap();

        let save_file = save_dir.join("Fenerbahce_2028.fm");
        fs::write(&save_file, b"VALID_CAREER_V1").unwrap();

        // 1) First backup succeeds
        let b1 = auto_backup_latest_save(&lib_dir, &[save_dir.clone()], 5)
            .unwrap()
            .expect("first backup should be created");
        assert_eq!(b1.career_name, "Fenerbahce_2028");

        // 2) Unchanged file is deduped (returns None)
        let dup = auto_backup_latest_save(&lib_dir, &[save_dir.clone()], 5).unwrap();
        assert!(dup.is_none(), "unchanged save must not create duplicate backup");

        // 3) 6 distinct save updates -> rotation keeps at most 5
        for i in 2..=7 {
            std::thread::sleep(std::time::Duration::from_millis(15));
            fs::write(&save_file, format!("VALID_CAREER_V{i}_PAYLOAD_{}", "x".repeat(i * 10))).unwrap();
            let b = auto_backup_latest_save(&lib_dir, &[save_dir.clone()], 5).unwrap();
            assert!(b.is_some());
        }
        let all = list_auto_save_backups(&lib_dir);
        assert_eq!(all.len(), 5, "rotation must keep only latest 5 backups");

        // 4) Corrupt live save, verify restore blocks when FM is running, then restores cleanly when closed
        fs::write(&save_file, b"CORRUPTED_ZERO").unwrap();
        assert!(restore_auto_save_backup(&lib_dir, &all[0].id, true).is_err());

        let msg = restore_auto_save_backup(&lib_dir, &all[0].id, false).unwrap();
        assert!(msg.contains("Fenerbahce_2028"));
        let restored = fs::read_to_string(&save_file).unwrap();
        assert!(restored.starts_with("VALID_CAREER_V7"));
        assert!(save_dir.join("Fenerbahce_2028.fm.before_restore.bak").is_file());
    }

    #[test]
    fn graphics_pack_installs_and_auto_links_fm24_without_fm27_game_dir() {
        let tmp = tempdir().unwrap();
        let lib_dir = tmp.path().join("FMReduxLibrary");
        let docs27 = tmp.path().join("DocsFM27");
        let docs24 = tmp.path().join("DocsFM24");
        fs::create_dir_all(&docs24).unwrap();

        let mut st = LauncherState::new_default(Path::new(""), &lib_dir);
        st.game_dir.clear();
        st.user_docs_dir = Some(docs27.to_string_lossy().to_string());
        st.fm_targets = vec![
            crate::state::FmTarget {
                id: "fm27".into(),
                label: "FM27".into(),
                docs_dir: docs27.to_string_lossy().to_string(),
                detected: false,
            },
            crate::state::FmTarget {
                id: "fm24".into(),
                label: "FM24".into(),
                docs_dir: docs24.to_string_lossy().to_string(),
                detected: true,
            },
        ];

        // 1) Graphics pack ($docs/ only) installs cleanly without FM27 and auto-links to FM24!
        let src_gfx = tmp.path().join("src_trophies");
        fs::create_dir_all(src_gfx.join("content")).unwrap();
        let cfg_path = src_gfx.join("content/config.xml");
        fs::write(&cfg_path, b"<record/>").unwrap();
        let cfg_sha = sha256_file(&cfg_path).unwrap();
        fs::write(
            src_gfx.join("fmredux.json"),
            format!(
                r#"{{
              "schema": 1,
              "id": "fmredux.world-trophy-pack",
              "name": "World Trophy Pack",
              "version": "1.0.0",
              "author": "FMRedux",
              "category": "logopack",
              "game": {{ "fm": "27" }},
              "install": [{{ "from": "content", "to": "$docs/graphics/trophies/FMRedux_Trophy_Pack" }}],
              "license": "Proprietary",
              "access": "public",
              "executesCode": false,
              "files": [{{ "path": "content/config.xml", "sha256": "{cfg_sha}", "size": 9 }}]
            }}"#
            ),
        )
        .unwrap();

        let (installed, _toggle) = install_from_source_with_fm_check(&mut st, &src_gfx, true, false)
            .expect("graphics pack must install without FM27 game_dir");
        assert!(installed.multi_fm_graphics);
        assert!(
            installed.enabled_targets.iter().any(|t| t == "fm24"),
            "FM24 target must be auto-enabled when FM27 is absent"
        );
        assert!(
            docs24
                .join("graphics/trophies/FMRedux_Trophy_Pack/config.xml")
                .is_file(),
            "FM24 graphics junction must expose config.xml"
        );

        // 2) FM27-only BepInEx mod must still reject when game_dir is empty
        let src_bep = tmp.path().join("src_spiker");
        fs::create_dir_all(src_bep.join("payload")).unwrap();
        let dll_path = src_bep.join("payload/test.dll");
        fs::write(&dll_path, b"DLL").unwrap();
        let dll_sha = sha256_file(&dll_path).unwrap();
        fs::write(
            src_bep.join("fmredux.json"),
            format!(
                r#"{{
              "schema": 1,
              "id": "fmredux.test-bepinex",
              "name": "Test BepInEx Mod",
              "version": "1.0.0",
              "author": "FMRedux",
              "category": "plugin",
              "game": {{ "fm": "27" }},
              "install": [{{ "from": "payload/test.dll", "to": "BepInEx/plugins/Test/test.dll" }}],
              "license": "Proprietary",
              "access": "public",
              "executesCode": true,
              "files": [{{ "path": "payload/test.dll", "sha256": "{dll_sha}", "size": 3 }}]
            }}"#
            ),
        )
        .unwrap();

        let err = install_from_source_with_fm_check(&mut st, &src_bep, true, false)
            .expect_err("BepInEx mod must require FM27 game_dir");
        assert!(err.contains("FM27"), "error should mention FM27: {err}");
    }

    #[test]
    fn compute_throttle_sleep_ms_paces_free_tier_and_skips_fast_tier() {
        let two_mb = FREE_DOWNLOAD_LIMIT_BYTES_PER_SEC;
        assert_eq!(compute_throttle_sleep_ms(two_mb * 4, 500, None), 0);
        assert_eq!(compute_throttle_sleep_ms(two_mb * 2, 1000, Some(two_mb)), 1000);
        assert_eq!(compute_throttle_sleep_ms(two_mb, 1500, Some(two_mb)), 0);
    }

    #[test]
    fn rejects_mismatched_manifest_id_before_mutating_installed_mods() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&lib).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);

        // Seed existing spiker mod at v7.0.1-beta.1
        st.installed_mods.push(InstalledMod {
            id: "fmredux.turkce-spiker".into(),
            name: "FM27 Türkçe Canlı Spiker".into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            active_version: "7.0.1-beta.1".into(),
            versions: vec![],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec!["fm27".into()],
        });

        // Build a malicious/mis-signed package claiming id=fmredux.turkce-spiker v4.6.0
        let bad_dir = tmp.path().join("bad_bui");
        fs::create_dir_all(&bad_dir).unwrap();
        let dll = bad_dir.join("FMReduxBroadcastUI.dll");
        fs::write(&dll, b"DUMMY_DLL").unwrap();
        let dll_sha = sha256_file(&dll).unwrap();
        fs::write(
            bad_dir.join("fmredux.json"),
            format!(
                r#"{{
              "schema": 1,
              "id": "fmredux.turkce-spiker",
              "name": "Wrong Manifest",
              "version": "4.6.0",
              "author": "FMRedux",
              "category": "plugin",
              "game": {{ "fm": "27" }},
              "install": [{{ "from": "", "to": "BepInEx/plugins/FM27TurkishCommentary/" }}],
              "license": "Proprietary",
              "access": "public",
              "executesCode": true,
              "files": [{{ "path": "FMReduxBroadcastUI.dll", "sha256": "{dll_sha}", "size": 9 }}]
            }}"#
            ),
        )
        .unwrap();

        let err = install_from_source_with_expected_id(
            &mut st,
            &bad_dir,
            false,
            false,
            None,
            Some("fmredux.broadcast-ui"),
        )
        .expect_err("Mismatched manifest ID must be rejected");
        assert!(err.contains("uyuşmazlığı"), "unexpected err: {err}");
        assert_eq!(st.installed_mods.len(), 1);
        assert_eq!(st.installed_mods[0].active_version, "7.0.1-beta.1");
    }

    #[test]
    fn verifies_repacked_broadcast_ui_beta5_zip_if_present() {
        let zip_path = Path::new(r"D:\FMRedux\releases\FMRedux_Broadcast_UI_v5.4.0-beta.5_FM27.zip");
        if !zip_path.is_file() {
            return;
        }
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&lib).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);

        let (installed, _) = install_from_source_with_expected_id(
            &mut st,
            zip_path,
            false,
            false,
            None,
            Some("fmredux.broadcast-ui"),
        )
        .expect("Repacked Broadcast UI v5.4.0-beta.5 must install cleanly");
        assert_eq!(installed.id, "fmredux.broadcast-ui");
        assert_eq!(installed.active_version, "5.4.0-beta.5");
        assert_eq!(installed.versions[0].trust, TrustLevel::Verified);
        assert_eq!(
            installed.versions[0].manifest.install[0].to,
            "BepInEx/plugins/FMReduxBroadcastUI/"
        );
    }

    #[test]
    fn modular_scoreboard_slug_aliases_match() {
        for alias in [
            "moduler-superlig-skorbord",
            "modular-scoreboard",
            "moduler-skorbord",
            "fmredux-modular-scoreboard",
            "superlig-skorbord",
            "modular-superlig-scoreboard",
        ] {
            assert!(
                matches_builtin_slug("moduler-superlig-skorbord", alias),
                "matches_builtin_slug failed for {alias}"
            );
            assert!(
                remote_slug_matches_mod_id("fmredux.modular-scoreboard", alias),
                "remote_slug_matches_mod_id failed for {alias}"
            );
        }
        assert!(!remote_slug_matches_mod_id("fmredux.turkce-spiker", "modular-scoreboard"));
        assert!(!matches_builtin_slug("tv-yayin-paketi", "modular-scoreboard"));
    }

    #[test]
    fn satisfies_mod_version_req_handles_prerelease_and_stable() {
        assert!(satisfies_mod_version_req("5.4.0-beta.6", Some(">=5.4.0-beta.6")));
        assert!(satisfies_mod_version_req("5.4.0-beta.7", Some(">=5.4.0-beta.6")));
        assert!(satisfies_mod_version_req("5.4.0", Some(">=5.4.0-beta.6")));
        assert!(!satisfies_mod_version_req("5.4.0-beta.5", Some(">=5.4.0-beta.6")));
        assert!(!satisfies_mod_version_req("5.3.9", Some(">=5.4.0-beta.6")));
        assert!(satisfies_mod_version_req("1.0.0", None));
        assert!(satisfies_mod_version_req("1.0.0", Some("*")));
    }

    #[test]
    fn enabling_mod_auto_enables_installed_dependency_and_disabling_dependency_auto_disables_dependent() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&lib).unwrap();
        let mut st = LauncherState::new_default(&game, &lib);

        let bui_pkg = lib.join("packages/fmredux.broadcast-ui/5.4.0-beta.6");
        let msb_pkg = lib.join("packages/fmredux.modular-scoreboard/1.0.0-beta.1");
        fs::create_dir_all(&bui_pkg).unwrap();
        fs::create_dir_all(&msb_pkg).unwrap();
        fs::write(bui_pkg.join("FMReduxBroadcastUI.dll"), b"bui").unwrap();
        fs::write(msb_pkg.join("FMReduxModularScoreboard.dll"), b"msb").unwrap();

        let make_ver = |id: &str, name: &str, ver: &str, dir: &Path, dll: &str, deps: Vec<crate::manifest::ModDep>| {
            InstalledModVersion {
                version: ver.into(),
                package_dir: dir.to_string_lossy().to_string(),
                manifest: ModManifest {
                    schema: 1,
                    id: id.into(),
                    name: name.into(),
                    summary: None,
                    version: ver.into(),
                    author: "FMRedux".into(),
                    category: ModCategory::Ui,
                    game: GameCompat {
                        fm: "27".into(),
                        build_min: None,
                        build_max: None,
                    },
                    install: vec![InstallRule {
                        from: "".into(),
                        to: format!("BepInEx/plugins/{}/", dll.trim_end_matches(".dll")),
                        overwrite: OverwriteMode::Always,
                    }],
                    requires: ModRequires {
                        bepinex: Some(">=6.0.0-be.738".into()),
                        mods: deps,
                    },
                    conflicts: vec![],
                    config_file: None,
                    config_schema: None,
                    license: "Proprietary".into(),
                    access: AccessTier::Public,
                    contains_licensed_assets: false,
                    executes_code: true,
                    support_url: None,
                    homepage_url: None,
                    changelog: None,
                    files: vec![ManifestFile {
                        path: dll.into(),
                        sha256: "0".repeat(64),
                        size: 3,
                    }],
                    signature: None,
                },
                trust: TrustLevel::Verified,
                installed_at: "now".into(),
            }
        };

        st.installed_mods.push(InstalledMod {
            id: "fmredux.broadcast-ui".into(),
            name: "FMRedux TV Yayın Paketi".into(),
            author: "FMRedux".into(),
            category: ModCategory::Ui,
            active_version: "5.4.0-beta.6".into(),
            versions: vec![make_ver(
                "fmredux.broadcast-ui",
                "FMRedux TV Yayın Paketi",
                "5.4.0-beta.6",
                &bui_pkg,
                "FMReduxBroadcastUI.dll",
                vec![],
            )],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec![],
        });
        st.installed_mods.push(InstalledMod {
            id: "fmredux.modular-scoreboard".into(),
            name: "FMRedux Modüler Süper Lig Skorbord".into(),
            author: "FMRedux".into(),
            category: ModCategory::Ui,
            active_version: "1.0.0-beta.1".into(),
            versions: vec![make_ver(
                "fmredux.modular-scoreboard",
                "FMRedux Modüler Süper Lig Skorbord",
                "1.0.0-beta.1",
                &msb_pkg,
                "FMReduxModularScoreboard.dll",
                vec![crate::manifest::ModDep {
                    id: "fmredux.broadcast-ui".into(),
                    version: Some(">=5.4.0-beta.6".into()),
                }],
            )],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec![],
        });

        let res_on =
            set_mod_enabled_with_fm_check(&mut st, "fmredux.modular-scoreboard", true, false)
                .unwrap();
        assert!(res_on.enabled);
        let enabled_after_on = st.active_profile().unwrap().enabled_mods.clone();
        assert!(enabled_after_on.contains(&"fmredux.modular-scoreboard".to_string()));
        assert!(enabled_after_on.contains(&"fmredux.broadcast-ui".to_string()));

        let res_off =
            set_mod_enabled_with_fm_check(&mut st, "fmredux.broadcast-ui", false, false).unwrap();
        assert!(!res_off.enabled);
        assert_eq!(
            res_off.auto_disabled_mod.as_deref(),
            Some("FMRedux Modüler Süper Lig Skorbord")
        );
        let enabled_after_off = st.active_profile().unwrap().enabled_mods.clone();
        assert!(!enabled_after_off.contains(&"fmredux.broadcast-ui".to_string()));
        assert!(!enabled_after_off.contains(&"fmredux.modular-scoreboard".to_string()));
    }

    #[test]
    fn enforces_mutual_exclusion_between_turkish_and_english_commentary() {
        let tmp = tempdir().unwrap();
        let game = tmp.path().join("FM27");
        let lib = tmp.path().join("Lib");
        let tr_pkg = lib.join("packages/fmredux.turkce-spiker/7.0.0");
        let en_pkg = lib.join("packages/fmredux.english-commentary/1.0.0");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&tr_pkg).unwrap();
        fs::create_dir_all(&en_pkg).unwrap();
        fs::write(tr_pkg.join("FM27TurkishCommentary.dll"), b"tr").unwrap();
        fs::write(en_pkg.join("FM27TurkishCommentary.dll"), b"en").unwrap();

        let mk_ver = |id: &str, name: &str, ver: &str, pkg: &Path| InstalledModVersion {
            version: ver.into(),
            package_dir: pkg.to_string_lossy().to_string(),
            manifest: ModManifest {
                schema: 1,
                id: id.into(),
                name: name.into(),
                summary: None,
                version: ver.into(),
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
                    from: "FM27TurkishCommentary.dll".into(),
                    to: "BepInEx/plugins/FM27TurkishCommentary/FM27TurkishCommentary.dll".into(),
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
                files: vec![],
                signature: None,
            },
            trust: TrustLevel::Verified,
            installed_at: "now".into(),
        };

        let mut st = LauncherState::new_default(&game, &lib);
        st.installed_mods.push(InstalledMod {
            id: "fmredux.turkce-spiker".into(),
            name: "Türkçe Spiker".into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            active_version: "7.0.0".into(),
            versions: vec![mk_ver("fmredux.turkce-spiker", "Türkçe Spiker", "7.0.0", &tr_pkg)],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec![],
        });
        st.installed_mods.push(InstalledMod {
            id: "fmredux.english-commentary".into(),
            name: "English Commentary".into(),
            author: "FMRedux".into(),
            category: ModCategory::Plugin,
            active_version: "1.0.0".into(),
            versions: vec![mk_ver("fmredux.english-commentary", "English Commentary", "1.0.0", &en_pkg)],
            auto_update: true,
            support_url: None,
            multi_fm_graphics: false,
            enabled_targets: vec![],
        });

        let r1 = set_mod_enabled_with_fm_check(&mut st, "fmredux.turkce-spiker", true, false).unwrap();
        assert!(r1.enabled);
        assert_eq!(st.active_profile().unwrap().enabled_mods, vec!["fmredux.turkce-spiker"]);

        let r2 = set_mod_enabled_with_fm_check(&mut st, "fmredux.english-commentary", true, false).unwrap();
        assert!(r2.enabled);
        assert_eq!(r2.auto_disabled_mod.as_deref(), Some("Türkçe Spiker"));
        assert_eq!(st.active_profile().unwrap().enabled_mods, vec!["fmredux.english-commentary"]);
    }
}
