import type { CatalogItem, LanguageCode, ShowcaseManifest } from "../types";

export const DEFAULT_SHOWCASE: ShowcaseManifest = {
  schema: 1,
  campaignId: "launch-wave-2026-12-30",
  badgeTr: "YENİ DALGA VİTRİNİ",
  badgeEn: "NEW RELEASE SHOWCASE",
  titleTr: "Süper Lig 3D Stadyumlar, Atmosfer, İngilizce Spiker & 5 Ücretsiz Mod",
  titleEn: "3D Stadiums, Matchday Atmosphere, English Commentary & 5 Free Mods",
  publishedAt: "2026-12-30",
  slides: [
    {
      id: "superlig-stadyum-3d",
      modId: "fmredux.superlig-stadyum-3d",
      tier: "early_access",
      accessBadgeTr: "İLK SPONSOR + PRO / VIP · 28. GÜN ÜCRETSİZ",
      accessBadgeEn: "FIRST SPONSORS + PRO / VIP · FREE ON DAY 28",
      titleTr: "Süper Lig 3D Stadyumlar",
      titleEn: "Super Lig 3D Stadiums",
      subtitleTr:
        "Kadıköy, RAMS Park, Tüpraş ve Papara Park; 3 LOD optimizasyonu, dev tribün koreografileri, LED panolar ve canlı F1 kontrol paneliyle FM27 sahasında.",
      subtitleEn:
        "Kadikoy, RAMS Park, Tupras, and Papara Park rebuilt in 3D with 3-tier LODs, giant tifo choreographies, LED boards, and a live F1 control panel.",
      highlightsTr: [
        "4 büyük Süper Lig stadı: özel mimari, 3D taraftar yerleşimi ve yüksek FPS LOD geçişleri",
        "Maç içi dev koreografiler: Lefter, Şampiyonların Efendisi, 1903 Kartal ve 61 Trabzon",
        "Launcher'dan tek tık özel kulüp / stadyum ID eşleştirme ve harici mod öncelik anahtarı",
      ],
      highlightsEn: [
        "4 flagship stadiums with custom architecture, 3D crowd mapping, and high-FPS LODs",
        "Live matchday tifos: Lefter, Champion's Legacy, 1903 Eagle, and 61 Trabzon",
        "One-click custom ClubID/StadiumID mapping and external mod priority toggle in Launcher",
      ],
      photos: [
        {
          url: "/media/showcase/stadium_01_kadikoy.jpg",
          captionTr: "Kadıköy — Chobani Stadyumu 3D (Fenerbahçe)",
          captionEn: "Kadikoy — Chobani Stadium 3D (Fenerbahce)",
        },
        {
          url: "/media/showcase/stadium_03_tupras.jpg",
          captionTr: "Tüpraş Stadyumu 3D (Beşiktaş)",
          captionEn: "Tupras Stadium 3D (Besiktas)",
        },
        {
          url: "/media/showcase/stadium_04_papara_park.jpg",
          captionTr: "Papara Park / Şenol Güneş 3D (Trabzonspor)",
          captionEn: "Papara Park / Senol Gunes 3D (Trabzonspor)",
        },
        {
          url: "/media/showcase/stadium_05_koreo_fb.jpg",
          captionTr: "Kadıköy Koreografi — Ordinaryüs Lefter 10",
          captionEn: "Kadikoy Tifo — Legend Lefter 10",
        },
        {
          url: "/media/showcase/stadium_06_koreo_gs.jpg",
          captionTr: "RAMS Park Koreografi — Şampiyonların Efendisi",
          captionEn: "RAMS Park Tifo — Masters of Champions",
        },
        {
          url: "/media/showcase/stadium_07_koreo_bjk.jpg",
          captionTr: "Tüpraş Koreografi — 1903'ten Beri Kartal",
          captionEn: "Tupras Tifo — Eagle Since 1903",
        },
        {
          url: "/media/showcase/stadium_08_koreo_ts.jpg",
          captionTr: "Papara Park Koreografi — 61 Trabzon",
          captionEn: "Papara Park Tifo — 61 Trabzon",
        },
      ],
      audioDemos: [],
    },
    {
      id: "superlig-atmosfer",
      modId: "fmredux.superlig-atmosfer",
      tier: "early_access",
      accessBadgeTr: "İLK SPONSOR + PRO / VIP · 28. GÜN ÜCRETSİZ",
      accessBadgeEn: "FIRST SPONSORS + PRO / VIP · FREE ON DAY 28",
      titleTr: "Süper Lig Maç Günü Atmosfer",
      titleEn: "Super Lig Matchday Atmosphere",
      subtitleTr:
        "Gerçek tribün meşaleleri, maç önü seremoniler, kulübe özel çıkış müzikleri ve spikerle çakışmayan akıllı -12 dB ses mikseri.",
      subtitleEn:
        "Authentic matchday flares, walkout ceremonies, club-specific anthems, and a smart -12 dB ducking mixer tuned for live commentary.",
      highlightsTr: [
        "FB, GS, BJK ve TS için renkli tribün meşaleleri, seremoni ve özel çıkış müzikleri",
        "Spiker konuştuğunda otomatik alçalan dengeli tribün sesi (F3 canlı mikser)",
        "Aşağıdaki 4 kulüp örneğini doğrudan buradan dinleyebilirsin",
      ],
      highlightsEn: [
        "Club-colored flares, walkout ceremonies, and authentic anthems for FB, GS, BJK, and TS",
        "Smart crowd ducking whenever commentary speaks (live F3 mixer)",
        "Preview all 4 club walkout audio samples right below",
      ],
      photos: [
        {
          url: "/media/showcase/atmosfer_01_fb_mesale.jpg",
          captionTr: "Fenerbahçe — Mavi-Sarı Meşale & Tribün Seremonisi",
          captionEn: "Fenerbahce — Blue & Yellow Flare Ceremony",
        },
        {
          url: "/media/showcase/atmosfer_02_gs_mesale.jpg",
          captionTr: "Galatasaray — Sarı-Kırmızı Meşale & Diziliş",
          captionEn: "Galatasaray — Yellow & Red Flare Lineup",
        },
        {
          url: "/media/showcase/atmosfer_03_bjk_mesale.jpg",
          captionTr: "Beşiktaş — Siyah-Beyaz Meşale & Diziliş",
          captionEn: "Besiktas — Black & White Flare Lineup",
        },
        {
          url: "/media/showcase/atmosfer_04_ts_mesale.jpg",
          captionTr: "Trabzonspor — Bordo-Mavi Meşale & ATAM Tribünü",
          captionEn: "Trabzonspor — Claret & Blue Flare Stand",
        },
      ],
      audioDemos: [
        {
          titleTr: "Fenerbahçe — Mohikan Çıkış (14 sn)",
          titleEn: "Fenerbahce — Mohikan Walkout (14s)",
          src: "/media/showcase/audio/atm_01_fb_mohikan.mp3",
          durationSec: 14,
        },
        {
          titleTr: "Galatasaray — Warchant Çıkış (14 sn)",
          titleEn: "Galatasaray — Warchant Walkout (14s)",
          src: "/media/showcase/audio/atm_02_gs_warchant.mp3",
          durationSec: 14,
        },
        {
          titleTr: "Beşiktaş — Gururlan Çıkış (14 sn)",
          titleEn: "Besiktas — Gururlan Walkout (14s)",
          src: "/media/showcase/audio/atm_03_bjk_gururlan.mp3",
          durationSec: 14,
        },
        {
          titleTr: "Trabzonspor — Kemençe Çıkış (14 sn)",
          titleEn: "Trabzonspor — Kemence Walkout (14s)",
          src: "/media/showcase/audio/atm_04_ts_kemence.mp3",
          durationSec: 14,
        },
      ],
    },
    {
      id: "english-commentary",
      modId: "fmredux.english-commentary",
      tier: "early_access",
      accessBadgeTr: "İLK SPONSOR + PRO / VIP · 28. GÜN ÜCRETSİZ",
      accessBadgeEn: "FIRST SPONSORS + PRO / VIP · FREE ON DAY 28",
      titleTr: "İngilizce Canlı Spiker (Peter Drury + Ally McCoist)",
      titleEn: "Live English Commentary (Peter Drury + Ally McCoist)",
      subtitleTr:
        "3.670+ mastered İngilizce ses klibiyle çift kabin canlı yayın deneyimi: maç önü açılışları, gol patlamaları, kritik kurtarışlar ve anlık diyaloglar.",
      subtitleEn:
        "Dual-booth English commentary featuring 3,670+ mastered clips: match openings, thunderous goal calls, huge saves, and natural co-commentary.",
      highlightsTr: [
        "Peter Drury ana anlatım + Ally McCoist canlı tekrar yorumları",
        "Türkçe Spiker ile aynı Launcher'dan tek tıkla çakışmasız geçiş",
        "Aşağıdaki 5 gerçek ses klibini şimdi Play'e basıp dinle",
      ],
      highlightsEn: [
        "Peter Drury play-by-play paired with Ally McCoist replay analysis",
        "Conflict-free one-click switching with Turkish Commentary inside Launcher",
        "Listen to 5 mastered live audio samples right below",
      ],
      photos: [
        {
          url: "/media/showcase/spiker_01_gs_live_match.jpg",
          captionTr: "RAMS Park — Maç Önü TV Başlık & Yayın Atmosferi",
          captionEn: "RAMS Park — Pre-Match Broadcast Title & Atmosphere",
        },
        {
          url: "/media/showcase/spiker_02_bjk_walkout.jpg",
          captionTr: "Tüpraş Stadyumu — Takımların Tünel Çıkışı",
          captionEn: "Tupras Stadium — Live Tunnel Walkout",
        },
      ],
      audioDemos: [
        {
          titleTr: "Peter Drury — Maç Açılışı",
          titleEn: "Peter Drury — Match Opening",
          src: "/media/showcase/audio/en_01_match_opening.mp3",
          durationSec: 12,
        },
        {
          titleTr: "Peter Drury — Gol Coşkusu",
          titleEn: "Peter Drury — Goal Roar",
          src: "/media/showcase/audio/en_02_goal_roar.mp3",
          durationSec: 12,
        },
        {
          titleTr: "Peter Drury — Kritik Kurtarış",
          titleEn: "Peter Drury — Big Save",
          src: "/media/showcase/audio/en_03_big_save.mp3",
          durationSec: 9,
        },
        {
          titleTr: "Ally McCoist — Gol Tekrar Yorumu",
          titleEn: "Ally McCoist — Goal Replay",
          src: "/media/showcase/audio/en_04_mccoist_replay.mp3",
          durationSec: 10,
        },
        {
          titleTr: "Drury + McCoist — Canlı Diyalog",
          titleEn: "Drury + McCoist — Live Dialogue",
          src: "/media/showcase/audio/en_05_drury_mccoist_dialogue.mp3",
          durationSec: 12,
        },
      ],
    },
    {
      id: "fm24-skin",
      modId: "fmredux.fm24-skin",
      tier: "free",
      accessBadgeTr: "ÜCRETSİZ",
      accessBadgeEn: "FREE",
      titleTr: "FM24 Klasik Tema Paketi",
      titleEn: "FM24 Classic Skin Pack",
      subtitleTr:
        "FM27'ye alışık olduğun FM24 hızını ve sadeliğini geri getirir. Yeniden düzenlenen Ana Sayfa, Kadro, Oyuncu Profili ve Taktik ekranlarıyla sıfır karmaşa.",
      subtitleEn:
        "Brings back the beloved FM24 speed and readability inside FM27 with clean Home, Squad, Player Profile, and Tactics layouts.",
      highlightsTr: [
        "16×5 kompakt Ana Sayfa özeti ve net lig tablosu okunabilirliği",
        "Hızlı Kadro, Oyuncu Profili ve Taktik yerleşimleri — güncel 27.2+ uyumlu",
        "Sonsuza kadar ücretsiz ve tam hızda tek tık kurulum",
      ],
      highlightsEn: [
        "Compact Home overview with razor-sharp league table readability",
        "Refined Squad, Player Profile, and Tactics layouts compatible with 27.2+",
        "Free forever with instant one-click Launcher installation",
      ],
      photos: [
        {
          url: "/media/showcase/skin_01_home.jpg",
          captionTr: "FM24 Klasik Tema — Ana Sayfa",
          captionEn: "FM24 Classic Skin — Home Screen",
        },
        {
          url: "/media/showcase/skin_02_squad.jpg",
          captionTr: "FM24 Klasik Tema — Kadro Ekranı",
          captionEn: "FM24 Classic Skin — Squad View",
        },
        {
          url: "/media/showcase/skin_03_player.jpg",
          captionTr: "FM24 Klasik Tema — Oyuncu Profili (Mert Müldür)",
          captionEn: "FM24 Classic Skin — Player Profile",
        },
        {
          url: "/media/showcase/skin_04_tactics.jpg",
          captionTr: "FM24 Klasik Tema — Taktik Ekranı",
          captionEn: "FM24 Classic Skin — Tactics Screen",
        },
      ],
      audioDemos: [],
    },
    {
      id: "pitch-weather",
      modId: "fmredux.pitch-weather",
      tier: "free",
      accessBadgeTr: "ÜCRETSİZ",
      accessBadgeEn: "FREE",
      titleTr: "Real Pitch & Weather",
      titleEn: "Real Pitch & Weather",
      subtitleTr:
        "Premier Lig zümrüt çiminden derbi güneş ışığına, ağır çamurdan yağmurlu geceye ve turuncu çizgili kış karına kadar 12 dinamik zemin ve hava durumu preset'i.",
      subtitleEn:
        "12 dynamic pitch and weather presets ranging from emerald Premier League turf and sunlit derby patterns to heavy mud, rain, and orange-line snow.",
      highlightsTr: [
        "F4 / Shift+F4 / Ctrl+F4 ile maç içinde anlık zemin ve hava geçişi",
        "Gerçekçi çamur aşınması, su sıçrama FX ve karlı zeminde turuncu çizgiler",
        "Performans dostu doku profilleri — herkese sonsuza kadar ücretsiz",
      ],
      highlightsEn: [
        "Live in-match switching with F4 / Shift+F4 / Ctrl+F4 shortcuts",
        "Realistic mud wear, rain splash FX, and orange-line snow visibility",
        "Performance-friendly presets — free forever for everyone",
      ],
      photos: [
        {
          url: "/media/showcase/pitch_01_emerald.jpg",
          captionTr: "FC26 Zümrüt — Premier Lig Çim",
          captionEn: "FC26 Emerald — Premier League Turf",
        },
        {
          url: "/media/showcase/pitch_02_sunrays.jpg",
          captionTr: "Güneş Işığı — Derbi Şov (Radial Çim Deseni)",
          captionEn: "Sunlight — Derby Show (Radial Mow Pattern)",
        },
        {
          url: "/media/showcase/pitch_03_mud.jpg",
          captionTr: "Çamur Deryası — Koyu Çamur",
          captionEn: "Heavy Mud Pitch Preset",
        },
        {
          url: "/media/showcase/pitch_04_rainy_night.jpg",
          captionTr: "Yağmurlu Gece — Su Sıçrama FX",
          captionEn: "Rainy Night — Splash FX",
        },
        {
          url: "/media/showcase/pitch_05_snow.jpg",
          captionTr: "Kış Karı — Turuncu Çizgi & Kar İzi",
          captionEn: "Winter Snow — Orange Lines & Footprints",
        },
      ],
      audioDemos: [],
    },
    {
      id: "modular-scoreboard",
      modId: "fmredux.modular-scoreboard",
      tier: "free",
      accessBadgeTr: "ÜCRETSİZ",
      accessBadgeEn: "FREE",
      titleTr: "Modüler Süper Lig Skorbord & TV Yayın Paketi",
      titleEn: "Modular Super Lig Scoreboard & TV Broadcast UI",
      subtitleTr:
        "Gerçek yayıncı grafikleri, canlı puan ve topla oynama bantları, oyuncu karşılaştırma radar kartları ve V0–V10 arası özelleştirilebilir skorbord yerleşimi.",
      subtitleEn:
        "Authentic broadcast graphics, live score & possession lower-thirds, head-to-head radar cards, and customizable V0–V10 scoreboard layouts.",
      highlightsTr: [
        "Maç önü TV başlık kartı, hat-hat kadro ve Karşı Karşıya radar grafikleri",
        "Launcher'dan V0–V10 yerleşim, 8 turnuva teması ve kanal logosu seçimi",
        "Canlı maç içi topla oynama, kart ve değişiklik morph modülleri",
      ],
      highlightsEn: [
        "Pre-match TV title cards, lineups, and head-to-head radar comparisons",
        "V0–V10 layout picker, 8 tournament themes, and channel bug selector in Launcher",
        "Dynamic in-match possession, card, and substitution morph modules",
      ],
      photos: [
        {
          url: "/media/showcase/broadcast_01_match_intro.jpg",
          captionTr: "Maç Önü TV Başlık Kartı (FB v Eyüpspor)",
          captionEn: "Pre-Match TV Title Card",
        },
        {
          url: "/media/showcase/broadcast_02_radar_card.jpg",
          captionTr: "Karşı Karşıya Radar Kartı (Muriqi vs Barasi)",
          captionEn: "Head-to-Head Radar Card",
        },
        {
          url: "/media/showcase/broadcast_03_live_hud.jpg",
          captionTr: "Temiz Maç İçi Modüler Skorbord & beIN SPORTS 1",
          captionEn: "Clean In-Match Modular Scoreboard & Channel Bug",
        },
        {
          url: "/media/showcase/broadcast_04_live_table.jpg",
          captionTr: "Canlı Skor Alt Bant & Topla Oynama Modülü",
          captionEn: "Live Score Lower-Third & Possession Module",
        },
      ],
      audioDemos: [],
    },
    {
      id: "manager-portrait",
      modId: "fmredux.manager-portrait",
      tier: "free",
      accessBadgeTr: "ÜCRETSİZ",
      accessBadgeEn: "FREE",
      titleTr: "Manager Portrait",
      titleEn: "Manager Portrait",
      subtitleTr:
        "Kendi fotoğrafını tek tıkla Launcher'dan yükle; hem Broadcast UI TV kartlarında hem de FM27 oyun içi teknik direktör profilinde otomatik görünsün.",
      subtitleEn:
        "Upload your own photo once inside the Launcher and see it synced automatically across Broadcast UI cards and your FM27 manager profile.",
      highlightsTr: [
        "Launcher içinden PNG/JPG/WebP yükleme ve canlı yayın kartı önizlemesi",
        "Oyun içi menajer UID'sini otomatik algılar ve profil görselini eşitler",
        "Aynı anda TV Yayın skorbord kartlarında kendi adın ve fotoğrafın çıkar",
      ],
      highlightsEn: [
        "One-click PNG/JPG/WebP upload with instant Broadcast UI preview",
        "Auto-detects your career manager UID and syncs the in-game portrait",
        "Shows your photo and name automatically on live TV broadcast cards",
      ],
      photos: [
        {
          url: "/media/showcase/manager_01_launcher.jpg",
          captionTr: "Launcher İçi Manager Portrait Yükleyici",
          captionEn: "Launcher Manager Portrait Uploader",
        },
        {
          url: "/media/showcase/manager_02_ingame.jpg",
          captionTr: "FM27 Oyun İçi Menajer Profili",
          captionEn: "FM27 In-Game Manager Profile",
        },
      ],
      audioDemos: [],
    },
    {
      id: "turkce-spiker",
      modId: "fmredux.turkce-spiker",
      tier: "free",
      accessBadgeTr: "ÜCRETSİZ GÜNCELLEME",
      accessBadgeEn: "FREE UPDATE",
      titleTr: "Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)",
      titleEn: "Turkish Live Commentary (Yalcin Cetin + Nihat Kahveci)",
      subtitleTr:
        "Güncellenmiş yayın temposu, daha hızlı gol/kurtarış senkronizasyonu ve tek spiker / çift kabin kontrolüyle FM27'nin en popüler ücretsiz modu.",
      subtitleEn:
        "Updated broadcast pacing, tighter goal/save synchronization, and solo or dual-booth control in FM27's flagship free commentary mod.",
      highlightsTr: [
        "Maç önü stüdyo, gol anonsu, VAR gerilimi, kurtarış ve Nihat Kahveci yorumu",
        "Launcher üzerinden yayın temposu, yorumcu sıklığı ve altyazı kontrolü",
        "Aşağıdaki 5 canlı ses örneğini hemen dinleyebilirsin",
      ],
      highlightsEn: [
        "Pre-match studio, goal calls, VAR drama, big saves, and Nihat Kahveci analysis",
        "Control broadcast tempo, co-commentator frequency, and subtitles in Launcher",
        "Listen to 5 live match audio samples directly below",
      ],
      photos: [
        {
          url: "/media/showcase/spiker_tr_kante_goal.jpg",
          captionTr: "Türkçe Spiker — Kante Gol Anı",
          captionEn: "Turkish Commentary — Kante Goal Call",
        },
        {
          url: "/media/showcase/spiker_tr_ederson_save.jpg",
          captionTr: "Türkçe Spiker — Ederson Kritik Kurtarış",
          captionEn: "Turkish Commentary — Ederson Big Save",
        },
      ],
      audioDemos: [
        {
          titleTr: "Maç Önü Stüdyo Açılışı",
          titleEn: "Pre-Match Studio Opening",
          src: "/media/demos/live_prematch.mp3",
          durationSec: 7,
        },
        {
          titleTr: "Kanté Gol Anlatımı",
          titleEn: "Kante Goal Call",
          src: "/media/demos/live_kante_goal.mp3",
          durationSec: 13,
        },
        {
          titleTr: "Ederson Kritik Kurtarış",
          titleEn: "Ederson Big Save",
          src: "/media/demos/live_ederson_save.mp3",
          durationSec: 10,
        },
        {
          titleTr: "VAR Penaltı Gerilimi",
          titleEn: "VAR Penalty Tension",
          src: "/media/demos/live_var_penalty.mp3",
          durationSec: 8,
        },
        {
          titleTr: "Nihat Kahveci Gol Analizi",
          titleEn: "Nihat Kahveci Replay Analysis",
          src: "/media/demos/live_nihat_replay.mp3",
          durationSec: 7,
        },
      ],
    },
  ],
};

export function shortShowcaseLabel(modId: string, lang: LanguageCode): string {
  const isTr = lang === "tr";
  switch (modId) {
    case "fmredux.superlig-stadyum-3d":
      return isTr ? "3D Stadyum" : "3D Stadiums";
    case "fmredux.superlig-atmosfer":
      return isTr ? "Atmosfer" : "Atmosphere";
    case "fmredux.english-commentary":
      return isTr ? "EN Spiker" : "EN Comm";
    case "fmredux.fm24-skin":
      return isTr ? "FM24 Tema" : "FM24 Skin";
    case "fmredux.pitch-weather":
      return isTr ? "Çim & Hava" : "Pitch FX";
    case "fmredux.modular-scoreboard":
      return isTr ? "Skorbord" : "Scoreboard";
    case "fmredux.manager-portrait":
      return isTr ? "Menajer" : "Portrait";
    case "fmredux.turkce-spiker":
      return isTr ? "TR Spiker" : "TR Comm";
    default:
      return modId.replace(/^fmredux\./i, "");
  }
}

export function mergeShowcaseIntoCatalog(
  catalog: CatalogItem[],
  showcase: ShowcaseManifest,
  lang: LanguageCode
): CatalogItem[] {
  if (!showcase.slides.length) return catalog;
  const byModId = new Map(showcase.slides.map((s) => [s.modId, s]));
  const isTr = lang === "tr";

  return catalog.map((item) => {
    const slide = byModId.get(item.id);
    if (!slide) return item;

    const slideShots = slide.photos.map((p) => p.url);
    const mergedShots = [...slideShots];
    for (const s of item.screenshots) {
      if (!mergedShots.includes(s)) mergedShots.push(s);
    }

    const slideDemos = slide.audioDemos.map((d) => ({
      title: isTr ? d.titleTr || d.titleEn : d.titleEn || d.titleTr,
      src: d.src,
    }));
    const seenAudio = new Set(slideDemos.map((d) => d.src));
    const mergedDemos = [...slideDemos];
    for (const d of item.audioDemos) {
      if (!seenAudio.has(d.src)) {
        seenAudio.add(d.src);
        mergedDemos.push(d);
      }
    }

    return {
      ...item,
      screenshots: mergedShots,
      audioDemos: mergedDemos,
    };
  });
}
