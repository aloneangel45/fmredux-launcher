use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::cfg_editor::{read_cfg_file, update_cfg_str};
use crate::security::atomic_write_bytes;

pub const CANONICAL_STADIUM_KEYS: [&str; 4] = ["kadikoy", "rams_park", "tupras", "papara_park"];
const MAPPINGS_SCHEMA_VERSION: u32 = 1;
const PRIORITY_FMREDUX_FIRST: &str = "FMReduxFirst";
const PRIORITY_EXTERNAL_FIRST: &str = "ExternalFirst";

fn default_version() -> u32 {
    MAPPINGS_SCHEMA_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomStadiumMappings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub club_mappings: BTreeMap<String, String>,
    #[serde(default)]
    pub stadium_mappings: BTreeMap<String, String>,
    #[serde(default)]
    pub disabled_clubs: Vec<u64>,
    #[serde(default)]
    pub disabled_stadiums: Vec<String>,
}

impl CustomStadiumMappings {
    pub fn default_v1() -> Self {
        Self {
            version: MAPPINGS_SCHEMA_VERSION,
            club_mappings: BTreeMap::new(),
            stadium_mappings: BTreeMap::new(),
            disabled_clubs: Vec::new(),
            disabled_stadiums: Vec::new(),
        }
    }
}

impl Default for CustomStadiumMappings {
    fn default() -> Self {
        Self::default_v1()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LastMatchIdsInfo {
    #[serde(default)]
    pub home_team_id: i64,
    #[serde(default)]
    pub away_team_id: i64,
    #[serde(default)]
    pub stadium_id: i64,
    #[serde(default)]
    pub resolved_stadium: String,
    #[serde(default)]
    pub match_source: String,
    #[serde(default)]
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StadiumMappingsResponse {
    pub mappings: CustomStadiumMappings,
    pub file_exists: bool,
    pub file_path: String,
    pub corrupt_error: Option<String>,
    pub external_stadium_priority: String,
    pub cfg_exists: bool,
    pub plugin_installed: bool,
    pub game_dir_configured: bool,
    #[serde(default)]
    pub last_match: Option<LastMatchIdsInfo>,
}

pub fn last_match_ids_path(game_dir: &Path) -> PathBuf {
    game_dir
        .join("BepInEx")
        .join("plugins")
        .join("FMReduxStadiums")
        .join("last_match_ids.json")
}

fn read_last_match_ids(game_dir: &Path) -> Option<LastMatchIdsInfo> {
    let path = last_match_ids_path(game_dir);
    let raw = fs::read_to_string(&path).ok()?;
    let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let info: LastMatchIdsInfo = serde_json::from_str(cleaned).ok()?;
    if info.home_team_id <= 0 && info.stadium_id <= 0 {
        return None;
    }
    Some(info)
}

pub fn mappings_file_path(game_dir: &Path) -> PathBuf {
    game_dir
        .join("BepInEx")
        .join("plugins")
        .join("FMReduxStadiums")
        .join("custom_mappings.json")
}

pub fn stadiums_cfg_path(game_dir: &Path) -> PathBuf {
    game_dir
        .join("BepInEx")
        .join("config")
        .join("tr.fmredux.stadiums.cfg")
}

pub fn plugin_dll_path(game_dir: &Path) -> PathBuf {
    game_dir
        .join("BepInEx")
        .join("plugins")
        .join("FMReduxStadiums")
        .join("FMReduxStadiums.dll")
}

pub fn normalize_stadium_key(raw: &str) -> Result<&'static str, String> {
    let clean = raw.trim().to_ascii_lowercase();
    match clean.as_str() {
        "kadikoy" | "fenerbahce_sukru_saracoglu" | "fb" | "1870" => Ok("kadikoy"),
        "rams_park" | "galatasaray_rams_park" | "gs" | "1871" => Ok("rams_park"),
        "tupras" | "besiktas_tupras_stadyumu" | "bjk" | "1866" => Ok("tupras"),
        "papara_park" | "trabzonspor_papara_park" | "turkcell_park" | "ts" | "1879" => {
            Ok("papara_park")
        }
        _ => Err(format!(
            "Geçersiz stadyum anahtarı: '{raw}' (beklenen: kadikoy, rams_park, tupras, papara_park)"
        )),
    }
}

pub fn parse_positive_numeric_id(raw: &str, label: &str) -> Result<u64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "Geçersiz {label}: '{raw}' (yalnızca pozitif tam sayı girilmelidir)."
        ));
    }
    let val = trimmed
        .parse::<u64>()
        .map_err(|_| format!("Geçersiz {label}: '{raw}' (sayı aralığı dışı)."))?;
    if val == 0 {
        return Err(format!(
            "Geçersiz {label}: '{raw}' (sıfırdan büyük pozitif tam sayı olmalıdır)."
        ));
    }
    Ok(val)
}

pub fn validate_and_normalize_mappings(
    input: &CustomStadiumMappings,
) -> Result<CustomStadiumMappings, String> {
    let mut club_mappings = BTreeMap::new();
    for (k, v) in &input.club_mappings {
        let id = parse_positive_numeric_id(k, "ClubID")?;
        let key = normalize_stadium_key(v)?;
        club_mappings.insert(id.to_string(), key.to_string());
    }

    let mut stadium_mappings = BTreeMap::new();
    for (k, v) in &input.stadium_mappings {
        let id = parse_positive_numeric_id(k, "StadiumID")?;
        let key = normalize_stadium_key(v)?;
        stadium_mappings.insert(id.to_string(), key.to_string());
    }

    let mut disabled_clubs: Vec<u64> = Vec::with_capacity(input.disabled_clubs.len());
    for &id in &input.disabled_clubs {
        if id == 0 {
            return Err(
                "Geçersiz disabledClubs değeri: '0' (yalnızca pozitif tam sayı girilmelidir)."
                    .into(),
            );
        }
        disabled_clubs.push(id);
    }
    disabled_clubs.sort_unstable();
    disabled_clubs.dedup();

    let mut disabled_set: Vec<&'static str> = Vec::with_capacity(input.disabled_stadiums.len());
    for raw_key in &input.disabled_stadiums {
        let key = normalize_stadium_key(raw_key)?;
        if !disabled_set.contains(&key) {
            disabled_set.push(key);
        }
    }
    let disabled_stadiums: Vec<String> = CANONICAL_STADIUM_KEYS
        .iter()
        .copied()
        .filter(|k| disabled_set.contains(k))
        .map(|k| k.to_string())
        .collect();

    Ok(CustomStadiumMappings {
        version: MAPPINGS_SCHEMA_VERSION,
        club_mappings,
        stadium_mappings,
        disabled_clubs,
        disabled_stadiums,
    })
}

fn read_external_stadium_priority(game_dir: &Path) -> (String, bool) {
    let cfg_path = stadiums_cfg_path(game_dir);
    let Ok(doc) = read_cfg_file(&cfg_path) else {
        return (PRIORITY_FMREDUX_FIRST.to_string(), false);
    };
    if !doc.exists {
        return (PRIORITY_FMREDUX_FIRST.to_string(), false);
    }
    let found = doc
        .sections
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("Compatibility"))
        .and_then(|s| {
            s.entries
                .iter()
                .find(|e| e.key.eq_ignore_ascii_case("ExternalStadiumPriority"))
        })
        .map(|e| e.value.trim());

    let canonical = match found {
        Some(v) if v.eq_ignore_ascii_case(PRIORITY_EXTERNAL_FIRST) => PRIORITY_EXTERNAL_FIRST,
        _ => PRIORITY_FMREDUX_FIRST,
    };
    (canonical.to_string(), true)
}

pub fn load_stadium_mappings_for_game_dir(
    game_dir_str: &str,
) -> Result<StadiumMappingsResponse, String> {
    let trimmed = game_dir_str.trim();
    if trimmed.is_empty() {
        return Ok(StadiumMappingsResponse {
            mappings: CustomStadiumMappings::default_v1(),
            file_exists: false,
            file_path: String::new(),
            corrupt_error: None,
            external_stadium_priority: PRIORITY_FMREDUX_FIRST.to_string(),
            cfg_exists: false,
            plugin_installed: false,
            game_dir_configured: false,
            last_match: None,
        });
    }

    let game_dir = Path::new(trimmed);
    let file_path = mappings_file_path(game_dir);
    let file_path_str = file_path.to_string_lossy().to_string();
    let plugin_installed = plugin_dll_path(game_dir).is_file();
    let (external_stadium_priority, cfg_exists) = read_external_stadium_priority(game_dir);
    let last_match = read_last_match_ids(game_dir);

    if !file_path.exists() {
        return Ok(StadiumMappingsResponse {
            mappings: CustomStadiumMappings::default_v1(),
            file_exists: false,
            file_path: file_path_str,
            corrupt_error: None,
            external_stadium_priority,
            cfg_exists,
            plugin_installed,
            game_dir_configured: true,
            last_match,
        });
    }

    let parsed_result: Result<CustomStadiumMappings, String> = (|| {
        let raw = fs::read_to_string(&file_path)
            .map_err(|e| format!("custom_mappings.json okunamadı: {e}"))?;
        let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let val: serde_json::Value = serde_json::from_str(cleaned)
            .map_err(|e| format!("custom_mappings.json JSON biçimi bozuk: {e}"))?;
        if let Some(ver) = val.get("version").and_then(|v| v.as_u64()) {
            if ver != MAPPINGS_SCHEMA_VERSION as u64 {
                return Err(format!(
                    "Desteklenmeyen şema sürümü: {ver} (beklenen: {MAPPINGS_SCHEMA_VERSION})."
                ));
            }
        }
        let parsed: CustomStadiumMappings = serde_json::from_value(val)
            .map_err(|e| format!("custom_mappings.json şema doğrulaması başarısız: {e}"))?;
        validate_and_normalize_mappings(&parsed)
    })();

    match parsed_result {
        Ok(mappings) => Ok(StadiumMappingsResponse {
            mappings,
            file_exists: true,
            file_path: file_path_str,
            corrupt_error: None,
            external_stadium_priority,
            cfg_exists,
            plugin_installed,
            game_dir_configured: true,
            last_match,
        }),
        Err(err_msg) => Ok(StadiumMappingsResponse {
            mappings: CustomStadiumMappings::default_v1(),
            file_exists: true,
            file_path: file_path_str,
            corrupt_error: Some(err_msg),
            external_stadium_priority,
            cfg_exists,
            plugin_installed,
            game_dir_configured: true,
            last_match,
        }),
    }
}

pub fn save_stadium_mappings_for_game_dir(
    game_dir_str: &str,
    input: CustomStadiumMappings,
) -> Result<StadiumMappingsResponse, String> {
    let trimmed = game_dir_str.trim();
    if trimmed.is_empty() {
        return Err("Önce Ayarlar'dan FM27 oyun klasörünü seçin.".into());
    }
    let game_dir = Path::new(trimmed);
    if !game_dir.is_dir() {
        return Err("FM27 oyun klasörü diskte bulunamadı.".into());
    }

    let normalized = validate_and_normalize_mappings(&input)?;
    let mut json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("custom_mappings.json serileştirilemedi: {e}"))?;
    json.push('\n');

    let out_path = mappings_file_path(game_dir);
    atomic_write_bytes(&out_path, json.as_bytes())?;
    load_stadium_mappings_for_game_dir(trimmed)
}

pub fn reset_stadium_mappings_for_game_dir(
    game_dir_str: &str,
) -> Result<StadiumMappingsResponse, String> {
    save_stadium_mappings_for_game_dir(game_dir_str, CustomStadiumMappings::default_v1())
}

pub fn set_external_stadium_priority_for_game_dir(
    game_dir_str: &str,
    priority: &str,
) -> Result<StadiumMappingsResponse, String> {
    let trimmed = game_dir_str.trim();
    if trimmed.is_empty() {
        return Err("Önce Ayarlar'dan FM27 oyun klasörünü seçin.".into());
    }
    let game_dir = Path::new(trimmed);
    if !game_dir.is_dir() {
        return Err("FM27 oyun klasörü diskte bulunamadı.".into());
    }

    let canonical = match priority.trim() {
        p if p.eq_ignore_ascii_case(PRIORITY_FMREDUX_FIRST) => PRIORITY_FMREDUX_FIRST,
        p if p.eq_ignore_ascii_case(PRIORITY_EXTERNAL_FIRST) => PRIORITY_EXTERNAL_FIRST,
        other => {
            return Err(format!(
                "Geçersiz ExternalStadiumPriority değeri: '{other}' (FMReduxFirst veya ExternalFirst olmalı)."
            ));
        }
    };

    let cfg_path = stadiums_cfg_path(game_dir);
    let existing = if cfg_path.exists() {
        let raw = fs::read_to_string(&cfg_path)
            .map_err(|e| format!("tr.fmredux.stadiums.cfg okunamadı: {e}"))?;
        raw.strip_prefix('\u{feff}').unwrap_or(&raw).to_string()
    } else {
        String::new()
    };

    let mut updates = HashMap::new();
    updates.insert(
        (
            String::from("Compatibility"),
            String::from("ExternalStadiumPriority"),
        ),
        canonical.to_string(),
    );
    let updated = update_cfg_str(&existing, &updates);
    atomic_write_bytes(&cfg_path, updated.as_bytes())?;
    load_stadium_mappings_for_game_dir(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn missing_file_returns_empty_v1_schema() {
        let tmp = tempdir().unwrap();
        let res = load_stadium_mappings_for_game_dir(&tmp.path().to_string_lossy()).unwrap();
        assert!(res.game_dir_configured);
        assert!(!res.file_exists);
        assert!(res.corrupt_error.is_none());
        assert_eq!(res.mappings, CustomStadiumMappings::default_v1());
        assert_eq!(res.external_stadium_priority, "FMReduxFirst");
        assert!(!res.cfg_exists);
        assert!(!res.plugin_installed);
    }

    #[test]
    fn saves_normalized_utf8_no_bom_and_exact_schema_keys() {
        let tmp = tempdir().unwrap();
        let game_str = tmp.path().to_string_lossy().to_string();

        let mut club_mappings = BTreeMap::new();
        club_mappings.insert("1878".into(), "fb".into());
        club_mappings.insert("1890".into(), "turkcell_park".into());

        let mut stadium_mappings = BTreeMap::new();
        stadium_mappings.insert("1301242".into(), "1871".into());
        stadium_mappings.insert("999001".into(), "besiktas_tupras_stadyumu".into());

        let input = CustomStadiumMappings {
            version: 1,
            club_mappings,
            stadium_mappings,
            disabled_clubs: vec![1866, 1870, 1866],
            disabled_stadiums: vec!["ts".into(), "tupras".into(), "papara_park".into()],
        };

        let saved = save_stadium_mappings_for_game_dir(&game_str, input).unwrap();
        assert!(saved.file_exists);
        assert!(saved.corrupt_error.is_none());
        assert_eq!(saved.mappings.version, 1);
        assert_eq!(
            saved.mappings.club_mappings.get("1878").map(String::as_str),
            Some("kadikoy")
        );
        assert_eq!(
            saved.mappings.club_mappings.get("1890").map(String::as_str),
            Some("papara_park")
        );
        assert_eq!(
            saved
                .mappings
                .stadium_mappings
                .get("1301242")
                .map(String::as_str),
            Some("rams_park")
        );
        assert_eq!(
            saved
                .mappings
                .stadium_mappings
                .get("999001")
                .map(String::as_str),
            Some("tupras")
        );
        assert_eq!(saved.mappings.disabled_clubs, vec![1866, 1870]);
        assert_eq!(saved.mappings.disabled_stadiums, vec!["tupras", "papara_park"]);

        let bytes = fs::read(mappings_file_path(tmp.path())).unwrap();
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "Must not have UTF-8 BOM");
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["version"], 1);
        assert!(v.get("clubMappings").is_some());
        assert!(v.get("stadiumMappings").is_some());
        assert!(v.get("disabledClubs").is_some());
        assert!(v.get("disabledStadiums").is_some());
    }

    #[test]
    fn rejects_invalid_ids_and_unknown_stadium_keys() {
        let tmp = tempdir().unwrap();
        let game_str = tmp.path().to_string_lossy().to_string();

        for bad_id in ["", "abc", "0", "-5", "18 70"] {
            let mut m = CustomStadiumMappings::default_v1();
            m.club_mappings.insert(bad_id.into(), "kadikoy".into());
            assert!(
                save_stadium_mappings_for_game_dir(&game_str, m).is_err(),
                "Expected error for club ID '{bad_id}'"
            );
        }

        let mut bad_stad_id = CustomStadiumMappings::default_v1();
        bad_stad_id.stadium_mappings.insert("0".into(), "rams_park".into());
        assert!(save_stadium_mappings_for_game_dir(&game_str, bad_stad_id).is_err());

        let mut bad_key = CustomStadiumMappings::default_v1();
        bad_key.club_mappings.insert("1878".into(), "wembley".into());
        assert!(save_stadium_mappings_for_game_dir(&game_str, bad_key).is_err());

        let mut bad_disabled_club = CustomStadiumMappings::default_v1();
        bad_disabled_club.disabled_clubs.push(0);
        assert!(save_stadium_mappings_for_game_dir(&game_str, bad_disabled_club).is_err());
    }

    #[test]
    fn reports_corrupt_json_and_recovers_on_reset() {
        let tmp = tempdir().unwrap();
        let game_str = tmp.path().to_string_lossy().to_string();
        let target = mappings_file_path(tmp.path());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "{not valid json!!!").unwrap();

        let loaded = load_stadium_mappings_for_game_dir(&game_str).unwrap();
        assert!(loaded.file_exists);
        assert!(loaded.corrupt_error.is_some());

        let after_reset = reset_stadium_mappings_for_game_dir(&game_str).unwrap();
        assert!(after_reset.file_exists);
        assert!(after_reset.corrupt_error.is_none());
        assert_eq!(after_reset.mappings, CustomStadiumMappings::default_v1());
    }

    #[test]
    fn updates_external_stadium_priority_preserving_cfg_comments_and_sections() {
        let tmp = tempdir().unwrap();
        let game_str = tmp.path().to_string_lossy().to_string();
        let cfg_path = stadiums_cfg_path(tmp.path());
        fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
        let sample_cfg = concat!(
            "[Compatibility]\r\n",
            "## Keep this comment\r\n",
            "# Setting type: String\r\n",
            "# Default value: FMReduxFirst\r\n",
            "ExternalStadiumPriority = FMReduxFirst\r\n",
            "DisabledStadiums = \r\n",
            "\r\n",
            "[Crowd]\r\n",
            "ForceStadiumSlug = \r\n",
        );
        fs::write(&cfg_path, sample_cfg).unwrap();

        assert!(set_external_stadium_priority_for_game_dir(&game_str, "InvalidMode").is_err());

        let updated = set_external_stadium_priority_for_game_dir(&game_str, "ExternalFirst").unwrap();
        assert_eq!(updated.external_stadium_priority, "ExternalFirst");
        assert!(updated.cfg_exists);

        let raw = fs::read_to_string(&cfg_path).unwrap();
        assert!(raw.contains("## Keep this comment"));
        assert!(raw.contains("ExternalStadiumPriority = ExternalFirst"));
        assert!(raw.contains("[Crowd]"));
        assert!(raw.contains("ForceStadiumSlug ="));
        assert!(!raw.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));

        let back = set_external_stadium_priority_for_game_dir(&game_str, "FMReduxFirst").unwrap();
        assert_eq!(back.external_stadium_priority, "FMReduxFirst");
    }

    #[test]
    fn supports_64bit_club_ids_and_reads_last_match_ids() {
        let tmp = tempdir().unwrap();
        let game_str = tmp.path().to_string_lossy().to_string();
        let large_id: u64 = (u32::MAX as u64) + 12345;

        let mut club_mappings = BTreeMap::new();
        club_mappings.insert(large_id.to_string(), "papara_park".into());

        let input = CustomStadiumMappings {
            version: 1,
            club_mappings,
            stadium_mappings: BTreeMap::new(),
            disabled_clubs: vec![large_id],
            disabled_stadiums: Vec::new(),
        };

        let saved = save_stadium_mappings_for_game_dir(&game_str, input).unwrap();
        assert_eq!(
            saved
                .mappings
                .club_mappings
                .get(&large_id.to_string())
                .map(String::as_str),
            Some("papara_park")
        );
        assert_eq!(saved.mappings.disabled_clubs, vec![large_id]);

        let lm_path = last_match_ids_path(tmp.path());
        fs::create_dir_all(lm_path.parent().unwrap()).unwrap();
        fs::write(
            &lm_path,
            format!(
                r#"{{"homeTeamId":{large_id},"awayTeamId":1870,"stadiumId":70048844,"resolvedStadium":"papara_park","matchSource":"club:{large_id}->papara_park","updatedAtUtc":"2026-12-27T14:00:00Z"}}"#
            ),
        )
        .unwrap();

        let reloaded = load_stadium_mappings_for_game_dir(&game_str).unwrap();
        let lm = reloaded.last_match.expect("last_match should be parsed");
        assert_eq!(lm.home_team_id, large_id as i64);
        assert_eq!(lm.stadium_id, 70048844);
        assert_eq!(lm.resolved_stadium, "papara_park");
    }
}
