use launcher_lib::crypto::{
    generate_keypair_b64, pubkey_from_secret_b64, sha256_file, sign_manifest_with_secret_b64,
    verify_manifest_signature_with_key,
};
use launcher_lib::manifest::{
    AccessTier, ConfigFieldSchema, ConfigFieldType, ConfigSchema, ConfigSectionSchema, GameCompat,
    InstallRule, ManifestFile, ModCategory, ModManifest, ModRequires, OverwriteMode,
    normalize_rel_slashes, validate_manifest,
};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:\n  fmredux-pack keygen --out <key_path>\n  fmredux-pack sign-spiker --dir <release_dir> --key <key_path>");
        std::process::exit(1);
    }

    match args[1].as_str() {
        "keygen" => {
            let out_idx = args.iter().position(|a| a == "--out").expect("--out required");
            let out_path = PathBuf::from(&args[out_idx + 1]);
            if out_path.exists() {
                let sec = fs::read_to_string(&out_path).expect("read existing key");
                let pubk = pubkey_from_secret_b64(&sec).expect("valid key");
                println!("KEY_EXISTS PUBKEY={pubk}");
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent).expect("create .secrets dir");
                }
                let (sec, pubk) = generate_keypair_b64();
                fs::write(&out_path, format!("{sec}\n")).expect("write secret key");
                println!("KEY_CREATED PUBKEY={pubk}");
            }
        }
        "sign-spiker" => {
            let dir_idx = args.iter().position(|a| a == "--dir").expect("--dir required");
            let key_idx = args.iter().position(|a| a == "--key").expect("--key required");
            let release_dir = PathBuf::from(&args[dir_idx + 1]);
            let key_path = PathBuf::from(&args[key_idx + 1]);
            sign_spiker(&release_dir, &key_path);
        }
        "sign-dir" => {
            let dir_idx = args.iter().position(|a| a == "--dir").expect("--dir required");
            let key_idx = args.iter().position(|a| a == "--key").expect("--key required");
            let pkg_dir = PathBuf::from(&args[dir_idx + 1]);
            let key_path = PathBuf::from(&args[key_idx + 1]);
            sign_existing_dir(&pkg_dir, &key_path);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}

fn collect_manifest_files(dir: &Path) -> Vec<ManifestFile> {
    let mut files: Vec<ManifestFile> = Vec::new();
    for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.path_is_symlink() || !entry.file_type().is_file() {
            continue;
        }
        let abs = entry.path();
        let rel = abs.strip_prefix(dir).expect("strip prefix");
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
        let meta = fs::metadata(abs).expect("metadata");
        let hash = sha256_file(abs).expect("sha256");
        files.push(ManifestFile {
            path: rel_str,
            sha256: hash,
            size: meta.len(),
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

fn sign_existing_dir(pkg_dir: &Path, key_path: &Path) {
    let sec = fs::read_to_string(key_path).expect("read secret key");
    let pubk = pubkey_from_secret_b64(&sec).expect("pubkey");
    let manifest_path = pkg_dir.join("fmredux.json");
    let raw = fs::read_to_string(&manifest_path).expect("read existing fmredux.json");
    let mut manifest: ModManifest = serde_json::from_str(&raw).expect("parse fmredux.json");
    manifest.files = collect_manifest_files(pkg_dir);
    manifest.signature = None;
    validate_manifest(&manifest).expect("manifest validation");
    sign_manifest_with_secret_b64(&mut manifest, &sec).expect("sign manifest");
    assert!(verify_manifest_signature_with_key(&manifest, &pubk));
    let json = serde_json::to_string_pretty(&manifest).expect("pretty json");
    fs::write(&manifest_path, json).expect("write fmredux.json");
    println!(
        "SIGNED {} ({} files) -> {} (sig={})",
        manifest.id,
        manifest.files.len(),
        manifest_path.display(),
        manifest.signature.as_deref().unwrap_or("")
    );
}

fn sign_spiker(release_dir: &Path, key_path: &Path) {
    if !release_dir.join("FM27TurkishCommentary.dll").is_file() {
        eprintln!(
            "FATAL: 'sign-spiker' can only be used on FM27TurkishCommentary (FM27TurkishCommentary.dll not found in {}). Use 'sign-dir' with an existing fmredux.json instead.",
            release_dir.display()
        );
        std::process::exit(2);
    }
    let sec = fs::read_to_string(key_path).expect("read secret key");
    let pubk = pubkey_from_secret_b64(&sec).expect("pubkey");

    let mut files: Vec<ManifestFile> = Vec::new();
    for entry in WalkDir::new(release_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let abs = entry.path();
        let rel = abs.strip_prefix(release_dir).expect("strip prefix");
        let rel_str = normalize_rel_slashes(&rel.to_string_lossy());
        if rel_str.ends_with(".bat") || rel_str == "fmredux.json" {
            continue;
        }
        let meta = fs::metadata(abs).expect("metadata");
        let hash = sha256_file(abs).expect("sha256");
        files.push(ManifestFile {
            path: rel_str,
            sha256: hash,
            size: meta.len(),
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let config_schema = ConfigSchema {
        sections: vec![
            ConfigSectionSchema {
                name: "Audio".into(),
                label: "Ses ve Miksaj".into(),
                label_en: Some("Audio & Mixing".into()),
                fields: vec![
                    ConfigFieldSchema {
                        key: "Volume".into(),
                        label: "Spiker Ses Seviyesi".into(),
                        label_en: Some("Commentary Volume".into()),
                        description: Some("Spiker ve yorumcu ana ses seviyesi (0.0 - 1.0)".into()),
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.0),
                        max: Some(1.0),
                        step: Some(0.05),
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "CriticalBoost".into(),
                        label: "Kritik An Ses Çarpanı".into(),
                        label_en: Some("Critical Moment Boost".into()),
                        description: Some("Gol ve kırmızı kartlarda ses çarpanı".into()),
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.5),
                        max: Some(1.5),
                        step: Some(0.05),
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "DuckOtherModAudio".into(),
                        label: "Gol Anında Diğer Modları Kıs".into(),
                        label_en: Some("Duck Other Mods on Goal".into()),
                        description: Some("Gollerde marş ve tribün seslerini kısarak spikeri öne çıkarır".into()),
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "DuckFactor".into(),
                        label: "Kısma Çarpanı".into(),
                        label_en: Some("Duck Factor".into()),
                        description: None,
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.1),
                        max: Some(1.0),
                        step: Some(0.05),
                        options: None,
                    },
                ],
            },
            ConfigSectionSchema {
                name: "BroadcastIntro".into(),
                label: "TV Maç Önü Jeneriği".into(),
                label_en: Some("Broadcast Intro".into()),
                fields: vec![
                    ConfigFieldSchema {
                        key: "EnableIntroSequence".into(),
                        label: "Maç Önü Sekansını Aç".into(),
                        label_en: Some("Enable Match Intro".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "IntroMode".into(),
                        label: "Jenerik Modu".into(),
                        label_en: Some("Intro Mode".into()),
                        description: None,
                        field_type: ConfigFieldType::Select,
                        min: None,
                        max: None,
                        step: None,
                        options: Some(vec![
                            "Full".into(),
                            "Quick".into(),
                            "BigMatchesOnly".into(),
                            "Off".into(),
                        ]),
                    },
                    ConfigFieldSchema {
                        key: "EnableBumperVideo".into(),
                        label: "Lig Jenerik Videosu".into(),
                        label_en: Some("League Bumper Video".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "EnableMatchCard".into(),
                        label: "Turnuva Maç Kartı".into(),
                        label_en: Some("Tournament Match Card".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                ],
            },
            ConfigSectionSchema {
                name: "Features".into(),
                label: "Yayın Zekası Özellikleri".into(),
                label_en: Some("Broadcast Features".into()),
                fields: vec![
                    ConfigFieldSchema {
                        key: "MomentumEngine".into(),
                        label: "Baskı / Momentum Yorumları".into(),
                        label_en: Some("Momentum Engine".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "VarDrama".into(),
                        label: "VAR Gerilim Sekansı".into(),
                        label_en: Some("VAR Drama".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "ShootoutNarration".into(),
                        label: "Seri Penaltı Anlatımı".into(),
                        label_en: Some("Shootout Narration".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "ReplayAnalysis".into(),
                        label: "Nihat Kahveci Gol Analizi".into(),
                        label_en: Some("Replay Analysis".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                ],
            },
            ConfigSectionSchema {
                name: "Playback".into(),
                label: "Anlatım Temposu".into(),
                label_en: Some("Commentary Pacing".into()),
                fields: vec![
                    ConfigFieldSchema {
                        key: "OnlyDuringHighlights".into(),
                        label: "Sadece Önemli Anlarda Konuş".into(),
                        label_en: Some("Only During Highlights".into()),
                        description: None,
                        field_type: ConfigFieldType::Boolean,
                        min: None,
                        max: None,
                        step: None,
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "BuildupCooldownSeconds".into(),
                        label: "Oyun Kurma Aralığı (sn)".into(),
                        label_en: Some("Buildup Cooldown (s)".into()),
                        description: None,
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.5),
                        max: Some(8.0),
                        step: Some(0.5),
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "PlayerCallCooldownSeconds".into(),
                        label: "Oyuncu İsim Aralığı (sn)".into(),
                        label_en: Some("Player Call Cooldown (s)".into()),
                        description: None,
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.5),
                        max: Some(5.0),
                        step: Some(0.1),
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "SamePlayerCooldownSeconds".into(),
                        label: "Aynı Oyuncu Tekrar Aralığı (sn)".into(),
                        label_en: Some("Same Player Cooldown (s)".into()),
                        description: None,
                        field_type: ConfigFieldType::Slider,
                        min: Some(1.0),
                        max: Some(10.0),
                        step: Some(0.2),
                        options: None,
                    },
                    ConfigFieldSchema {
                        key: "NihatFrequency".into(),
                        label: "Nihat Kahveci Sıklığı".into(),
                        label_en: Some("Nihat Frequency".into()),
                        description: None,
                        field_type: ConfigFieldType::Slider,
                        min: Some(0.0),
                        max: Some(2.0),
                        step: Some(0.5),
                        options: None,
                    },
                ],
            },
        ],
    };

    let mut manifest = ModManifest {
        schema: 1,
        id: "fmredux.turkce-spiker".into(),
        name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)".into(),
        summary: Some(
            "4.326 mastered ses klibi, 781 futbolcu ismi, çift sesli canlı yayın beyni ve Süper Lig TV maç önü jeneriği.".into(),
        ),
        version: "4.6.0".into(),
        author: "FMRedux".into(),
        category: ModCategory::Plugin,
        game: GameCompat {
            fm: "27".into(),
            build_min: Some("27.0.0".into()),
            build_max: Some("27.*".into()),
        },
        requires: ModRequires {
            bepinex: Some(">=6.0.0-be.738".into()),
            mods: vec![],
        },
        conflicts: vec!["tr.fm27.matchdaysounds-legacy".into()],
        install: vec![InstallRule {
            from: "".into(),
            to: "BepInEx/plugins/FM27TurkishCommentary/".into(),
            overwrite: OverwriteMode::Always,
        }],
        config_file: Some("BepInEx/config/tr.fm27.turkishcommentary.cfg".into()),
        config_schema: Some(config_schema),
        license: "free".into(),
        access: AccessTier::Public,
        contains_licensed_assets: false,
        executes_code: true,
        support_url: Some("https://fmredux.com/destek".into()),
        homepage_url: Some("https://fmredux.com/modlar/turkce-spiker-fm27".into()),
        changelog: Some(
            "v4.6.0: Deplasman golü ayrımı, 38 kaleci tek-klip kurtarış, şut/penaltı duygu-uyumlu zincir, 2 ayaklı rövanş toplam skor, Haftanın Maçı intro.".into(),
        ),
        files,
        signature: None,
    };

    validate_manifest(&manifest).expect("manifest validation");
    sign_manifest_with_secret_b64(&mut manifest, &sec).expect("sign manifest");
    assert!(verify_manifest_signature_with_key(&manifest, &pubk));

    let out_file = release_dir.join("fmredux.json");
    let json = serde_json::to_string_pretty(&manifest).expect("pretty json");
    fs::write(&out_file, json).expect("write fmredux.json");
    println!(
        "SIGNED {} files -> {} (sig={})",
        manifest.files.len(),
        out_file.display(),
        manifest.signature.as_deref().unwrap_or("")
    );
}
