import type { CatalogItem, NewsItem, LanguageCode } from "../types";

const EN_CATALOG: Record<
  string,
  { name: string; summary: string; changelog?: string }
> = {
  "fmredux.turkce-spiker": {
    name: "FM27 Turkish Live Commentary (Yalçın Çetin + Nihat Kahveci)",
    summary:
      "4,559 mastered voice clips, 781 player names, dual-booth live match engine, and Süper Lig pre-match TV intro. · Early naming structure credit: boka (newbieboka — sortitoutsi.net/content/78090)",
    changelog:
      "v5.4.0: Ed25519-signed launch release — dual-booth live commentary, 781 player calls, and Süper Lig TV pre-match intro.",
  },
  "fmredux.broadcast-ui": {
    name: "FMRedux Broadcast UI — Süper Lig & European TV Overlay",
    summary:
      "18 live TV broadcast cards: live league standings, lineups by line, manager/card/sub morph animations, and 4K/Lite modes.",
    changelog:
      "v5.0.0: Ed25519-signed launch release — 18 live broadcast cards with Lite / Standard / Ultra performance presets.",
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
  "fmredux.logos-kits": {
    name: "FM27 Real Clubs Logos, Kits & Trophies Pack",
    summary:
      "High-resolution club crests, current-season kits, and competition trophies across Süper Lig and top 5 European leagues. Free forever.",
    changelog: "High-resolution crests and kits pack coming soon with one-click install.",
  },
  "fmredux.stadiums-3d": {
    name: "FM27 3D Stadiums & Night Match Atmosphere Pack",
    summary:
      "Realistic stadium floodlights, derby night lighting, LED pitch-side perimeter boards, and supporter banners.",
    changelog: "3D matchday lighting and stadium atmosphere upgrade coming soon.",
  },
  "fmredux.faces-hd": {
    name: "FM27 Süper Lig & Europe HD Cut-Out Faces Pack",
    summary:
      "Thousands of crisp HD cut-out portraits for players and managers with automatic profile sync. 100% free.",
    changelog: "Full Süper Lig and European squad portrait pack coming soon.",
  },
  "fmredux.tactics-data": {
    name: "FM27 Tactics, Training & Data Hub Pack",
    summary:
      "Pro match analysis custom views, Süper Lig & European tactic templates, training schedules, and scout filters.",
    changelog: "Pro tactic presets and scouting views collection coming soon.",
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
