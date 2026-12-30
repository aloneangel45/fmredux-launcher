import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AuthSessionStatus,
  BepInExStatus,
  BootstrapResponse,
  BugReportInput,
  CacheClearResult,
  CatalogItem,
  CfgDocument,
  CreatorApplicationInput,
  CreatorApplicationResult,
  CustomOrderItem,
  CustomStadiumMappings,
  DeltaPatchStep,
  DiagnosticReport,
  DownloadProgress,
  ExternalModItem,
  ExternalModKind,
  ExternalStadiumPriority,
  ExtrasStatus,
  InstalledMod,
  LauncherSettings,
  LegalDocsBundle,
  LocalModInspection,
  ManagerPhotoState,
  NewsItem,
  ProtectedDownloadInfo,
  RedeemCodeResult,
  StadiumMappingsResponse,
  SupportBundleResult,
  SaveBackupResult,
  UpdateReport,
  UserEntitlements,
} from "../types";

export const APP_VERSION = "0.1.14";

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let previewState: {
  installed: boolean;
  enabled: boolean;
  settings: LauncherSettings;
  activeProfileId: string;
  externalMods: ExternalModItem[];
} = {
  installed: false,
  enabled: true,
  activeProfileId: "default-superlig",
  externalMods: [
    {
      id: "ext:editorData:pack:world-leagues-megapack",
      kind: "editorData",
      targets: [
        "UEFA Albania.fmf",
        "UEFA Andorra.fmf",
        "AFC Japan.fmf",
        "CAF Morocco.fmf",
      ],
      displayName: "Dünya Ligleri Megapack (UEFA · AFC · CAF · CONCACAF)",
      enabled: true,
      activeCount: 4,
      totalCount: 4,
      sizeBytes: 3_420_000,
      locationLabel: "Belgeler/editor data",
      parentDir: "C:\\Users\\Player\\Documents\\Sports Interactive\\Football Manager 27\\editor data",
      subItems: [
        { target: "UEFA Albania.fmf", displayName: "UEFA Albania.fmf", enabled: true, sizeBytes: 22084 },
        { target: "UEFA Andorra.fmf", displayName: "UEFA Andorra.fmf", enabled: true, sizeBytes: 18625 },
        { target: "AFC Japan.fmf", displayName: "AFC Japan.fmf", enabled: true, sizeBytes: 19963 },
        { target: "CAF Morocco.fmf", displayName: "CAF Morocco.fmf", enabled: true, sizeBytes: 19417 },
      ],
    },
    {
      id: "ext:pluginDir:StadiumInjection",
      kind: "pluginDir",
      targets: ["StadiumInjection"],
      displayName: "StadiumInjection",
      enabled: true,
      activeCount: 1,
      totalCount: 1,
      sizeBytes: 18_400_000,
      locationLabel: "BepInEx/plugins",
      parentDir: "D:\\SteamLibrary\\steamapps\\common\\Football Manager 27\\BepInEx\\plugins",
      companionNote: "+ CustomStadium",
    },
    {
      id: "ext:graphics:faces/DF11 Pure - Megapack Men FM26",
      kind: "graphics",
      targets: ["faces/DF11 Pure - Megapack Men FM26"],
      displayName: "DF11 Pure - Megapack Men FM26",
      enabled: true,
      activeCount: 1,
      totalCount: 1,
      sizeBytes: 9_800_000_000,
      locationLabel: "Belgeler/graphics/faces",
      parentDir: "C:\\Users\\Player\\Documents\\Sports Interactive\\Football Manager 27\\graphics\\faces",
    },
  ],
  settings: {
    language: "tr",
    theme: "dark",
    downloadLimitMbps: 0,
    telemetryEnabled: false,
    crashReportsEnabled: false,
    onboardingCompleted: true,
    apiBaseUrl: "https://fmredux.com",
    hideBepinexConsole: true,
    discordRpcEnabled: true,
    betaChannelEnabled: true,
    lastSeenVersion: "0.0.8",
  },
};

function previewBootstrap(): BootstrapResponse {
  const installedMods: InstalledMod[] = previewState.installed
    ? [
        {
          id: "fmredux.turkce-spiker",
          name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)",
          author: "FMRedux",
          category: "plugin",
          activeVersion: "4.6.0",
          autoUpdate: true,
          supportUrl: "https://fmredux.com/destek",
          versions: [
            {
              version: "4.6.0",
              packageDir: "D:\\FMReduxLibrary\\packages\\fmredux.turkce-spiker\\4.6.0",
              trust: "verified",
              installedAt: "2026-12-09T14:00:00Z",
              manifest: {
                schema: 1,
                id: "fmredux.turkce-spiker",
                name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)",
                summary:
                  "4.326 mastered ses klibi, 781 futbolcu ismi, çift sesli canlı yayın beyni ve Süper Lig TV maç önü jeneriği.",
                version: "4.6.0",
                author: "FMRedux",
                category: "plugin",
                game: { fm: "27", buildMin: "27.0.0", buildMax: "27.*" },
                conflicts: ["tr.fm27.matchdaysounds-legacy"],
                configFile: "BepInEx/config/tr.fm27.turkishcommentary.cfg",
                license: "free",
                access: "public",
                containsLicensedAssets: false,
                executesCode: true,
                supportUrl: "https://fmredux.com/destek",
                homepageUrl: "https://fmredux.com/modlar/turkce-spiker",
                changelog:
                  "v4.6.0: Deplasman golü ayrımı, 38 kaleci tek-klip kurtarış, şut/penaltı duygu-uyumlu zincir, 2 ayaklı rövanş toplam skor, Haftanın Maçı intro.",
                files: [
                  { path: "FM27TurkishCommentary.dll", sha256: "0".repeat(64), size: 225792 },
                  { path: "NLayer.dll", sha256: "2".repeat(64), size: 72192 },
                  { path: "audio.dat", sha256: "1".repeat(64), size: 242159560 },
                  { path: "event_map.json", sha256: "3".repeat(64), size: 24376 },
                  { path: "players_all.json", sha256: "4".repeat(64), size: 131946 },
                ],
              },
            },
          ],
        },
      ]
    : [];

  return {
    state: {
      schema: 1,
      gameDir: "D:\\SteamLibrary\\steamapps\\common\\Football Manager 27",
      libraryDir: "D:\\FMReduxLibrary",
      activeProfileId: previewState.activeProfileId,
      profiles: [
        {
          id: "default-superlig",
          name: "Süper Lig Yayın",
          enabledMods: previewState.installed && previewState.enabled ? ["fmredux.turkce-spiker"] : [],
          createdAt: "2026-12-09T12:00:00Z",
        },
        {
          id: "vanilla",
          name: "Temiz / Vanilla",
          enabledMods: [],
          createdAt: "2026-12-09T12:00:00Z",
        },
      ],
      installedMods,
      activeLinks: previewState.installed
        ? [
            {
              modId: "fmredux.turkce-spiker",
              version: "4.6.0",
              targetRel: "BepInEx/plugins/FM27TurkishCommentary/FM27TurkishCommentary.dll",
              sourceAbs: "D:\\FMReduxLibrary\\packages\\fmredux.turkce-spiker\\4.6.0\\FM27TurkishCommentary.dll",
              method: "hardlink",
              backedUpOriginal: true,
            },
          ]
        : [],
      snapshots: [],
      pendingQueue: [],
      settings: { ...previewState.settings },
    },
    detectedGames: [
      {
        fmVersion: "27",
        name: "Football Manager 27",
        path: "D:\\SteamLibrary\\steamapps\\common\\Football Manager 27",
        source: "steam",
        appId: "2911000",
        buildHint: "27.2",
        hasFmExe: true,
      },
    ],
    bepinex: {
      installed: true,
      coreOk: true,
      dotnetOk: true,
      doorstopOk: true,
      doorstopEnabled: true,
      il2cppTargetOk: true,
      proxyType: "winhttp.dll",
      proxyConflict: false,
      existingPlugins: ["FM27TurkishCommentary"],
      logExists: true,
      versionHint: "BepInEx 6.0.0-be.738",
    },
    fmRunning: false,
    conflicts: [],
    externalMods: previewState.externalMods.map((m) => ({ ...m })),
  };
}

export const api = {
  async getBootstrap(): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    return invoke<BootstrapResponse>("get_bootstrap_state");
  },
  async getCatalog(): Promise<CatalogItem[]> {
    if (!isTauriEnv()) {
      return [
        {
          id: "fmredux.turkce-spiker",
          slug: "turkce-spiker",
          name: "FM27 Türkçe Canlı Spiker (Yalçın Çetin + Nihat Kahveci)",
          summary:
            "4.326 mastered ses klibi, 781 futbolcu ismi, çift sesli canlı yayın beyni ve Süper Lig TV maç önü jeneriği.",
          author: "FMRedux",
          version: "5.4.0",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 274716441,
          downloadUrl: "https://cdn.fmredux.com/mods/turkce-spiker/FMRedux_Turkce_Spiker_v5.4.0_FM27.zip",
          sha256: "84b721689fd712b90ffc8f05256e3e6899266243f9b99e0ea03bd33b1e3d6bc6",
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com/modlar/turkce-spiker",
          status: "available",
          heroUrl: "/art/spiker_hero.jpg",
          iconUrl: "/art/spiker_icon.jpg",
          screenshots: [
            "/media/screenshots/stadium-hero.jpg",
            "/media/screenshots/kante-goal.jpg",
            "/media/screenshots/ederson-save.jpg",
            "/media/screenshots/var-penalty.jpg",
            "/media/screenshots/tv-intro.jpg",
            "/media/screenshots/fulltime-broadcast.jpg",
          ],
          audioDemos: [
            { title: "Maç Önü Stüdyo Açılışı", src: "/media/demos/live_prematch.mp3" },
            { title: "Kanté Gol Anlatımı", src: "/media/demos/live_kante_goal.mp3" },
            { title: "Ederson Kritik Kurtarış", src: "/media/demos/live_ederson_save.mp3" },
            { title: "VAR Penaltı Gerilimi", src: "/media/demos/live_var_penalty.mp3" },
            { title: "Nihat Kahveci Gol Analizi", src: "/media/demos/live_nihat_replay.mp3" },
            { title: "90+2' Muriqi Direk", src: "/media/demos/live_muriqi_post.mp3" },
            { title: "Maç Sonu Kapanış", src: "/media/demos/live_fulltime.mp3" },
          ],
          changelog:
            "v5.4.0: Ed25519 imzalı final çıkış paketi — canlı çift kabin spiker, 781 futbolcu anonsu ve Süper Lig TV maç önü jeneriği.",
        },
        {
          id: "fmredux.broadcast-ui",
          slug: "tv-yayin-paketi",
          name: "FMRedux TV Yayın Paketi — Süper Lig & Avrupa Skorbord",
          summary:
            "18 canlı TV yayın kartı: gerçek puanlı canlı lig tablosu, hat-hat kadro, hoca/kart/değişiklik morph animasyonları ve 4K/Lite profil.",
          author: "FMRedux",
          version: "5.0.0",
          category: "ui",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 23540672,
          downloadUrl: "https://cdn.fmredux.com/mods/tv-yayin-paketi/FMRedux_Broadcast_UI_v5.0.0_FM27.zip",
          sha256: "b2d6edf6e4a6a6bfcec9a647902a1c5b7ba7d67eae617ac4ea03de99559af27c",
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com/modlar/tv-yayin-paketi",
          status: "available",
          heroUrl: "/art/broadcast_ui_hero.jpg",
          iconUrl: "/art/broadcast_ui_icon.jpg",
          screenshots: [
            "/media/screenshots/tv-intro.jpg",
            "/media/screenshots/fulltime-broadcast.jpg",
            "/media/screenshots/kante-goal.jpg",
            "/media/screenshots/var-penalty.jpg",
          ],
          audioDemos: [],
          changelog: "v5.0.0: Süper Lig ve Avrupa maçları için 18 canlı TV yayın kartı ve Lite/Standart/Ultra performans profilleri.",
        },
        {
          id: "fmredux.superlig-stadyum-3d",
          slug: "superlig-stadyum-3d",
          name: "FMRedux Süper Lig 3D Stadyumlar",
          summary: "Kadıköy, RAMS Park, Tüpraş ve Papara Park 3D modelleri, koreografi ve F1 paneli.",
          author: "FMRedux",
          version: "5.3.0-beta.2",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 90585574,
          channel: "early_access",
          minTier: "pro",
          status: "available",
          heroUrl: "/media/showcase/stadium_01_kadikoy.jpg",
          iconUrl: "/art/superlig_stadyum_3d_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.superlig-atmosfer",
          slug: "superlig-atmosfer",
          name: "FMRedux Süper Lig Maç Günü Atmosfer",
          summary: "Tribün meşaleleri, seremoniler ve kulübe özel çıkış müzikleri.",
          author: "FMRedux",
          version: "1.0.0-beta.1",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 36385587,
          channel: "early_access",
          minTier: "pro",
          status: "available",
          heroUrl: "/media/showcase/atmosfer_01_fb_mesale.jpg",
          iconUrl: "/art/superlig_atmosfer_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.english-commentary",
          slug: "english-commentary",
          name: "FM27 Live English Commentary (Peter Drury + Ally McCoist)",
          summary: "3.670+ mastered İngilizce ses klibiyle çift kabin canlı maç yayını.",
          author: "FMRedux",
          version: "1.0.0-beta.1",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 150051225,
          channel: "early_access",
          minTier: "pro",
          status: "available",
          heroUrl: "/media/showcase/spiker_01_gs_live_match.jpg",
          iconUrl: "/art/english_commentary_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.fm24-skin",
          slug: "fm24-skin",
          name: "FMRedux FM24 Klasik Tema Paketi",
          summary: "FM27 için hızlı ve sade FM24 klasik arayüz düzeni.",
          author: "FMRedux",
          version: "27.2.5",
          category: "skin",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 54211379,
          status: "available",
          heroUrl: "/media/showcase/skin_01_home.jpg",
          iconUrl: "/art/fm24_skin_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.pitch-weather",
          slug: "pitch-weather",
          name: "FMRedux Real Pitch & Weather",
          summary: "12 dinamik zemin ve hava durumu preset'i: zümrüt çim, çamur, yağmur ve kar.",
          author: "FMRedux",
          version: "1.0.0",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 8808038,
          status: "available",
          heroUrl: "/media/showcase/pitch_01_emerald.jpg",
          iconUrl: "/art/cim_saha_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.modular-scoreboard",
          slug: "moduler-superlig-skorbord",
          name: "FMRedux Modüler Süper Lig Skorbord",
          summary: "V0–V10 arası özelleştirilebilir canlı Süper Lig skorbord eklentisi.",
          author: "FMRedux",
          version: "1.0.0-beta.1",
          category: "ui",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 12400000,
          status: "available",
          heroUrl: "/media/showcase/broadcast_03_live_hud.jpg",
          iconUrl: "/art/broadcast_ui_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.manager-portrait",
          slug: "manager-portrait",
          name: "FMRedux Manager Portrait",
          summary: "Kendi fotoğrafını tek tıkla TV kartlarına ve oyun içi profile eşitle.",
          author: "FMRedux",
          version: "1.0.0",
          category: "plugin",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 10956,
          status: "available",
          heroUrl: "/media/showcase/manager_01_launcher.jpg",
          iconUrl: "/art/manager_portrait_icon.jpg",
          screenshots: [],
          audioDemos: [],
        },
        {
          id: "fmredux.real-name-fix",
          slug: "real-name-fix",
          name: "FMRedux Real Name Fix (Otomatik Lisans & Gerçek İsimler)",
          summary:
            "Avrupa, Süper Lig ve milli takım lisans/gerçek kulüp-turnuva isimlerini oyun açılışında kendi kendini onararak uygular (BepInEx eklentisi).",
          author: "FMRedux",
          version: "1.0.0",
          category: "tactic",
          gameTarget: "FM27",
          executesCode: true,
          trust: "verified",
          sizeBytes: 12394,
          downloadUrl: "https://cdn.fmredux.com/mods/real-name-fix/FMRedux_Real_Name_Fix_v1.0.0_FM27.zip",
          sha256: "14ca328f1666e49f91254a539fc3eca3a44bcb68c0532a220bd306fd4e57b682",
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com/modlar/real-name-fix",
          status: "available",
          heroUrl: "/art/real_name_fix_hero.jpg",
          iconUrl: "/art/real_name_fix_hero.jpg",
          screenshots: ["/art/real_name_fix_hero.jpg", "/media/screenshots/stadium-hero.jpg"],
          audioDemos: [],
          changelog: "v1.0.0: Self-healing BepInEx 6 Real Name Fix eklentisi.",
        },
        {
          id: "fmredux.world-trophy-pack",
          slug: "world-trophy-pack",
          name: "FMRedux World Trophy Pack (Dünya Kupaları HD Paketi)",
          summary:
            "Süper Lig, Şampiyonlar Ligi ve dünya genelindeki tüm turnuvalar için yüksek çözünürlüklü gerçek kupa görselleri. BepInEx gerektirmez.",
          author: "FMRedux",
          version: "1.0.0",
          category: "facepack",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 203729319,
          downloadUrl: "https://cdn.fmredux.com/mods/world-trophy-pack/FMRedux_World_Trophy_Pack_v1.0.0_FM27.zip",
          sha256: "7d1f891e941db747c1799154a98f4323ae99881b9f5b561468b5c25ffedc2477",
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com/modlar/world-trophy-pack",
          status: "available",
          heroUrl: "/art/world_trophy_pack_hero.jpg",
          iconUrl: "/art/world_trophy_pack_hero.jpg",
          screenshots: ["/art/world_trophy_pack_hero.jpg", "/art/pack_logos_hero.jpg"],
          audioDemos: [],
          changelog: "v1.0.0: 2.600+ yüksek çözünürlüklü gerçek turnuva kupası.",
        },
        {
          id: "fmredux.logos-kits",
          slug: "fm27-gercek-arma-forma-paketi",
          name: "FM27 Gerçek Arma, Forma & Kupa Paketi",
          summary:
            "Süper Lig ve Avrupa'nın 5 büyük ligi için yüksek çözünürlüklü kulüp armaları, güncel sezon formaları ve turnuva kupaları. Tamamen ücretsiz.",
          author: "FMRedux Graphics",
          version: "1.0.0",
          category: "facepack",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 1_420_000_000,
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com",
          status: "coming_soon",
          heroUrl: "/art/world_trophy_pack_hero.jpg",
          iconUrl: "/art/world_trophy_pack_hero.jpg",
          screenshots: ["/art/world_trophy_pack_hero.jpg", "/art/pack_logos_hero.jpg"],
          audioDemos: [],
          changelog: "Süper Lig + Avrupa ligleri yüksek çözünürlüklü arma ve forma paketi. Çok yakında tek tıkla kurulumla yayında.",
        },
        {
          id: "fmredux.stadiums-3d",
          slug: "fm27-3d-stadyum-atmosfer",
          name: "FM27 3D Stadyum & Gece Atmosferi Paketi",
          summary:
            "Gerçekçi stadyum projektörleri, derbi gece atmosferi, LED saha kenarı panoları ve tribün pankart iyileştirmeleri.",
          author: "FMRedux Stadiums",
          version: "1.0.0",
          category: "tactic",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 680_000_000,
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com",
          status: "coming_soon",
          heroUrl: "/art/pack_stadiums_hero.jpg",
          iconUrl: "/art/cat_stadiums.jpg",
          screenshots: ["/art/pack_stadiums_hero.jpg", "/art/cat_stadiums.jpg"],
          audioDemos: [],
          changelog: "3D maç motoru için optimize edilmiş gece ışıkları ve stadyum çevre paketi. Yakında FMRedux Launcher'da.",
        },
        {
          id: "fmredux.faces-hd",
          slug: "fm27-superlig-avrupa-yuz-paketi",
          name: "FM27 Süper Lig & Avrupa Yüz Paketi (HD)",
          summary:
            "Binlerce futbolcu ve teknik direktör için keskin HD kesim (cut-out) portre koleksiyonu. Otomatik profil senkronizasyonuyla tamamen ücretsiz.",
          author: "FMRedux Community",
          version: "1.0.0",
          category: "facepack",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 3_150_000_000,
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com",
          status: "coming_soon",
          heroUrl: "/art/pack_faces_hero.jpg",
          iconUrl: "/art/cat_graphics.jpg",
          screenshots: ["/art/pack_faces_hero.jpg", "/art/cat_graphics.jpg"],
          audioDemos: [],
          changelog: "Süper Lig 1. ve 2. Lig ile Avrupa ligleri güncel oyuncu yüzleri. Yakında tek tıkla yayında.",
        },
        {
          id: "fmredux.tactics-data",
          slug: "fm27-taktik-veri-merkezi",
          name: "FM27 Taktik, Antrenman & Veri Paketi",
          summary:
            "Gelişmiş maç analiz görünümleri, hazır Süper Lig/Avrupa taktik şablonları, antrenman programları ve özel scout filtreleri.",
          author: "FMRedux Tactics",
          version: "1.0.0",
          category: "tactic",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: 34_000_000,
          supportUrl: "https://fmredux.com/destek",
          homepageUrl: "https://fmredux.com",
          status: "coming_soon",
          heroUrl: "/art/pack_tactics_hero.jpg",
          iconUrl: "/art/cat_tactics.jpg",
          screenshots: ["/art/pack_tactics_hero.jpg", "/art/cat_tactics.jpg"],
          audioDemos: [],
          changelog: "Profesyonel taktik şablonları ve scout görünüm koleksiyonu. Yakında FMRedux Launcher'da.",
        },
      ];
    }
    return invoke<CatalogItem[]>("get_catalog_cmd");
  },
  async installSpikerLocal(): Promise<BootstrapResponse> {
    if (!isTauriEnv()) {
      previewState.installed = true;
      previewState.enabled = true;
      return previewBootstrap();
    }
    const res = await invoke<[InstalledMod, unknown, BootstrapResponse]>("install_spiker_local");
    return res[2];
  },
  async inspectLocalMod(sourcePath: string): Promise<LocalModInspection> {
    if (!isTauriEnv()) {
      const name = sourcePath.split(/[/\\]/).pop() ?? "CustomMod";
      return {
        name,
        executesCode: name.toLowerCase().endsWith(".dll"),
        verified: false,
      };
    }
    return invoke<LocalModInspection>("inspect_local_mod_cmd", { sourcePath });
  },
  async installLocalModFull(
    sourcePath: string
  ): Promise<{ installed: InstalledMod; boot: BootstrapResponse }> {
    if (!isTauriEnv()) {
      const boot = previewBootstrap();
      const installed = boot.state.installedMods[0];
      return { installed, boot };
    }
    const res = await invoke<[InstalledMod, unknown, BootstrapResponse]>("install_local_mod", {
      sourcePath,
      autoEnable: true,
    });
    return { installed: res[0], boot: res[2] };
  },
  async installLocalMod(sourcePath: string): Promise<BootstrapResponse> {
    const res = await this.installLocalModFull(sourcePath);
    return res.boot;
  },
  async pauseModDownload(modId: string): Promise<void> {
    if (!isTauriEnv()) return;
    await invoke("pause_mod_download_cmd", { modId });
  },
  async cancelModDownload(modId: string): Promise<void> {
    if (!isTauriEnv()) return;
    await invoke("cancel_mod_download_cmd", { modId });
  },
  async installRemoteMod(
    modId: string,
    url: string,
    expectedSha256?: string
  ): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    const res = await invoke<[InstalledMod, unknown, BootstrapResponse]>("install_remote_mod", {
      modId,
      url,
      expectedSha256: expectedSha256 ?? null,
    });
    return res[2];
  },
  async updateModWithDelta(
    modId: string,
    deltaPatches: DeltaPatchStep[],
    fullUrl?: string,
    fullSha256?: string
  ): Promise<{ boot: BootstrapResponse; usedDelta: boolean }> {
    if (!isTauriEnv()) return { boot: previewBootstrap(), usedDelta: deltaPatches.length > 0 };
    const res = await invoke<[InstalledMod, BootstrapResponse, boolean]>("update_mod_with_delta_cmd", {
      modId,
      deltaPatches,
      fullUrl: fullUrl ?? null,
      fullSha256: fullSha256 ?? null,
    });
    return { boot: res[1], usedDelta: res[2] };
  },
  async toggleMod(
    modId: string,
    enabled: boolean
  ): Promise<{ queued: boolean; autoDisabledMod?: string | null; boot: BootstrapResponse }> {
    if (!isTauriEnv()) {
      previewState.enabled = enabled;
      return { queued: false, boot: previewBootstrap() };
    }
    const [toggleRes, boot] = await invoke<
      [{ queued: boolean; autoDisabledMod?: string | null }, BootstrapResponse]
    >("toggle_mod", {
      modId,
      enabled,
    });
    return { queued: toggleRes.queued, autoDisabledMod: toggleRes.autoDisabledMod, boot };
  },
  async toggleModFmTarget(
    modId: string,
    targetId: string,
    enabled: boolean
  ): Promise<{ autoDisabledMod?: string | null; boot: BootstrapResponse }> {
    if (!isTauriEnv()) return { boot: previewBootstrap() };
    const [autoDisabledMod, boot] = await invoke<[string | null, BootstrapResponse]>(
      "toggle_mod_fm_target_cmd",
      {
        modId,
        targetId,
        enabled,
      }
    );
    return { autoDisabledMod, boot };
  },
  async syncAllGraphicsToTarget(
    targetId: string
  ): Promise<{ count: number; boot: BootstrapResponse }> {
    if (!isTauriEnv()) return { count: 0, boot: previewBootstrap() };
    const [count, boot] = await invoke<[number, BootstrapResponse]>(
      "sync_all_graphics_to_target_cmd",
      { targetId }
    );
    return { count, boot };
  },
  async addCustomFmTarget(label: string, docsDir: string): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    return invoke<BootstrapResponse>("add_custom_fm_target_cmd", { label, docsDir });
  },
  async uninstallMod(modId: string): Promise<BootstrapResponse> {
    if (!isTauriEnv()) {
      previewState.installed = false;
      return previewBootstrap();
    }
    return invoke<BootstrapResponse>("uninstall_mod", { modId });
  },
  async switchModVersion(modId: string, version: string): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("switch_mod_version", { modId, version });
  },
  async rollbackSnapshot(): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    const [, boot] = await invoke<[unknown, BootstrapResponse]>("rollback_snapshot_cmd");
    return boot;
  },
  async flushPendingQueue(): Promise<BootstrapResponse> {
    const [, boot] = await invoke<[unknown, BootstrapResponse]>("flush_pending_queue");
    return boot;
  },
  async createProfile(name: string, cloneActive: boolean): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("create_profile", { name, cloneActive });
  },
  async switchProfile(profileId: string): Promise<{ queued: boolean; boot: BootstrapResponse }> {
    if (!isTauriEnv()) {
      previewState.activeProfileId = profileId;
      return { queued: false, boot: previewBootstrap() };
    }
    const [queued, boot] = await invoke<[boolean, BootstrapResponse]>("switch_profile", { profileId });
    return { queued, boot };
  },
  async deleteProfile(profileId: string): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("delete_profile", { profileId });
  },
  async exportProfile(profileId: string): Promise<string> {
    if (!isTauriEnv()) return "FMREDUX-PROF:demo";
    return invoke<string>("export_profile", { profileId });
  },
  async importProfile(code: string): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("import_profile", { code });
  },
  async readModCfg(modId: string): Promise<CfgDocument> {
    if (!isTauriEnv()) {
      return {
        path: "BepInEx/config/tr.fm27.turkishcommentary.cfg",
        exists: true,
        sections: [
          {
            name: "Audio",
            entries: [
              {
                section: "Audio",
                key: "Volume",
                value: "0.85",
                description: "Spiker ses seviyesi (0.0 - 1.0)",
                settingType: "Single",
                defaultValue: "0.85",
                options: [],
              },
              {
                section: "Audio",
                key: "DuckOtherModAudio",
                value: "true",
                description: "Gol anında diğer mod seslerini kıs, spiker öne çıksın",
                settingType: "Boolean",
                defaultValue: "true",
                options: [],
              },
            ],
          },
          {
            name: "BroadcastIntro",
            entries: [
              {
                section: "BroadcastIntro",
                key: "IntroMode",
                value: "Full",
                description: "Maç önü TV jenerik modu",
                settingType: "String",
                defaultValue: "Full",
                options: ["Full", "Quick", "BigMatchesOnly", "Off"],
              },
            ],
          },
        ],
      };
    }
    return invoke<CfgDocument>("read_mod_cfg", { modId });
  },
  async saveModCfg(
    modId: string,
    updates: Array<{ section: string; key: string; value: string }>
  ): Promise<CfgDocument> {
    if (!isTauriEnv()) return this.readModCfg(modId);
    return invoke<CfgDocument>("save_mod_cfg", { modId, updates });
  },
  async setGameDir(path: string): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("set_game_dir", { path });
  },
  async setLibraryDir(path: string): Promise<BootstrapResponse> {
    return invoke<BootstrapResponse>("set_library_dir", { path });
  },
  async installBepInEx(zipPath?: string): Promise<BepInExStatus> {
    if (!isTauriEnv()) {
      return {
        installed: true,
        coreOk: true,
        dotnetOk: true,
        doorstopOk: true,
        doorstopEnabled: true,
        il2cppTargetOk: true,
        proxyType: "winhttp.dll",
        proxyConflict: false,
        existingPlugins: [],
        logExists: false,
        versionHint: "BepInEx 6.0.0-be.793",
      };
    }
    return invoke<BepInExStatus>("install_bepinex_cmd", { zipPath: zipPath ?? null });
  },
  async fixBepInExProxy(): Promise<BepInExStatus> {
    if (!isTauriEnv()) return this.installBepInEx();
    return invoke<BepInExStatus>("fix_bepinex_proxy_cmd");
  },
  async enableDoorstop(): Promise<BepInExStatus> {
    if (!isTauriEnv()) return this.installBepInEx();
    return invoke<BepInExStatus>("enable_doorstop_cmd");
  },
  async readBepInExLog(): Promise<string> {
    if (!isTauriEnv()) return "[Info   :   BepInEx] BepInEx 6.0.0-be.738 loaded FM27\n[Info   :FM27Spiker] Loaded 4326 clips in 31ms";
    return invoke<string>("read_bepinex_log_cmd", { tailLines: 140 });
  },
  async launchGame(targetId?: string): Promise<string> {
    if (!isTauriEnv()) return "Steam üzerinden başlatılıyor (Önizleme)";
    return invoke<string>("launch_game_cmd", { targetId: targetId ?? null });
  },
  async setActiveLaunchGame(targetId: string): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    return invoke<BootstrapResponse>("set_active_launch_game_cmd", { targetId });
  },
  async backupSaves(): Promise<SaveBackupResult> {
    if (!isTauriEnv()) {
      return {
        count: 3,
        skipped: 0,
        zipPath: "D:\\FMReduxLibrary\\save_backups\\saves_preview.zip",
        backupDir: "D:\\FMReduxLibrary\\save_backups",
        sizeBytes: 128 * 1024 * 1024,
      };
    }
    return invoke<SaveBackupResult>("backup_saves_cmd");
  },
  async listAutoSaveBackups(): Promise<import("../types").AutoSaveBackupEntry[]> {
    if (!isTauriEnv()) return [];
    return invoke<import("../types").AutoSaveBackupEntry[]>("list_auto_save_backups_cmd");
  },
  async triggerAutoSaveBackup(): Promise<import("../types").AutoSaveBackupEntry | null> {
    if (!isTauriEnv()) return null;
    return invoke<import("../types").AutoSaveBackupEntry | null>("trigger_auto_save_backup_cmd");
  },
  async restoreAutoSaveBackup(backupId: string): Promise<string> {
    if (!isTauriEnv()) return "Kariyer yedeği geri yüklendi.";
    return invoke<string>("restore_auto_save_backup_cmd", { backupId });
  },
  async getAuthSession(): Promise<AuthSessionStatus> {
    if (!isTauriEnv()) {
      const params = new URLSearchParams(window.location.search);
      if (params.get("previewAuth") === "1" || sessionStorage.getItem("fmredux_preview_auth") === "1") {
        return {
          authenticated: true,
          offlineCached: false,
          user: {
            id: 1,
            email: "arda@fmredux.com",
            displayName: "AloneAngel",
            role: "admin",
            preferredLocale: "tr",
            emailVerified: true,
          },
        };
      }
      return { authenticated: false, offlineCached: false, user: null };
    }
    return invoke<AuthSessionStatus>("auth_get_session_cmd");
  },
  async login(email: string, password: string): Promise<AuthSessionStatus> {
    if (!isTauriEnv()) {
      sessionStorage.setItem("fmredux_preview_auth", "1");
      return {
        authenticated: true,
        offlineCached: false,
        user: {
          id: 1,
          email: email || "arda@fmredux.com",
          displayName: (email.split("@")[0] || "Manager").slice(0, 20),
          role: "user",
          preferredLocale: "tr",
          emailVerified: true,
        },
      };
    }
    return invoke<AuthSessionStatus>("auth_login_cmd", { email, password });
  },
  async register(
    displayName: string,
    email: string,
    password: string,
    locale: import("../types").LanguageCode | string
  ): Promise<AuthSessionStatus> {
    if (!isTauriEnv()) {
      sessionStorage.setItem("fmredux_preview_auth", "1");
      return {
        authenticated: true,
        offlineCached: false,
        user: {
          id: 2,
          email,
          displayName,
          role: "user",
          preferredLocale: locale,
          emailVerified: false,
        },
      };
    }
    return invoke<AuthSessionStatus>("auth_register_cmd", {
      displayName,
      email,
      password,
      locale,
    });
  },
  async resendVerification(email: string): Promise<void> {
    if (!isTauriEnv()) return;
    return invoke<void>("auth_resend_verification_cmd", { email });
  },
  async logout(): Promise<void> {
    if (!isTauriEnv()) {
      sessionStorage.removeItem("fmredux_preview_auth");
      return;
    }
    return invoke<void>("auth_logout_cmd");
  },
  async openFolder(path: string): Promise<void> {
    if (!isTauriEnv()) return;
    return invoke<void>("open_folder_cmd", { path });
  },
  async saveSettings(settings: LauncherSettings): Promise<BootstrapResponse> {
    if (!isTauriEnv()) {
      previewState.settings = { ...settings };
      return previewBootstrap();
    }
    return invoke<BootstrapResponse>("save_settings_cmd", { settings });
  },
  async fetchShowcase(): Promise<import("../types").ShowcaseManifest | null> {
    if (!isTauriEnv()) return null;
    return invoke<import("../types").ShowcaseManifest | null>("fetch_showcase_cmd");
  },
  async fetchNews(): Promise<NewsItem[]> {
    if (!isTauriEnv()) {
      return [
        {
          slug: "turkce-spiker-v4-6-0",
          title: "FM27 Türkçe Canlı Spiker v4.6.0 Yayında",
          summary:
            "4.326 mastered ses klibi, 38 kaleci tek-klip kurtarış, deplasman golü ayrımı ve Süper Lig TV maç önü jeneriği.",
          publishedAt: "2026-12-08",
        },
        {
          slug: "fmredux-launcher-v0-2-0",
          title: "FMRedux Launcher v0.2.0 Yayında",
          summary:
            "FM27 için tek tıkla mod kurulumu, canlı mod ayarları, kariyer profilleri ve otomatik güncelleme desteği.",
          publishedAt: "2026-12-09",
        },
      ];
    }
    const res = await invoke<{ items?: Record<string, unknown>[] } | Record<string, unknown>[]>("fetch_news_cmd");
    const rawList = Array.isArray(res) ? res : (res?.items ?? []);
    return rawList.map((it): NewsItem => {
      const slug = String(it.slug ?? "");
      const title = String(it.title ?? it.titleTr ?? it.titleEn ?? "");
      const summary = String(it.summary ?? it.excerptTr ?? it.excerptEn ?? "");
      const body = typeof it.bodyTr === "string" ? it.bodyTr : typeof it.body === "string" ? it.body : undefined;
      const titleEn = typeof it.titleEn === "string" && it.titleEn.trim() ? it.titleEn : undefined;
      const summaryEn = typeof it.excerptEn === "string" && it.excerptEn.trim() ? it.excerptEn : undefined;
      const bodyEn = typeof it.bodyEn === "string" && it.bodyEn.trim() ? it.bodyEn : undefined;
      const category = typeof it.category === "string" ? it.category : undefined;
      const publishedAt = String(it.publishedAt ?? it.createdAt ?? "").slice(0, 10);
      return { slug, title, summary, body, titleEn, summaryEn, bodyEn, category, publishedAt };
    });
  },
  async checkUpdates(): Promise<UpdateReport> {
    if (!isTauriEnv()) {
      return {
        checkedAt: new Date().toISOString(),
        online: true,
        launcher: {
          currentVersion: APP_VERSION,
          latestVersion: APP_VERSION,
          hasUpdate: false,
        },
        modUpdates: [],
      };
    }
    return invoke<UpdateReport>("check_updates_cmd");
  },
  async applyLauncherUpdate(url: string, expectedSha256?: string): Promise<string> {
    return invoke<string>("apply_launcher_update_cmd", {
      url,
      expectedSha256: expectedSha256 ?? null,
    });
  },
  async runDiagnostics(): Promise<DiagnosticReport> {
    if (!isTauriEnv()) {
      return {
        checkedAt: new Date().toISOString(),
        overall: "healthy",
        recentErrors: [],
        checks: [
          {
            id: "fm_exe",
            title: "Football Manager Yürütücüsü (fm.exe)",
            status: "ok",
            detail: "Doğrulandı: D:\\SteamLibrary\\steamapps\\common\\Football Manager 27\\fm.exe",
          },
          {
            id: "bepinex_core",
            title: "BepInEx 6 IL2CPP Çekirdeği",
            status: "ok",
            detail: "Çekirdek hazır · 1 plugin dizini",
          },
          {
            id: "doorstop",
            title: "Doorstop Başlatıcı (doorstop_config.ini)",
            status: "ok",
            detail: "enabled = true doğrulanmış.",
          },
          {
            id: "proxy",
            title: "DLL Proxy (winhttp.dll)",
            status: "ok",
            detail: "Tek temiz proxy aktif: winhttp.dll",
          },
          {
            id: "vfs_integrity",
            title: "Sanal Mod Katmanı (VFS) Bütünlüğü",
            status: "ok",
            detail: "Tüm bağlı mod dosyaları doğrulandı.",
          },
        ],
      };
    }
    return invoke<DiagnosticReport>("run_diagnostics_cmd");
  },
  async repairVfs(): Promise<BootstrapResponse> {
    if (!isTauriEnv()) return previewBootstrap();
    const [, boot] = await invoke<[unknown, BootstrapResponse]>("repair_vfs_cmd");
    return boot;
  },
  async clearFmCache(): Promise<CacheClearResult> {
    if (!isTauriEnv()) {
      return { removedFiles: 0, freedBytes: 0, cacheDir: "" };
    }
    return invoke<CacheClearResult>("clear_fm_cache_cmd");
  },
  async exportSupportLogBundle(): Promise<SupportBundleResult> {
    if (!isTauriEnv()) {
      return {
        zipPath: "Desktop/FMRedux_Support_Log.zip",
        parentDir: "Desktop",
        fileCount: 3,
        sizeBytes: 12000,
        summaryText: "FMRedux Support Summary",
      };
    }
    return invoke<SupportBundleResult>("export_support_log_bundle_cmd");
  },
  async uploadDiagnosticsTelemetry(): Promise<string> {
    if (!isTauriEnv()) {
      return "Önizleme modu: tanılama paketi gönderimi simüle edildi.";
    }
    return invoke<string>("upload_diagnostics_telemetry_cmd");
  },
  async getLegalDocs(): Promise<LegalDocsBundle> {
    if (!isTauriEnv()) {
      return {
        terms: "FMRedux Üyelik, Erken Erişim (28 gün), 1 PC Cihaz Kilidi (.fmredux.lic) ve Dijital İade Sözleşmesi.",
        license: "MIT License — Copyright (c) 2026 FMRedux",
        disclaimer: "FMRedux Launcher, Sports Interactive Ltd. veya SEGA Europe Ltd. ile bağlantılı değildir.",
        privacy: "Tüm mod ve profil verileri yerel olarak FMReduxLibrary içinde tutulur. Telemetri varsayılan kapalıdır.",
        thirdParty: "Tauri 2, React 19, Tailwind CSS, Lucide Icons, ed25519-dalek, WebView2Loader.",
      };
    }
    return invoke<LegalDocsBundle>("get_legal_docs_cmd");
  },
  async checkFmRunning(): Promise<boolean> {
    if (!isTauriEnv()) return false;
    return invoke<boolean>("check_fm_running_cmd");
  },
  async scanExternalMods(): Promise<ExternalModItem[]> {
    if (!isTauriEnv()) return previewState.externalMods.map((m) => ({ ...m }));
    return invoke<ExternalModItem[]>("scan_external_mods_cmd");
  },
  async toggleExternalMod(
    kind: ExternalModKind,
    targets: string[],
    enable: boolean
  ): Promise<BootstrapResponse> {
    if (!isTauriEnv()) {
      const targetSet = new Set(targets);
      previewState.externalMods = previewState.externalMods.map((m) => {
        if (m.kind !== kind) return m;
        const hits = m.targets.filter((t) => targetSet.has(t));
        if (hits.length === 0) return m;
        const nextSubs = m.subItems?.map((s) =>
          targetSet.has(s.target) ? { ...s, enabled: enable } : s
        );
        const activeCount = nextSubs
          ? nextSubs.filter((s) => s.enabled).length
          : enable
            ? m.totalCount
            : 0;
        return {
          ...m,
          subItems: nextSubs,
          activeCount,
          enabled: activeCount > 0,
        };
      });
      return previewBootstrap();
    }
    return invoke<BootstrapResponse>("toggle_external_mod_cmd", { kind, targets, enable });
  },
  async applyPerformanceProfile(profile: "Lite" | "Standard" | "Ultra"): Promise<string> {
    if (!isTauriEnv()) return `Performans profili uygulandı: ${profile}`;
    return invoke<string>("apply_performance_profile_cmd", { profile });
  },
  async setCommentatorMode(nihatFreq: number): Promise<string> {
    if (!isTauriEnv()) return `Spiker kabin modu güncellendi (${nihatFreq}x)`;
    return invoke<string>("set_commentator_mode_cmd", { nihatFreq });
  },
  async getRealNameFixStatus(): Promise<boolean> {
    if (!isTauriEnv()) return true;
    return invoke<boolean>("get_real_name_fix_status_cmd");
  },
  async getExtrasStatus(): Promise<ExtrasStatus> {
    if (!isTauriEnv()) {
      return {
        performanceProfile: "Standard",
        nihatFreq: 1.0,
        realNameFixInstalled: true,
      };
    }
    return invoke<ExtrasStatus>("get_extras_status_cmd");
  },
  async toggleRealNameFix(enable: boolean): Promise<string> {
    if (!isTauriEnv()) return enable ? "FMRedux Real Name Fix kuruldu!" : "Real Name Fix geri alındı.";
    return invoke<string>("toggle_real_name_fix_cmd", { enable });
  },
  async installGraphicsPack(sourcePath: string, packType: "kits" | "faces" | "logos"): Promise<string> {
    if (!isTauriEnv()) return `Grafik paketi kuruldu (${packType})`;
    return invoke<string>("install_graphics_pack_cmd", { sourcePath, packType });
  },
  async submitCreatorApplication(
    input: CreatorApplicationInput
  ): Promise<CreatorApplicationResult> {
    if (!isTauriEnv()) {
      return {
        id: 101,
        status: "open",
        createdAt: new Date().toISOString(),
      };
    }
    return invoke<CreatorApplicationResult>("submit_creator_application_cmd", { input });
  },
  async getMyCustomOrders(): Promise<CustomOrderItem[]> {
    if (!isTauriEnv()) return [];
    return invoke<CustomOrderItem[]>("get_my_custom_orders_cmd");
  },
  async installCustomOrder(
    orderRef: string,
    modId: string,
    downloadEndpoint: string,
    licenseEndpoint?: string | null,
    expectedSha256?: string | null
  ): Promise<{ installed: InstalledMod; boot: BootstrapResponse }> {
    if (!isTauriEnv()) {
      return {
        installed: previewBootstrap().state.installedMods[0],
        boot: previewBootstrap(),
      };
    }
    const [installed, , boot] = await invoke<[InstalledMod, unknown, BootstrapResponse]>(
      "install_custom_order_cmd",
      {
        orderRef,
        modId,
        downloadEndpoint,
        licenseEndpoint: licenseEndpoint ?? null,
        expectedSha256: expectedSha256 ?? null,
      }
    );
    return { installed, boot };
  },
  async submitBugReport(input: BugReportInput): Promise<CreatorApplicationResult> {
    if (!isTauriEnv()) {
      return {
        id: 202,
        status: "open",
        createdAt: new Date().toISOString(),
      };
    }
    return invoke<CreatorApplicationResult>("submit_bug_report_cmd", { input });
  },
  async pickFolder(): Promise<string | null> {
    if (!isTauriEnv()) return null;
    const picked = await open({ directory: true, multiple: false });
    return typeof picked === "string" ? picked : null;
  },
  async pickModSource(directory: boolean): Promise<string | null> {
    if (!isTauriEnv()) return null;
    const picked = await open({
      directory,
      multiple: false,
      filters: directory
        ? undefined
        : [{ name: "FM27 Mod (.zip, .fmf, .tac, .bundle, .dll)", extensions: ["zip", "fmf", "tac", "bundle", "dll"] }],
    });
    return typeof picked === "string" ? picked : null;
  },
  async pickImageFile(): Promise<string | null> {
    if (!isTauriEnv()) return null;
    const picked = await open({
      directory: false,
      multiple: false,
      filters: [{ name: "Görsel (.png, .jpg, .jpeg, .webp)", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    return typeof picked === "string" ? picked : null;
  },
  async getManagerPhotoState(): Promise<ManagerPhotoState> {
    if (!isTauriEnv()) {
      return {
        hasPhoto: false,
        enabled: false,
        customName: "",
        syncGameFaces: true,
        manualUid: 0,
        detectedUid: 0,
        detectedName: "",
        detectedClub: "",
        effectiveUid: 0,
        gameFaceSynced: false,
        photoDataUrl: null,
        photoPath: null,
        gameDirConfigured: true,
      };
    }
    return invoke<ManagerPhotoState>("get_manager_photo_state_cmd");
  },
  async uploadManagerPhoto(sourcePath: string): Promise<ManagerPhotoState> {
    return invoke<ManagerPhotoState>("upload_manager_photo_cmd", { sourcePath });
  },
  async saveManagerPhotoSettings(
    enabled: boolean,
    customName: string,
    syncGameFaces: boolean,
    manualUid: number
  ): Promise<ManagerPhotoState> {
    return invoke<ManagerPhotoState>("save_manager_photo_settings_cmd", {
      enabled,
      customName,
      syncGameFaces,
      manualUid,
    });
  },
  async removeManagerPhoto(): Promise<ManagerPhotoState> {
    return invoke<ManagerPhotoState>("remove_manager_photo_cmd");
  },
  async getStadiumMappings(): Promise<StadiumMappingsResponse> {
    if (!isTauriEnv()) {
      return {
        mappings: {
          version: 1,
          clubMappings: {},
          stadiumMappings: {},
          disabledClubs: [],
          disabledStadiums: [],
        },
        fileExists: false,
        filePath: "BepInEx\\plugins\\FMReduxStadiums\\custom_mappings.json",
        corruptError: null,
        externalStadiumPriority: "FMReduxFirst",
        cfgExists: true,
        pluginInstalled: true,
        gameDirConfigured: true,
      };
    }
    return invoke<StadiumMappingsResponse>("get_stadium_mappings");
  },
  async saveStadiumMappings(mappings: CustomStadiumMappings): Promise<StadiumMappingsResponse> {
    if (!isTauriEnv()) {
      return {
        mappings,
        fileExists: true,
        filePath: "BepInEx\\plugins\\FMReduxStadiums\\custom_mappings.json",
        corruptError: null,
        externalStadiumPriority: "FMReduxFirst",
        cfgExists: true,
        pluginInstalled: true,
        gameDirConfigured: true,
      };
    }
    return invoke<StadiumMappingsResponse>("save_stadium_mappings", { mappings });
  },
  async resetStadiumMappings(): Promise<StadiumMappingsResponse> {
    if (!isTauriEnv()) {
      return {
        mappings: {
          version: 1,
          clubMappings: {},
          stadiumMappings: {},
          disabledClubs: [],
          disabledStadiums: [],
        },
        fileExists: true,
        filePath: "BepInEx\\plugins\\FMReduxStadiums\\custom_mappings.json",
        corruptError: null,
        externalStadiumPriority: "FMReduxFirst",
        cfgExists: true,
        pluginInstalled: true,
        gameDirConfigured: true,
      };
    }
    return invoke<StadiumMappingsResponse>("reset_stadium_mappings");
  },
  async setExternalStadiumPriority(
    priority: ExternalStadiumPriority
  ): Promise<StadiumMappingsResponse> {
    if (!isTauriEnv()) {
      return {
        mappings: {
          version: 1,
          clubMappings: {},
          stadiumMappings: {},
          disabledClubs: [],
          disabledStadiums: [],
        },
        fileExists: false,
        filePath: "BepInEx\\plugins\\FMReduxStadiums\\custom_mappings.json",
        corruptError: null,
        externalStadiumPriority: priority,
        cfgExists: true,
        pluginInstalled: true,
        gameDirConfigured: true,
      };
    }
    return invoke<StadiumMappingsResponse>("set_external_stadium_priority", { priority });
  },
  async detectUserCountry(): Promise<string> {
    if (!isTauriEnv()) return "";
    try {
      return await invoke<string>("detect_user_country_cmd");
    } catch {
      return "";
    }
  },
  async getEntitlements(): Promise<UserEntitlements> {
    if (!isTauriEnv()) {
      return {
        planTier: "free",
        planExpiresAt: null,
        planSource: null,
        vipFreeVoiceUsed: false,
        vipSlotsUsed: 0,
        vipSlotsMax: 20,
        authorizedChannels: ["stable"],
      };
    }
    return invoke<UserEntitlements>("get_entitlements_cmd");
  },
  async redeemProCode(code: string): Promise<RedeemCodeResult> {
    if (!isTauriEnv()) {
      return {
        ok: true,
        tier: "pro",
        planExpiresAt: new Date(Date.now() + 30 * 86400 * 1000).toISOString(),
        durationDays: 30,
        message: "Önizleme modu: Kod aktive edildi.",
      };
    }
    return invoke<RedeemCodeResult>("redeem_pro_code_cmd", { code });
  },
  async resolveModDownloadUrl(slug: string, version?: string): Promise<ProtectedDownloadInfo> {
    return invoke<ProtectedDownloadInfo>("resolve_mod_download_url_cmd", {
      slug,
      version: version ?? null,
    });
  },
  async fetchAndWriteModLicense(modId: string, slug: string): Promise<boolean> {
    if (!isTauriEnv()) return false;
    return invoke<boolean>("fetch_and_write_mod_license_cmd", { modId, slug });
  },
  async openExternal(url: string): Promise<void> {
    const trimmed = url.trim();
    if (!trimmed.toLowerCase().startsWith("https://")) {
      throw new Error("Yalnızca güvenli HTTPS bağlantıları açılabilir.");
    }
    if (!isTauriEnv()) {
      window.open(trimmed, "_blank", "noopener,noreferrer");
      return;
    }
    try {
      await invoke<void>("open_external_url_cmd", { url: trimmed });
    } catch {
      await openUrl(trimmed);
    }
  },
  async listenDownloadProgress(cb: (ev: DownloadProgress) => void): Promise<UnlistenFn> {
    if (!isTauriEnv()) return () => {};
    return listen<DownloadProgress>("download-progress", (e) => cb(e.payload));
  },
  async listenWindowFileDrop(cb: (ev: { type: "hover" | "leave" | "drop"; paths?: string[] }) => void): Promise<UnlistenFn> {
    if (!isTauriEnv()) return () => {};
    return getCurrentWindow().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        cb({ type: "hover" });
      } else if (payload.type === "drop") {
        cb({ type: "drop", paths: payload.paths });
      } else {
        cb({ type: "leave" });
      }
    });
  },
  windowControls: {
    minimize: () => isTauriEnv() && getCurrentWindow().minimize(),
    toggleMax: () => isTauriEnv() && getCurrentWindow().toggleMaximize(),
    close: () => isTauriEnv() && getCurrentWindow().close(),
    startDrag: () => isTauriEnv() && getCurrentWindow().startDragging(),
  },
};
