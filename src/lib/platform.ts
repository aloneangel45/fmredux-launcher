export const FREE_DOWNLOAD_LIMIT_MBPS = 2.0;
export const FMREDUX_PATREON_URL = "https://fmredux.com/destek?via=patreon";
export const FMREDUX_SHOPIER_URL = "https://fmredux.com/destek?via=shopier";

const FAST_DOWNLOAD_ROLES = new Set([
  "admin",
  "tester",
  "supporter",
  "patron",
  "pro",
  "vip",
  "sponsor",
  "donor",
  "shopier",
]);

export function isFastDownloadRole(role?: string | null): boolean {
  if (!role) return false;
  return FAST_DOWNLOAD_ROLES.has(role.trim().toLowerCase());
}

export function isMacOS(): boolean {
  if (typeof navigator === "undefined") return false;
  const ua = (navigator.userAgent ?? "").toLowerCase();
  const plat = (navigator.platform ?? "").toLowerCase();
  return ua.includes("macintosh") || ua.includes("mac os") || plat.includes("mac");
}

/**
 * All FMRedux mods (Graphics Packs, Real Name Fix, Turkish Commentary, Broadcast UI,
 * Club HUD) are now verified on macOS via FMRedux's patched BepInEx 6 IL2CPP runtime.
 */
export function isMacOsUnsupportedCodeMod(
  _mod?: { id?: string; executesCode?: boolean } | null
): boolean {
  return false;
}

export interface MacOsGuideCopy {
  launchOptionsCmd: string;
  title: string;
  desc: string;
  copyBtn: string;
  copiedToast: string;
  gatekeeperHint: string;
  gameNotFoundMac: string;
  onboardingStepHint: string;
  comingSoonBadge: string;
  codeModLockedBanner: string;
  onboardingGraphicsReady: string;
  settingsMacNoticeTitle: string;
  settingsMacNoticeDesc: string;
}

export function getMacOsGuide(lang: string): MacOsGuideCopy {
  const isTr = (lang ?? "tr").toLowerCase().startsWith("tr");
  if (isTr) {
    return {
      launchOptionsCmd: "./run_bepinex.sh %command%",
      title: "macOS Steam Başlatma Seçenekleri (Zorunlu)",
      desc: "Steam'de Football Manager 27 → Sağ Tık → Özellikler → Genel → Başlatma Seçenekleri kutusuna aşağıdaki komutu yapıştır. BepInEx modları Mac'te bu komut olmadan yüklenmez.",
      copyBtn: "Komutu Kopyala",
      copiedToast: "Steam komutu panoya kopyalandı: ./run_bepinex.sh %command%",
      gatekeeperHint:
        "İlk açılışta Apple Gatekeeper uyarısı çıkarsa Terminal'de: xattr -cr \"/Applications/FMRedux Launcher.app\" — grafik paketleri yalnızca FMReduxLibrary'de 1 kez tutulur, FM27 klasörüne 0 MB symlink (kısayol) konur.",
      gameNotFoundMac:
        "FM27 klasörü otomatik bulunamadı — 'Klasör Seç' ile fm.app dizinini gösterebilir veya sonra Ayarlar'dan seçebilirsin.",
      onboardingStepHint:
        "Mac'te BepInEx'in devreye girmesi için Steam → FM27 Özellikler → Başlatma Seçenekleri'ne ekle:",
      comingSoonBadge: "Yakında macOS'ta",
      codeModLockedBanner:
        "Türkçe Spiker, Skorbord (Broadcast UI) ve benzeri kod eklentileri şimdilik yalnızca Windows'ta aktif — macOS desteği yakında geliyor. Tüm Grafik Yamaları (Logolar, Yüzler, Formalar, Stadyumlar) ve Real Name Fix macOS'ta 0 MB anlık paylaşımla tam çalışır.",
      onboardingGraphicsReady:
        "macOS Grafik Yamaları (Logolar, Yüzler, Formalar, Stadyumlar) & Real Name Fix hazır!",
      settingsMacNoticeTitle: "macOS Mod Desteği — Grafik Yamaları & Real Name Fix Aktif",
      settingsMacNoticeDesc:
        "macOS sürümünde tüm Grafik Yamaları (Logolar, Yüzler, Formalar, Stadyumlar), Multi-FM 0 MB paylaşım ve Real Name Fix ek kurulum gerekmeden çalışır. Spiker & Skorbord (BepInEx) eklentileri yakında macOS'a eklenecek.",
    };
  }
  return {
    launchOptionsCmd: "./run_bepinex.sh %command%",
    title: "macOS Steam Launch Options (Required)",
    desc: "In Steam, right-click Football Manager 27 → Properties → General → Launch Options and paste the command below. BepInEx plugins will not load on macOS without it.",
    copyBtn: "Copy Command",
    copiedToast: "Steam command copied: ./run_bepinex.sh %command%",
    gatekeeperHint:
      "If Apple Gatekeeper warns on first launch, run in Terminal: xattr -cr \"/Applications/FMRedux Launcher.app\" — graphics packs are stored once in FMReduxLibrary and linked via 0 MB Unix symlink.",
    gameNotFoundMac:
      "FM27 folder was not detected automatically — click 'Select Folder' to locate fm.app or configure it later in Settings.",
    onboardingStepHint:
      "On macOS, paste this into Steam → FM27 Properties → Launch Options so BepInEx loads:",
    comingSoonBadge: "Coming Soon on macOS",
    codeModLockedBanner:
      "Code plugins (Turkish Commentary, Broadcast UI / Scoreboard, Club HUD) are currently Windows-only — macOS support is coming soon. All Graphics Packs (Logos, Faces, Kits, Stadiums) and Real Name Fix work natively on macOS with 0 MB instant symlinks.",
    onboardingGraphicsReady:
      "macOS Graphics Packs (Logos, Faces, Kits, Stadiums) & Real Name Fix ready!",
    settingsMacNoticeTitle: "macOS Mod Support — Graphics Packs & Real Name Fix Active",
    settingsMacNoticeDesc:
      "On macOS, all Graphics Packs (Logos, Faces, Kits, Stadiums), 0 MB Multi-FM sharing, and Real Name Fix work out of the box without BepInEx. Commentary & Scoreboard (BepInEx) plugins are coming soon to macOS.",
  };
}
