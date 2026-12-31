import React, { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  CalendarClock,
  CheckCircle2,
  Crown,
  ExternalLink,
  Globe,
  Headphones,
  KeyRound,
  Lock,
  Mail,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Store,
  Wrench,
} from "lucide-react";
import { api } from "../lib/tauri";
import { normalizeLanguage } from "../i18n";
import {
  PATREON_MEMBERSHIP_URL,
  PATREON_SHOP_URL,
  SHOPIER_CUSTOM_ORDER_URLS,
  SHOPIER_STORE_URL,
  SHOPIER_TIER_URLS,
  planTierLabel,
  resolvePaymentProvider,
  type PaymentProvider,
} from "../lib/platform";
import type {
  AuthUser,
  BootstrapResponse,
  CustomOrderItem,
  DownloadProgress,
  LanguageCode,
  LegalDocsBundle,
  UserEntitlements,
} from "../types";
import type { Translation } from "../i18n/tr";
import { CreatorApplySection } from "./CreatorApplySection";
import { PersonalOrdersSection } from "./PersonalOrdersSection";

interface SteamStoreViewProps {
  t: Translation;
  boot: BootstrapResponse;
  user: AuthUser;
  detectedCountry?: string;
  entitlements?: UserEntitlements | null;
  customOrders?: CustomOrderItem[];
  busyId?: string | null;
  progress?: DownloadProgress | null;
  onInstallCustomOrder?: (order: CustomOrderItem) => Promise<void>;
  onRefreshCustomOrders?: () => Promise<void>;
  onRefreshAuth?: () => void;
  onOpenRedeem?: () => void;
  onOpenLegal?: (tab: keyof LegalDocsBundle) => void;
  onOpenInLibrary: (modId: string) => void;
  onToast: (msg: string) => void;
}

type OrderCategory = "all" | "audio" | "club" | "studio";

interface StoreCopy {
  heroBadge: string;
  heroTitle: string;
  heroDesc: string;
  redeemBtn: string;
  compareBtn: string;
  regionShopier: string;
  regionPatreon: string;
  trustFree: string;
  trustSpeed: string;
  trustKeep: string;
  trustLock: string;
  eaShowcaseLabel: string;
  eaDay0: string;
  scheduleTitle: string;
  scheduleSub: string;
  step0Title: string;
  step0Desc: string;
  step21Title: string;
  step21Desc: string;
  step28Title: string;
  step28Desc: string;
  plansHeading: string;
  plansSubShopier: string;
  plansSubPatreon: string;
  per30Days: string;
  perMonth: string;
  buyShopier: (price: string) => string;
  joinPatreon: (price: string) => string;
  orderShopier: (price: string) => string;
  orderPatreon: (price: string) => string;
  soldOut: string;
  vipQuotaLabel: (used: number, max: number) => string;
  verifyTitle: string;
  verifyDesc: (email: string) => string;
  resendBtn: string;
  resendingBtn: string;
  resentBtn: string;
  checkBtn: string;
  verifiedOk: (email: string) => string;
  termsPrefix: string;
  termsLink: string;
  termsSuffix: string;
  termsNeedCheck: string;
  termsChecked: string;
  openedShopier: string;
  openedPatreon: string;
  redeemNow: string;
  activePlanPrefix: string;
  workshopHeading: string;
  workshopSub: string;
  catAll: string;
  catAudio: string;
  catClub: string;
  catStudio: string;
  deliveryPrefix: string;
  proDiscountTag: (price: string) => string;
  creatorDividerTitle: string;
}

const STORE_COPY: Partial<Record<LanguageCode, StoreCopy>> & { tr: StoreCopy; en: StoreCopy } = {
  tr: {
    heroBadge: "FMREDUX MAĞAZA & ERKEN ERİŞİM",
    heroTitle: "Sahaya Herkesten Önce Çık. 28 Gün Sonra Bedava.",
    heroDesc:
      "3D Stadyumlar, Süper Lig Maç Günü Atmosfer ve Canlı İngilizce Spiker paketlerine çıktığı saniye Launcher içinden ulaş. Ödemeni güvenle tamamla, FMRX kodunu aktive et ve tam hızda kur.",
    redeemBtn: "FMRX Kodu Aktive Et",
    compareBtn: "Mağazayı Web'de Aç",
    regionShopier: "Türkiye · Shopier (TL)",
    regionPatreon: "Global · Patreon (USD)",
    trustFree: "9 Mevcut + 3 Hediye Mod Sonsuza Kadar Ücretsiz",
    trustSpeed: "Sıfır Hız Sınırı (R2 CDN)",
    trustKeep: "İndirdiğin Sürüm Kalıcı",
    trustLock: "1 PC Ed25519 Lisans Koruması",
    eaShowcaseLabel: "ERKEN ERİŞİMDEKİ AMİRAL GEMİSİ MODLAR",
    eaDay0: "İLK SPONSOR + PRO / VIP · 0. GÜN",
    scheduleTitle: "Sabit 28 Günlük Şeffaf Yayın Takvimi",
    scheduleSub: "Önce bedava çıkarıp sonradan kilitlemek yok. Her sürüm 28. günde otomatik herkesin erişimine iner.",
    step0Title: "Pro + Stüdyo VIP",
    step0Desc: "Çıkış anında (0. gün) korumalı erken erişim kanalından hemen indir.",
    step21Title: "Supporter",
    step21Desc: "21. gün dolduğunda herkesten tam 7 gün önce otomatik açılır.",
    step28Title: "Herkese Ücretsiz",
    step28Desc: "28. günde stable kanala iner ve tüm topluluğa sıfır ücretle açılır.",
    plansHeading: "Aylık Erken Erişim Paketleri",
    plansSubShopier: "Shopier güvenli ödeme — ödeme sonrası anında 30 günlük tek kullanımlık FMRX kodu teslim edilir.",
    plansSubPatreon: "Patreon aylık üyelik — Visa, Mastercard, PayPal ve Apple Pay ile anında katılım.",
    per30Days: "/ 30 gün",
    perMonth: "/ ay",
    buyShopier: (p) => `Shopier ile Al — ${p}`,
    joinPatreon: (p) => `Patreon'da Katıl — ${p}`,
    orderShopier: (p) => `Sipariş Ver — ${p}`,
    orderPatreon: (p) => `Patreon'da İncele — ${p}`,
    soldOut: "Kontenjan Dolu",
    vipQuotaLabel: (u, m) => `VIP Kontenjan: ${u}/${m}`,
    verifyTitle: "Satın Alma İçin E-Posta Doğrulaması Zorunludur",
    verifyDesc: (e) => `Güvenli kod teslimatı ve 1 PC lisans tanımlaması için önce ${e} adresine gönderilen doğrulama bağlantısına tıkla.`,
    resendBtn: "Doğrulama E-postasını Tekrar Gönder",
    resendingBtn: "Gönderiliyor...",
    resentBtn: "Tekrar Gönderildi!",
    checkBtn: "Doğruladım, Kontrol Et",
    verifiedOk: (e) => `Doğrulanmış hesap: ${e}`,
    termsPrefix: "",
    termsLink: "Üyelik, 1 PC Cihaz Kilidi ve Dijital İade Sözleşmesi",
    termsSuffix: "'ni okudum, kabul ediyorum. (Erken erişim sürümleri 28. günde ücretsiz açılır; aktive edilen dijital kodlarda cayma hakkı istisnası uygulanır.)",
    termsNeedCheck: "Satın almak için sözleşmeyi onayla",
    termsChecked: "Sözleşme onaylandı — satın almaya hazır",
    openedShopier: "Shopier ödeme sayfası tarayıcıda açıldı. Aynı e-postayla aldıysan üyeliğin otomatik tanımlanır (Üyeliği Yenile'ye basabilirsin); FMRX kodun geldiyse hemen aktive et.",
    openedPatreon: "Patreon sayfası tarayıcıda açıldı. Üyeliğini tamamladıktan sonra aşağıdan hesabını yenileyebilirsin.",
    redeemNow: "Kodumu Aldım — Aktive Et",
    activePlanPrefix: "Aktif Üyeliğin:",
    workshopHeading: "Özel Sipariş Atölyesi",
    workshopSub: "Abonelikten bağımsız, tek seferlik kişiye özel stüdyo üretimi. Tüm ürünlerde canlı Shopier indirimleri ve Pro / VIP üyelere öncelik.",
    catAll: "Tümü",
    catAudio: "Ses & Spiker",
    catClub: "Kulüp & Görsel",
    catStudio: "Stadyum & Yayıncı",
    deliveryPrefix: "Teslimat:",
    proDiscountTag: (p) => `Pro / VIP: ${p}`,
    creatorDividerTitle: "Topluluk Yapımcısı mısın?",
  },
  en: {
    heroBadge: "FMREDUX STORE & EARLY ACCESS",
    heroTitle: "Hit the Pitch First. Free for Everyone After 28 Days.",
    heroDesc:
      "Unlock 3D Stadiums, Matchday Atmosphere, and Live English Commentary the moment they launch — directly inside the Launcher with uncapped CDN speed and a clean 1-PC license.",
    redeemBtn: "Redeem FMRX Code",
    compareBtn: "Open Store in Browser",
    regionShopier: "Turkey · Shopier (TRY)",
    regionPatreon: "Global · Patreon (USD)",
    trustFree: "9 Existing + 3 Gift Mods Free Forever",
    trustSpeed: "Uncapped Download Speed (R2 CDN)",
    trustKeep: "Keep Downloaded Versions",
    trustLock: "1-PC Ed25519 License Guard",
    eaShowcaseLabel: "FLAGSHIP EARLY ACCESS RELEASES",
    eaDay0: "FIRST SPONSORS + PRO / VIP · DAY 0",
    scheduleTitle: "Fixed 28-Day Transparent Schedule",
    scheduleSub: "No surprise paywalls. Every early-access release automatically drops to the free stable channel on Day 28.",
    step0Title: "Pro + Studio VIP",
    step0Desc: "Instant Day-0 download through the protected early-access channel.",
    step21Title: "Supporter",
    step21Desc: "Automatically unlocks on Day 21 — a full 7 days ahead of public release.",
    step28Title: "Free for Everyone",
    step28Desc: "Moves to the stable channel on Day 28 at zero cost for the whole community.",
    plansHeading: "Monthly Early Access Plans",
    plansSubShopier: "Secure Shopier checkout — instant 30-day single-use FMRX activation code after payment.",
    plansSubPatreon: "Monthly Patreon membership — Visa, Mastercard, PayPal, and Apple Pay supported.",
    per30Days: "/ 30 days",
    perMonth: "/ month",
    buyShopier: (p) => `Buy on Shopier — ${p}`,
    joinPatreon: (p) => `Join on Patreon — ${p}`,
    orderShopier: (p) => `Order Now — ${p}`,
    orderPatreon: (p) => `View on Patreon — ${p}`,
    soldOut: "Slots Full",
    vipQuotaLabel: (u, m) => `VIP Slots: ${u}/${m}`,
    verifyTitle: "Email Verification Required Before Purchase",
    verifyDesc: (e) => `For secure license delivery, please click the verification link sent to ${e} before purchasing.`,
    resendBtn: "Resend Verification Email",
    resendingBtn: "Sending...",
    resentBtn: "Sent!",
    checkBtn: "I Verified, Check Now",
    verifiedOk: (e) => `Verified account: ${e}`,
    termsPrefix: "I have read and agree to the ",
    termsLink: "Membership, 1-PC License & Digital Refund Terms",
    termsSuffix: ". (Early access becomes free on Day 28; redeemed digital codes waive statutory withdrawal rights.)",
    termsNeedCheck: "Accept terms above to unlock buttons",
    termsChecked: "Terms accepted — ready to checkout",
    openedShopier: "Shopier checkout opened in your browser. Purchases with the same email activate automatically (click Check Status) or redeem your FMRX code below.",
    openedPatreon: "Patreon opened in your browser. Click Check Status below after joining.",
    redeemNow: "Redeem Code Now",
    activePlanPrefix: "Active Plan:",
    workshopHeading: "Custom Order Workshop",
    workshopSub: "One-time bespoke studio commissions independent of subscriptions. Pro & VIP members receive 20% off.",
    catAll: "All",
    catAudio: "Audio & Commentary",
    catClub: "Club & Visuals",
    catStudio: "Stadium & Streamer",
    deliveryPrefix: "Delivery:",
    proDiscountTag: (p) => `Pro / VIP: ${p}`,
    creatorDividerTitle: "Building Mods for FM27?",
  },
};

export const SteamStoreView: React.FC<SteamStoreViewProps> = ({
  t,
  boot,
  user,
  detectedCountry,
  entitlements,
  customOrders: personalOrders = [],
  busyId = null,
  progress = null,
  onInstallCustomOrder,
  onRefreshCustomOrders,
  onRefreshAuth,
  onOpenRedeem,
  onOpenLegal,
  onOpenInLibrary,
  onToast,
}) => {
  const lang = normalizeLanguage(boot.state.settings.language);
  const isTr = lang === "tr";
  const c = STORE_COPY[lang] ?? (isTr ? STORE_COPY.tr : STORE_COPY.en);

  const autoProvider = resolvePaymentProvider(lang, detectedCountry);
  const [manualProvider, setManualProvider] = useState<PaymentProvider | null>(null);
  const [orderCat, setOrderCat] = useState<OrderCategory>("all");
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [checkoutOpened, setCheckoutOpened] = useState(false);
  const [resendState, setResendState] = useState<"idle" | "sending" | "sent" | "error">("idle");

  useEffect(() => {
    setManualProvider(null);
  }, [lang, detectedCountry]);

  const provider: PaymentProvider = manualProvider ?? autoProvider;
  const isShopier = provider === "shopier";
  const emailVerified = Boolean(user.emailVerified || user.role === "admin");
  const canProceed = emailVerified && termsAccepted;

  const vipUsed = entitlements?.vipSlotsUsed ?? 0;
  const vipMax = entitlements?.vipSlotsMax ?? 20;
  const vipFull = vipUsed >= vipMax;
  const vipPct = vipMax > 0 ? Math.min(100, Math.round((vipUsed / vipMax) * 100)) : 0;
  const currentTier = entitlements?.planTier ?? "free";

  const handleResend = async () => {
    setResendState("sending");
    try {
      await api.resendVerification(user.email);
      setResendState("sent");
      onToast(
        isTr
          ? `Doğrulama bağlantısı ${user.email} adresine tekrar gönderildi.`
          : `Verification link sent again to ${user.email}.`
      );
    } catch {
      setResendState("error");
    }
  };

  const openCheckout = (url: string) => {
    if (!canProceed) return;
    setCheckoutOpened(true);
    api.openExternal(url).catch((e) => onToast(String(e)));
  };

  const flagshipMods = [
    {
      id: "fmredux.superlig-stadyum-3d",
      title: isTr ? "Süper Lig 3D Stadyumlar" : "Super Lig 3D Stadiums",
      sub: isTr ? "Kadıköy • RAMS Park • Tüpraş • Papara Park (4 LOD + Koreografi + LED)" : "Kadikoy • RAMS Park • Tupras • Papara Park (4 LOD + Tifo + LED)",
      size: "2.66 GB",
      img: "/art/superlig_stadyum_3d_hero.jpg",
    },
    {
      id: "fmredux.superlig-atmosfer",
      title: isTr ? "Süper Lig Maç Günü Atmosfer" : "Super Lig Matchday Atmosphere",
      sub: isTr ? "4 Büyükler meşale, İstiklal Marşı, tribün besteleri & F3 mikser" : "Big 4 flares, ceremonies, chants & live F3 mixer",
      size: "45.6 MB",
      img: "/art/superlig_atmosfer_hero.jpg",
    },
    {
      id: "fmredux.english-commentary",
      title: isTr ? "İngilizce Canlı Spiker Paketi" : "Live English Commentary",
      sub: isTr ? "Peter Drury + Ally McCoist çift kabin, 3.670+ klip" : "Peter Drury + Ally McCoist booth, 3,670+ clips",
      size: "140.7 MB",
      img: "/art/english_commentary_hero.jpg",
    },
  ];

  const plans = [
    {
      id: "supporter" as const,
      title: "Supporter",
      tagline: isTr
        ? "FMRedux'a destek ol! Lansman jesti olarak v1 erken erişim paketleri BUGÜN açılır; sonraki sürümler herkesten 7 gün önce (21. gün) iner."
        : "Support FMRedux! As a launch gift, all 3 v1 early-access drops unlock TODAY; future updates unlock 7 days ahead of public (Day 21).",
      img: "/art/cim_saha_hero.jpg",
      badge: isTr ? "İLK SPONSOR JESTİ · v1 BUGÜN AÇIK" : "LAUNCH GIFT · v1 OPEN TODAY",
      accent: "border-sky-500/35",
      badgeCls: "bg-sky-500/20 border-sky-400/40 text-sky-200",
      trPrice: "99 TL",
      globalPrice: "$3.99",
      delivery: isShopier
        ? isTr ? "Anında 30 günlük FMRX kodu" : "Instant 30-day FMRX code"
        : isTr ? "Aylık Patreon üyeliği" : "Monthly Patreon tier",
      shopierUrl: SHOPIER_TIER_URLS.supporter,
      patreonUrl: PATREON_MEMBERSHIP_URL,
      disabled: false,
      perks: isTr
        ? [
            "Lansman Jesti: İlk 3 erken erişim sürümü BUGÜN (0. gün) açık!",
            "Sonraki tüm güncellemelerde 21. gün erişim (herkesten 7 gün önce)",
            "Site + Launcher + Discord Supporter rozeti",
            "Yeni stadyum / lig / dil oylama ağırlığı: 1x",
            "Öncelikli topluluk desteği",
          ]
        : [
            "Launch Gift: All 3 initial early-access drops unlocked TODAY (Day 0)!",
            "Day 21 early access on all future updates (7 days ahead of public)",
            "Site + Launcher + Discord Supporter badge",
            "1x voting weight on new stadiums & languages",
            "Priority community support",
          ],
    },
    {
      id: "pro" as const,
      title: "FMRedux Pro",
      tagline: isTr
        ? "Çıktığı saniye 3D stadyum, atmosfer ve canlı spiker paketlerini indirip tüm özel siparişlerde %20 indirim al."
        : "The main tier: instant Day-0 access to every flagship release plus 20% off custom commissions.",
      img: "/art/superlig_stadyum_3d_hero.jpg",
      badge: isTr ? "EN POPÜLER · 0. GÜN" : "MOST POPULAR · DAY 0",
      accent: "border-[var(--accent)]/65 shadow-[0_24px_60px_-20px_rgba(242,27,45,0.45)]",
      badgeCls: "bg-[var(--accent)] border-transparent text-white",
      trPrice: "179 TL",
      globalPrice: "$6.99",
      delivery: isShopier
        ? isTr ? "Anında 30 günlük FMRX kodu" : "Instant 30-day FMRX code"
        : isTr ? "Aylık Patreon üyeliği" : "Monthly Patreon tier",
      shopierUrl: SHOPIER_TIER_URLS.pro,
      patreonUrl: PATREON_MEMBERSHIP_URL,
      disabled: false,
      perks: isTr
        ? [
            "0. gün erken erişim — çıktığı an indir!",
            "3D Stadyumlar, Süper Lig Atmosfer & İngilizce Spiker",
            "Site + Launcher + Discord Pro rozeti & #early-access",
            "Yeni stadyum / lig / dil oylama ağırlığı: 2x",
            "Tüm Özel Siparişlerde %20 indirim",
            "İndirimli Menajer Ses Paketi (189 TL)",
          ]
        : [
            "Instant Day-0 early access on launch",
            "3D Stadiums, Matchday Atmosphere & English Commentary",
            "Pro badge + #early-access Discord channel",
            "2x voting weight on roadmap polls",
            "20% discount on all Custom Orders",
            "Discounted Manager Voice Pack ($7.99)",
          ],
    },
    {
      id: "vip" as const,
      title: isTr ? "Stüdyo VIP" : "Studio VIP",
      tagline: isTr
        ? "Sınırlı 20 kontenjan. İlk katılımda kendi adını söyleyen 1 ücretsiz özel spiker paketi ve birebir destek."
        : "Capped at 20 founding members. Includes 1 free custom manager voice pack and priority queue.",
      img: "/art/cat_stadiums.jpg",
      badge: c.vipQuotaLabel(vipUsed, vipMax),
      accent: "border-amber-400/55",
      badgeCls: "bg-amber-500/20 border-amber-400/45 text-amber-200",
      trPrice: "449 TL",
      globalPrice: "$14.99",
      delivery: isShopier
        ? isTr ? "Anında 30 günlük FMRX kodu" : "Instant 30-day FMRX code"
        : isTr ? "Aylık Patreon üyeliği" : "Monthly Patreon tier",
      shopierUrl: SHOPIER_TIER_URLS.vip,
      patreonUrl: PATREON_MEMBERSHIP_URL,
      disabled: vipFull,
      perks: isTr
        ? [
            "0. gün erken erişim + tüm FMRedux Pro avantajları",
            "İlk katılımda 1x Kişiye Özel Menajer Ses Paketi ÜCRETSİZ",
            "Özel siparişlerde %20 indirim + sıra önceliği",
            "Yeni stadyum / lig / dil oylama ağırlığı: 3x",
            "Birebir VIP geliştirici desteği",
            `Sınırlı başlangıç kontenjanı (${Math.max(0, vipMax - vipUsed)} boş yer)`,
          ]
        : [
            "Day-0 access + every FMRedux Pro perk",
            "1x FREE Custom Manager Voice Pack on join",
            "20% off custom orders + priority production slot",
            "3x voting weight on roadmap polls",
            "1-on-1 VIP developer support",
            `Limited initial cap (${Math.max(0, vipMax - vipUsed)} open slots)`,
          ],
    },
  ];

  const customOrders = useMemo(
    () => [
      {
        id: "voice",
        cat: "audio" as const,
        img: "/art/manager_portrait_hero.jpg",
        tag: isTr ? "VIP İlk Katılımda ÜCRETSİZ" : "FREE on VIP Join",
        title: isTr ? "Kişiye Özel Menajer Ses Paketi" : "Custom Manager Voice Pack",
        desc: isTr
          ? "Yalçın Çetin & Nihat Kahveci (veya Peter Drury) maç önü, gol, devre arası ve galibiyet anlarında doğrudan SENİN adını canlı anons etsin."
          : "Hear Peter Drury & Ally McCoist (or Turkish booth) call out YOUR name live at kickoff, goals, halftime, and full-time.",
        delivery: isTr ? "5–6 özel klip · Kişisel mini .pak" : "5–6 custom clips · Personal mini .pak",
        trOld: "249 TL",
        trPrice: "189 TL",
        trDisc: "-%24",
        globalOld: "$9.99",
        globalPrice: "$9.99",
        globalProPrice: "$7.99",
        stockLabel: isTr ? "Stok: 30" : "In Stock",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.voice,
      },
      {
        id: "squadVoice",
        cat: "audio" as const,
        img: "/art/english_commentary_hero.jpg",
        tag: isTr ? "5–10 ÖZEL İSİM" : "5–10 CUSTOM NAMES",
        title: isTr ? "Takım & Kanka Kadrosu Spiker Paketi" : "Custom Squad Commentary Pack",
        desc: isTr
          ? "Kendin, arkadaşların, Create-a-Club oyuncuların veya özel wonderkid'lerin için 5–10 kişilik canlı spiker isim anons paketi."
          : "A custom commentary pack voicing 5–10 friends, Create-a-Club players, or favorite wonderkids during live matches.",
        delivery: isTr ? "Kişisel ses .pak · Launcher uyumlu" : "Personal voice .pak · Launcher ready",
        trOld: "599 TL",
        trPrice: "499 TL",
        trDisc: "-%17",
        globalOld: "$24.99",
        globalPrice: "$24.99",
        globalProPrice: "$19.99",
        stockLabel: isTr ? "Stok: 20" : "In Stock",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.squadVoice,
      },
      {
        id: "createClub",
        cat: "club" as const,
        img: "/art/real_name_fix_hero.jpg",
        tag: isTr ? "2D + 3D SET" : "2D + 3D SET",
        title: isTr ? "Create-a-Club Özel Forma (2D+3D) & Arma" : "Create-a-Club Kits (2D+3D) & Badge",
        desc: isTr
          ? "Hayalindeki kulüp için yüksek çözünürlüklü arma + iç saha, deplasman ve 3. forma (hem 2D menü hem 3D maç motoru) tasarımı."
          : "High-resolution custom club badge plus home, away, and third kits for both 2D menus and the 3D match engine.",
        delivery: isTr ? "Arma + 3 forma (2D/3D) + config.xml" : "Badge + 3 kits (2D/3D) + config.xml",
        trOld: "499 TL",
        trPrice: "400 TL",
        trDisc: "-%20",
        globalOld: "$19.99",
        globalPrice: "$19.99",
        globalProPrice: "$15.99",
        stockLabel: isTr ? "Stok: 20" : "In Stock",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.createClub,
      },
      {
        id: "scoreboard",
        cat: "club" as const,
        img: "/art/fm24_skin_hero.jpg",
        tag: isTr ? "BROADCAST UI" : "BROADCAST UI",
        title: isTr ? "Özel TV Skorboard / Nostalji Yayın Teması" : "Custom TV Scoreboard Theme",
        desc: isTr
          ? "FMRedux Broadcast UI motoru üzerine istediğin lig, nostalji yayın tarzı veya kişisel kanal kimliğine göre özel skorboard ve maç kartı tasarımı."
          : "Bespoke scoreboard and pre-match broadcast cards built on top of the FMRedux Broadcast UI engine.",
        delivery: isTr ? "Özel UI tema paketi + kurulum rehberi" : "Custom UI overlay pack + setup guide",
        trOld: "899 TL",
        trPrice: "699 TL",
        trDisc: "-%22",
        globalOld: "$29.99",
        globalPrice: "$29.99",
        globalProPrice: "$23.99",
        stockLabel: isTr ? "Stok: 10" : "In Stock",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.scoreboard,
      },
      {
        id: "atmosphere",
        cat: "club" as const,
        img: "/art/superlig_atmosfer_hero.jpg",
        tag: isTr ? "TRİBÜN & MARŞ" : "CHANTS & ANTHEM",
        title: isTr ? "Özel Kulüp Atmosfer & Tribün Beste Paketi" : "Custom Club Atmosphere Pack",
        desc: isTr
          ? "İstediğin herhangi bir kulübün tribün tezahüratları, maç önü marşı, gol müziği ve galibiyet seremonisi. Teslim sonrası Pro kütüphanesine de eklenir."
          : "Dedicated stadium chants, walkout anthem, goal music, and victory ceremony for any club you choose.",
        delivery: isTr ? "Kulübe özel mastered atmosfer.pak" : "Club-specific mastered atmosfer.pak",
        trOld: "999 TL",
        trPrice: "799 TL",
        trDisc: "-%20",
        globalOld: "$34.99",
        globalPrice: "$34.99",
        globalProPrice: "$27.99",
        stockLabel: isTr ? "Stok: 10" : "In Stock",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.atmosphere,
      },
      {
        id: "streamer",
        cat: "studio" as const,
        img: "/art/spiker_hero.jpg",
        tag: isTr ? "KICK • TWITCH" : "KICK • TWITCH",
        title: isTr ? "Yayıncı Özel Stüdyo Paketi" : "Streamer Custom Studio Pack",
        desc: isTr
          ? "Kick ve Twitch yayıncılarına özel kanal logolu TV skorboardı, özel spiker maç giriş anonsu ve kanal kimliğine uygun maç başı jeneriği."
          : "Branded broadcast scoreboard with your channel logo, custom commentator intro line, and matchday bumper.",
        delivery: isTr ? "Skorboard + ses anonsu + giriş jeneriği" : "Overlay + voice intro + opener bumper",
        trOld: "2.499 TL",
        trPrice: "1.999 TL",
        trDisc: "-%20",
        globalOld: "$79.99",
        globalPrice: "$79.99",
        globalProPrice: "$63.99",
        stockLabel: isTr ? "Stok: 5" : "5 Slots",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.streamer,
      },
      {
        id: "stadium",
        cat: "studio" as const,
        img: "/art/superlig_stadyum_3d_hero.jpg",
        tag: isTr ? "AYDA MAKS. 3 SLOT" : "MAX 3 SLOTS / MO",
        title: isTr ? "Özel 3D Stadyum Siparişi" : "Custom 3D Stadium Commission",
        desc: isTr
          ? "İstediğin kulübün stadı Blender'da sıfırdan modellenir; LOW/MED/HIGH LOD, taraftar koltuk haritası, koreografi, LED panolar ve canlı Unity testi dahil."
          : "Full custom stadium built from scratch in Blender with LOW/MED/HIGH LODs, seat mapping, tifo choreos, LED boards, and live Unity QA.",
        delivery: isTr ? "3 LOD GLB + LED + Koreo + Plugin profili" : "3 LOD GLB + LED + Tifo + Plugin profile",
        trOld: "2.999 TL",
        trPrice: "2.599 TL",
        trDisc: "-%13",
        globalOld: "$79.99",
        globalPrice: "$79.99",
        globalProPrice: "$63.99",
        stockLabel: isTr ? "Stok: 5" : "3 Slots/mo",
        shopierUrl: SHOPIER_CUSTOM_ORDER_URLS.stadium,
      },
    ],
    [isTr]
  );

  const visibleOrders =
    orderCat === "all"
      ? customOrders
      : customOrders.filter((o) => o.cat === orderCat);

  const catTabs: Array<{ id: OrderCategory; label: string; count: number }> = [
    { id: "all", label: c.catAll, count: customOrders.length },
    { id: "audio", label: c.catAudio, count: customOrders.filter((o) => o.cat === "audio").length },
    { id: "club", label: c.catClub, count: customOrders.filter((o) => o.cat === "club").length },
    { id: "studio", label: c.catStudio, count: customOrders.filter((o) => o.cat === "studio").length },
  ];

  const countrySuffix = detectedCountry && manualProvider === null ? ` · ${detectedCountry.toUpperCase()}` : "";

  return (
    <div className="h-full overflow-y-auto bg-[var(--bg-page)] stadium-ambient">
      <div className="max-w-6xl mx-auto px-6 py-7 space-y-8 pb-16">
        {/* 1. CINEMATIC HERO SHOWCASE */}
        <section className="relative rounded-[28px] overflow-hidden border border-white/10 shadow-[0_32px_90px_-24px_rgba(0,0,0,0.85)]">
          <img
            src="/art/superlig_stadyum_3d_hero.jpg"
            alt="FMRedux Early Access"
            className="absolute inset-0 w-full h-full object-cover object-center opacity-40"
          />
          <div className="absolute inset-0 bg-gradient-to-r from-[#070A12] via-[#070A12]/90 to-[#070A12]/65" />
          <div className="absolute inset-0 bg-gradient-to-t from-[#070A12] via-transparent to-[#070A12]/40" />

          <div className="relative p-7 sm:p-8 space-y-6">
            {/* Top Status Row */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2">
                <span className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-[var(--accent)]/20 border border-[var(--accent)]/50 text-[11px] font-label font-extrabold uppercase tracking-[0.15em] text-white">
                  <Crown className="w-3.5 h-3.5 text-[var(--accent)]" />
                  {c.heroBadge}
                </span>
                <span className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-amber-500/15 border border-amber-400/40 text-[11px] font-bold text-amber-200">
                  {c.vipQuotaLabel(vipUsed, vipMax)}
                </span>
                {currentTier !== "free" && (
                  <span className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-emerald-500/20 border border-emerald-400/40 text-[11px] font-bold text-emerald-200">
                    <Sparkles className="w-3 h-3" />
                    {c.activePlanPrefix} {planTierLabel(currentTier, isTr)}
                  </span>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => setManualProvider(isShopier ? "patreon" : "shopier")}
                  title={isTr ? "Bölge / ödeme sağlayıcısını değiştir" : "Switch region / payment provider"}
                  className="px-3.5 py-1.5 rounded-full bg-black/50 hover:bg-black/75 border border-white/15 text-[11px] font-bold text-white inline-flex items-center gap-1.5 transition cursor-pointer"
                >
                  <Globe className="w-3.5 h-3.5 text-[var(--accent)]" />
                  <span>
                    {isShopier ? c.regionShopier : c.regionPatreon}
                    {countrySuffix}
                  </span>
                </button>
                {onOpenRedeem && (
                  <button
                    type="button"
                    onClick={onOpenRedeem}
                    className="px-3.5 py-1.5 rounded-full bg-white/[0.10] hover:bg-white/[0.18] border border-white/15 text-[11px] font-display font-bold text-white inline-flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <KeyRound className="w-3.5 h-3.5 text-[var(--accent)]" />
                    {c.redeemBtn}
                  </button>
                )}
              </div>
            </div>

            {/* Hero Copy */}
            <div className="max-w-2xl space-y-3">
              <h1 className="font-display font-black text-3xl sm:text-4xl text-white leading-[1.08] tracking-tight">
                {c.heroTitle}
              </h1>
              <p className="text-sm text-[var(--text-secondary)] leading-relaxed">
                {c.heroDesc}
              </p>
            </div>

            {/* Trust Strip */}
            <div className="flex flex-wrap items-center gap-2.5 text-[11px] font-semibold text-white/90">
              {[c.trustFree, c.trustSpeed, c.trustKeep, c.trustLock].map((item) => (
                <span
                  key={item}
                  className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-white/[0.06] border border-white/10"
                >
                  <ShieldCheck className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                  {item}
                </span>
              ))}
            </div>

            {/* 3 Flagship Early-Access Mod Preview Cards */}
            <div className="space-y-2.5 pt-2">
              <div className="text-[10px] font-label font-extrabold uppercase tracking-[0.18em] text-[var(--text-muted)]">
                {c.eaShowcaseLabel}
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3.5">
                {flagshipMods.map((mod) => (
                  <button
                    key={mod.id}
                    type="button"
                    onClick={() => onOpenInLibrary(mod.id)}
                    className="group relative rounded-2xl overflow-hidden border border-white/10 hover:border-[var(--accent)]/60 bg-[#0B101B] text-left transition cursor-pointer"
                  >
                    <div className="relative h-28 w-full overflow-hidden">
                      <img
                        src={mod.img}
                        alt={mod.title}
                        className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                      />
                      <div className="absolute inset-0 bg-gradient-to-t from-[#0B101B] via-[#0B101B]/35 to-transparent" />
                      <span className="absolute top-2.5 left-2.5 px-2.5 py-0.5 rounded-full bg-[var(--accent)] text-white text-[9px] font-label font-extrabold uppercase tracking-wider">
                        {c.eaDay0}
                      </span>
                      <span className="absolute top-2.5 right-2.5 px-2 py-0.5 rounded-full bg-black/65 border border-white/15 text-white/90 text-[9px] font-bold">
                        {mod.size}
                      </span>
                    </div>
                    <div className="p-3.5 flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="font-display font-bold text-xs text-white truncate">
                          {mod.title}
                        </div>
                        <div className="text-[11px] text-[var(--text-muted)] truncate mt-0.5">
                          {mod.sub}
                        </div>
                      </div>
                      <ArrowRight className="w-4 h-4 text-[var(--text-muted)] group-hover:text-[var(--accent)] shrink-0 transition" />
                    </div>
                  </button>
                ))}
              </div>
            </div>
          </div>
        </section>

        {/* 2. VERIFICATION + TERMS + POST-CHECKOUT RETURN BAR */}
        <section className="space-y-3">
          {!emailVerified ? (
            <div className="rounded-2xl bg-amber-500/12 border border-amber-400/45 p-4 flex flex-wrap items-center justify-between gap-4 text-xs">
              <div className="flex items-start gap-3 min-w-[260px] flex-1">
                <Mail className="w-5 h-5 text-amber-300 shrink-0 mt-0.5" />
                <div className="space-y-1">
                  <div className="font-display font-extrabold text-amber-200">{c.verifyTitle}</div>
                  <p className="text-amber-100/85 leading-relaxed">{c.verifyDesc(user.email)}</p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2 shrink-0">
                <button
                  type="button"
                  disabled={resendState === "sending"}
                  onClick={handleResend}
                  className="px-4 py-2 rounded-full bg-amber-500/20 hover:bg-amber-500/30 border border-amber-400/40 text-amber-100 font-bold text-xs transition cursor-pointer disabled:opacity-50"
                >
                  {resendState === "sending"
                    ? c.resendingBtn
                    : resendState === "sent"
                      ? c.resentBtn
                      : c.resendBtn}
                </button>
                {onRefreshAuth && (
                  <button
                    type="button"
                    onClick={onRefreshAuth}
                    className="px-4 py-2 rounded-full bg-white/[0.10] hover:bg-white/[0.18] border border-white/15 text-white font-bold text-xs inline-flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5" />
                    {c.checkBtn}
                  </button>
                )}
              </div>
            </div>
          ) : (
            <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/30 px-4 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
              <span className="text-emerald-300 font-semibold flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                {c.verifiedOk(user.email)}
              </span>
              <button
                type="button"
                onClick={() =>
                  api
                    .openExternal(isShopier ? SHOPIER_STORE_URL : PATREON_MEMBERSHIP_URL)
                    .catch(() => {})
                }
                className="text-[11px] font-semibold text-[var(--text-secondary)] hover:text-white inline-flex items-center gap-1 transition cursor-pointer"
              >
                {isShopier
                  ? isTr
                    ? "Shopier Mağazasını Aç"
                    : "Open Shopier Store"
                  : isTr
                    ? "Patreon Sayfasını Aç"
                    : "Open Patreon Page"}{" "}
                <ExternalLink className="w-3 h-3" />
              </button>
            </div>
          )}

          {checkoutOpened && (
            <div className="rounded-2xl bg-[var(--accent)]/12 border border-[var(--accent)]/45 px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs">
              <span className="text-white font-semibold flex-1 min-w-[240px]">
                {isShopier ? c.openedShopier : c.openedPatreon}
              </span>
              <div className="flex items-center gap-2 shrink-0">
                {onRefreshAuth && (
                  <button
                    type="button"
                    onClick={() => {
                      onRefreshAuth();
                      onToast(
                        isTr
                          ? "Üyelik ve mod kataloğu yenileniyor..."
                          : "Refreshing membership status and catalog..."
                      );
                    }}
                    className="px-3.5 py-1.5 rounded-full bg-white/[0.10] hover:bg-white/[0.18] border border-white/15 text-white font-bold text-xs inline-flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5" />
                    {isTr ? "Üyeliği Yenile" : "Refresh Plan"}
                  </button>
                )}
                {onOpenRedeem && (
                  <button
                    type="button"
                    onClick={onOpenRedeem}
                    className="fmredux-launch-btn px-4 py-1.5 rounded-full text-white font-bold text-xs inline-flex items-center gap-1.5 cursor-pointer"
                  >
                    <KeyRound className="w-3.5 h-3.5" />
                    {c.redeemNow}
                  </button>
                )}
              </div>
            </div>
          )}

          <label
            className={`flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-4 text-xs transition cursor-pointer select-none ${
              termsAccepted
                ? "bg-emerald-500/[0.07] border-emerald-500/35 text-white"
                : "bg-white/[0.03] border-white/12 hover:border-white/25 text-[var(--text-secondary)]"
            }`}
          >
            <div className="flex items-start gap-3 flex-1 min-w-[260px]">
              <input
                type="checkbox"
                checked={termsAccepted}
                onChange={(e) => setTermsAccepted(e.target.checked)}
                className="mt-0.5 w-4 h-4 accent-[#F21B2D] cursor-pointer shrink-0"
              />
              <span className="leading-relaxed">
                {c.termsPrefix}
                <button
                  type="button"
                  onClick={(e) => {
                    e.preventDefault();
                    onOpenLegal?.("terms");
                  }}
                  className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                >
                  {c.termsLink}
                </button>
                {c.termsSuffix}
              </span>
            </div>
            <span
              className={`px-3 py-1 rounded-full text-[10px] font-label font-extrabold uppercase tracking-wider shrink-0 ${
                termsAccepted
                  ? "bg-emerald-500/20 text-emerald-300 border border-emerald-400/40"
                  : "bg-white/[0.06] text-[var(--text-muted)] border border-white/10"
              }`}
            >
              {termsAccepted ? `✓ ${c.termsChecked}` : c.termsNeedCheck}
            </span>
          </label>
        </section>

        {/* 3. FIXED 28-DAY SCHEDULE */}
        <section className="rounded-[24px] bg-[#0B101B] border border-white/[0.08] p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="inline-flex items-center gap-1.5 text-[10px] font-label font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                <CalendarClock className="w-3.5 h-3.5" />
                {c.scheduleTitle}
              </div>
              <p className="text-xs text-[var(--text-secondary)] mt-0.5">{c.scheduleSub}</p>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            {[
              { day: "0", title: c.step0Title, desc: c.step0Desc, cls: "bg-[var(--accent)]/15 border-[var(--accent)]/40 text-white" },
              { day: "21", title: c.step21Title, desc: c.step21Desc, cls: "bg-sky-500/12 border-sky-400/35 text-sky-100" },
              { day: "28", title: c.step28Title, desc: c.step28Desc, cls: "bg-emerald-500/12 border-emerald-400/35 text-emerald-100" },
            ].map((s) => (
              <div key={s.day} className={`rounded-2xl border p-3.5 flex items-start gap-3 ${s.cls}`}>
                <div className="w-11 h-11 rounded-xl bg-black/40 border border-white/10 flex flex-col items-center justify-center shrink-0">
                  <span className="font-display font-black text-base leading-none">{s.day}</span>
                  <span className="text-[8px] font-bold uppercase tracking-wider opacity-75">
                    {isTr ? "GÜN" : "DAY"}
                  </span>
                </div>
                <div className="min-w-0">
                  <div className="font-display font-bold text-xs text-white">{s.title}</div>
                  <div className="text-[11px] opacity-80 leading-relaxed mt-0.5">{s.desc}</div>
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* 4. MONTHLY MEMBERSHIP PLANS (WITH 16:9 COVER ART & RICH DESCRIPTIONS) */}
        <section className="space-y-4">
          <div className="flex flex-wrap items-end justify-between gap-3">
            <div>
              <h2 className="font-display font-black text-2xl text-white flex items-center gap-2">
                <Crown className="w-5 h-5 text-[var(--accent)]" />
                {c.plansHeading}
              </h2>
              <p className="text-xs text-[var(--text-secondary)] mt-1">
                {isShopier ? c.plansSubShopier : c.plansSubPatreon}
              </p>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
            {plans.map((p) => {
              const price = isShopier ? p.trPrice : p.globalPrice;
              const url = isShopier ? p.shopierUrl : p.patreonUrl;
              const btnDisabled = !canProceed || p.disabled;
              return (
                <div
                  key={p.id}
                  className={`rounded-[24px] bg-[#0B101B] border overflow-hidden flex flex-col justify-between transition ${p.accent}`}
                >
                  <div>
                    {/* 16:9 Card Cover Image */}
                    <div className="relative h-40 w-full overflow-hidden">
                      <img
                        src={p.img}
                        alt={p.title}
                        className="w-full h-full object-cover object-center"
                      />
                      <div className="absolute inset-0 bg-gradient-to-t from-[#0B101B] via-[#0B101B]/45 to-transparent" />
                      <span
                        className={`absolute top-3 left-3 px-2.5 py-1 rounded-full border text-[10px] font-label font-extrabold uppercase tracking-wider ${p.badgeCls}`}
                      >
                        {p.badge}
                      </span>
                      <div className="absolute bottom-3 left-4 right-4 flex items-baseline justify-between gap-2">
                        <h3 className="font-display font-black text-xl text-white drop-shadow">
                          {p.title}
                        </h3>
                      </div>
                    </div>

                    <div className="p-5 space-y-4">
                      <div className="space-y-1">
                        <div className="flex items-baseline gap-2">
                          <span className="font-display font-black text-3xl text-white">
                            {price}
                          </span>
                          <span className="text-xs text-[var(--text-muted)]">
                            {isShopier ? c.per30Days : c.perMonth}
                          </span>
                        </div>
                        <div className="text-[11px] font-semibold text-emerald-300/90">
                          {p.delivery}
                        </div>
                      </div>

                      <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                        {p.tagline}
                      </p>

                      {p.id === "vip" && (
                        <div className="space-y-1.5 rounded-xl bg-amber-500/10 border border-amber-400/30 p-3">
                          <div className="flex justify-between text-[11px] font-bold text-amber-200">
                            <span>{c.vipQuotaLabel(vipUsed, vipMax)}</span>
                            <span>%{vipPct}</span>
                          </div>
                          <div className="w-full h-1.5 rounded-full bg-black/40 overflow-hidden">
                            <div
                              className="h-full bg-amber-400 transition-all"
                              style={{ width: `${vipPct}%` }}
                            />
                          </div>
                        </div>
                      )}

                      <ul className="space-y-2 text-xs text-[var(--text-secondary)]">
                        {p.perks.map((perk) => (
                          <li key={perk} className="flex items-start gap-2">
                            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0 mt-0.5" />
                            <span>{perk}</span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  </div>

                  <div className="px-5 pb-5 pt-1">
                    <button
                      type="button"
                      disabled={btnDisabled}
                      onClick={() => openCheckout(url)}
                      className={`w-full py-3 px-4 rounded-full text-xs font-display font-extrabold flex items-center justify-center gap-2 transition ${
                        p.id === "pro"
                          ? "fmredux-launch-btn text-white"
                          : "bg-white/[0.10] hover:bg-white/[0.18] border border-white/15 text-white"
                      } disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer`}
                    >
                      {btnDisabled ? (
                        <Lock className="w-3.5 h-3.5 shrink-0" />
                      ) : (
                        <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                      )}
                      <span>
                        {p.disabled
                          ? c.soldOut
                          : isShopier
                            ? c.buyShopier(price)
                            : c.joinPatreon(price)}
                      </span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        {/* 5. CUSTOM ORDER WORKSHOP (7 VISUAL CARDS WITH LIVE VERIFIED PRICES) */}
        <section className="space-y-4 pt-2">
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div className="space-y-1 max-w-2xl">
              <h2 className="font-display font-black text-2xl text-white flex items-center gap-2">
                <Wrench className="w-5 h-5 text-[var(--accent)]" />
                {c.workshopHeading}
              </h2>
              <p className="text-xs text-[var(--text-secondary)]">{c.workshopSub}</p>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              {catTabs.map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setOrderCat(tab.id)}
                  className={`px-3.5 py-1.5 rounded-full text-xs font-bold transition cursor-pointer ${
                    orderCat === tab.id
                      ? "bg-[var(--accent)] text-white"
                      : "bg-white/[0.05] hover:bg-white/[0.10] text-[var(--text-secondary)] hover:text-white border border-white/[0.07]"
                  }`}
                >
                  {tab.label} ({tab.count})
                </button>
              ))}
            </div>
          </div>

          {onInstallCustomOrder && (
            <PersonalOrdersSection
              lang={lang}
              orders={personalOrders}
              installedMods={boot.state.installedMods}
              enabledIds={
                boot.state.profiles.find((p) => p.id === boot.state.activeProfileId)?.enabledMods ?? []
              }
              busyId={busyId}
              progress={progress}
              fmRunning={boot.fmRunning}
              onInstallOrder={onInstallCustomOrder}
              onRefreshOrders={onRefreshCustomOrders}
              onOpenInstalled={onOpenInLibrary}
              showEmptyRefresh
            />
          )}

          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
            {visibleOrders.map((item) => {
              const url = isShopier ? item.shopierUrl : PATREON_SHOP_URL;
              return (
                <div
                  key={item.id}
                  className="group rounded-[22px] bg-[#0B101B] border border-white/[0.09] hover:border-white/25 overflow-hidden flex flex-col justify-between transition"
                >
                  <div>
                    <div className="relative h-36 w-full overflow-hidden">
                      <img
                        src={item.img}
                        alt={item.title}
                        className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                      />
                      <div className="absolute inset-0 bg-gradient-to-t from-[#0B101B] via-[#0B101B]/35 to-transparent" />
                      <span className="absolute top-2.5 left-2.5 px-2.5 py-0.5 rounded-full bg-black/70 border border-white/15 text-[9px] font-label font-extrabold uppercase tracking-wider text-white">
                        {item.tag}
                      </span>
                      {isShopier && item.trDisc && (
                        <span className="absolute top-2.5 right-2.5 px-2 py-0.5 rounded-full bg-[var(--accent)] text-white text-[10px] font-extrabold">
                          {item.trDisc}
                        </span>
                      )}
                    </div>

                    <div className="p-4 space-y-2.5">
                      <h3 className="font-display font-black text-sm text-white leading-snug">
                        {item.title}
                      </h3>
                      <p className="text-[11px] text-[var(--text-secondary)] leading-relaxed">
                        {item.desc}
                      </p>
                      <div className="pt-1 flex items-center gap-1.5 text-[10px] font-semibold text-emerald-300/90">
                        <Headphones className="w-3 h-3 shrink-0" />
                        <span>
                          {c.deliveryPrefix} {item.delivery}
                        </span>
                      </div>
                    </div>
                  </div>

                  <div className="px-4 pb-4 pt-2 border-t border-white/[0.06] space-y-3">
                    <div className="flex items-end justify-between gap-2">
                      <div>
                        {isShopier ? (
                          <div className="flex items-baseline gap-2">
                            <span className="font-display font-black text-xl text-white">
                              {item.trPrice}
                            </span>
                            <span className="text-xs text-[var(--text-muted)] line-through">
                              {item.trOld}
                            </span>
                          </div>
                        ) : (
                          <div className="space-y-0.5">
                            <div className="font-display font-black text-xl text-white">
                              {item.globalPrice}
                            </div>
                            <div className="text-[10px] font-semibold text-amber-300">
                              {c.proDiscountTag(item.globalProPrice)}
                            </div>
                          </div>
                        )}
                      </div>
                      <span className="text-[10px] font-bold text-[var(--text-muted)]">
                        {item.stockLabel}
                      </span>
                    </div>

                    <button
                      type="button"
                      disabled={!canProceed}
                      onClick={() => openCheckout(url)}
                      className="w-full py-2.5 px-3 rounded-full bg-white/[0.08] hover:bg-[var(--accent)] border border-white/15 hover:border-transparent text-white text-xs font-display font-bold inline-flex items-center justify-center gap-1.5 transition disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
                    >
                      {!canProceed ? (
                        <Lock className="w-3.5 h-3.5 shrink-0" />
                      ) : (
                        <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                      )}
                      <span>
                        {isShopier
                          ? c.orderShopier(item.trPrice)
                          : c.orderPatreon(item.globalPrice)}
                      </span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        {/* 6. COMMUNITY CREATOR HUB */}
        <section className="pt-4 border-t border-white/[0.08] space-y-4">
          <div className="flex items-center gap-2 text-xs font-label font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)]">
            <Store className="w-4 h-4 text-[var(--accent)]" />
            {c.creatorDividerTitle}
          </div>
          <CreatorApplySection t={t} user={user} onToast={onToast} />
        </section>
      </div>
    </div>
  );
};
