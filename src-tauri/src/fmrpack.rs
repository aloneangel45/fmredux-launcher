use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{BufWriter, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use color_quant::NeuQuant;
use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::manifest::{
    AccessTier, GameCompat, InstallRule, ModCategory, ModManifest, ModRequires, OverwriteMode,
    normalize_rel_slashes, validate_rel_no_traversal,
};

pub const FMRPACK_MANIFEST_NAME: &str = "fmrpack_manifest.json";
const CHUNK_SIZE: usize = 1500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FmrPackManifest {
    pub schema: u32,
    pub id: String,
    #[serde(rename = "type")]
    pub pack_type: String, // "logos" | "kits_2d" | "kits_3d" | "faces"
    #[serde(default = "default_edition")]
    pub edition: String, // "full" | "lite"
    pub version: String,
    pub target_dir: String, // e.g. "graphics/logos/FMRedux_Logos"
    #[serde(default)]
    pub generate_small_icons: bool,
    #[serde(default = "default_small_icon_size")]
    pub small_icon_size: u32,
    #[serde(default = "default_output_format")]
    pub output_format: String, // "png8"
    #[serde(default = "default_png8_colors")]
    pub png8_colors: usize,
    #[serde(default)]
    pub image_count: usize,
    #[serde(default)]
    pub raw_bytes: u64,
    #[serde(default)]
    pub pack_bytes: u64,
    #[serde(default)]
    pub created_at: String,
}

fn default_edition() -> String {
    "full".into()
}
fn default_small_icon_size() -> u32 {
    20
}
fn default_output_format() -> String {
    "png8".into()
}
fn default_png8_colors() -> usize {
    256
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FmrPackUnpackReport {
    pub manifest: FmrPackManifest,
    pub decoded_images: usize,
    pub small_icons_generated: usize,
    pub skipped_errors: usize,
    pub output_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FmrPackPatchReport {
    pub manifest: FmrPackManifest,
    pub decoded_images: usize,
    pub small_icons_generated: usize,
    pub deleted_entries: usize,
    pub total_config_records: usize,
    pub skipped_errors: usize,
    pub output_bytes: u64,
}

pub fn is_fmrpack_archive(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "fmrpack" {
        return true;
    }
    if ext == "zip" {
        if let Ok(file) = File::open(path) {
            if let Ok(mut archive) = ZipArchive::new(file) {
                return archive.by_name(FMRPACK_MANIFEST_NAME).is_ok();
            }
        }
    }
    false
}

pub fn inspect_fmrpack(path: &Path) -> Result<FmrPackManifest, String> {
    let file = File::open(path).map_err(|e| format!("fmrpack açılamadı: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("fmrpack ZIP okunamadı: {e}"))?;
    let mut entry = archive
        .by_name(FMRPACK_MANIFEST_NAME)
        .map_err(|_| "fmrpack_manifest.json bulunamadı".to_string())?;
    let mut raw = String::new();
    entry
        .read_to_string(&mut raw)
        .map_err(|e| format!("fmrpack_manifest.json okunamadı: {e}"))?;
    let m: FmrPackManifest =
        serde_json::from_str(&raw).map_err(|e| format!("fmrpack_manifest.json geçersiz: {e}"))?;
    if m.schema != 1 {
        return Err(format!("Desteklenmeyen fmrpack şeması: {}", m.schema));
    }
    Ok(m)
}

/// Encode RGBA8 pixels into a compact 8-bit indexed PNG (PLTE + tRNS alpha chunk).
/// Preserves smooth alpha transparency and matches FM27's native PNG loader.
pub fn encode_rgba_to_png8(
    width: u32,
    height: u32,
    rgba: &[u8],
    colors: usize,
    dst: &Path,
) -> Result<u64, String> {
    let n_colors = colors.clamp(16, 256);
    // NeuQuant samplefac=10 gives excellent quality at ~4x speed
    let samplefac = if (width * height) <= 1024 { 1 } else { 10 };
    let nq = NeuQuant::new(samplefac, n_colors, rgba);
    let palette_rgba = nq.color_map_rgba();

    let mut rgb_palette = Vec::with_capacity(n_colors * 3);
    let mut alpha_trns = Vec::with_capacity(n_colors);
    let mut has_transparency = false;
    for chunk in palette_rgba.chunks_exact(4) {
        rgb_palette.push(chunk[0]);
        rgb_palette.push(chunk[1]);
        rgb_palette.push(chunk[2]);
        alpha_trns.push(chunk[3]);
        if chunk[3] < 255 {
            has_transparency = true;
        }
    }

    let pixel_count = (width as usize) * (height as usize);
    let mut indexed = Vec::with_capacity(pixel_count);
    for px in rgba.chunks_exact(4) {
        indexed.push(nq.index_of(px) as u8);
    }

    let file = File::create(dst).map_err(|e| format!("PNG yazılamadı {:?}: {e}", dst))?;
    let mut writer = BufWriter::with_capacity(32 * 1024, file);
    {
        let mut encoder = png::Encoder::new(&mut writer, width, height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_palette(rgb_palette);
        if has_transparency {
            encoder.set_trns(alpha_trns);
        }
        let mut png_writer = encoder
            .write_header()
            .map_err(|e| format!("PNG başlık hatası {:?}: {e}", dst))?;
        png_writer
            .write_image_data(&indexed)
            .map_err(|e| format!("PNG veri yazma hatası {:?}: {e}", dst))?;
    }
    let meta = fs::metadata(dst).map_err(|e| format!("PNG boyut okuma hatası: {e}"))?;
    Ok(meta.len())
}

fn generate_small_config_xml(normal_xml: &str) -> String {
    let mut out = String::with_capacity(normal_xml.len());
    for line in normal_xml.lines() {
        if line.contains("/logo\"") {
            out.push_str(&line.replace("/logo\"", "/icon\""));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn extract_xml_attr(tag: &str, attr_name: &str) -> Option<String> {
    let double_pat = format!("{attr_name}=\"");
    if let Some(start) = tag.find(&double_pat) {
        let rest = &tag[start + double_pat.len()..];
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
    }
    let single_pat = format!("{attr_name}='");
    if let Some(start) = tag.find(&single_pat) {
        let rest = &tag[start + single_pat.len()..];
        if let Some(end) = rest.find('\'') {
            return Some(rest[..end].to_string());
        }
    }
    None
}

/// Parses `<record from="..." to="..."/>` mappings from an FM27 `config.xml` into a sorted, deduped map.
pub fn parse_config_xml_records(xml: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("<record") {
        let rest = &cursor[pos..];
        let Some(end) = rest.find('>') else {
            break;
        };
        let tag = &rest[..=end];
        if let (Some(from), Some(to)) = (extract_xml_attr(tag, "from"), extract_xml_attr(tag, "to"))
        {
            if !from.trim().is_empty() && !to.trim().is_empty() {
                map.insert(from, to);
            }
        }
        cursor = &rest[end + 1..];
    }
    map
}

fn render_config_xml(records: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(records.len() * 88 + 256);
    out.push_str("<record>\n");
    out.push_str("\t<!-- resource manager options -->\n");
    out.push_str("\t<boolean id=\"preload\" value=\"false\"/>\n");
    out.push_str("\t<boolean id=\"amap\" value=\"false\"/>\n");
    out.push_str("\t<list id=\"maps\">\n");
    for (from, to) in records {
        out.push_str("\t\t<record from=\"");
        out.push_str(from);
        out.push_str("\" to=\"");
        out.push_str(to);
        out.push_str("\"/>\n");
    }
    out.push_str("\t</list>\n");
    out.push_str("</record>\n");
    out
}

fn write_atomic_text(dest: &Path, content: &str) -> Result<(), String> {
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.xml");
    let tmp = dest.with_file_name(format!("{file_name}.tmp"));
    fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("Geçici dosya yazılamadı {:?}: {e}", tmp))?;
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Atomik dosya yazma hatası {:?}: {e}", dest));
    }
    Ok(())
}

fn parse_deleted_json(raw: &str) -> Result<Vec<String>, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("deleted.json geçersiz: {e}"))?;
    let mut out = Vec::new();
    let mut push_arr = |arr: &[serde_json::Value]| {
        for v in arr {
            if let Some(s) = v.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    out.push(t.to_string());
                }
            } else if let Some(n) = v.as_u64() {
                out.push(n.to_string());
            }
        }
    };
    if let Some(arr) = val.as_array() {
        push_arr(arr);
    } else if let Some(obj) = val.as_object() {
        for key in ["uids", "files", "deleted", "remove"] {
            if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
                push_arr(arr);
            }
        }
    }
    Ok(out)
}

pub fn unpack_fmrpack_to_dir(
    archive_path: &Path,
    dest_content_dir: &Path,
    progress_cb: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<FmrPackUnpackReport, String> {
    let manifest = inspect_fmrpack(archive_path)?;
    fs::create_dir_all(dest_content_dir)
        .map_err(|e| format!("Hedef klasör oluşturulamadı {:?}: {e}", dest_content_dir))?;

    let file = File::open(archive_path).map_err(|e| format!("fmrpack açılamadı: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("fmrpack okunamadı: {e}"))?;

    // 1. Extract config.xml (and optional small/config.xml)
    let mut config_xml_raw = String::new();
    {
        let mut cfg = archive
            .by_name("config.xml")
            .map_err(|_| "fmrpack içinde config.xml bulunamadı".to_string())?;
        cfg.read_to_string(&mut config_xml_raw)
            .map_err(|e| format!("config.xml okunamadı: {e}"))?;
    }
    fs::write(dest_content_dir.join("config.xml"), config_xml_raw.as_bytes())
        .map_err(|e| format!("config.xml yazılamadı: {e}"))?;

    let small_root = dest_content_dir.join("small");
    if manifest.generate_small_icons {
        fs::create_dir_all(&small_root)
            .map_err(|e| format!("small klasörü oluşturulamadı: {e}"))?;
        let small_xml = generate_small_config_xml(&config_xml_raw);
        fs::write(small_root.join("config.xml"), small_xml.as_bytes())
            .map_err(|e| format!("small/config.xml yazılamadı: {e}"))?;
    }

    // 2. Collect all asset entry indices and pre-create parent dirs
    let mut asset_entries: Vec<(usize, PathBuf)> = Vec::new();
    let mut parent_dirs: HashSet<PathBuf> = HashSet::new();
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("ZIP indeks hatası ({idx}): {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let norm = normalize_rel_slashes(entry.name());
        let Some(rel_after_assets) = norm.strip_prefix("assets/") else {
            continue;
        };
        if !rel_after_assets.to_ascii_lowercase().ends_with(".webp") {
            continue;
        }
        let safe_rel = validate_rel_no_traversal(rel_after_assets)?;
        let png_rel = safe_rel.with_extension("png");
        if let Some(p) = png_rel.parent() {
            if !p.as_os_str().is_empty() {
                parent_dirs.insert(dest_content_dir.join(p));
                if manifest.generate_small_icons {
                    parent_dirs.insert(small_root.join(p));
                }
            }
        }
        asset_entries.push((idx, png_rel));
    }

    for dir in parent_dirs {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Alt klasör oluşturulamadı {:?}: {e}", dir))?;
    }

    let total = asset_entries.len();
    let done_counter = AtomicUsize::new(0);
    let skipped_counter = AtomicUsize::new(0);
    let small_counter = AtomicUsize::new(0);
    let bytes_counter = std::sync::atomic::AtomicU64::new(0);
    let colors = manifest.png8_colors.clamp(16, 256);
    let gen_small = manifest.generate_small_icons;
    let small_sz = manifest.small_icon_size.clamp(16, 64);

    // 3. Process in bounded memory chunks: read chunk bytes sequentially, decode+quantize in parallel via rayon
    for chunk in asset_entries.chunks(CHUNK_SIZE) {
        let mut batch: Vec<(PathBuf, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for (idx, png_rel) in chunk {
            let mut entry = archive
                .by_index(*idx)
                .map_err(|e| format!("ZIP okuma hatası: {e}"))?;
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("WebP okuma hatası: {e}"))?;
            batch.push((png_rel.clone(), buf));
        }

        fmrpack_thread_pool().install(|| {
            batch.par_iter().for_each(|(png_rel, webp_bytes)| {
                let decoded = image::load_from_memory_with_format(webp_bytes, ImageFormat::WebP);
                match decoded {
                    Ok(img) => {
                        let (w, h) = img.dimensions();
                        let rgba = img.to_rgba8();
                        let dst = dest_content_dir.join(png_rel);
                        match encode_rgba_to_png8(w, h, rgba.as_raw(), colors, &dst) {
                            Ok(sz) => {
                                bytes_counter.fetch_add(sz, Ordering::Relaxed);
                            }
                            Err(_) => {
                                skipped_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }

                        if gen_small {
                            let small_img = img.resize(small_sz, small_sz, FilterType::Triangle);
                            let (sw, sh) = small_img.dimensions();
                            let srgba = small_img.to_rgba8();
                            let sdst = small_root.join(png_rel);
                            if let Ok(ssz) = encode_rgba_to_png8(sw, sh, srgba.as_raw(), 128, &sdst) {
                                bytes_counter.fetch_add(ssz, Ordering::Relaxed);
                                small_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                    Err(_) => {
                        skipped_counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
                let cur = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(cb) = progress_cb {
                    if cur % 250 == 0 || cur == total {
                        cb(cur, total);
                    }
                }
            });
        });
    }

    let skipped = skipped_counter.load(Ordering::Relaxed);
    let decoded = total.saturating_sub(skipped);
    Ok(FmrPackUnpackReport {
        manifest,
        decoded_images: decoded,
        small_icons_generated: small_counter.load(Ordering::Relaxed),
        skipped_errors: skipped,
        output_bytes: bytes_counter.load(Ordering::Relaxed),
    })
}

fn fmrpack_thread_pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        // Leave at least 1-2 CPU cores free so Windows & WebView2 UI never freeze at 100% CPU.
        let threads = ((cores * 3) / 4)
            .min(cores.saturating_sub(1))
            .max(1);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("fmrpack-worker-{i}"))
            .build()
            .unwrap_or_else(|_| {
                rayon::ThreadPoolBuilder::new()
                    .num_threads(1)
                    .build()
                    .expect("fallback rayon pool")
            })
    })
}

/// Applies an incremental delta `.fmrpack` patch on top of an existing unpacked `content/` directory.
/// - Preserves all untouched existing PNG files.
/// - Decodes patched `assets/*.webp` in parallel via `rayon` to PNG8 (and updates `small/` icons if enabled).
/// - Removes any entries listed in optional `deleted.json`.
/// - Merges existing `config.xml` + patch `config.xml` (deduped + sorted) and writes atomically (`config.xml.tmp` -> `config.xml`).
pub fn apply_fmrpack_patch_to_dir(
    patch_path: &Path,
    existing_content_dir: &Path,
    progress_cb: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<FmrPackPatchReport, String> {
    if !existing_content_dir.is_dir() {
        return Err(format!(
            "Mevcut içerik klasörü bulunamadı: {}",
            existing_content_dir.display()
        ));
    }

    let manifest = inspect_fmrpack(patch_path)?;
    let file = File::open(patch_path).map_err(|e| format!("Delta fmrpack açılamadı: {e}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Delta fmrpack okunamadı: {e}"))?;

    // 1. Read optional patch config.xml and optional deleted.json
    let patch_config_xml = match archive.by_name("config.xml") {
        Ok(mut cfg) => {
            let mut raw = String::new();
            cfg.read_to_string(&mut raw)
                .map_err(|e| format!("Patch config.xml okunamadı: {e}"))?;
            Some(raw)
        }
        Err(_) => None,
    };

    let deleted_list: Vec<String> = match archive.by_name("deleted.json") {
        Ok(mut del) => {
            let mut raw = String::new();
            del.read_to_string(&mut raw)
                .map_err(|e| format!("deleted.json okunamadı: {e}"))?;
            parse_deleted_json(&raw)?
        }
        Err(_) => Vec::new(),
    };

    let small_root = existing_content_dir.join("small");
    let gen_small = manifest.generate_small_icons || small_root.is_dir();
    if gen_small {
        fs::create_dir_all(&small_root)
            .map_err(|e| format!("small klasörü oluşturulamadı: {e}"))?;
    }

    // 2. Collect all patched asset entries and pre-create any new parent subdirectories
    let mut asset_entries: Vec<(usize, PathBuf)> = Vec::new();
    let mut parent_dirs: HashSet<PathBuf> = HashSet::new();
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("ZIP indeks hatası ({idx}): {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let norm = normalize_rel_slashes(entry.name());
        let Some(rel_after_assets) = norm.strip_prefix("assets/") else {
            continue;
        };
        if !rel_after_assets.to_ascii_lowercase().ends_with(".webp") {
            continue;
        }
        let safe_rel = validate_rel_no_traversal(rel_after_assets)?;
        let png_rel = safe_rel.with_extension("png");
        if let Some(p) = png_rel.parent() {
            if !p.as_os_str().is_empty() {
                parent_dirs.insert(existing_content_dir.join(p));
                if gen_small {
                    parent_dirs.insert(small_root.join(p));
                }
            }
        }
        asset_entries.push((idx, png_rel));
    }

    for dir in parent_dirs {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Alt klasör oluşturulamadı {:?}: {e}", dir))?;
    }

    // 3. Decode & overwrite only patched assets in parallel via rayon
    let total = asset_entries.len();
    let done_counter = AtomicUsize::new(0);
    let skipped_counter = AtomicUsize::new(0);
    let small_counter = AtomicUsize::new(0);
    let bytes_counter = std::sync::atomic::AtomicU64::new(0);
    let colors = manifest.png8_colors.clamp(16, 256);
    let small_sz = manifest.small_icon_size.clamp(16, 64);

    for chunk in asset_entries.chunks(CHUNK_SIZE) {
        let mut batch: Vec<(PathBuf, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for (idx, png_rel) in chunk {
            let mut entry = archive
                .by_index(*idx)
                .map_err(|e| format!("ZIP okuma hatası: {e}"))?;
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("WebP okuma hatası: {e}"))?;
            batch.push((png_rel.clone(), buf));
        }

        fmrpack_thread_pool().install(|| {
            batch.par_iter().for_each(|(png_rel, webp_bytes)| {
                let decoded = image::load_from_memory_with_format(webp_bytes, ImageFormat::WebP);
                match decoded {
                    Ok(img) => {
                        let (w, h) = img.dimensions();
                        let rgba = img.to_rgba8();
                        let dst = existing_content_dir.join(png_rel);
                        match encode_rgba_to_png8(w, h, rgba.as_raw(), colors, &dst) {
                            Ok(sz) => {
                                bytes_counter.fetch_add(sz, Ordering::Relaxed);
                            }
                            Err(_) => {
                                skipped_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }

                        if gen_small {
                            let small_img = img.resize(small_sz, small_sz, FilterType::Triangle);
                            let (sw, sh) = small_img.dimensions();
                            let srgba = small_img.to_rgba8();
                            let sdst = small_root.join(png_rel);
                            if let Ok(ssz) = encode_rgba_to_png8(sw, sh, srgba.as_raw(), 128, &sdst) {
                                bytes_counter.fetch_add(ssz, Ordering::Relaxed);
                                small_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                    Err(_) => {
                        skipped_counter.fetch_add(1, Ordering::Relaxed);
                    }
                }
                let cur = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(cb) = progress_cb {
                    if cur % 100 == 0 || cur == total {
                        cb(cur, total);
                    }
                }
            });
        });
    }

    let skipped = skipped_counter.load(Ordering::Relaxed);
    if total > 0 && skipped == total {
        return Err("Delta patch içindeki hiçbir görsel açılamadı.".into());
    }

    // 4. Load existing config.xml records, apply deletions, merge patch records, and write atomically
    let existing_cfg_path = existing_content_dir.join("config.xml");
    let mut merged_records = if existing_cfg_path.is_file() {
        let raw = fs::read_to_string(&existing_cfg_path)
            .map_err(|e| format!("Mevcut config.xml okunamadı: {e}"))?;
        parse_config_xml_records(&raw)
    } else {
        BTreeMap::new()
    };

    let mut deleted_entries = 0usize;
    for raw_del in &deleted_list {
        let norm = normalize_rel_slashes(raw_del);
        let no_ext = norm
            .strip_suffix(".png")
            .or_else(|| norm.strip_suffix(".webp"))
            .unwrap_or(&norm);
        if let Ok(safe_rel) = validate_rel_no_traversal(no_ext) {
            let png_rel = safe_rel.with_extension("png");
            let main_target = existing_content_dir.join(&png_rel);
            if main_target.is_file() {
                let _ = fs::remove_file(&main_target);
                deleted_entries += 1;
            }
            if gen_small {
                let small_target = small_root.join(&png_rel);
                if small_target.is_file() {
                    let _ = fs::remove_file(&small_target);
                }
            }
        }
        // Also remove any matching config.xml entries by exact `from` or UID suffix (e.g. "club/1870" vs "1870")
        let suffix_pat = format!("/{no_ext}");
        let keys_to_remove: Vec<String> = merged_records
            .keys()
            .filter(|k| {
                k.as_str() == no_ext
                    || k.as_str() == norm.as_str()
                    || k.ends_with(&suffix_pat)
            })
            .cloned()
            .collect();
        for k in keys_to_remove {
            if let Ok(safe_rel) = validate_rel_no_traversal(&k) {
                let png_rel = safe_rel.with_extension("png");
                let main_target = existing_content_dir.join(&png_rel);
                if main_target.is_file() {
                    let _ = fs::remove_file(&main_target);
                    deleted_entries += 1;
                }
                if gen_small {
                    let small_target = small_root.join(&png_rel);
                    if small_target.is_file() {
                        let _ = fs::remove_file(&small_target);
                    }
                }
            }
            merged_records.remove(&k);
        }
    }

    if let Some(ref patch_xml) = patch_config_xml {
        for (from, to) in parse_config_xml_records(patch_xml) {
            merged_records.insert(from, to);
        }
    }

    let rendered_xml = render_config_xml(&merged_records);
    write_atomic_text(&existing_cfg_path, &rendered_xml)?;

    if gen_small {
        let small_xml = generate_small_config_xml(&rendered_xml);
        write_atomic_text(&small_root.join("config.xml"), &small_xml)?;
    }

    let decoded = total.saturating_sub(skipped);
    Ok(FmrPackPatchReport {
        manifest,
        decoded_images: decoded,
        small_icons_generated: small_counter.load(Ordering::Relaxed),
        deleted_entries,
        total_config_records: merged_records.len(),
        skipped_errors: skipped,
        output_bytes: bytes_counter.load(Ordering::Relaxed),
    })
}

pub fn build_mod_manifest_for_fmrpack(m: &FmrPackManifest) -> ModManifest {
    let (category, display_name, summary) = match m.pack_type.as_str() {
        "logos" => (
            ModCategory::Logopack,
            format!("FMRedux Logo Megapack ({})", m.edition.to_uppercase()),
            format!(
                "{} kulüp, turnuva ve federasyon arması + otomatik 20px küçük ikonlar.",
                m.image_count
            ),
        ),
        "kits_2d" => (
            ModCategory::Kitpack,
            format!("FMRedux 2D Forma Paketi ({})", m.edition.to_uppercase()),
            format!("{} adet 26/27 sezon yüksek çözünürlüklü 2D forma.", m.image_count),
        ),
        "kits_3d" => (
            ModCategory::Kitpack,
            format!("FMRedux 3D Forma Paketi ({})", m.edition.to_uppercase()),
            format!(
                "{} adet FM27 Unity maç motoruna özel 3D forma.",
                m.image_count
            ),
        ),
        "faces" => (
            ModCategory::Facepack,
            format!("FMRedux Oyuncu Yüz Paketi ({})", m.edition.to_uppercase()),
            format!("{} adet doğrulanmış oyuncu ve personel portresi.", m.image_count),
        ),
        _ => (
            ModCategory::Logopack,
            format!("FMRedux Grafik Paketi ({})", m.id),
            format!("{} adet FM27 grafik dosyası.", m.image_count),
        ),
    };

    let norm_target = normalize_rel_slashes(&m.target_dir);
    let target_with_docs = if norm_target.to_ascii_lowercase().starts_with("$docs/") {
        norm_target
    } else {
        format!("$docs/{}", norm_target.trim_start_matches('/'))
    };

    ModManifest {
        schema: 1,
        id: m.id.clone(),
        name: display_name,
        summary: Some(summary),
        version: m.version.clone(),
        author: "FMRedux".into(),
        category,
        game: GameCompat {
            fm: "27".into(),
            build_min: Some("27.0.0".into()),
            build_max: Some("27.*".into()),
        },
        requires: ModRequires::default(),
        conflicts: vec![],
        install: vec![InstallRule {
            from: "content".into(),
            to: target_with_docs,
            overwrite: OverwriteMode::Always,
        }],
        config_file: None,
        config_schema: None,
        license: "FMRedux Community Pack".into(),
        access: AccessTier::Public,
        contains_licensed_assets: false,
        executes_code: false,
        support_url: Some("https://fmredux.com/destek".into()),
        homepage_url: Some("https://fmredux.com/modlar".into()),
        changelog: Some(format!(
            "v{}: .fmrpack ultra sıkıştırılmış paket ({} görsel, anında paralel PNG8 kurulum).",
            m.version, m.image_count
        )),
        files: vec![],
        signature: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    #[test]
    fn roundtrip_fmrpack_unpack_and_small_icons() {
        let tmp = TempDir::new().unwrap();
        let pack_path = tmp.path().join("test_logos.fmrpack");

        // Build a synthetic 64x64 RGBA logo with transparency
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                if x >= 8 && x < 56 && y >= 8 && y < 56 {
                    img.put_pixel(x, y, Rgba([242, 27, 45, 255]));
                } else {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                }
            }
        }
        let mut webp_buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut webp_buf, ImageFormat::WebP).unwrap();

        let manifest = FmrPackManifest {
            schema: 1,
            id: "fmredux.logos-test".into(),
            pack_type: "logos".into(),
            edition: "full".into(),
            version: "2027.00".into(),
            target_dir: "graphics/logos/FMRedux_Logos".into(),
            generate_small_icons: true,
            small_icon_size: 20,
            output_format: "png8".into(),
            png8_colors: 256,
            image_count: 1,
            raw_bytes: 1000,
            pack_bytes: 500,
            created_at: "2026-12-13T00:00:00Z".into(),
        };

        let xml = "<record>\n\t<list id=\"maps\">\n\t\t<record from=\"club/1870\" to=\"graphics/pictures/club/1870/logo\"/>\n\t</list>\n</record>\n";

        {
            let f = File::create(&pack_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zw.start_file(FMRPACK_MANIFEST_NAME, opts).unwrap();
            zw.write_all(serde_json::to_string_pretty(&manifest).unwrap().as_bytes())
                .unwrap();
            zw.start_file("config.xml", opts).unwrap();
            zw.write_all(xml.as_bytes()).unwrap();
            zw.start_file("assets/club/1870.webp", opts).unwrap();
            zw.write_all(&webp_buf.into_inner()).unwrap();
            zw.finish().unwrap();
        }

        assert!(is_fmrpack_archive(&pack_path));
        let out_dir = tmp.path().join("unpacked");
        let report = unpack_fmrpack_to_dir(&pack_path, &out_dir, None).unwrap();

        assert_eq!(report.decoded_images, 1);
        assert_eq!(report.small_icons_generated, 1);
        assert_eq!(report.skipped_errors, 0);

        let main_png = out_dir.join("club").join("1870.png");
        let small_png = out_dir.join("small").join("club").join("1870.png");
        assert!(main_png.exists());
        assert!(small_png.exists());

        // Verify valid PNG8 with alpha preserved
        let decoded_main = image::open(&main_png).unwrap();
        assert_eq!(decoded_main.dimensions(), (64, 64));
        assert_eq!(decoded_main.get_pixel(0, 0)[3], 0); // transparent corner
        assert_eq!(decoded_main.get_pixel(32, 32)[3], 255); // opaque center

        let decoded_small = image::open(&small_png).unwrap();
        assert_eq!(decoded_small.dimensions(), (20, 20));

        let small_xml = fs::read_to_string(out_dir.join("small").join("config.xml")).unwrap();
        assert!(small_xml.contains("graphics/pictures/club/1870/icon"));
    }

    #[test]
    fn end_to_end_fmrpack_install_junction_toggle_and_cleanup() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("Library");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();
        fs::create_dir_all(&lib_dir).unwrap();

        let pack_path = tmp.path().join("FMRedux_Logos_Test.fmrpack");
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                img.put_pixel(x, y, Rgba([242, 27, 45, if x < 8 { 0 } else { 255 }]));
            }
        }
        let mut webp_buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut webp_buf, ImageFormat::WebP).unwrap();

        let manifest = FmrPackManifest {
            schema: 1,
            id: "fmredux.logos-full".into(),
            pack_type: "logos".into(),
            edition: "full".into(),
            version: "2027.00".into(),
            target_dir: "graphics/logos/FMRedux_Logos".into(),
            generate_small_icons: true,
            small_icon_size: 20,
            output_format: "png8".into(),
            png8_colors: 256,
            image_count: 1,
            raw_bytes: 2048,
            pack_bytes: 600,
            created_at: "2026-12-13T00:00:00Z".into(),
        };
        let xml = "<!-- FMRedux Graphics Pack -->\n<record>\n\t<list id=\"maps\">\n\t\t<record from=\"club/1870\" to=\"graphics/pictures/club/1870/logo\"/>\n\t</list>\n</record>\n";
        {
            let f = File::create(&pack_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zw.start_file(FMRPACK_MANIFEST_NAME, opts).unwrap();
            zw.write_all(serde_json::to_string(&manifest).unwrap().as_bytes()).unwrap();
            zw.start_file("config.xml", opts).unwrap();
            zw.write_all(xml.as_bytes()).unwrap();
            zw.start_file("assets/club/1870.webp", opts).unwrap();
            zw.write_all(&webp_buf.into_inner()).unwrap();
            zw.finish().unwrap();
        }

        let mut state = crate::state::LauncherState::new_default(&game_dir, &lib_dir);
        state.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        // 1. Install + auto-enable -> mounts NTFS junction at $docs/graphics/logos/FMRedux_Logos
        let (installed, toggle) = crate::installer::install_from_source_with_fm_check(
            &mut state,
            &pack_path,
            true,
            false,
        )
        .unwrap();
        assert_eq!(installed.id, "fmredux.logos-full");
        assert!(toggle.enabled);
        assert_eq!(state.active_links.len(), 1); // 1 single junction entry, NOT 91k!

        let mounted = docs_dir.join("graphics").join("logos").join("FMRedux_Logos");
        assert!(crate::vfs::is_dir_link(&mounted));
        assert!(mounted.join("config.xml").exists());
        assert!(mounted.join("club").join("1870.png").exists());
        assert!(mounted.join("small").join("club").join("1870.png").exists());
        assert!(mounted.join("small").join("config.xml").exists());

        // 2. Toggle OFF -> removes ONLY junction, preserves unpacked library content!
        let off = crate::installer::set_mod_enabled_with_fm_check(
            &mut state,
            "fmredux.logos-full",
            false,
            false,
        )
        .unwrap();
        assert!(!off.enabled);
        assert!(!mounted.exists());
        let lib_content = lib_dir
            .join("packages")
            .join("fmredux.logos-full")
            .join("2027.00")
            .join("content")
            .join("club")
            .join("1870.png");
        assert!(lib_content.exists());

        // 3. Toggle ON -> instantly remounts junction!
        let on = crate::installer::set_mod_enabled_with_fm_check(
            &mut state,
            "fmredux.logos-full",
            true,
            false,
        )
        .unwrap();
        assert!(on.enabled);
        assert!(crate::vfs::is_dir_link(&mounted));
        assert!(mounted.join("club").join("1870.png").exists());
    }

    #[test]
    #[ignore]
    fn live_r2_2d_kits_benchmark() {
        let tmp = TempDir::new().unwrap();
        let dl_path = tmp.path().join("FMRedux_2D_Kits_Full_v2027.01.fmrpack");
        let out_dir = tmp.path().join("unpacked_2d_kits");
        let url = "https://cdn.fmredux.com/graphics/kits-2d/FMRedux_2D_Kits_Full_v2027.01.fmrpack";
        let expected_sha = "8063ec31e496373f29393ca3d3bda4b792a63432ea1e38074805ec8889a915d1";

        let t0 = std::time::Instant::now();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let client = reqwest::Client::builder()
                .user_agent("FMReduxLauncher/0.0.8")
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .unwrap();
            let resp = client.get(url).send().await.unwrap();
            assert!(resp.status().is_success(), "HTTP {}", resp.status());
            let bytes = resp.bytes().await.unwrap();
            fs::write(&dl_path, &bytes).unwrap();
        });
        let dl_secs = t0.elapsed().as_secs_f64();
        let dl_mb = fs::metadata(&dl_path).unwrap().len() as f64 / (1024.0 * 1024.0);

        let actual_sha = crate::crypto::sha256_file(&dl_path).unwrap();
        assert_eq!(actual_sha.to_lowercase(), expected_sha);

        let t1 = std::time::Instant::now();
        let report = unpack_fmrpack_to_dir(&dl_path, &out_dir, None).unwrap();
        let unpack_secs = t1.elapsed().as_secs_f64();
        let out_mb = report.output_bytes as f64 / (1024.0 * 1024.0);

        println!(
            "LIVE R2 BENCHMARK OK | Download: {:.2} MB in {:.2}s ({:.1} MB/s) | SHA256: MATCH | Unpacked: {} PNG8 images ({} errors) in {:.2}s ({:.0} img/s) | SSD Size: {:.2} MB (vs 2,315 MB raw!)",
            dl_mb,
            dl_secs,
            dl_mb / dl_secs.max(0.01),
            report.decoded_images,
            report.skipped_errors,
            unpack_secs,
            report.decoded_images as f64 / unpack_secs.max(0.01),
            out_mb
        );

        assert_eq!(report.decoded_images, 4147);
        assert_eq!(report.skipped_errors, 0);
        assert!(out_dir.join("config.xml").exists());
    }

    #[test]
    #[ignore]
    fn verify_studio2627_overlay_backup() {
        let pack_path = Path::new(r"D:\FMRedux\studio_faces_2627\output\FMRedux_Faces_Studio2627_Overlay_v2027.03.fmrpack");
        assert!(pack_path.exists(), "Overlay backup pack not found");
        let tmp = TempDir::new().unwrap();
        let out_dir = tmp.path().join("unpacked_studio2627");

        let t0 = std::time::Instant::now();
        let report = unpack_fmrpack_to_dir(pack_path, &out_dir, None).unwrap();
        let secs = t0.elapsed().as_secs_f64();

        assert_eq!(report.decoded_images, 2349);
        assert_eq!(report.skipped_errors, 0);
        assert!(out_dir.join("config.xml").exists());
        // Verify Nathan Ake (37025551.png) unpacked as valid indexed PNG8 with PLTE + tRNS
        let ake_bytes = fs::read(out_dir.join("37025551.png")).unwrap();
        assert!(ake_bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        assert!(ake_bytes.windows(4).any(|w| w == b"PLTE"), "Missing PLTE chunk");
        assert!(ake_bytes.windows(4).any(|w| w == b"tRNS"), "Missing tRNS chunk");

        println!(
            "STUDIO 26/27 RUST UNPACK VERIFIED OK | {} PNG8 faces (0 errors) in {:.2}s ({:.0} img/s) | SSD: {:.2} MB | PLTE+tRNS verified",
            report.decoded_images,
            secs,
            report.decoded_images as f64 / secs.max(0.01),
            report.output_bytes as f64 / (1024.0 * 1024.0)
        );
    }

    fn make_solid_webp(rgba_color: [u8; 4]) -> Vec<u8> {
        let mut img = RgbaImage::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let px = if x < 4 || y < 4 {
                    Rgba([0, 0, 0, 0])
                } else {
                    Rgba(rgba_color)
                };
                img.put_pixel(x, y, px);
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::WebP).unwrap();
        buf.into_inner()
    }

    fn write_test_fmrpack(
        path: &Path,
        version: &str,
        uids: &[(&str, [u8; 4])],
        deleted: Option<&[&str]>,
    ) {
        let manifest = FmrPackManifest {
            schema: 1,
            id: "fmredux.logos-full".into(),
            pack_type: "logos".into(),
            edition: "full".into(),
            version: version.into(),
            target_dir: "graphics/logos/FMRedux_Logos".into(),
            generate_small_icons: true,
            small_icon_size: 20,
            output_format: "png8".into(),
            png8_colors: 256,
            image_count: uids.len(),
            raw_bytes: (uids.len() as u64) * 2048,
            pack_bytes: (uids.len() as u64) * 512,
            created_at: "2026-12-14T00:00:00Z".into(),
        };

        let mut xml = String::from("<record>\n\t<list id=\"maps\">\n");
        for (uid, _) in uids {
            xml.push_str(&format!(
                "\t\t<record from=\"club/{uid}\" to=\"graphics/pictures/club/{uid}/logo\"/>\n"
            ));
        }
        xml.push_str("\t</list>\n</record>\n");

        let f = File::create(path).unwrap();
        let mut zw = ZipWriter::new(f);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zw.start_file(FMRPACK_MANIFEST_NAME, opts).unwrap();
        zw.write_all(serde_json::to_string_pretty(&manifest).unwrap().as_bytes())
            .unwrap();
        zw.start_file("config.xml", opts).unwrap();
        zw.write_all(xml.as_bytes()).unwrap();
        if let Some(del_list) = deleted {
            zw.start_file("deleted.json", opts).unwrap();
            zw.write_all(serde_json::to_string(&del_list).unwrap().as_bytes())
                .unwrap();
        }
        for (uid, color) in uids {
            zw.start_file(format!("assets/club/{uid}.webp"), opts).unwrap();
            zw.write_all(&make_solid_webp(*color)).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn end_to_end_delta_patch_v1_to_v2_preserves_junction_and_merges_config() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("FM27");
        let docs_dir = tmp.path().join("DocsFM27");
        let lib_dir = tmp.path().join("Library");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();
        fs::create_dir_all(&lib_dir).unwrap();

        let red = [240, 20, 40, 255];
        let green = [20, 220, 90, 255];

        // 1. Build & install v1 (10 images: 1001..1010)
        let v1_uids: Vec<(&str, [u8; 4])> = vec![
            ("1001", red),
            ("1002", red),
            ("1003", red),
            ("1004", red),
            ("1005", red),
            ("1006", red),
            ("1007", red),
            ("1008", red),
            ("1009", red),
            ("1010", red),
        ];
        let v1_path = tmp.path().join("logos_v2027.01.fmrpack");
        write_test_fmrpack(&v1_path, "2027.01", &v1_uids, None);

        let mut state = crate::state::LauncherState::new_default(&game_dir, &lib_dir);
        state.user_docs_dir = Some(docs_dir.to_string_lossy().to_string());

        let (inst_v1, tog_v1) = crate::installer::install_from_source_with_fm_check(
            &mut state,
            &v1_path,
            true,
            false,
        )
        .unwrap();
        assert_eq!(inst_v1.active_version, "2027.01");
        assert!(tog_v1.enabled);

        let mounted = docs_dir.join("graphics").join("logos").join("FMRedux_Logos");
        assert!(crate::vfs::is_dir_link(&mounted));

        // 2. Build v1 -> v2 delta patch (3 new: 1011..1013 + 2 updated: 1002, 1005 in green)
        let patch_uids: Vec<(&str, [u8; 4])> = vec![
            ("1002", green),
            ("1005", green),
            ("1011", green),
            ("1012", green),
            ("1013", green),
        ];
        let patch_path = tmp.path().join("logos_patch_2027.01_to_2027.02.fmrpack");
        write_test_fmrpack(&patch_path, "2027.02", &patch_uids, None);

        let (inst_v2, report) = crate::installer::apply_fmrpack_delta_patch_chain(
            &mut state,
            "fmredux.logos-full",
            &[(patch_path.clone(), "2027.02".into())],
            false,
            None,
        )
        .unwrap();

        assert_eq!(inst_v2.active_version, "2027.02");
        assert_eq!(report.decoded_images, 5);
        assert_eq!(report.small_icons_generated, 5);
        assert_eq!(report.skipped_errors, 0);
        assert_eq!(report.total_config_records, 13);

        // Verify junction is still intact and points to updated content
        assert!(crate::vfs::is_dir_link(&mounted));
        let main_png_count = fs::read_dir(mounted.join("club"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("png"))
            .count();
        let small_png_count = fs::read_dir(mounted.join("small").join("club"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("png"))
            .count();
        assert_eq!(main_png_count, 13);
        assert_eq!(small_png_count, 13);

        // Verify untouched image (1001) stayed red and updated image (1002) turned green
        let untouched = image::open(mounted.join("club").join("1001.png")).unwrap();
        let px_untouched = untouched.get_pixel(16, 16);
        assert!(px_untouched[0] > 200 && px_untouched[1] < 80, "1001 should stay red: {:?}", px_untouched);

        let updated = image::open(mounted.join("club").join("1002.png")).unwrap();
        let px_updated = updated.get_pixel(16, 16);
        assert!(px_updated[1] > 180 && px_updated[0] < 80, "1002 should be updated green: {:?}", px_updated);

        // Verify config.xml & small/config.xml have exactly 13 deduped sorted records
        let cfg_raw = fs::read_to_string(mounted.join("config.xml")).unwrap();
        let parsed = parse_config_xml_records(&cfg_raw);
        assert_eq!(parsed.len(), 13);
        assert!(parsed.contains_key("club/1001"));
        assert!(parsed.contains_key("club/1013"));

        let small_cfg_raw = fs::read_to_string(mounted.join("small").join("config.xml")).unwrap();
        let small_parsed = parse_config_xml_records(&small_cfg_raw);
        assert_eq!(small_parsed.len(), 13);
        assert_eq!(
            small_parsed.get("club/1013").map(|s| s.as_str()),
            Some("graphics/pictures/club/1013/icon")
        );

        // 3. Apply a second patch with deleted.json removing club/1003 and club/1004
        let patch_v3 = tmp.path().join("logos_patch_2027.02_to_2027.03.fmrpack");
        write_test_fmrpack(&patch_v3, "2027.03", &[], Some(&["club/1003", "1004"]));
        let (inst_v3, rep_v3) = crate::installer::apply_fmrpack_delta_patch_chain(
            &mut state,
            "fmredux.logos-full",
            &[(patch_v3, "2027.03".into())],
            false,
            None,
        )
        .unwrap();
        assert_eq!(inst_v3.active_version, "2027.03");
        assert_eq!(rep_v3.total_config_records, 11);
        assert!(!mounted.join("club").join("1003.png").exists());
        assert!(!mounted.join("club").join("1004.png").exists());
        assert!(!mounted.join("small").join("club").join("1003.png").exists());
        assert!(crate::vfs::is_dir_link(&mounted));
    }

    #[test]
    fn multi_fm_shared_junction_fm27_and_fm24_isolation_and_sync_all() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("FM27");
        let si_dir = tmp.path().join("Documents").join("Sports Interactive");
        let docs_fm27 = si_dir.join("Football Manager 27");
        let docs_fm24 = si_dir.join("Football Manager 2024");
        let lib_dir = tmp.path().join("Library");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_fm27).unwrap();
        fs::create_dir_all(&docs_fm24).unwrap();
        fs::create_dir_all(&lib_dir).unwrap();

        let pack_path = tmp.path().join("logos_multi_fm.fmrpack");
        write_test_fmrpack(
            &pack_path,
            "2027.00",
            &[("1870", [240, 20, 40, 255]), ("1905", [255, 200, 0, 255])],
            None,
        );

        let mut state = crate::state::LauncherState::new_default(&game_dir, &lib_dir);
        state.user_docs_dir = Some(docs_fm27.to_string_lossy().to_string());
        state.fm_targets =
            crate::game_detect::detect_fm_targets_in_si_dir(Some(&si_dir), Some(&docs_fm27));
        assert!(state.fm_targets.iter().any(|t| t.id == "fm27"));
        assert!(state.fm_targets.iter().any(|t| t.id == "fm24"));

        // 1. Install on FM27
        let (installed, _) = crate::installer::install_from_source_with_fm_check(
            &mut state,
            &pack_path,
            true,
            false,
        )
        .unwrap();
        assert!(installed.multi_fm_graphics);

        let fm27_mount = docs_fm27.join("graphics").join("logos").join("FMRedux_Logos");
        let fm24_mount = docs_fm24.join("graphics").join("logos").join("FMRedux_Logos");
        assert!(crate::vfs::is_dir_link(&fm27_mount));
        assert!(!fm24_mount.exists());

        // Refuses while FM is running
        assert!(
            crate::installer::toggle_mod_fm_target_inner(
                &mut state,
                "fmredux.logos-full",
                "fm24",
                true,
                true
            )
            .is_err()
        );

        // 2. Enable FM24 -> 0-byte 1ms shared junction!
        let (linked, _) = crate::installer::toggle_mod_fm_target_inner(
            &mut state,
            "fmredux.logos-full",
            "fm24",
            true,
            false,
        )
        .unwrap();
        assert!(linked);
        assert!(crate::vfs::is_dir_link(&fm24_mount));
        assert!(fm24_mount.join("config.xml").is_file());
        assert!(fm24_mount.join("club").join("1870.png").is_file());
        assert!(fm24_mount.join("small").join("club").join("1870.png").is_file());
        assert!(fm27_mount.join("club").join("1870.png").is_file());

        // 3. Disable FM24 -> ONLY FM24 junction removed; FM27 + Library 100% intact!
        let (unlinked, _) = crate::installer::toggle_mod_fm_target_inner(
            &mut state,
            "fmredux.logos-full",
            "fm24",
            false,
            false,
        )
        .unwrap();
        assert!(!unlinked);
        assert!(!fm24_mount.exists());
        assert!(crate::vfs::is_dir_link(&fm27_mount));
        assert!(fm27_mount.join("club").join("1870.png").is_file());
        let lib_png = lib_dir
            .join("packages")
            .join("fmredux.logos-full")
            .join("2027.00")
            .join("content")
            .join("club")
            .join("1870.png");
        assert!(lib_png.is_file());

        // 4. Sync all graphics to FM24 in one click
        let count =
            crate::installer::sync_all_graphics_to_target_inner(&mut state, "fm24", false).unwrap();
        assert_eq!(count, 1);
        assert!(crate::vfs::is_dir_link(&fm24_mount));
    }

    #[test]
    fn facepack_studio_and_cutout_mutual_exclusion_across_fm27_and_fm24() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("FM27");
        let si_dir = tmp.path().join("Documents").join("Sports Interactive");
        let docs_fm27 = si_dir.join("Football Manager 27");
        let docs_fm24 = si_dir.join("Football Manager 2024");
        let lib_dir = tmp.path().join("Library");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&docs_fm27).unwrap();
        fs::create_dir_all(&docs_fm24).unwrap();
        fs::create_dir_all(&lib_dir).unwrap();

        let write_face_pack = |path: &Path, id: &str, target_dir: &str| {
            let manifest = FmrPackManifest {
                schema: 1,
                id: id.into(),
                pack_type: "faces".into(),
                edition: "full".into(),
                version: "2027.00".into(),
                target_dir: target_dir.into(),
                generate_small_icons: false,
                small_icon_size: 20,
                output_format: "png8".into(),
                png8_colors: 256,
                image_count: 1,
                raw_bytes: 2048,
                pack_bytes: 512,
                created_at: "2026-12-15T00:00:00Z".into(),
            };
            let xml = "<record>\n\t<list id=\"maps\">\n\t\t<record from=\"12345\" to=\"graphics/pictures/person/12345/portrait\"/>\n\t</list>\n</record>\n";
            let f = File::create(path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zw.start_file(FMRPACK_MANIFEST_NAME, opts).unwrap();
            zw.write_all(serde_json::to_string_pretty(&manifest).unwrap().as_bytes())
                .unwrap();
            zw.start_file("config.xml", opts).unwrap();
            zw.write_all(xml.as_bytes()).unwrap();
            zw.start_file("assets/12345.webp", opts).unwrap();
            zw.write_all(&make_solid_webp([200, 40, 60, 255])).unwrap();
            zw.finish().unwrap();
        };

        let studio_path = tmp.path().join("faces_studio.fmrpack");
        let cutout_path = tmp.path().join("faces_cutout.fmrpack");
        write_face_pack(&studio_path, "fmredux.faces-full", "graphics/faces/FMRedux_Faces");
        write_face_pack(
            &cutout_path,
            "fmredux.faces-cutout-full",
            "graphics/faces/FMRedux_Faces_CutOut",
        );

        let mut state = crate::state::LauncherState::new_default(&game_dir, &lib_dir);
        state.user_docs_dir = Some(docs_fm27.to_string_lossy().to_string());
        state.fm_targets =
            crate::game_detect::detect_fm_targets_in_si_dir(Some(&si_dir), Some(&docs_fm27));

        // 1. Install Studio facepack + enable on FM24 too
        crate::installer::install_from_source_with_fm_check(&mut state, &studio_path, true, false)
            .unwrap();
        crate::installer::toggle_mod_fm_target_inner(
            &mut state,
            "fmredux.faces-full",
            "fm24",
            true,
            false,
        )
        .unwrap();

        let studio_fm27 = docs_fm27.join("graphics/faces/FMRedux_Faces");
        let studio_fm24 = docs_fm24.join("graphics/faces/FMRedux_Faces");
        let cutout_fm27 = docs_fm27.join("graphics/faces/FMRedux_Faces_CutOut");
        assert!(crate::vfs::is_dir_link(&studio_fm27));
        assert!(crate::vfs::is_dir_link(&studio_fm24));

        // 2. Install & auto-enable Cut-Out facepack -> Studio MUST be auto-disabled on BOTH FM27 and FM24!
        let (_, tog) = crate::installer::install_from_source_with_fm_check(
            &mut state,
            &cutout_path,
            true,
            false,
        )
        .unwrap();
        assert!(tog.auto_disabled_mod.is_some());
        assert!(crate::vfs::is_dir_link(&cutout_fm27));
        assert!(!studio_fm27.exists());
        assert!(!studio_fm24.exists());
        assert!(!state
            .active_profile()
            .unwrap()
            .enabled_mods
            .contains(&"fmredux.faces-full".to_string()));
        assert!(state
            .active_profile()
            .unwrap()
            .enabled_mods
            .contains(&"fmredux.faces-cutout-full".to_string()));
    }
}
