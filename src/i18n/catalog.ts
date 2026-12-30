import type { CatalogItem, NewsItem, LanguageCode } from "../types";

const EN_CATALOG: Record<
  string,
  { name: string; summary: string; changelog?: string }
> = {
  "fmredux.turkce-spiker": {
    name: "FM27 Turkish Live Commentary (Yalçın Çetin + Nihat Kahveci)",
    summary:
      "Dual-booth live commentary engine with thousands of mastered clips, player spotlight, broadcast tempo modes, F9 in-game menu, and Süper Lig pre-match TV intro. · Early naming structure credit: boka (newbieboka — sortitoutsi.net/content/78090)",
    changelog:
      "v7.0+: Dual-booth live commentary, Non-Stop/Balanced/Critical tempo modes, Player Spotlight, and automatic vanilla subtitle hider.",
  },
  "fmredux.broadcast-ui": {
    name: "FMRedux Broadcast UI — Süper Lig & European TV Overlay",
    summary:
      "4K TV scoreboards across 8 tournaments (Süper Lig, 1. Lig, 2. Lig, 3. Lig, BAL, ZTK, Super Cup, Friendlies), top-right channel bugs, live other-match goal alerts, exterior flyovers, and Modular Scoreboard bridge.",
    changelog:
      "v5.4.0+: 8 tournament scoreboards, channel bugs, live other-match goal alerts, and read-only BroadcastScorebugEventBus bridge for Modular Scoreboard.",
  },
  "fmredux.modular-scoreboard": {
    name: "FMRedux Modular Süper Lig Scoreboard Add-on",
    summary:
      "Free 11-layout (V0–V10) modular scoreboard add-on with glass textures and 60 fps stinger animations exclusively for Trendyol Süper Lig matches. Other competitions keep Broadcast UI's scoreboard.",
    changelog:
      "11 layout presets (V0–V10), live goal/VAR/penalty/stats modules, and Broadcast UI v5.4.0+ event bridge. Coming soon to FMRedux Launcher.",
  },
  "fmredux.real-name-fix": {
    name: "FMRedux Real Name Fix (Self-Healing License & Real Names)",
    summary:
      "Automatically applies real club, competition, and national team names on launch via a self-healing BepInEx 6 plugin.",
    changelog:
      "v1.0.0: Self-healing BepInEx 6 Real Name Fix plugin resilient to FM27 updates.",
  },
  "fmredux.world-trophy-pack": {
    name: "FMRedux World Trophy Pack (HD Competition Trophies)",
    summary:
      "2,600+ high-resolution authentic competition trophies across Süper Lig, UEFA, and worldwide leagues. No BepInEx required.",
    changelog:
      "v1.0.0: 2,600+ HD competition trophies installed directly into Documents/graphics/trophies.",
  },
  "fmredux.faces-full": {
    name: "FMRedux Studio Player Faces Pack (26/27 · 190K+ Faces)",
    summary:
      "190,167 crystal-clear studio player and staff portraits converted via parallel PNG8 (.fmrpack). Compatible with FM27, FM24, FM23 & FM22.",
    changelog:
      "v2027.05: 190,167 high-definition 26/27 studio player and staff portraits with automatic multi-FM sharing.",
  },
  "fmredux.faces-cutout-full": {
    name: "FMRedux Cut-Out Faces Pack (Classic Cut · 566K+ Faces)",
    summary:
      "566,668 shoulder-up transparent cut-out player and staff portraits (250x250). 4.76 GB optimized .fmrpack — works on FM27, FM24, FM23 & FM22.",
    changelog:
      "v2027.00: 566,668 classic cut-out 250x250 portraits compressed from 14.8 GB to 4.76 GB.",
  },
  "fmredux.logos-full": {
    name: "FMRedux World Logo Megapack (91,340+ Club & League Crests)",
    summary:
      "91,340+ crisp standard & 20x20 small crests for every playable club, federation, and competition worldwide (.fmrpack).",
    changelog: "v2027.00: Complete global club & competition crest pack with multi-FM instant mount.",
  },
  "fmredux.kits-2d-full": {
    name: "FMRedux 2D Kits Megapack (Current Season Club & National Kits)",
    summary:
      "Thousands of high-definition home, away, and third 2D kits for leagues worldwide. Compatible with FM27, FM24, FM23 & FM22.",
    changelog: "v2027.01: Full current-season 2D kit collection in ultra-compact .fmrpack format.",
  },
  "fmredux.kits-3d-full": {
    name: "FMRedux 3D Matchday Kits Pack (FM27 Match Engine)",
    summary:
      "Authentic 3D on-pitch matchday jerseys tailored specifically for the Football Manager 27 Unity engine.",
    changelog: "v2027.03: High-resolution 3D kits calibrated for the FM27 match engine.",
  },
  "fmredux.manager-portrait": {
    name: "FMRedux Manager Portrait (Global In-Game Manager Photo)",
    summary:
      "Displays your custom manager portrait across Profile, Top Bar, Inbox, News, Press Conferences, Club, and Squad screens with 2s live hot-reload.",
    changelog:
      "Global in-game manager portrait — rolling out publicly in the Big Update.",
  },
  "fmredux.fm24-skin": {
    name: "FMRedux FM24 Classic Theme Pack",
    summary:
      "Refreshed dark theme bringing the classic Football Manager 24 interface layout and screen flow to FM27.",
    changelog:
      "FM27 27.2.1+ compatible classic theme — releasing publicly after tester sign-off.",
  },
  "fmredux.superlig-stadyum-3d": {
    name: "FMRedux 3D Stadium Pack (Süper Lig)",
    summary:
      "Custom 3D stadiums for the Big 4 (FB, GS, BJK, TS), 59 crowd choreographies, F1 live in-game stadium panel, competition-aware LED boards, and hot-reload Custom Stadium Mapping.",
    changelog:
      "Big 4 3D stadiums, 59 choreographies, F1 live panel, and Custom Stadium Mapping.",
  },
  "fmredux.pitch-weather": {
    name: "FMRedux Real Pitch & Weather (Photorealistic Turf & Dynamic Weather)",
    summary:
      "Photorealistic stadium turf, 12 mower patterns, 7 broadcast 3D LUT color grades, live player/snow footprints, dynamic rain/snow/fog, F2 live panel, Shift+F2 instant A/B compare, and F4 cinematic tour.",
    changelog:
      "12 mower patterns, 7 3D LUTs, live footprints, dynamic weather, F2 panel, Shift+F2 compare, and F4 cinematic tour.",
  },
  "fmredux.superlig-atmosfer": {
    name: "FMRedux 3D Matchday Atmosphere Pack",
    summary:
      "Club-specific crowd chants, Big 4 pre-match ceremonies and National Anthem, derby whistles, goal music, F3 live audio mixer, and automatic -12 dB commentary ducking.",
    changelog:
      "Big 4 ceremonies, National Anthem, crowd chants, F3 live mixer, and automatic commentary ducking.",
  },
  "fmredux.english-commentary": {
    name: "FM27 Live English Commentary Pack (Peter Drury + Ally McCoist)",
    summary:
      "3,670+ studio-grade voice clips, dual-booth banter, 1,850 player names, and live Player Spotlight commentary for stars.",
    changelog:
      "Peter Drury + Ally McCoist dual-booth live English commentary pack.",
  },
  "fmredux.club-hud": {
    name: "FMRedux Club HUD (Transfer Budget, Real Trophies & Calendar)",
    summary:
      "Live transfer budget HUD on transfer and scouting screens, real HD trophy graphics in club trophy rooms, and F10 Smart/Always/Off mode toggle.",
    changelog:
      "v1.5.2: Transfer budget HUD, real trophy room graphics, calendar holiday shortcut, and F10 display mode cycle.",
  },
};

const EN_DEMO_TITLES: Record<string, string> = {
  "Maç Önü Stüdyo Açılışı": "Pre-Match Studio Opening",
  "Kanté Gol Anlatımı": "Kanté Goal Call",
  "Ederson Kritik Kurtarış": "Ederson Crucial Save",
  "VAR Penaltı Gerilimi": "VAR Penalty Tension",
  "Nihat Kahveci Gol Analizi": "Nihat Kahveci Goal Analysis",
  "90+2' Muriqi Direk": "90+2' Muriqi Off the Post",
  "Maç Sonu Kapanış": "Full-Time Sign-Off",
};

const EN_NEWS: Record<string, { title: string; summary: string }> = {
  "turkce-spiker-v5-3-0": {
    title: "FM27 Turkish Live Commentary Is Out",
    summary:
      "Solo / Dual-Booth live co-host frequency control, 4,326 mastered clips, and 781 player calls.",
  },
  "fmredux-launcher-v0-3-0": {
    title: "FMRedux Launcher — Multi-FM Sync, Cut-Out Pack & Global Support",
    summary:
      "Direct fmredux.com login, strict security hardening, fast ZIP64 save backups, Real Name Fix, and full multi-language localization.",
  },
};

export function localizeCatalogItem(item: CatalogItem, lang: LanguageCode | string): CatalogItem {
  if (lang === "tr") return item;
  const ov = EN_CATALOG[item.id];
  return {
    ...item,
    name: ov?.name ?? item.name,
    summary: ov?.summary ?? item.summary,
    changelog: ov?.changelog ?? item.changelog,
    audioDemos: item.audioDemos.map((d) => ({
      ...d,
      title: EN_DEMO_TITLES[d.title] ?? d.title,
    })),
  };
}

export function localizeNewsItem(item: NewsItem, lang: LanguageCode | string): NewsItem {
  if (lang === "tr") return item;
  if (item.titleEn || item.summaryEn || item.bodyEn) {
    return {
      ...item,
      title: item.titleEn || item.title,
      summary: item.summaryEn || item.summary,
      body: item.bodyEn || item.body,
    };
  }
  const ov = EN_NEWS[item.slug];
  if (!ov) return item;
  return { ...item, title: ov.title, summary: ov.summary };
}
