use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::state::LauncherState;

const MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;
const PORTRAIT_CANVAS_SIZE: u32 = 512;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerPhotoConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub custom_name: String,
    #[serde(default = "default_photo_file")]
    pub custom_photo_file: String,
    #[serde(default = "default_true")]
    pub show_photo_on_manager_cards: bool,
    #[serde(default = "default_true")]
    pub sync_game_faces: bool,
    #[serde(default)]
    pub manager_uid: u32,
}

fn default_true() -> bool {
    true
}
fn default_mode() -> String {
    "auto_3d".to_string()
}
fn default_photo_file() -> String {
    "manager_photo.png".to_string()
}

impl Default for ManagerPhotoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: "auto_3d".to_string(),
            custom_name: String::new(),
            custom_photo_file: "manager_photo.png".to_string(),
            show_photo_on_manager_cards: true,
            sync_game_faces: true,
            manager_uid: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DetectedManagerMeta {
    #[serde(default)]
    pub manager_uid: u32,
    #[serde(default)]
    pub manager_name: String,
    #[serde(default)]
    pub club_name: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerPhotoState {
    pub has_photo: bool,
    pub enabled: bool,
    pub custom_name: String,
    pub sync_game_faces: bool,
    pub manual_uid: u32,
    pub detected_uid: u32,
    pub detected_name: String,
    pub detected_club: String,
    pub effective_uid: u32,
    pub game_face_synced: bool,
    pub photo_data_url: Option<String>,
    pub photo_path: Option<String>,
    pub game_dir_configured: bool,
}

fn shared_dir(state: &LauncherState) -> Option<PathBuf> {
    let g = state.game_dir.trim();
    if g.is_empty() {
        return None;
    }
    Some(Path::new(g).join("BepInEx").join("config").join("FMRedux"))
}

fn legacy_plugin_photo_dir(state: &LauncherState) -> Option<PathBuf> {
    let g = state.game_dir.trim();
    if g.is_empty() {
        return None;
    }
    let plugin_root = Path::new(g)
        .join("BepInEx")
        .join("plugins")
        .join("FMReduxBroadcastUI");
    if plugin_root.exists() {
        Some(plugin_root.join("menajer_foto"))
    } else {
        None
    }
}

fn game_face_dir(state: &LauncherState) -> PathBuf {
    state
        .effective_fm_docs_dir()
        .join("graphics")
        .join("faces")
        .join("FMRedux_Manager")
}

fn read_config(dir: &Path) -> ManagerPhotoConfig {
    let p = dir.join("manager_config.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(cfg) = serde_json::from_str::<ManagerPhotoConfig>(&raw) {
            return cfg;
        }
    }
    ManagerPhotoConfig::default()
}

fn read_detected(dir: &Path) -> DetectedManagerMeta {
    let p = dir.join("detected_manager.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(meta) = serde_json::from_str::<DetectedManagerMeta>(&raw) {
            return meta;
        }
    }
    DetectedManagerMeta::default()
}

fn write_config_files(state: &LauncherState, cfg: &ManagerPhotoConfig) -> Result<(), String> {
    let dir = shared_dir(state).ok_or_else(|| "Önce Ayarlar'dan FM27 oyun klasörünü seçin.".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(dir.join("manager_config.json"), &json)
        .map_err(|e| format!("manager_config.json yazılamadı: {}", e))?;

    // Legacy mirror for older Broadcast UI DLLs
    if let Some(leg_dir) = legacy_plugin_photo_dir(state) {
        if fs::create_dir_all(&leg_dir).is_ok() {
            let mut leg_cfg = cfg.clone();
            leg_cfg.custom_photo_file = "menajer.png".to_string();
            if let Ok(leg_json) = serde_json::to_string_pretty(&leg_cfg) {
                let _ = fs::write(leg_dir.join("menajer_config.json"), leg_json);
            }
        }
    }
    Ok(())
}

fn sync_game_faces_folder(
    state: &LauncherState,
    cfg: &ManagerPhotoConfig,
    photo_path: &Path,
    effective_uid: u32,
) -> Result<bool, String> {
    let fdir = game_face_dir(state);
    if !cfg.enabled || !cfg.sync_game_faces || effective_uid == 0 || !photo_path.exists() {
        if fdir.exists() {
            let _ = fs::remove_file(fdir.join("config.xml"));
            let _ = fs::remove_file(fdir.join("menajer.png"));
        }
        return Ok(false);
    }

    fs::create_dir_all(&fdir).map_err(|e| format!("FM27 faces klasörü oluşturulamadı: {}", e))?;
    fs::copy(photo_path, fdir.join("menajer.png"))
        .map_err(|e| format!("FM27 menajer.png kopyalanamadı: {}", e))?;

    let xml = format!(
        "<record>\n  <boolean id=\"preload\" value=\"false\"/>\n  <boolean id=\"amap\" value=\"false\"/>\n  <list id=\"maps\">\n    <record from=\"menajer\" to=\"graphics/pictures/person/{}/portrait\"/>\n  </list>\n</record>\n",
        effective_uid
    );
    fs::write(fdir.join("config.xml"), xml)
        .map_err(|e| format!("FM27 faces config.xml yazılamadı: {}", e))?;
    Ok(true)
}

pub fn get_state(state: &LauncherState) -> ManagerPhotoState {
    let Some(dir) = shared_dir(state) else {
        return ManagerPhotoState {
            has_photo: false,
            enabled: false,
            custom_name: String::new(),
            sync_game_faces: true,
            manual_uid: 0,
            detected_uid: 0,
            detected_name: String::new(),
            detected_club: String::new(),
            effective_uid: 0,
            game_face_synced: false,
            photo_data_url: None,
            photo_path: None,
            game_dir_configured: false,
        };
    };

    let cfg = read_config(&dir);
    let detected = read_detected(&dir);
    let photo_path = dir.join("manager_photo.png");
    let has_photo = photo_path.is_file();
    let effective_uid = if cfg.manager_uid > 0 {
        cfg.manager_uid
    } else {
        detected.manager_uid
    };
    let game_face_synced = game_face_dir(state).join("config.xml").is_file()
        && game_face_dir(state).join("menajer.png").is_file();

    let photo_data_url = if has_photo {
        fs::read(&photo_path)
            .ok()
            .map(|bytes| format!("data:image/png;base64,{}", B64.encode(bytes)))
    } else {
        None
    };

    ManagerPhotoState {
        has_photo,
        enabled: cfg.enabled && has_photo,
        custom_name: cfg.custom_name,
        sync_game_faces: cfg.sync_game_faces,
        manual_uid: cfg.manager_uid,
        detected_uid: detected.manager_uid,
        detected_name: detected.manager_name,
        detected_club: detected.club_name,
        effective_uid,
        game_face_synced,
        photo_data_url,
        photo_path: if has_photo {
            Some(photo_path.to_string_lossy().to_string())
        } else {
            None
        },
        game_dir_configured: true,
    }
}

fn normalize_portrait_to_square(img: DynamicImage) -> RgbaImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return RgbaImage::from_pixel(PORTRAIT_CANVAS_SIZE, PORTRAIT_CANVAS_SIZE, Rgba([0, 0, 0, 0]));
    }

    // Check corners and sampled pixels for alpha transparency (cut-out PNG detection)
    let corner_transparent = [
        (0, 0),
        (w - 1, 0),
        (0, h - 1),
        (w - 1, h - 1),
    ]
    .iter()
    .any(|&(x, y)| rgba.get_pixel(x, y)[3] < 240);

    if corner_transparent {
        // Cut-out portrait: preserve aspect ratio, fit inside 512x512, anchor bottom-center
        let resized = img.resize(PORTRAIT_CANVAS_SIZE, PORTRAIT_CANVAS_SIZE, FilterType::Lanczos3).to_rgba8();
        let (rw, rh) = resized.dimensions();
        let mut canvas = RgbaImage::from_pixel(PORTRAIT_CANVAS_SIZE, PORTRAIT_CANVAS_SIZE, Rgba([0, 0, 0, 0]));
        let offset_x = ((PORTRAIT_CANVAS_SIZE - rw) / 2) as i64;
        let offset_y = (PORTRAIT_CANVAS_SIZE - rh) as i64;
        imageops::overlay(&mut canvas, &resized, offset_x, offset_y);
        canvas
    } else {
        // Opaque photo (JPG/PNG): square crop biased toward upper-center (face framing)
        let side = w.min(h);
        let crop_x = (w - side) / 2;
        let crop_y = ((h - side) as f32 * 0.18).round() as u32;
        let cropped = img.crop_imm(crop_x, crop_y.min(h - side), side, side);
        cropped
            .resize_exact(PORTRAIT_CANVAS_SIZE, PORTRAIT_CANVAS_SIZE, FilterType::Lanczos3)
            .to_rgba8()
    }
}

pub fn upload_photo(state: &LauncherState, source_path: &str) -> Result<ManagerPhotoState, String> {
    let dir = shared_dir(state)
        .ok_or_else(|| "Önce Ayarlar'dan FM27 oyun klasörünü seçin.".to_string())?;
    let src = Path::new(source_path.trim());
    if !src.is_file() {
        return Err("Seçilen görsel dosyası bulunamadı.".into());
    }
    let meta = fs::metadata(src).map_err(|e| format!("Dosya okunamadı: {}", e))?;
    if meta.len() > MAX_UPLOAD_BYTES {
        return Err("Görsel 25 MB'dan büyük olamaz.".into());
    }

    let img = image::open(src)
        .map_err(|e| format!("Görsel açılamadı (PNG, JPG veya WebP seçin): {}", e))?;
    let squared = normalize_portrait_to_square(img);

    fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
    let dest = dir.join("manager_photo.png");
    squared
        .save_with_format(&dest, image::ImageFormat::Png)
        .map_err(|e| format!("PNG kaydedilemedi: {}", e))?;

    if let Some(leg_dir) = legacy_plugin_photo_dir(state) {
        if fs::create_dir_all(&leg_dir).is_ok() {
            let _ = fs::copy(&dest, leg_dir.join("menajer.png"));
        }
    }

    let mut cfg = read_config(&dir);
    cfg.enabled = true;
    cfg.mode = "custom_file".to_string();
    cfg.custom_photo_file = "manager_photo.png".to_string();
    cfg.show_photo_on_manager_cards = true;
    write_config_files(state, &cfg)?;

    let detected = read_detected(&dir);
    let effective_uid = if cfg.manager_uid > 0 {
        cfg.manager_uid
    } else {
        detected.manager_uid
    };
    let _ = sync_game_faces_folder(state, &cfg, &dest, effective_uid);

    Ok(get_state(state))
}

pub fn save_settings(
    state: &LauncherState,
    enabled: bool,
    custom_name: String,
    sync_game_faces: bool,
    manual_uid: u32,
) -> Result<ManagerPhotoState, String> {
    let dir = shared_dir(state)
        .ok_or_else(|| "Önce Ayarlar'dan FM27 oyun klasörünü seçin.".to_string())?;
    let photo_path = dir.join("manager_photo.png");

    let mut cfg = read_config(&dir);
    cfg.enabled = enabled;
    cfg.mode = if enabled && photo_path.is_file() {
        "custom_file".to_string()
    } else {
        "auto_3d".to_string()
    };
    cfg.custom_name = custom_name.trim().chars().take(60).collect();
    cfg.show_photo_on_manager_cards = enabled;
    cfg.sync_game_faces = sync_game_faces;
    cfg.manager_uid = manual_uid;
    write_config_files(state, &cfg)?;

    let detected = read_detected(&dir);
    let effective_uid = if cfg.manager_uid > 0 {
        cfg.manager_uid
    } else {
        detected.manager_uid
    };
    let _ = sync_game_faces_folder(state, &cfg, &photo_path, effective_uid);

    Ok(get_state(state))
}

pub fn remove_photo(state: &LauncherState) -> Result<ManagerPhotoState, String> {
    let dir = shared_dir(state)
        .ok_or_else(|| "Önce Ayarlar'dan FM27 oyun klasörünü seçin.".to_string())?;
    let photo_path = dir.join("manager_photo.png");
    if photo_path.exists() {
        let _ = fs::remove_file(&photo_path);
    }
    if let Some(leg_dir) = legacy_plugin_photo_dir(state) {
        let _ = fs::remove_file(leg_dir.join("menajer.png"));
    }

    let mut cfg = read_config(&dir);
    cfg.enabled = false;
    cfg.mode = "auto_3d".to_string();
    cfg.show_photo_on_manager_cards = false;
    write_config_files(state, &cfg)?;

    let fdir = game_face_dir(state);
    if fdir.exists() {
        let _ = fs::remove_file(fdir.join("config.xml"));
        let _ = fs::remove_file(fdir.join("menajer.png"));
    }

    Ok(get_state(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn upload_transparent_and_opaque_photos_and_sync_faces() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("FM27");
        let lib_dir = tmp.path().join("Lib");
        let docs_dir = tmp.path().join("FM27Docs");
        fs::create_dir_all(game_dir.join("BepInEx").join("plugins").join("FMReduxBroadcastUI")).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let mut st = LauncherState::new_default(&game_dir, &lib_dir);
        st.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        // Simulate Broadcast UI having detected the career manager UID
        let shared = shared_dir(&st).unwrap();
        fs::create_dir_all(&shared).unwrap();
        fs::write(
            shared.join("detected_manager.json"),
            r#"{"managerUid":2002042100,"managerName":"Alex Manager","clubName":"FENERBAHÇE"}"#,
        )
        .unwrap();

        // 1) Upload a tall transparent cut-out PNG (300x600)
        let cutout_path = tmp.path().join("cutout.png");
        let mut cutout = RgbaImage::from_pixel(300, 600, Rgba([0, 0, 0, 0]));
        for y in 100..600 {
            for x in 50..250 {
                cutout.put_pixel(x, y, Rgba([240, 30, 45, 255]));
            }
        }
        cutout.save_with_format(&cutout_path, image::ImageFormat::Png).unwrap();

        let res = upload_photo(&st, cutout_path.to_str().unwrap()).unwrap();
        assert!(res.has_photo);
        assert!(res.enabled);
        assert_eq!(res.effective_uid, 2002042100);
        assert!(res.game_face_synced);
        assert!(res.photo_data_url.as_deref().unwrap().starts_with("data:image/png;base64,"));

        // Output must be normalized 512x512 preserving top-left transparency
        let saved_img = image::open(shared.join("manager_photo.png")).unwrap().to_rgba8();
        assert_eq!(saved_img.dimensions(), (512, 512));
        assert_eq!(saved_img.get_pixel(0, 0)[3], 0);

        // Legacy mirror + FM27 graphics/faces config.xml must exist
        assert!(game_dir
            .join("BepInEx/plugins/FMReduxBroadcastUI/menajer_foto/menajer.png")
            .is_file());
        let xml = fs::read_to_string(docs_dir.join("graphics/faces/FMRedux_Manager/config.xml")).unwrap();
        assert!(xml.contains("graphics/pictures/person/2002042100/portrait"));

        // 2) Upload a wide opaque JPG (800x400) -> 512x512 opaque square crop
        let jpg_path = tmp.path().join("selfie.jpg");
        let opaque = RgbaImage::from_pixel(800, 400, Rgba([30, 60, 120, 255]));
        DynamicImage::ImageRgba8(opaque)
            .to_rgb8()
            .save_with_format(&jpg_path, image::ImageFormat::Jpeg)
            .unwrap();
        let res2 = upload_photo(&st, jpg_path.to_str().unwrap()).unwrap();
        assert!(res2.has_photo);
        let saved_jpg = image::open(shared.join("manager_photo.png")).unwrap().to_rgba8();
        assert_eq!(saved_jpg.dimensions(), (512, 512));
        assert_eq!(saved_jpg.get_pixel(0, 0)[3], 255);

        // 3) Save settings with manual UID + custom name, then remove photo
        let res3 = save_settings(&st, true, "  Hoca  ".into(), true, 99887766).unwrap();
        assert_eq!(res3.custom_name, "Hoca");
        assert_eq!(res3.effective_uid, 99887766);
        let xml2 = fs::read_to_string(docs_dir.join("graphics/faces/FMRedux_Manager/config.xml")).unwrap();
        assert!(xml2.contains("graphics/pictures/person/99887766/portrait"));

        let res4 = remove_photo(&st).unwrap();
        assert!(!res4.has_photo);
        assert!(!res4.enabled);
        assert!(!res4.game_face_synced);
        assert!(!docs_dir.join("graphics/faces/FMRedux_Manager/config.xml").exists());
    }
}
