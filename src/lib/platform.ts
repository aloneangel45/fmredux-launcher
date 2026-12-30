export const FREE_DOWNLOAD_LIMIT_MBPS = 0; // Uncapped — V2 Monetization Plan
export const FMREDUX_PRO_URL = "https://fmredux.com/pro";
export const FMREDUX_PATREON_URL = "https://www.patreon.com/fmredux/membership";
export const FMREDUX_SHOPIER_URL = "https://www.shopier.com/fmredux";

export const SHOPIER_STORE_URL = "https://www.shopier.com/fmredux";
export const SHOPIER_TIER_URLS = {
  supporter: "https://www.shopier.com/fmredux/54698582",
  pro: "https://www.shopier.com/fmredux/54698643",
  vip: "https://www.shopier.com/fmredux/54698695",
} as const;

export const SHOPIER_CUSTOM_ORDER_URLS = {
  voice: "https://www.shopier.com/fmredux/54698776",
  createClub: "https://www.shopier.com/fmredux/54698931",
  squadVoice: "https://www.shopier.com/fmredux/54698868",
  scoreboard: "https://www.shopier.com/fmredux/54698995",
  atmosphere: "https://www.shopier.com/fmredux/54699056",
  streamer: "https://www.shopier.com/fmredux/54699250",
  stadium: "https://www.shopier.com/fmredux/54699172",
} as const;

export const PATREON_MEMBERSHIP_URL = "https://www.patreon.com/fmredux/membership";
export const PATREON_SHOP_URL = "https://www.patreon.com/fmredux/shop";

export type PaymentProvider = "shopier" | "patreon";

export function inferBrowserCountryFallback(): string {
  try {
    const tz = (Intl.DateTimeFormat().resolvedOptions().timeZone ?? "").trim();
    if (tz === "Europe/Istanbul" || tz === "Asia/Istanbul") {
      return "TR";
    }
    if (tz.length > 0) {
      return "GLOBAL";
    }
  } catch {
    // ignore
  }
  return "";
}

/**
 * Picks Shopier (TL) only when BOTH language is Turkish AND country is Turkey (or unknown offline).
 * Users outside Turkey or using any non-Turkish language automatically get Patreon (USD).
 */
export function resolvePaymentProvider(
  lang: string,
  detectedCountry?: string | null
): PaymentProvider {
  const cleanLang = (lang ?? "tr").trim().toLowerCase();
  const country = ((detectedCountry ?? "").trim() || inferBrowserCountryFallback()).toUpperCase();
  if (country && country !== "TR") {
    return "patreon";
  }
  if (!cleanLang.startsWith("tr")) {
    return "patreon";
  }
  return "shopier";
}

export function isFastDownloadRole(_role?: string | null): boolean {
  return true;
}

export type NormalizedPlanTier = "free" | "supporter" | "pro" | "vip";

export function normalizePlanTier(raw?: string | null): NormalizedPlanTier {
  switch ((raw ?? "").trim().toLowerCase()) {
    case "vip":
    case "studio_vip":
    case "studio-vip":
      return "vip";
    case "pro":
    case "founder":
      return "pro";
    case "supporter":
    case "patron":
    case "donor":
    case "sponsor":
      return "supporter";
    default:
      return "free";
  }
}

export function planTierRank(tier?: string | null): number {
  switch (normalizePlanTier(tier)) {
    case "vip":
      return 3;
    case "pro":
      return 2;
    case "supporter":
      return 1;
    default:
      return 0;
  }
}

export type PaidPlanTier = "supporter" | "pro" | "vip";

export interface ShopierExpiryDismissState {
  mode: "expiring_soon" | "expired";
  expiresAt: string;
  dayKey?: string;
}

export interface ShopierExpiryReminder {
  mode: "expiring_soon" | "expired";
  tier: PaidPlanTier;
  tierName: "Supporter" | "Pro" | "VIP";
  daysLeft: number;
  expiresAt: string;
  renewUrl: string;
}

export const SHOPIER_EXPIRY_DISMISS_KEY = "fmredux_shopier_expiry_dismiss_v1";

const MS_PER_DAY = 86_400_000;
const SHOPIER_WARN_DAYS = 5;
const SHOPIER_EXPIRED_WINDOW_DAYS = 7;

export function formatLocalDayKey(nowMs: number = Date.now()): string {
  const d = new Date(nowMs);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function readShopierExpiryDismiss(): ShopierExpiryDismissState | null {
  try {
    const raw = window.localStorage.getItem(SHOPIER_EXPIRY_DISMISS_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<ShopierExpiryDismissState>;
    if (
      (parsed.mode === "expiring_soon" || parsed.mode === "expired") &&
      typeof parsed.expiresAt === "string" &&
      parsed.expiresAt.length > 0
    ) {
      return {
        mode: parsed.mode,
        expiresAt: parsed.expiresAt,
        dayKey: typeof parsed.dayKey === "string" ? parsed.dayKey : undefined,
      };
    }
  } catch {
    // ignore storage errors
  }
  return null;
}

export function writeShopierExpiryDismiss(state: ShopierExpiryDismissState): void {
  try {
    window.localStorage.setItem(SHOPIER_EXPIRY_DISMISS_KEY, JSON.stringify(state));
  } catch {
    // ignore storage errors
  }
}

function shopierShortTierName(tier: PaidPlanTier): "Supporter" | "Pro" | "VIP" {
  switch (tier) {
    case "vip":
      return "VIP";
    case "pro":
      return "Pro";
    case "supporter":
      return "Supporter";
  }
}

/**
 * Computes whether a Shopier 30-day membership expiry reminder should be displayed.
 * - Only fires for `planSource === "shopier"` (Patreon auto-renews, so never shown for Patreon).
 * - Active & <= 5 days left (`planTier !== "free"`): shown at most once per calendar day when dismissed.
 * - Expired within the last 7 days (`rawPlanTier` or `planTier` was paid): shown once per `planExpiresAt`.
 */
export function evaluateShopierExpiryReminder(
  entitlements: {
    planTier?: string | null;
    rawPlanTier?: string | null;
    planExpiresAt?: string | null;
    planSource?: string | null;
  } | null | undefined,
  nowMs: number = Date.now(),
  dismissed: ShopierExpiryDismissState | null = null
): ShopierExpiryReminder | null {
  if (!entitlements) return null;
  const source = (entitlements.planSource ?? "").trim().toLowerCase();
  if (source !== "shopier") return null;

  const expiresRaw = (entitlements.planExpiresAt ?? "").trim();
  if (!expiresRaw) return null;
  const expiresMs = Date.parse(expiresRaw);
  if (Number.isNaN(expiresMs)) return null;

  const activeTier = normalizePlanTier(entitlements.planTier);
  const rawTier = normalizePlanTier(entitlements.rawPlanTier);
  const remainingMs = expiresMs - nowMs;

  if (remainingMs > 0) {
    if (activeTier === "free") return null;
    if (remainingMs > SHOPIER_WARN_DAYS * MS_PER_DAY) return null;

    const todayKey = formatLocalDayKey(nowMs);
    if (
      dismissed &&
      dismissed.mode === "expiring_soon" &&
      dismissed.expiresAt === expiresRaw &&
      dismissed.dayKey === todayKey
    ) {
      return null;
    }

    const daysLeft = Math.max(1, Math.min(SHOPIER_WARN_DAYS, Math.ceil(remainingMs / MS_PER_DAY)));
    return {
      mode: "expiring_soon",
      tier: activeTier,
      tierName: shopierShortTierName(activeTier),
      daysLeft,
      expiresAt: expiresRaw,
      renewUrl: SHOPIER_TIER_URLS[activeTier],
    };
  }

  // Expired: show once if expired within the last 7 days.
  const elapsedMs = nowMs - expiresMs;
  if (elapsedMs > SHOPIER_EXPIRED_WINDOW_DAYS * MS_PER_DAY) return null;

  const expiredTier = activeTier !== "free" ? activeTier : rawTier;
  if (expiredTier === "free") return null;

  if (dismissed && dismissed.mode === "expired" && dismissed.expiresAt === expiresRaw) {
    return null;
  }

  return {
    mode: "expired",
    tier: expiredTier,
    tierName: shopierShortTierName(expiredTier),
    daysLeft: 0,
    expiresAt: expiresRaw,
    renewUrl: SHOPIER_TIER_URLS[expiredTier],
  };
}

export function canAccessTier(
  userTier?: string | null,
  minTier?: string | null,
  role?: string | null
): boolean {
  const r = (role ?? "").trim().toLowerCase();
  if (r === "admin" || r === "tester") return true;
  return planTierRank(userTier) >= planTierRank(minTier);
}

export function planTierLabel(tier?: string | null, isTr = true): string {
  switch (normalizePlanTier(tier)) {
    case "vip":
      return isTr ? "STÜDYO VIP" : "STUDIO VIP";
    case "pro":
      return "PRO";
    case "supporter":
      return "SUPPORTER";
    default:
      return isTr ? "ÜCRETSİZ" : "FREE";
  }
}

export function isMacOS(): boolean {
  if (typeof navigator === "undefined") return false;
  const ua = (navigator.userAgent ?? "").toLowerCase();
  const plat = (navigator.platform ?? "").toLowerCase();
  return ua.includes("macintosh") || ua.includes("mac os") || plat.includes("mac");
}

/**
 * Most FMRedux mods (Graphics Packs, Real Name Fix, Turkish Commentary, English Commentary,
 * Broadcast UI, Club HUD, Manager Portrait, 3D Stadiums, Atmosphere, Pitch & Weather) are
 * macOS-compatible via FMRedux's patched BepInEx 6 IL2CPP runtime + zero-copy Unix symlinks.
 * Only `fmredux.fm24-skin` ships platform-specific StandaloneWindows64 Unity AssetBundles,
 * so it stays Windows-only until StandaloneOSX bundles are built.
 */
export function isMacOsUnsupportedCodeMod(
  mod?: { id?: string; executesCode?: boolean } | null
): boolean {
  if (!isMacOS() || !mod) return false;
  return mod.id === "fmredux.fm24-skin";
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
        "FM24 Klasik Tema paketi Windows'a özel Unity AssetBundle dosyaları içerdiği için şimdilik yalnızca Windows'ta aktif (macOS sürümü hazırlanıyor). Türkçe Spiker, 3D Stadyumlar, Atmosfer, Skorbord ve diğer tüm 16 FMRedux modu macOS'ta aktif!",
      onboardingGraphicsReady:
        "macOS hazır — 16 FMRedux modu (Spiker, 3D Stadyumlar, Atmosfer, Skorbord & Grafik Paketleri) aktif!",
      settingsMacNoticeTitle: "macOS Tam Mod Desteği (16/17 Mod Aktif)",
      settingsMacNoticeDesc:
        "Yamalanmış BepInEx 6 (Rosetta 2) ile Türkçe/İngilizce Spiker, 3D Stadyumlar, Atmosfer, Skorbord, Pro/VIP Erken Erişim (1 PC lisans) ve tüm Grafik Paketleri macOS'ta aktif. Yalnızca FM24 Klasik Tema şimdilik Windows'a özel.",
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
      "FM24 Classic Skin ships Windows-only Unity AssetBundles and is temporarily Windows-only (macOS build coming soon). Commentary, 3D Stadiums, Atmosphere, Broadcast UI, and all other 16 FMRedux mods are active on macOS!",
    onboardingGraphicsReady:
      "macOS ready — 16 FMRedux mods (Commentary, 3D Stadiums, Atmosphere, Broadcast UI & Graphics Packs) active!",
    settingsMacNoticeTitle: "macOS Full Mod Support (16/17 Mods Active)",
    settingsMacNoticeDesc:
      "With patched BepInEx 6 (Rosetta 2), Commentary, 3D Stadiums, Atmosphere, Broadcast UI, Pro/VIP Early Access (1-PC license), and all Graphics Packs run on macOS. Only FM24 Classic Skin is currently Windows-only.",
  };
}
