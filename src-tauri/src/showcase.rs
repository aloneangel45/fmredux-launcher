use serde::{Deserialize, Serialize};
use crate::manifest::validate_mod_id;
use crate::security::{build_resilient_http_client, validate_https_url};

pub const CDN_SHOWCASE_URL: &str = "https://cdn.fmredux.com/launcher/showcase.json";
const MAX_SHOWCASE_SLIDES: usize = 20;
const MAX_PHOTOS_PER_SLIDE: usize = 12;
const MAX_DEMOS_PER_SLIDE: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShowcasePhoto {
    pub url: String,
    #[serde(default)]
    pub caption_tr: String,
    #[serde(default)]
    pub caption_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseAudioDemo {
    #[serde(default)]
    pub title_tr: String,
    #[serde(default)]
    pub title_en: String,
    pub src: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_sec: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseSlide {
    pub id: String,
    pub mod_id: String,
    pub tier: String, // "free" | "early_access"
    #[serde(default)]
    pub access_badge_tr: String,
    #[serde(default)]
    pub access_badge_en: String,
    pub title_tr: String,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub subtitle_tr: String,
    #[serde(default)]
    pub subtitle_en: String,
    #[serde(default)]
    pub highlights_tr: Vec<String>,
    #[serde(default)]
    pub highlights_en: Vec<String>,
    #[serde(default)]
    pub photos: Vec<ShowcasePhoto>,
    #[serde(default)]
    pub audio_demos: Vec<ShowcaseAudioDemo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_post_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseManifest {
    pub schema: u32,
    pub campaign_id: String,
    #[serde(default)]
    pub badge_tr: String,
    #[serde(default)]
    pub badge_en: String,
    #[serde(default)]
    pub title_tr: String,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub slides: Vec<ShowcaseSlide>,
}

fn is_safe_relative_media_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    trimmed.starts_with("/media/") || trimmed.starts_with("/art/")
}

pub fn is_trusted_media_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if is_safe_relative_media_path(trimmed) {
        return true;
    }
    let Ok(safe) = validate_https_url(trimmed, false) else {
        return false;
    };
    let lower = safe.to_ascii_lowercase();
    let Some(after) = lower.strip_prefix("https://") else {
        return false;
    };
    let authority = after.split(&['/', '?', '#'][..]).next().unwrap_or("");
    let host = authority.split(':').next().unwrap_or("");
    matches!(host, "cdn.fmredux.com" | "fmredux.com" | "www.fmredux.com")
}

pub fn sanitize_x_post_url(raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_string();
    if trimmed.is_empty() {
        return None;
    }
    let safe = validate_https_url(&trimmed, false).ok()?;
    let lower = safe.to_ascii_lowercase();
    let after = lower.strip_prefix("https://")?;
    let (authority, rest) = match after.find('/') {
        Some(idx) => (&after[..idx], &after[idx..]),
        None => return None,
    };
    let host = authority.split(':').next().unwrap_or("");
    if !matches!(host, "x.com" | "www.x.com" | "twitter.com" | "www.twitter.com") {
        return None;
    }
    let clean_path = rest.split(&['?', '#'][..]).next().unwrap_or("");
    if clean_path.len() <= 1 {
        return None;
    }
    Some(safe)
}

pub fn sanitize_showcase_manifest(mut manifest: ShowcaseManifest) -> Option<ShowcaseManifest> {
    if manifest.schema != 1 {
        return None;
    }
    manifest.campaign_id = manifest.campaign_id.trim().chars().take(80).collect();
    if manifest.campaign_id.is_empty()
        || !manifest
            .campaign_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return None;
    }

    let mut clean_slides = Vec::new();
    for mut slide in manifest.slides.into_iter().take(MAX_SHOWCASE_SLIDES) {
        if validate_mod_id(slide.mod_id.trim()).is_err() {
            continue;
        }
        slide.mod_id = slide.mod_id.trim().to_string();
        slide.id = if slide.id.trim().is_empty() {
            slide.mod_id.clone()
        } else {
            slide.id.trim().chars().take(64).collect()
        };
        slide.tier = if slide.tier.trim().eq_ignore_ascii_case("early_access") {
            "early_access".to_string()
        } else {
            "free".to_string()
        };
        slide.photos = slide
            .photos
            .into_iter()
            .filter(|p| is_trusted_media_url(&p.url))
            .take(MAX_PHOTOS_PER_SLIDE)
            .map(|mut p| {
                p.url = p.url.trim().to_string();
                p
            })
            .collect();
        if slide.photos.is_empty() {
            continue;
        }
        slide.audio_demos = slide
            .audio_demos
            .into_iter()
            .filter(|d| is_trusted_media_url(&d.src))
            .take(MAX_DEMOS_PER_SLIDE)
            .map(|mut d| {
                d.src = d.src.trim().to_string();
                d
            })
            .collect();
        slide.highlights_tr = slide
            .highlights_tr
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(5)
            .collect();
        slide.highlights_en = slide
            .highlights_en
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(5)
            .collect();
        slide.x_post_url = sanitize_x_post_url(slide.x_post_url);
        clean_slides.push(slide);
    }

    if clean_slides.is_empty() {
        return None;
    }
    manifest.slides = clean_slides;
    Some(manifest)
}

pub async fn fetch_remote_showcase() -> Option<ShowcaseManifest> {
    let client = build_resilient_http_client(4, None, Some(6)).ok()?;
    let resp = client.get(CDN_SHOWCASE_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed = resp.json::<ShowcaseManifest>().await.ok()?;
    sanitize_showcase_manifest(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> ShowcaseManifest {
        ShowcaseManifest {
            schema: 1,
            campaign_id: "launch-wave-2026-12-30".into(),
            badge_tr: "YENİ DALGA".into(),
            badge_en: "NEW DROP".into(),
            title_tr: "Vitrin".into(),
            title_en: "Showcase".into(),
            published_at: "2026-12-30".into(),
            slides: vec![ShowcaseSlide {
                id: "stadiums".into(),
                mod_id: "fmredux.superlig-stadyum-3d".into(),
                tier: "early_access".into(),
                access_badge_tr: "0. GÜN".into(),
                access_badge_en: "DAY 0".into(),
                title_tr: "3D Stadyumlar".into(),
                title_en: "3D Stadiums".into(),
                subtitle_tr: "Alt başlık".into(),
                subtitle_en: "Subtitle".into(),
                highlights_tr: vec!["a".into()],
                highlights_en: vec!["a".into()],
                photos: vec![
                    ShowcasePhoto {
                        url: "/media/showcase/stadium_01_kadikoy.jpg".into(),
                        caption_tr: "Kadıköy".into(),
                        caption_en: "Kadikoy".into(),
                    },
                    ShowcasePhoto {
                        url: "https://cdn.fmredux.com/media/shot.jpg".into(),
                        caption_tr: "CDN".into(),
                        caption_en: "CDN".into(),
                    },
                    ShowcasePhoto {
                        url: "https://evil.example.com/tracker.jpg".into(),
                        caption_tr: "Bad".into(),
                        caption_en: "Bad".into(),
                    },
                    ShowcasePhoto {
                        url: "/media/../secret.jpg".into(),
                        caption_tr: "Traversal".into(),
                        caption_en: "Traversal".into(),
                    },
                ],
                audio_demos: vec![
                    ShowcaseAudioDemo {
                        title_tr: "Demo".into(),
                        title_en: "Demo".into(),
                        src: "/media/showcase/audio/en_01_match_opening.mp3".into(),
                        duration_sec: Some(12),
                    },
                    ShowcaseAudioDemo {
                        title_tr: "Bad".into(),
                        title_en: "Bad".into(),
                        src: "http://evil.example.com/a.mp3".into(),
                        duration_sec: Some(5),
                    },
                ],
                x_post_url: Some("https://x.com/aloneangel20_1/status/123456".into()),
            }],
        }
    }

    #[test]
    fn sanitizes_media_and_x_post_urls_strictly() {
        let clean = sanitize_showcase_manifest(sample_manifest()).expect("valid manifest");
        assert_eq!(clean.slides.len(), 1);
        let s = &clean.slides[0];
        assert_eq!(s.photos.len(), 2);
        assert_eq!(s.audio_demos.len(), 1);
        assert_eq!(
            s.x_post_url.as_deref(),
            Some("https://x.com/aloneangel20_1/status/123456")
        );

        assert_eq!(
            sanitize_x_post_url(Some("https://evil.com/aloneangel20_1/status/1".into())),
            None
        );
        assert_eq!(sanitize_x_post_url(Some("https://x.com/".into())), None);
        assert_eq!(sanitize_x_post_url(Some("".into())), None);
    }

    #[test]
    fn rejects_invalid_schema_or_empty_slides() {
        let mut m = sample_manifest();
        m.schema = 2;
        assert!(sanitize_showcase_manifest(m).is_none());

        let mut empty = sample_manifest();
        empty.slides.clear();
        assert!(sanitize_showcase_manifest(empty).is_none());
    }
}
