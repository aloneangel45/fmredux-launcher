use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use crate::manifest::{ConfigFieldType, ConfigSchema};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfgEntry {
    pub section: String,
    pub key: String,
    pub value: String,
    pub description: String,
    pub setting_type: String,
    pub default_value: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfgSection {
    pub name: String,
    pub entries: Vec<CfgEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfgDocument {
    pub path: String,
    pub exists: bool,
    pub sections: Vec<CfgSection>,
}

fn infer_options(key: &str, description: &str) -> Vec<String> {
    if key.eq_ignore_ascii_case("IntroMode") {
        return vec![
            "Full".into(),
            "Quick".into(),
            "BigMatchesOnly".into(),
            "Off".into(),
        ];
    }
    // Check pattern like `Acceptable values: a, b, c`
    if let Some(idx) = description.to_ascii_lowercase().find("acceptable values:") {
        let rest = &description[idx + "acceptable values:".len()..];
        let opts: Vec<String> = rest
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !opts.is_empty() {
            return opts;
        }
    }
    Vec::new()
}

pub fn parse_cfg_str(path_str: &str, content: &str) -> CfgDocument {
    let mut sections: Vec<CfgSection> = Vec::new();
    let mut current_section = String::from("General");
    let mut pending_desc: Vec<String> = Vec::new();
    let mut pending_type = String::from("String");
    let mut pending_default = String::new();

    let push_section = |sections: &mut Vec<CfgSection>, name: &str| {
        if !sections.iter().any(|s| s.name == name) {
            sections.push(CfgSection {
                name: name.to_string(),
                entries: Vec::new(),
            });
        }
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            current_section = line[1..line.len() - 1].trim().to_string();
            push_section(&mut sections, &current_section);
            pending_desc.clear();
            pending_type = String::from("String");
            pending_default.clear();
            continue;
        }
        if let Some(desc) = line.strip_prefix("##") {
            let d = desc.trim();
            if !d.starts_with("Settings file was created") && !d.starts_with("Plugin GUID:") {
                pending_desc.push(d.to_string());
            }
            continue;
        }
        if let Some(meta) = line.strip_prefix('#') {
            let m = meta.trim();
            if let Some(t) = m.strip_prefix("Setting type:") {
                pending_type = t.trim().to_string();
            } else if let Some(dv) = m.strip_prefix("Default value:") {
                pending_default = dv.trim().to_string();
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let value = v.trim().to_string();
            let description = pending_desc.join(" ");
            let options = infer_options(&key, &description);
            push_section(&mut sections, &current_section);
            if let Some(sec) = sections.iter_mut().find(|s| s.name == current_section) {
                sec.entries.push(CfgEntry {
                    section: current_section.clone(),
                    key,
                    value,
                    description,
                    setting_type: pending_type.clone(),
                    default_value: pending_default.clone(),
                    options,
                });
            }
            pending_desc.clear();
            pending_type = String::from("String");
            pending_default.clear();
        }
    }

    CfgDocument {
        path: path_str.to_string(),
        exists: true,
        sections,
    }
}

pub fn read_cfg_file(path: &Path) -> Result<CfgDocument, String> {
    if !path.exists() {
        return Ok(CfgDocument {
            path: path.to_string_lossy().to_string(),
            exists: false,
            sections: Vec::new(),
        });
    }
    let content = fs::read_to_string(path).map_err(|e| format!("CFG okunamadı: {e}"))?;
    Ok(parse_cfg_str(&path.to_string_lossy(), &content))
}

pub fn update_cfg_str(
    original: &str,
    updates: &HashMap<(String, String), String>,
) -> String {
    let mut normalized_updates: Vec<(String, String, String)> = updates
        .iter()
        .map(|((sec, key), val)| (sec.clone(), key.clone(), val.clone()))
        .collect();
    normalized_updates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut current_section = String::new();
    let mut out_lines: Vec<String> = Vec::with_capacity(original.lines().count() + 8);
    let mut applied_indices: Vec<usize> = Vec::new();

    let flush_remaining_in_section = |sec_name: &str,
                                      out: &mut Vec<String>,
                                      updates_list: &[(String, String, String)],
                                      applied: &mut Vec<usize>| {
        if sec_name.is_empty() {
            return;
        }
        for (idx, (u_sec, u_key, u_val)) in updates_list.iter().enumerate() {
            if u_sec.eq_ignore_ascii_case(sec_name) && !applied.contains(&idx) {
                out.push(format!("{u_key} = {u_val}"));
                applied.push(idx);
            }
        }
    };

    for raw_line in original.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
            flush_remaining_in_section(
                &current_section,
                &mut out_lines,
                &normalized_updates,
                &mut applied_indices,
            );
            current_section = trimmed[1..trimmed.len() - 1].trim().to_string();
            out_lines.push(raw_line.to_string());
            continue;
        }
        if !trimmed.starts_with('#') && !trimmed.is_empty() && !current_section.is_empty() {
            if let Some((k, _)) = trimmed.split_once('=') {
                let key = k.trim();
                if let Some((idx, (_, _, new_val))) = normalized_updates
                    .iter()
                    .enumerate()
                    .find(|(_, (s, uk, _))| {
                        s.eq_ignore_ascii_case(&current_section) && uk.eq_ignore_ascii_case(key)
                    })
                {
                    applied_indices.push(idx);
                    out_lines.push(format!("{key} = {new_val}"));
                    continue;
                }
            }
        }
        out_lines.push(raw_line.to_string());
    }

    flush_remaining_in_section(
        &current_section,
        &mut out_lines,
        &normalized_updates,
        &mut applied_indices,
    );

    // Group remaining keys by brand-new sections (never duplicate headers)
    let mut new_sections: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (idx, (sec, key, val)) in normalized_updates.into_iter().enumerate() {
        if !applied_indices.contains(&idx) {
            new_sections.entry(sec).or_default().push((key, val));
        }
    }

    for (sec, kvs) in new_sections {
        if !out_lines.is_empty() && !out_lines.last().map(|l| l.is_empty()).unwrap_or(true) {
            out_lines.push(String::new());
        }
        out_lines.push(format!("[{sec}]"));
        for (key, val) in kvs {
            out_lines.push(format!("{key} = {val}"));
        }
    }

    let mut result = out_lines.join("\r\n");
    if !result.is_empty() {
        result.push_str("\r\n");
    }
    result
}

fn known_default_for_key(section: &str, key: &str) -> Option<&'static str> {
    match (
        section.to_ascii_lowercase().as_str(),
        key.to_ascii_lowercase().as_str(),
    ) {
        ("audio", "volume") => Some("0.85"),
        ("audio", "criticalboost") => Some("1.15"),
        ("audio", "duckothermodaudio") => Some("true"),
        ("audio", "duckfactor") => Some("0.35"),
        ("broadcastintro", "enableintrosequence") => Some("true"),
        ("broadcastintro", "intromode") => Some("Full"),
        ("broadcastintro", "enablebumpervideo") => Some("true"),
        ("broadcastintro", "enablematchcard") => Some("true"),
        ("features", "momentumengine") => Some("true"),
        ("features", "vardrama") => Some("true"),
        ("features", "shootoutnarration") => Some("true"),
        ("features", "replayanalysis") => Some("true"),
        ("playback", "onlyduringhighlights") => Some("false"),
        ("playback", "buildupcooldownseconds") => Some("2.5"),
        ("playback", "playercallcooldownseconds") => Some("1.4"),
        ("playback", "sameplayercooldownseconds") => Some("3.6"),
        ("playback", "nihatfrequency") => Some("1.0"),
        ("general", "performancemode") => Some("Standard"),
        _ => None,
    }
}

fn schema_default_value(section: &str, field: &crate::manifest::ConfigFieldSchema) -> String {
    if let Some(d) = known_default_for_key(section, &field.key) {
        return d.to_string();
    }
    match field.field_type {
        ConfigFieldType::Boolean => "true".into(),
        ConfigFieldType::Select => field
            .options
            .as_ref()
            .and_then(|o| o.first())
            .cloned()
            .unwrap_or_default(),
        ConfigFieldType::Slider | ConfigFieldType::Number => {
            if let (Some(mn), Some(mx)) = (field.min, field.max) {
                let mid = (mn + mx) / 2.0;
                format!("{mid:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            } else if let Some(mn) = field.min {
                mn.to_string()
            } else {
                "1".into()
            }
        }
        ConfigFieldType::Text => String::new(),
    }
}

/// Fills missing sections/keys from `ConfigSchema` so freshly installed mods can be configured
/// before the game is launched for the first time.
pub fn merge_cfg_with_schema(mut doc: CfgDocument, schema: Option<&ConfigSchema>) -> CfgDocument {
    let Some(schema) = schema else {
        return doc;
    };
    for s_sec in &schema.sections {
        if !doc
            .sections
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&s_sec.name))
        {
            doc.sections.push(CfgSection {
                name: s_sec.name.clone(),
                entries: Vec::new(),
            });
        }
        let target_sec = doc
            .sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case(&s_sec.name))
            .unwrap();

        for field in &s_sec.fields {
            let def = schema_default_value(&s_sec.name, field);
            if let Some(existing) = target_sec
                .entries
                .iter_mut()
                .find(|e| e.key.eq_ignore_ascii_case(&field.key))
            {
                if existing.default_value.is_empty() && !def.is_empty() {
                    existing.default_value = def;
                }
                if existing.options.is_empty() {
                    if let Some(opts) = &field.options {
                        existing.options = opts.clone();
                    }
                }
            } else {
                let st_type = match field.field_type {
                    ConfigFieldType::Boolean => "Boolean",
                    ConfigFieldType::Slider | ConfigFieldType::Number => "Single",
                    ConfigFieldType::Select | ConfigFieldType::Text => "String",
                };
                target_sec.entries.push(CfgEntry {
                    section: s_sec.name.clone(),
                    key: field.key.clone(),
                    value: def.clone(),
                    description: field.description.clone().unwrap_or_default(),
                    setting_type: st_type.into(),
                    default_value: def,
                    options: field.options.clone().unwrap_or_default(),
                });
            }
        }
    }
    doc
}

pub fn save_cfg_file(
    path: &Path,
    updates: &HashMap<(String, String), String>,
) -> Result<CfgDocument, String> {
    let existing = if path.exists() {
        fs::read_to_string(path).map_err(|e| format!("CFG okunamadı: {e}"))?
    } else {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("CFG klasörü oluşturulamadı: {e}"))?;
        }
        String::new()
    };
    let updated = update_cfg_str(&existing, updates);
    crate::security::atomic_write_bytes(path, updated.as_bytes())?;
    Ok(parse_cfg_str(&path.to_string_lossy(), &updated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{ConfigFieldSchema, ConfigSectionSchema};
    use tempfile::tempdir;

    #[test]
    fn round_trip_preserves_comments_on_real_spiker_cfg() {
        let sample = "## Settings file was created by plugin FM27\r\n[Audio]\r\n\r\n## Spiker ses seviyesi\r\n# Setting type: Single\r\n# Default value: 0.85\r\nVolume = 0.85\r\n\r\n[BroadcastIntro]\r\n# Setting type: String\r\nIntroMode = Full\r\n";
        let doc = parse_cfg_str("test.cfg", sample);
        assert_eq!(doc.sections.len(), 2);
        assert_eq!(doc.sections[0].entries[0].key, "Volume");
        assert_eq!(doc.sections[0].entries[0].value, "0.85");
        assert_eq!(doc.sections[1].entries[0].options.len(), 4);

        let mut upd = HashMap::new();
        upd.insert(("Audio".into(), "Volume".into()), "0.95".into());
        upd.insert(("BroadcastIntro".into(), "IntroMode".into()), "Quick".into());
        upd.insert(("BroadcastIntro".into(), "EnableBumperVideo".into()), "false".into());
        let saved = update_cfg_str(sample, &upd);
        assert!(saved.contains("## Spiker ses seviyesi"));
        assert!(saved.contains("# Default value: 0.85"));
        assert!(saved.contains("Volume = 0.95"));
        assert!(saved.contains("IntroMode = Quick"));
        assert!(saved.contains("EnableBumperVideo = false"));
        assert_eq!(saved.matches("[BroadcastIntro]").count(), 1);
    }

    #[test]
    fn seeds_missing_cfg_from_schema_and_writes_cleanly() {
        let tmp = tempdir().unwrap();
        let cfg_path = tmp.path().join("BepInEx/config/tr.fm27.turkishcommentary.cfg");
        let schema = ConfigSchema {
            sections: vec![ConfigSectionSchema {
                name: "Playback".into(),
                label: "Anlatım".into(),
                label_en: None,
                fields: vec![ConfigFieldSchema {
                    key: "NihatFrequency".into(),
                    label: "Nihat".into(),
                    label_en: None,
                    description: None,
                    field_type: ConfigFieldType::Slider,
                    min: Some(0.0),
                    max: Some(2.0),
                    step: Some(0.5),
                    options: None,
                }],
            }],
        };

        let raw = read_cfg_file(&cfg_path).unwrap();
        assert!(!raw.exists);
        let merged = merge_cfg_with_schema(raw, Some(&schema));
        assert_eq!(merged.sections.len(), 1);
        assert_eq!(merged.sections[0].entries[0].value, "1.0");

        let mut upd = HashMap::new();
        upd.insert(("Playback".into(), "NihatFrequency".into()), "0".into());
        save_cfg_file(&cfg_path, &upd).unwrap();
        let reread = read_cfg_file(&cfg_path).unwrap();
        assert!(reread.exists);
        assert_eq!(reread.sections[0].entries[0].value, "0");
    }

    #[test]
    fn parses_real_live_spiker_cfg_read_only() {
        let p = Path::new("D:\\SteamLibrary\\steamapps\\common\\Football Manager 27\\BepInEx\\config\\tr.fm27.turkishcommentary.cfg");
        if p.exists() {
            let doc = read_cfg_file(p).unwrap();
            assert!(doc.exists);
            assert!(doc.sections.len() >= 5);
        }
    }
}
