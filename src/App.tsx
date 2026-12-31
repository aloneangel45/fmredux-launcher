import { Suspense, lazy, useEffect, useMemo, useRef, useState } from "react";
import { APP_VERSION, api } from "./lib/tauri";
import { getTranslation, isRtlLanguage, normalizeLanguage } from "./i18n";
import { localizeCatalogItem, localizeNewsItem } from "./i18n/catalog";
import { DEFAULT_SHOWCASE, mergeShowcaseIntoCatalog } from "./data/showcase";
import {
  evaluateShopierExpiryReminder,
  formatLocalDayKey,
  isMacOS,
  readShopierExpiryDismiss,
  writeShopierExpiryDismiss,
  type ShopierExpiryDismissState,
} from "./lib/platform";
import type {
  AuthSessionStatus,
  AutoSaveBackupEntry,
  BootstrapResponse,
  CatalogItem,
  CustomOrderItem,
  DownloadProgress,
  LanguageCode,
  LegalDocsBundle,
  NavTab,
  NewsItem,
  ShowcaseManifest,
  UpdateReport,
  UserEntitlements,
} from "./types";
import { AuthGateView } from "./components/AuthGateView";
import { SteamTopBar } from "./components/SteamTopBar";
import { SteamFooterBar } from "./components/SteamFooterBar";
import { SteamLibraryView } from "./components/SteamLibraryView";
import type { SettingsCategory } from "./components/SettingsView";
import { DllSecurityModal } from "./components/DllSecurityModal";
import { Clock, ExternalLink, KeyRound, Megaphone, Rocket, UploadCloud, X } from "lucide-react";

const SteamStoreView = lazy(() =>
  import("./components/SteamStoreView").then((m) => ({ default: m.SteamStoreView }))
);
const DownloadsView = lazy(() =>
  import("./components/DownloadsView").then((m) => ({ default: m.DownloadsView }))
);
const ProfilesView = lazy(() =>
  import("./components/ProfilesView").then((m) => ({ default: m.ProfilesView }))
);
const CommunityView = lazy(() =>
  import("./components/CommunityView").then((m) => ({ default: m.CommunityView }))
);
const SettingsView = lazy(() =>
  import("./components/SettingsView").then((m) => ({ default: m.SettingsView }))
);
const OnboardingModal = lazy(() =>
  import("./components/OnboardingModal").then((m) => ({ default: m.OnboardingModal }))
);
const DiagnosticsModal = lazy(() =>
  import("./components/DiagnosticsModal").then((m) => ({ default: m.DiagnosticsModal }))
);
const HotkeysModal = lazy(() =>
  import("./components/HotkeysModal").then((m) => ({ default: m.HotkeysModal }))
);
const RedeemCodeModal = lazy(() =>
  import("./components/RedeemCodeModal").then((m) => ({ default: m.RedeemCodeModal }))
);
const AboutLegalModal = lazy(() =>
  import("./components/AboutLegalModal").then((m) => ({ default: m.AboutLegalModal }))
);
const BugReportModal = lazy(() =>
  import("./components/BugReportModal").then((m) => ({ default: m.BugReportModal }))
);
const WhatsNewModal = lazy(() =>
  import("./components/WhatsNewModal").then((m) => ({ default: m.WhatsNewModal }))
);
const LaunchShowcaseModal = lazy(() =>
  import("./components/LaunchShowcaseModal").then((m) => ({ default: m.LaunchShowcaseModal }))
);

export function App() {
  const [auth, setAuth] = useState<AuthSessionStatus | null>(null);
  const [boot, setBoot] = useState<BootstrapResponse | null>(null);
  const [rawCatalog, setRawCatalog] = useState<CatalogItem[]>([]);
  const [rawNews, setRawNews] = useState<NewsItem[]>([]);
  const [updates, setUpdates] = useState<UpdateReport | null>(null);
  const [history, setHistory] = useState<NavTab[]>(["library"]);
  const [histIdx, setHistIdx] = useState(0);
  const [selectedModId, setSelectedModId] = useState<string>("__home__");
  const [toast, setToast] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [installQueue, setInstallQueue] = useState<CatalogItem[]>([]);
  const [optimisticToggles, setOptimisticToggles] = useState<Record<string, boolean>>({});
  const [optimisticExtToggles, setOptimisticExtToggles] = useState<Record<string, boolean>>({});
  const toggleChainRef = useRef<Promise<void>>(Promise.resolve());
  const toggleSeqRef = useRef<Record<string, number>>({});
  const extToggleSeqRef = useRef<Record<string, number>>({});
  const installQueueRef = useRef<CatalogItem[]>([]);
  const queuedUpdateIdsRef = useRef<Set<string>>(new Set());
  const installBusyRef = useRef(false);
  const activeInstallIdRef = useRef<string | null>(null);
  const tabRef = useRef<NavTab>("library");
  const bootRef = useRef<BootstrapResponse | null>(null);
  bootRef.current = boot;

  const [diagOpen, setDiagOpen] = useState(false);
  const [hotkeysOpen, setHotkeysOpen] = useState(false);
  const [redeemOpen, setRedeemOpen] = useState(false);
  const [detectedCountry, setDetectedCountry] = useState<string>("");
  const [entitlements, setEntitlements] = useState<UserEntitlements | null>(null);
  const entitlementsRef = useRef<UserEntitlements | null>(null);
  entitlementsRef.current = entitlements;
  const lastFocusEntitlementSyncRef = useRef<number>(0);
  const [customOrders, setCustomOrders] = useState<CustomOrderItem[]>([]);
  const [settingsSection, setSettingsSection] = useState<SettingsCategory>("general");
  const [autoBackups, setAutoBackups] = useState<AutoSaveBackupEntry[]>([]);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [aboutTab, setAboutTab] = useState<keyof LegalDocsBundle>("terms");
  const [bugOpen, setBugOpen] = useState(false);
  const [whatsNewOpen, setWhatsNewOpen] = useState<{ open: boolean; justUpdated: boolean }>({
    open: false,
    justUpdated: false,
  });
  const [showcase, setShowcase] = useState<ShowcaseManifest>(DEFAULT_SHOWCASE);
  const [showcaseState, setShowcaseState] = useState<{ open: boolean; initialIndex: number }>({
    open: false,
    initialIndex: 0,
  });
  const [seenShowcaseLocal, setSeenShowcaseLocal] = useState<string>(() => {
    try {
      return window.localStorage.getItem("fmredux_seen_showcase_id") ?? "";
    } catch {
      return "";
    }
  });
  const autoPopupCheckedRef = useRef<string>("");
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [dismissedAnnouncementSlug, setDismissedAnnouncementSlug] = useState<string>(() => {
    try {
      return window.localStorage.getItem("fmredux_dismissed_announcement") ?? "";
    } catch {
      return "";
    }
  });
  const [shopierExpiryDismiss, setShopierExpiryDismiss] = useState<ShopierExpiryDismissState | null>(
    () => readShopierExpiryDismiss()
  );
  const [announcementModalOpen, setAnnouncementModalOpen] = useState(false);
  const [updatingSelf, setUpdatingSelf] = useState(false);
  const [windowDragHover, setWindowDragHover] = useState(false);
  const nativeDropRef = useRef<{
    enabled: () => boolean;
    onDropPath: (path: string) => void;
  }>({
    enabled: () => false,
    onDropPath: () => {},
  });
  const [pendingDllInstall, setPendingDllInstall] = useState<{
    item?: CatalogItem;
    localPath?: string;
    name: string;
    verified: boolean;
  } | null>(null);

  const tab = history[histIdx] ?? "library";
  tabRef.current = tab;

  const navigate = (next: NavTab) => {
    if (next === tab) return;
    const sliced = history.slice(0, histIdx + 1);
    sliced.push(next);
    setHistory(sliced);
    setHistIdx(sliced.length - 1);
  };

  const toastTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const showToast = (msg: string) => {
    setToast(msg);
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    const isLongOrError =
      msg.length > 90 || /hata|engel|os error|failed|error|izin ver/i.test(msg);
    toastTimerRef.current = setTimeout(
      () => setToast((cur) => (cur === msg ? null : cur)),
      isLongOrError ? 10_000 : 4_500
    );
  };

  const lastFocusSyncRef = useRef<{ auth: number; updates: number; ext: number }>({
    auth: 0,
    updates: 0,
    ext: 0,
  });
  const announcedVersionRef = useRef<string | null>(null);
  const announcedModsRef = useRef<string>("");
  const autoUpdateAttemptedRef = useRef<string | null>(null);

  const refreshCustomOrders = async () => {
    try {
      const list = await api.getMyCustomOrders();
      setCustomOrders(list);
    } catch {
      // ignore offline or pre-deploy 404
    }
  };

  const refreshEntitlements = (alsoCatalog = false) => {
    api
      .getEntitlements()
      .then((next) => {
        const prevTier = entitlementsRef.current?.planTier ?? null;
        setEntitlements(next);
        const tierChanged = prevTier !== null && prevTier !== next.planTier;
        if (alsoCatalog || tierChanged) {
          api.getCatalog().then(setRawCatalog).catch(() => {});
        }
        if (tierChanged && next.planTier !== "free") {
          const curLang = normalizeLanguage(bootRef.current?.state.settings.language);
          const tierName =
            next.planTier === "vip"
              ? curLang === "tr" ? "Stüdyo VIP" : "Studio VIP"
              : next.planTier === "pro"
                ? "FMRedux Pro"
                : "Supporter";
          showToast(
            curLang === "tr"
              ? `${tierName} üyeliğin aktif! Erken erişim modları indirilebilir.`
              : `${tierName} membership active! Early access mods are now unlocked.`
          );
        }
      })
      .catch(() => {});
    void refreshCustomOrders();
  };

  const handleInstallCustomOrder = async (order: CustomOrderItem) => {
    if (!order.downloadEndpoint) {
      showToast(
        lang === "tr"
          ? "Bu sipariş henüz teslimata hazır değil."
          : "This order is not ready for download yet."
      );
      return;
    }
    if (installBusyRef.current) {
      showToast(
        lang === "tr"
          ? "Başka bir indirme devam ediyor; bitince özel paketini kurabilirsin."
          : "Another download is currently active; wait for it to finish."
      );
      return;
    }
    const modId = order.modId ?? `fmredux.custom-${order.orderRef.toLowerCase()}`;
    installBusyRef.current = true;
    activeInstallIdRef.current = modId;
    setBusyId(modId);
    try {
      const { installed, boot: nextBoot } = await api.installCustomOrder(
        order.orderRef,
        modId,
        order.downloadEndpoint,
        order.requiresLicense ? order.licenseEndpoint : null,
        order.sha256
      );
      setBoot(nextBoot);
      setProgress(null);
      setSelectedModId(installed.id);
      navigate("library");
      showToast(
        lang === "tr"
          ? `${order.title} kuruldu ve 1 PC lisansınla aktif edildi!`
          : `${order.title} installed and activated with your 1-PC license!`
      );
    } catch (e) {
      setProgress(null);
      showToast(`${order.title}: ${String(e)}`);
    } finally {
      installBusyRef.current = false;
      activeInstallIdRef.current = null;
      setBusyId(null);
      setProgress(null);
    }
  };

  const refreshUpdates = async () => {
    api.getCatalog().then(setRawCatalog).catch(() => {});
    refreshEntitlements();
    try {
      const rep = await api.checkUpdates();
      setUpdates(rep);
      if (
        rep.launcher.hasUpdate &&
        rep.launcher.latestVersion &&
        announcedVersionRef.current !== rep.launcher.latestVersion
      ) {
        announcedVersionRef.current = rep.launcher.latestVersion;
        setUpdateBannerDismissed(false);
        if (!rep.launcher.mandatory) {
          showToast(tRef.current.updateBanner.toastDetected(rep.launcher.latestVersion));
        }
      }
      if (rep.modUpdates.length > 0) {
        const modSig = rep.modUpdates
          .map((u) => `${u.modId}@${u.latestVersion}`)
          .sort()
          .join(",");
        if (announcedModsRef.current !== modSig) {
          announcedModsRef.current = modSig;
          setUpdateBannerDismissed(false);
          if (!rep.launcher.hasUpdate) {
            showToast(tRef.current.updateBanner.toastModUpdates(rep.modUpdates.length));
          }
        }
      }
    } catch {
      // offline safe
    }
  };

  // Silent automatic self-update whenever a mandatory update is available and
  // no FM game or mod download is currently active — zero user prompt needed.
  useEffect(() => {
    const l = updates?.launcher;
    if (!l?.hasUpdate || !l.mandatory || !l.downloadUrl || !l.latestVersion) return;
    if (!boot || boot.fmRunning) return;
    if (busyId || installBusyRef.current || updatingSelf) return;
    if (autoUpdateAttemptedRef.current === l.latestVersion) return;

    autoUpdateAttemptedRef.current = l.latestVersion;
    setUpdatingSelf(true);
    api
      .applyLauncherUpdate(l.downloadUrl, l.sha256)
      .catch((e) => {
        showToast(String(e));
        setUpdatingSelf(false);
      });
  }, [updates, boot, busyId, updatingSelf]);

  const lang = normalizeLanguage(boot?.state.settings.language);
  const t = getTranslation(lang);
  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = isRtlLanguage(lang) ? "rtl" : "ltr";
  }, [lang]);

  // Auto-Save Guardian: silently back up the latest FM27 career save whenever FM27 closes.
  const prevFmRunningRef = useRef<boolean>(false);
  useEffect(() => {
    const running = Boolean(boot?.fmRunning);
    const wasRunning = prevFmRunningRef.current;
    prevFmRunningRef.current = running;
    if (wasRunning && !running && boot?.state.settings.autoSaveBackupEnabled !== false) {
      const timer = setTimeout(() => {
        api
          .triggerAutoSaveBackup()
          .then((entry) => {
            void api.listAutoSaveBackups().then(setAutoBackups).catch(() => {});
            if (entry) {
              const mb = (entry.sizeBytes / (1024 * 1024)).toFixed(1);
              showToast(
                lang === "tr"
                  ? `Kariyer otomatik yedeklendi: ${entry.careerName} (${mb} MB)`
                  : `Career auto-backed up: ${entry.careerName} (${mb} MB)`
              );
            }
          })
          .catch(() => {});
      }, 1500);
      return () => clearTimeout(timer);
    }
  }, [boot?.fmRunning, boot?.state.settings.autoSaveBackupEnabled, lang]);

  useEffect(() => {
    if (!boot?.state.libraryDir) return;
    api.listAutoSaveBackups().then(setAutoBackups).catch(() => {});
  }, [boot?.state.libraryDir]);

  const refreshAuthSession = async (manual = false) => {
    try {
      const next = await api.getAuthSession();
      setAuth((prev) => {
        if (
          prev?.user &&
          !prev.user.emailVerified &&
          next.user?.emailVerified
        ) {
          showToast(tRef.current.auth.emailVerifiedNowToast);
        } else if (manual && next.user && !next.user.emailVerified) {
          showToast(tRef.current.auth.emailStillPendingToast);
        }
        return next;
      });
    } catch {
      // ignore transient network errors
    }
  };

  useEffect(() => {
    api
      .getAuthSession()
      .then(setAuth)
      .catch(() => setAuth({ authenticated: false, offlineCached: false, user: null }));
    api.getBootstrap().then(setBoot).catch((e) => showToast(String(e)));
    api.getCatalog().then(setRawCatalog).catch(() => {});
    api.fetchNews().then(setRawNews).catch(() => {});
    api.detectUserCountry().then(setDetectedCountry).catch(() => {});
    refreshUpdates();

    let unlisten: (() => void) | undefined;
    api
      .listenDownloadProgress((ev) => {
        if (ev.stage === "done") {
          setProgress((cur) => (cur?.modId === ev.modId ? null : cur));
        } else {
          setProgress(ev);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    let unlistenDrop: (() => void) | undefined;
    api
      .listenWindowFileDrop((ev) => {
        if (!nativeDropRef.current.enabled()) {
          setWindowDragHover(false);
          return;
        }
        if (ev.type === "hover") {
          setWindowDragHover(true);
        } else if (ev.type === "drop") {
          setWindowDragHover(false);
          const dropped = ev.paths?.[0];
          if (dropped) {
            nativeDropRef.current.onDropPath(dropped);
          }
        } else {
          setWindowDragHover(false);
        }
      })
      .then((fn) => {
        unlistenDrop = fn;
      })
      .catch(() => {});

    const interval = setInterval(async () => {
      try {
        const running = await api.checkFmRunning();
        setBoot((prev) =>
          prev && prev.fmRunning !== running ? { ...prev, fmRunning: running } : prev
        );
      } catch {
        // ignore
      }
    }, 3000);

    // Silent background update check every 60 seconds (never restarts while playing).
    const updatePoll = setInterval(() => {
      refreshUpdates();
    }, 60_000);

    const onWindowActive = () => {
      if (document.visibilityState === "hidden") return;
      const now = Date.now();
      if (now - lastFocusSyncRef.current.auth >= 5_000) {
        lastFocusSyncRef.current.auth = now;
        void refreshAuthSession(false);
      }
      if (now - lastFocusSyncRef.current.updates >= 15_000) {
        lastFocusSyncRef.current.updates = now;
        void refreshUpdates();
      }
      if (now - lastFocusSyncRef.current.ext >= 15_000) {
        lastFocusSyncRef.current.ext = now;
        api
          .getBootstrap()
          .then((fresh) => {
            if (!fresh.fmRunning) {
              setBoot(fresh);
            }
          })
          .catch(() => {});
      }
    };

    window.addEventListener("focus", onWindowActive);
    document.addEventListener("visibilitychange", onWindowActive);

    return () => {
      clearInterval(interval);
      clearInterval(updatePoll);
      window.removeEventListener("focus", onWindowActive);
      document.removeEventListener("visibilitychange", onWindowActive);
      if (unlisten) unlisten();
      if (unlistenDrop) unlistenDrop();
    };
  }, []);

  useEffect(() => {
    if (!auth?.authenticated || !auth.user || auth.user.emailVerified) return;
    const poll = setInterval(() => {
      void refreshAuthSession(false);
    }, 15_000);
    return () => clearInterval(poll);
  }, [auth?.authenticated, auth?.user?.emailVerified]);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", "dark");
  }, []);

  useEffect(() => {
    if (!announcementModalOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setAnnouncementModalOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [announcementModalOpen]);

  useEffect(() => {
    if (!auth?.authenticated) return;
    api.getCatalog().then(setRawCatalog).catch(() => {});
    api
      .fetchShowcase()
      .then((remote) => {
        if (remote && remote.slides.length > 0) setShowcase(remote);
      })
      .catch(() => {});
    refreshEntitlements();
    void refreshUpdates();
  }, [auth?.authenticated, auth?.user?.role, boot?.state.settings.betaChannelEnabled]);

  useEffect(() => {
    if (!auth?.authenticated) return;
    const syncOnReturn = () => {
      if (document.visibilityState === "hidden") return;
      const now = Date.now();
      if (now - lastFocusEntitlementSyncRef.current < 8_000) return;
      lastFocusEntitlementSyncRef.current = now;
      refreshEntitlements();
    };
    window.addEventListener("focus", syncOnReturn);
    document.addEventListener("visibilitychange", syncOnReturn);
    return () => {
      window.removeEventListener("focus", syncOnReturn);
      document.removeEventListener("visibilitychange", syncOnReturn);
    };
  }, [auth?.authenticated]);

  useEffect(() => {
    if (!auth?.authenticated || !boot?.state.settings.onboardingCompleted) return;
    const seenShowcaseId = boot.state.settings.lastSeenShowcaseId || seenShowcaseLocal;
    const key = `${showcase.campaignId}:${APP_VERSION}`;
    if (autoPopupCheckedRef.current === key) return;
    autoPopupCheckedRef.current = key;

    if (seenShowcaseId !== showcase.campaignId) {
      setShowcaseState({ open: true, initialIndex: 0 });
    } else if (boot.state.settings.lastSeenVersion !== APP_VERSION) {
      setWhatsNewOpen({ open: true, justUpdated: true });
    }
  }, [
    auth?.authenticated,
    boot?.state.settings.onboardingCompleted,
    boot?.state.settings.lastSeenShowcaseId,
    boot?.state.settings.lastSeenVersion,
    seenShowcaseLocal,
    showcase.campaignId,
  ]);

  const catalog = useMemo(() => {
    const localized = rawCatalog.map((item) => localizeCatalogItem(item, lang));
    return mergeShowcaseIntoCatalog(localized, showcase, lang);
  }, [rawCatalog, showcase, lang]);

  const markShowcaseSeen = () => {
    setSeenShowcaseLocal(showcase.campaignId);
    try {
      window.localStorage.setItem("fmredux_seen_showcase_id", showcase.campaignId);
    } catch {}
    if (
      boot &&
      (boot.state.settings.lastSeenShowcaseId !== showcase.campaignId ||
        boot.state.settings.lastSeenVersion !== APP_VERSION)
    ) {
      api
        .saveSettings({
          ...boot.state.settings,
          lastSeenShowcaseId: showcase.campaignId,
          lastSeenVersion: APP_VERSION,
        })
        .then(setBoot)
        .catch(() => {});
    }
  };
  const news = useMemo(
    () => rawNews.map((item) => localizeNewsItem(item, lang)),
    [rawNews, lang]
  );
  const activeAnnouncement = useMemo(
    () => news.find((item) => item.category === "announcement") ?? null,
    [news]
  );
  const showAnnouncementBanner =
    !!activeAnnouncement && activeAnnouncement.slug !== dismissedAnnouncementSlug;

  const dismissAnnouncement = (slug: string) => {
    setDismissedAnnouncementSlug(slug);
    setAnnouncementModalOpen(false);
    try {
      window.localStorage.setItem("fmredux_dismissed_announcement", slug);
    } catch {}
  };

  const selectLanguage = async (nextLang: LanguageCode) => {
    if (!boot) return;
    try {
      const next = await api.saveSettings({
        ...boot.state.settings,
        language: nextLang,
      });
      setBoot(next);
    } catch (e) {
      showToast(String(e));
    }
  };

  const effectiveBootMemo = useMemo<BootstrapResponse | null>(() => {
    if (!boot) return null;
    const hasModOpt = Object.keys(optimisticToggles).length > 0;
    const hasExtOpt = Object.keys(optimisticExtToggles).length > 0;
    if (!hasModOpt && !hasExtOpt) return boot;

    const profiles = hasModOpt
      ? boot.state.profiles.map((p) => {
          if (p.id !== boot.state.activeProfileId) return p;
          const set = new Set(p.enabledMods);
          for (const [id, val] of Object.entries(optimisticToggles)) {
            if (val) set.add(id);
            else set.delete(id);
          }
          return { ...p, enabledMods: Array.from(set) };
        })
      : boot.state.profiles;

    const externalMods = hasExtOpt
      ? boot.externalMods.map((ext) => {
          const extKey = `${ext.kind}:${ext.targets.join("|")}`;
          if (!(extKey in optimisticExtToggles)) return ext;
          const nextEnabled = optimisticExtToggles[extKey];
          return {
            ...ext,
            enabled: nextEnabled,
            activeCount: nextEnabled ? ext.totalCount : 0,
          };
        })
      : boot.externalMods;

    return {
      ...boot,
      state: hasModOpt ? { ...boot.state, profiles } : boot.state,
      externalMods,
    };
  }, [boot, optimisticToggles, optimisticExtToggles]);

  const shopierExpiryReminder = useMemo(
    () => evaluateShopierExpiryReminder(entitlements, Date.now(), shopierExpiryDismiss),
    [entitlements, shopierExpiryDismiss]
  );

  if (!boot || !auth) {
    return (
      <div className="h-screen w-screen flex flex-col items-center justify-center bg-[#080B10] text-white gap-4">
        <img src="/brand/app-icon.png" alt="FMRedux" className="w-16 h-16 rounded-2xl shadow-2xl animate-pulse" />
        <div className="font-display font-black tracking-wider text-sm">FMREDUX LAUNCHER</div>
      </div>
    );
  }

  const diagnosticsSummaryText = [
    `Launcher: v${APP_VERSION}`,
    `OS: ${isMacOS() ? "macOS" : "Windows"}`,
    `Tier: ${entitlements?.planTier ?? "free"}`,
    `Screen: ${auth.authenticated ? tab : "authGate"}`,
    `FMRunning: ${boot.fmRunning}`,
    `BepInEx: ${boot.bepinex.installed} (proxy=${boot.bepinex.proxyType ?? "none"}, conflict=${boot.bepinex.proxyConflict})`,
    `InstalledMods: ${boot.state.installedMods.length}`,
    `ExternalMods: ${boot.externalMods?.length ?? 0}`,
  ].join(" | ");

  if (!auth.authenticated || !auth.user) {
    return (
      <>
        <AuthGateView
          t={t}
          lang={lang}
          onSelectLang={selectLanguage}
          onOpenBugReport={() => setBugOpen(true)}
          onOpenLegal={(legalTab) => {
            setAboutTab(legalTab);
            setAboutOpen(true);
          }}
          onAuthenticated={(status) => {
            setAuth(status);
            refreshEntitlements();
            if (status.user) {
              showToast(
                status.user.emailVerified
                  ? t.auth.welcomeToast(status.user.displayName)
                  : t.auth.welcomeVerifyToast(status.user.displayName)
              );
            }
          }}
        />
        {aboutOpen && (
          <AboutLegalModal
            t={t}
            initialTab={aboutTab}
            onClose={() => setAboutOpen(false)}
          />
        )}
        {bugOpen && (
          <BugReportModal
            t={t}
            user={null}
            diagnosticsSummary={diagnosticsSummaryText}
            onClose={() => setBugOpen(false)}
            onToast={showToast}
          />
        )}
        {updates?.launcher.hasUpdate &&
        updates.launcher.mandatory &&
        updates.launcher.downloadUrl && (
          <div className="fixed inset-0 z-[60] bg-black/85 backdrop-blur-md flex items-center justify-center p-6">
            <div className="surface-card rounded-[28px] w-full max-w-md border border-[var(--accent)]/50 p-7 shadow-[0_32px_90px_-15px_rgba(242,27,45,0.45)] space-y-5 text-center">
              <div className="w-16 h-16 mx-auto rounded-2xl bg-[var(--accent)]/15 border border-[var(--accent)]/40 flex items-center justify-center">
                <Rocket className="w-8 h-8 text-[var(--accent)]" />
              </div>
              <div className="space-y-2">
                <div className="inline-flex items-center gap-1.5 px-3 py-0.5 rounded-full bg-[var(--accent)]/20 text-[var(--accent)] font-label text-[11px] font-extrabold uppercase tracking-[0.16em]">
                  {t.extra.requiredUpdateBadge}
                </div>
                <h2 className="font-display font-black text-xl text-white">
                  FMRedux Launcher v{updates.launcher.latestVersion}
                </h2>
                <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                  {t.extra.outdatedDesc(APP_VERSION)}
                </p>
                {updates.launcher.notes && (
                  <div className="rounded-xl bg-white/[0.04] border border-white/[0.07] p-3 text-[11px] text-[var(--text-secondary)] text-left leading-relaxed">
                    {updates.launcher.notes}
                  </div>
                )}
              </div>

              {progress?.modId === "fmredux.launcher" && (
                <div className="space-y-1.5 text-left">
                  <div className="flex justify-between text-[11px] font-bold text-[var(--text-secondary)]">
                    <span>{t.extra.downloadingUpdate}</span>
                    <span className="text-[var(--accent)]">%{progress.percent.toFixed(0)}</span>
                  </div>
                  <div className="w-full h-2 rounded-full bg-white/[0.07] overflow-hidden">
                    <div
                      className="h-full bg-[var(--accent)] transition-all"
                      style={{ width: `${Math.min(100, progress.percent)}%` }}
                    />
                  </div>
                </div>
              )}

              {boot.fmRunning ? (
                <div className="rounded-xl bg-amber-500/15 border border-amber-400/35 px-4 py-3 text-xs font-semibold text-amber-200">
                  {t.updateBanner.fmRunningSafe}
                </div>
              ) : (
                <button
                  disabled={updatingSelf}
                  onClick={async () => {
                    setUpdatingSelf(true);
                    try {
                      const msg = await api.applyLauncherUpdate(
                        updates.launcher.downloadUrl!,
                        updates.launcher.sha256
                      );
                      showToast(msg);
                    } catch (e) {
                      showToast(String(e));
                    } finally {
                      setUpdatingSelf(false);
                    }
                  }}
                  className="w-full fmredux-launch-btn py-3 rounded-full text-white text-sm font-display font-extrabold flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
                >
                  <Rocket className="w-4 h-4" />
                  {updatingSelf ? t.updateBanner.updatingBtn : t.updateBanner.updateNowBtn}
                </button>
              )}
            </div>
          </div>
        )}

      {toast && (
          <div className="fixed bottom-6 right-5 z-50 max-w-lg px-4 py-3 rounded-xl bg-[var(--bg-surface-elevated)] border border-[var(--accent)] text-xs font-semibold text-[var(--text-primary)] shadow-2xl flex items-start gap-3 leading-relaxed">
            <span className="flex-1">{toast}</span>
            <button
              onClick={() => setToast(null)}
              className="p-0.5 rounded-full text-[var(--text-muted)] hover:text-white hover:bg-white/10 transition shrink-0 cursor-pointer"
              aria-label="Kapat"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}
      </>
    );
  }

  const handleLogout = async () => {
    try {
      await api.logout();
    } finally {
      setAuth({ authenticated: false, offlineCached: false, user: null });
      setEntitlements(null);
      setCustomOrders([]);
      showToast(t.auth.signedOutToast);
    }
  };

  const handleBackupSaves = async () => {
    try {
      const res = await api.backupSaves();
      const mb = (res.sizeBytes / (1024 * 1024)).toFixed(1);
      showToast(t.toasts.saveBackedUp(res.count, mb));
    } catch (e) {
      showToast(String(e));
    }
  };

  const openSettingsSection = (section: SettingsCategory) => {
    setSettingsSection(section);
    navigate("settings");
  };

  const handleClearFmCache = async () => {
    try {
      const res = await api.clearFmCache();
      showToast(
        res.removedFiles > 0
          ? lang === "tr"
            ? `FM grafik önbelleği temizlendi (${res.removedFiles} dosya). Oyunu açtığında grafikler yenilenecek.`
            : `Graphics cache cleared (${res.removedFiles} files). Restart FM to reload graphics.`
          : lang === "tr"
            ? "FM grafik önbelleği zaten temiz."
            : "FM graphics cache is already clean."
      );
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleTriggerAutoSaveBackup = async () => {
    try {
      const entry = await api.triggerAutoSaveBackup();
      const list = await api.listAutoSaveBackups().catch(() => autoBackups);
      setAutoBackups(list);
      showToast(
        entry
          ? lang === "tr"
            ? `Kariyer yedeklendi: ${entry.careerName}`
            : `Career backed up: ${entry.careerName}`
          : lang === "tr"
            ? "Son kariyer zaten güncel yedekte."
            : "Latest career is already backed up."
      );
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleInstallGraphicsZip = async (kind: "kits" | "faces" | "logos") => {
    const picked = await api.pickModSource(false);
    if (!picked) return;
    try {
      const msg = await api.installGraphicsPack(picked, kind);
      showToast(msg);
      const updated = await api.getBootstrap();
      setBoot(updated);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleFixBepInExProxy = async () => {
    setBusyId("bep");
    try {
      await api.fixBepInExProxy();
      const updated = await api.getBootstrap();
      setBoot(updated);
      showToast(t.diagnostics.fixedProxyToast);
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusyId((cur) => (cur === "bep" ? null : cur));
    }
  };

  const handleEnableDoorstop = async () => {
    setBusyId("bep");
    try {
      await api.enableDoorstop();
      const updated = await api.getBootstrap();
      setBoot(updated);
      showToast(t.diagnostics.enabledDoorstopToast);
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusyId((cur) => (cur === "bep" ? null : cur));
    }
  };

  const activeLaunchGameLabel =
    boot.launchableGames?.find((g) => g.id === boot.state.activeLaunchGameId)?.label ??
    boot.launchableGames?.find((g) => g.id === "fm27")?.label ??
    boot.launchableGames?.[0]?.label ??
    "FM27";

  const runInstallBepInEx = async () => {
    if (installBusyRef.current) {
      showToast(t.extra.bepBusyModDownloading);
      return;
    }
    setBusyId("bep");
    try {
      await api.installBepInEx();
      const updated = await api.getBootstrap();
      setBoot(updated);
      setProgress(null);
      showToast(t.settings.bepInstalledToast);
    } catch (e) {
      setProgress(null);
      showToast(String(e));
    } finally {
      setBusyId((cur) => (cur === "bep" ? null : cur));
    }
  };

  const runInstallSpiker = async () => {
    const spikerCat = catalog.find((c) => c.id === "fmredux.turkce-spiker");
    if (spikerCat) {
      await executeCatalogInstall(spikerCat);
      return;
    }
    setBusyId("fmredux.turkce-spiker");
    try {
      const updated = await api.installSpikerLocal();
      setBoot(updated);
      setSelectedModId("fmredux.turkce-spiker");
      showToast(t.toasts.spikerInstalled);
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleInstallCatalogItem = async (item: CatalogItem) => {
    if (item.executesCode) {
      setPendingDllInstall({
        item,
        name: item.name,
        verified: item.trust === "verified",
      });
      return;
    }
    await executeCatalogInstall(item);
  };

  const handlePauseDownload = async (modId: string) => {
    try {
      await api.pauseModDownload(modId);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleCancelDownload = async (modId: string) => {
    try {
      await api.cancelModDownload(modId);
    } catch (e) {
      showToast(String(e));
    }
  };

  const removeFromInstallQueue = (modId: string) => {
    const before = installQueueRef.current.length;
    installQueueRef.current = installQueueRef.current.filter((x) => x.id !== modId);
    queuedUpdateIdsRef.current.delete(modId);
    setInstallQueue([...installQueueRef.current]);
    if (installQueueRef.current.length < before) {
      showToast(t.extra.removedFromQueue);
    }
  };

  const moveQueuedToTop = (modId: string) => {
    const idx = installQueueRef.current.findIndex((x) => x.id === modId);
    if (idx <= 0) return;
    const copy = [...installQueueRef.current];
    const [picked] = copy.splice(idx, 1);
    copy.unshift(picked);
    installQueueRef.current = copy;
    setInstallQueue(copy);
  };

  const executeCatalogInstall = async (item: CatalogItem, isUpdate = false) => {
    if (installBusyRef.current) {
      if (
        activeInstallIdRef.current === item.id ||
        installQueueRef.current.some((q) => q.id === item.id)
      ) {
        showToast(t.extra.alreadyQueued(item.name));
        return;
      }
      if (isUpdate) {
        queuedUpdateIdsRef.current.add(item.id);
      }
      installQueueRef.current = [...installQueueRef.current, item];
      setInstallQueue([...installQueueRef.current]);
      showToast(t.extra.addedToQueue(installQueueRef.current.length, item.name));
      return;
    }

    installBusyRef.current = true;
    let current: { item: CatalogItem; isUpdate: boolean } | undefined = { item, isUpdate };
    try {
      while (current) {
        const { item: target, isUpdate: targetIsUpdate } = current;
        activeInstallIdRef.current = target.id;
        setBusyId(target.id);
        try {
          if (targetIsUpdate && target.deltaPatches && target.deltaPatches.length > 0) {
            const { boot: updated } = await api.updateModWithDelta(
              target.id,
              target.deltaPatches,
              target.downloadUrl,
              target.sha256
            );
            setBoot(updated);
            setProgress(null);
            await refreshUpdates();
            showToast(t.toasts.modDownloadedUpdated);
          } else if (
            target.downloadUrl ||
            target.requiresProtectedDownload ||
            target.channel === "early_access"
          ) {
            // When downloadUrl is already present (including authenticated fmredux.com
            // /api/v1/mods/<slug>/download?version=... ticket endpoints), pass it directly
            // to Rust so `install_from_url` resolves it once and can auto-refresh expired
            // 300-second R2 presigned URLs mid-download.
            const resolvedInfo = !target.downloadUrl
              ? await api.resolveModDownloadUrl(target.slug, target.version)
              : null;
            const resolvedUrl = resolvedInfo ? resolvedInfo.downloadUrl : target.downloadUrl!;
            const resolvedSha = resolvedInfo?.sha256 ?? target.sha256;
            const updated = await api.installRemoteMod(target.id, resolvedUrl, resolvedSha);
            const knownLicensed =
              target.id === "fmredux.superlig-stadyum-3d" ||
              target.id === "fmredux.superlig-atmosfer" ||
              target.id === "fmredux.english-commentary";
            const needsLicense =
              target.channel === "early_access" ||
              (Boolean(target.minTier) && target.minTier !== "free") ||
              knownLicensed;
            if (needsLicense) {
              try {
                await api.fetchAndWriteModLicense(target.id, target.slug);
              } catch (licErr) {
                showToast(
                  lang === "tr"
                    ? `${target.name} kuruldu ancak cihaz lisansı (.fmredux.lic) alınamadı: ${String(licErr)}`
                    : `${target.name} installed, but device license (.fmredux.lic) could not be fetched: ${String(licErr)}`
                );
              }
            }
            setBoot(updated);
            setProgress(null);
            if (!targetIsUpdate) {
              setSelectedModId(target.id);
            }
            await refreshUpdates();
            showToast(
              targetIsUpdate
                ? t.toasts.modDownloadedUpdated
                : t.toasts.catalogDownloaded(target.name)
            );
          } else if (target.id === "fmredux.turkce-spiker" && target.localSourceDir) {
            const updated = await api.installSpikerLocal();
            setBoot(updated);
            if (!targetIsUpdate) {
              setSelectedModId(target.id);
            }
            await refreshUpdates();
            showToast(targetIsUpdate ? t.toasts.modUpdated : t.toasts.catalogInstalled(target.name));
          } else if (target.localSourceDir) {
            const updated = await api.installLocalMod(target.localSourceDir);
            setBoot(updated);
            if (!targetIsUpdate) {
              setSelectedModId(target.id);
            }
            await refreshUpdates();
            showToast(targetIsUpdate ? t.toasts.modUpdated : t.toasts.catalogInstalled(target.name));
          } else {
            showToast(t.toasts.noDownloadYet);
          }
        } catch (e) {
          setProgress(null);
          const msg = String(e);
          if (msg.includes("__DOWNLOAD_PAUSED__")) {
            showToast(
              lang === "tr"
                ? `${target.name}: İndirme duraklatıldı — tekrar İndir'e bastığında kaldığı yerden devam eder.`
                : `${target.name}: Download paused — click Install again to resume.`
            );
          } else if (msg.includes("__DOWNLOAD_CANCELLED__")) {
            showToast(
              lang === "tr"
                ? `${target.name}: İndirme iptal edildi.`
                : `${target.name}: Download cancelled.`
            );
          } else {
            showToast(`${target.name}: ${msg}`);
          }
        }

        if (installQueueRef.current.length > 0) {
          const [nextItem, ...rest] = installQueueRef.current;
          installQueueRef.current = rest;
          setInstallQueue(rest);
          const nextIsUpdate =
            queuedUpdateIdsRef.current.has(nextItem.id) ||
            Boolean(bootRef.current?.state.installedMods.some((m) => m.id === nextItem.id));
          queuedUpdateIdsRef.current.delete(nextItem.id);
          current = { item: nextItem, isUpdate: nextIsUpdate };
        } else {
          current = undefined;
          if (tabRef.current !== "downloads" && tabRef.current !== "library") {
            navigate("library");
          }
        }
      }
    } finally {
      installBusyRef.current = false;
      activeInstallIdRef.current = null;
      setBusyId(null);
      setProgress(null);
    }
  };

  const startLocalModFlow = async (path: string) => {
    try {
      const inspection = await api.inspectLocalMod(path);
      if (inspection.executesCode && !inspection.verified) {
        setPendingDllInstall({
          localPath: path,
          name: inspection.name,
          verified: inspection.verified,
        });
        return;
      }
      setBusyId("__local__");
      const { installed, boot: next } = await api.installLocalModFull(path);
      setBoot(next);
      setSelectedModId(installed.id);
      navigate("library");
      showToast(t.toasts.localInstalled);
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusyId(null);
    }
  };

  nativeDropRef.current = {
    enabled: () => Boolean(auth?.authenticated && !bugOpen),
    onDropPath: (droppedPath) => {
      void startLocalModFlow(droppedPath);
    },
  };

  const handleAddLocal = async (directory: boolean) => {
    const path = await api.pickModSource(directory);
    if (!path) return;
    await startLocalModFlow(path);
  };

  const handleUpdateMod = async (
    modId: string,
    url?: string,
    localDir?: string,
    sha?: string
  ) => {
    const existingCat = catalog.find((c) => c.id === modId);
    const installedMod = boot.state.installedMods.find((m) => m.id === modId);
    const updateEntry = updates?.modUpdates.find((u) => u.modId === modId);
    const syntheticItem: CatalogItem = existingCat
      ? {
          ...existingCat,
          downloadUrl: url ?? existingCat.downloadUrl,
          localSourceDir: localDir ?? existingCat.localSourceDir,
          sha256: sha ?? existingCat.sha256,
          sizeBytes: updateEntry?.sizeBytes ?? existingCat.sizeBytes,
          channel: updateEntry?.channel ?? existingCat.channel,
          requiresProtectedDownload:
            updateEntry?.requiresProtectedDownload ?? existingCat.requiresProtectedDownload,
          deltaPatches: updateEntry?.deltaPatches,
        }
      : {
          id: modId,
          slug: updateEntry?.slug ?? modId.replace(/^fmredux\./i, ""),
          name: updateEntry?.name ?? installedMod?.name ?? modId,
          summary: "",
          author: installedMod?.author ?? "FMRedux",
          version: updateEntry?.latestVersion ?? installedMod?.activeVersion ?? "1.0.0",
          category: installedMod?.category ?? "plugin",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: updateEntry?.sizeBytes ?? 0,
          channel: updateEntry?.channel,
          requiresProtectedDownload: updateEntry?.requiresProtectedDownload,
          downloadUrl: url,
          localSourceDir: localDir,
          sha256: sha,
          deltaPatches: updateEntry?.deltaPatches,
          status: "available",
          screenshots: [],
          audioDemos: [],
        };
    await executeCatalogInstall(syntheticItem, true);
  };

  const handleToggleMod = (modId: string, enabled: boolean) => {
    const seq = (toggleSeqRef.current[modId] ?? 0) + 1;
    toggleSeqRef.current[modId] = seq;
    setOptimisticToggles((prev) => ({ ...prev, [modId]: enabled }));

    toggleChainRef.current = toggleChainRef.current
      .then(async () => {
        try {
          const { queued, autoDisabledMod, boot: nextBoot } = await api.toggleMod(modId, enabled);
          setBoot(nextBoot);
          if (autoDisabledMod) {
            showToast(t.extra.conflictAutoDisabled(autoDisabledMod));
          } else if (queued) showToast(t.toasts.queuedAction);
          else showToast(enabled ? t.toasts.modEnabled : t.toasts.modDisabled);
        } catch (e) {
          showToast(String(e));
        } finally {
          if (toggleSeqRef.current[modId] === seq) {
            setOptimisticToggles((prev) => {
              if (!(modId in prev)) return prev;
              const next = { ...prev };
              delete next[modId];
              return next;
            });
          }
        }
      })
      .catch(() => {});
  };

  const handleToggleExternalMod = (
    kind: BootstrapResponse["externalMods"][number]["kind"],
    targets: string[],
    displayName: string,
    enable: boolean
  ): Promise<void> => {
    const extKey = `${kind}:${targets.join("|")}`;
    const seq = (extToggleSeqRef.current[extKey] ?? 0) + 1;
    extToggleSeqRef.current[extKey] = seq;
    setOptimisticExtToggles((prev) => ({ ...prev, [extKey]: enable }));

    const nextTask = toggleChainRef.current
      .then(async () => {
        try {
          const next = await api.toggleExternalMod(kind, targets, enable);
          setBoot(next);
          showToast(
            enable
              ? t.toasts.externalEnabled(displayName)
              : t.toasts.externalDisabled(displayName)
          );
        } catch (e) {
          showToast(String(e));
        } finally {
          if (extToggleSeqRef.current[extKey] === seq) {
            setOptimisticExtToggles((prev) => {
              if (!(extKey in prev)) return prev;
              const next = { ...prev };
              delete next[extKey];
              return next;
            });
          }
        }
      })
      .catch(() => {});
    toggleChainRef.current = nextTask;
    return nextTask;
  };

  const effectiveBoot = effectiveBootMemo ?? boot;

  const handlePlay = async (targetId?: string) => {
    try {
      const msg = await api.launchGame(targetId);
      showToast(msg);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleSelectLaunchGame = async (targetId: string) => {
    try {
      const next = await api.setActiveLaunchGame(targetId);
      setBoot(next);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleRollback = async () => {
    try {
      const next = await api.rollbackSnapshot();
      setBoot(next);
      showToast(t.toasts.rollbackDone);
    } catch (e) {
      showToast(String(e));
    }
  };

  const dismissShopierExpiryReminder = () => {
    if (!shopierExpiryReminder) return;
    const next: ShopierExpiryDismissState =
      shopierExpiryReminder.mode === "expiring_soon"
        ? {
            mode: "expiring_soon",
            expiresAt: shopierExpiryReminder.expiresAt,
            dayKey: formatLocalDayKey(),
          }
        : {
            mode: "expired",
            expiresAt: shopierExpiryReminder.expiresAt,
          };
    setShopierExpiryDismiss(next);
    writeShopierExpiryDismiss(next);
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-[var(--bg-page)] text-[var(--text-primary)] overflow-hidden">
      <SteamTopBar
        t={t}
        lang={lang}
        activeTab={tab}
        canGoBack={histIdx > 0}
        canGoForward={histIdx < history.length - 1}
        onBack={() => histIdx > 0 && setHistIdx(histIdx - 1)}
        onForward={() => histIdx < history.length - 1 && setHistIdx(histIdx + 1)}
        onSelectTab={navigate}
        bepinex={boot.bepinex}
        updates={updates}
        pendingCount={boot.state.pendingQueue.length}
        user={auth.user}
        entitlements={entitlements}
        offlineCached={auth.offlineCached}
        onRefreshAuth={() => {
          void refreshAuthSession(true);
          refreshEntitlements(true);
        }}
        onOpenRedeem={() => setRedeemOpen(true)}
        onOpenProPlans={() => navigate("store")}
        onLogout={handleLogout}
        onSelectLang={selectLanguage}
        onOpenDiagnostics={() => setDiagOpen(true)}
        onOpenHotkeys={() => setHotkeysOpen(true)}
        onOpenBugReport={() => setBugOpen(true)}
        onOpenWhatsNew={() => setWhatsNewOpen({ open: true, justUpdated: false })}
        onOpenAbout={() => {
          setAboutTab("terms");
          setAboutOpen(true);
        }}
        onCheckUpdates={async () => {
          await refreshUpdates();
          navigate("downloads");
          showToast(t.toasts.updatesChecked);
        }}
        onAddLocalZip={() => handleAddLocal(false)}
        onAddLocalFolder={() => handleAddLocal(true)}
        onRollback={handleRollback}
        onBackupSaves={handleBackupSaves}
        onToast={showToast}
        gameDir={boot.state.gameDir}
        libraryDir={boot.state.libraryDir}
      />

      {shopierExpiryReminder && (
        <div
          className={`shrink-0 px-4 py-2 border-b flex flex-wrap items-center justify-between gap-3 text-xs ${
            shopierExpiryReminder.mode === "expiring_soon"
              ? "bg-gradient-to-r from-[#23160D] via-[#17121E] to-[#111624] border-amber-400/40"
              : "bg-gradient-to-r from-[#221016] via-[#151320] to-[#111624] border-[var(--accent)]/40"
          }`}
        >
          <div className="flex items-center gap-2.5 min-w-0 flex-1">
            <Clock
              className={`w-4 h-4 shrink-0 ${
                shopierExpiryReminder.mode === "expiring_soon"
                  ? "text-amber-300"
                  : "text-[var(--accent)]"
              }`}
            />
            <span className="font-semibold text-white leading-snug">
              {shopierExpiryReminder.mode === "expiring_soon"
                ? lang === "tr"
                  ? `FMRedux ${shopierExpiryReminder.tierName} üyeliğinin bitmesine ${shopierExpiryReminder.daysLeft} gün kaldı. Yeni erken erişim güncellemeleri için yenileyebilirsin.`
                  : `Your FMRedux ${shopierExpiryReminder.tierName} membership ends in ${shopierExpiryReminder.daysLeft} day(s). Renew anytime for upcoming early-access updates.`
                : lang === "tr"
                  ? "Üyeliğin sona erdi. Kurulu mevcut sürümlerini kullanmaya devam edebilirsin; yeni güncellemeler için istediğin zaman yenileyebilirsin."
                  : "Your membership has ended. You can keep using your installed versions and renew anytime for new updates."}
            </span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={() => {
                api.openExternal(shopierExpiryReminder.renewUrl).catch(() => {});
                showToast(
                  lang === "tr"
                    ? "Shopier yenileme sayfası açıldı. Yeni kodun geldiğinde 'Kod Gir' ile anında aktive edebilirsin."
                    : "Shopier renewal page opened. Activate your new code via Redeem Code."
                );
              }}
              className="fmredux-launch-btn px-3.5 py-1 rounded-full text-white text-xs font-bold inline-flex items-center gap-1.5 cursor-pointer"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              {shopierExpiryReminder.mode === "expiring_soon"
                ? lang === "tr"
                  ? "Shopier'den Yenile"
                  : "Renew on Shopier"
                : lang === "tr"
                  ? "Yenile"
                  : "Renew"}
            </button>
            <button
              type="button"
              onClick={() => setRedeemOpen(true)}
              className="px-3 py-1 rounded-full bg-white/[0.08] hover:bg-white/[0.15] border border-white/15 text-xs font-bold text-white inline-flex items-center gap-1.5 transition cursor-pointer"
            >
              <KeyRound className="w-3.5 h-3.5 text-[var(--accent)]" />
              {lang === "tr" ? "Kod Gir" : "Redeem Code"}
            </button>
            <button
              type="button"
              onClick={dismissShopierExpiryReminder}
              aria-label={lang === "tr" ? "Hatırlatıcıyı kapat" : "Dismiss reminder"}
              className="p-1 rounded-full text-[var(--text-muted)] hover:text-white hover:bg-white/10 transition cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {showAnnouncementBanner && activeAnnouncement && (
        <div className="shrink-0 px-4 py-2.5 bg-gradient-to-r from-[#261117] via-[#171321] to-[#121726] border-b border-[var(--accent)]/45 flex flex-wrap items-center justify-between gap-3 text-xs">
          <div className="flex items-center gap-2.5 min-w-0 flex-1">
            <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-[var(--accent)] text-white font-label text-[10px] font-extrabold uppercase tracking-wider shrink-0">
              <Megaphone className="w-3 h-3" />
              {lang === "tr" ? "DUYURU" : "NOTICE"}
            </span>
            <div className="min-w-0 flex-1">
              <span className="font-bold text-white">{activeAnnouncement.title}</span>
              {activeAnnouncement.summary && (
                <span className="ml-2 text-[var(--text-secondary)] hidden sm:inline">
                  — {activeAnnouncement.summary}
                </span>
              )}
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={() => setAnnouncementModalOpen(true)}
              className="px-3 py-1 rounded-full bg-[var(--accent)]/20 hover:bg-[var(--accent)]/35 border border-[var(--accent)]/45 text-xs font-bold text-white transition cursor-pointer"
            >
              {lang === "tr" ? "Detayları Oku" : "Read More"}
            </button>
            <button
              onClick={() => dismissAnnouncement(activeAnnouncement.slug)}
              aria-label={lang === "tr" ? "Duyuruyu kapat" : "Dismiss announcement"}
              className="p-1 rounded-full text-[var(--text-muted)] hover:text-white hover:bg-white/10 transition cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {!updateBannerDismissed &&
        (updates?.launcher.hasUpdate || (updates?.modUpdates.length ?? 0) > 0) && (
          <div className="shrink-0 px-4 py-2 bg-[#141A29] border-b border-[var(--accent)]/40 flex flex-wrap items-center justify-between gap-3 text-xs">
            <div className="flex items-center gap-2.5 min-w-0">
              <Rocket className="w-4 h-4 text-[var(--accent)] shrink-0" />
              <div className="min-w-0">
                <span className="font-bold text-white">
                  {updates?.launcher.hasUpdate
                    ? t.updateBanner.launcherReady(updates.launcher.latestVersion)
                    : t.updateBanner.modsReady(updates?.modUpdates.length ?? 0)}
                </span>
                {boot.fmRunning && (
                  <span className="ml-2 text-amber-300 font-semibold">
                    · {t.updateBanner.fmRunningSafe}
                  </span>
                )}
                {updates?.launcher.hasUpdate && updates.launcher.notes && (
                  <div className="text-[11px] text-[var(--text-secondary)] truncate mt-0.5 max-w-2xl">
                    {updates.launcher.notes}
                  </div>
                )}
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <button
                onClick={() => navigate("downloads")}
                className="px-3 py-1 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-xs font-semibold text-white cursor-pointer"
              >
                {t.updateBanner.detailsBtn}
              </button>
              {updates?.launcher.hasUpdate &&
                updates.launcher.downloadUrl &&
                !boot.fmRunning && (
                  <button
                    disabled={updatingSelf}
                    onClick={async () => {
                      setUpdatingSelf(true);
                      try {
                        const msg = await api.applyLauncherUpdate(
                          updates.launcher.downloadUrl!,
                          updates.launcher.sha256
                        );
                        showToast(msg);
                      } catch (e) {
                        showToast(String(e));
                      } finally {
                        setUpdatingSelf(false);
                      }
                    }}
                    className="fmredux-launch-btn px-3.5 py-1 rounded-full text-white text-xs font-bold disabled:opacity-50 cursor-pointer"
                  >
                    {updatingSelf ? t.updateBanner.updatingBtn : t.updateBanner.updateNowBtn}
                  </button>
                )}
              <button
                onClick={() => setUpdateBannerDismissed(true)}
                className="px-2.5 py-1 rounded-full text-[var(--text-muted)] hover:text-white text-xs cursor-pointer"
              >
                {t.updateBanner.laterBtn}
              </button>
            </div>
          </div>
        )}

      <div className="flex-1 min-h-0">
        {tab === "library" && (
          <SteamLibraryView
            t={t}
            lang={lang}
            boot={effectiveBoot}
            catalog={catalog}
            updates={updates}
            selectedModId={selectedModId}
            onSelectModId={setSelectedModId}
            busyId={busyId}
            queuedIds={installQueue.map((q) => q.id)}
            progress={progress}
            onRemoveQueued={removeFromInstallQueue}
            onPauseDownload={handlePauseDownload}
            onCancelDownload={handleCancelDownload}
            onPlay={handlePlay}
            onSelectLaunchGame={handleSelectLaunchGame}
            onUpdateMod={handleUpdateMod}
            onSwitchProfile={async (id) => {
              try {
                const { queued, boot: next } = await api.switchProfile(id);
                setBoot(next);
                showToast(queued ? t.toasts.profileQueued : t.toasts.profileActivated);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onInstallItem={handleInstallCatalogItem}
            onToggleMod={handleToggleMod}
            onToggleFmTarget={async (modId, targetId, enabled) => {
              try {
                const { autoDisabledMod, boot: next } = await api.toggleModFmTarget(
                  modId,
                  targetId,
                  enabled
                );
                setBoot(next);
                const label =
                  next.state.fmTargets?.find((ft) => ft.id === targetId)?.label ??
                  targetId.toUpperCase();
                if (autoDisabledMod) {
                  showToast(t.extra.linkedWithConflict(label, autoDisabledMod));
                } else {
                  showToast(
                    enabled
                      ? t.extra.linkedToTarget(label)
                      : t.extra.unlinkedFromTarget(label)
                  );
                }
              } catch (e) {
                showToast(String(e));
              }
            }}
            onSyncAllToTarget={async (targetId) => {
              try {
                const { count, boot: next } = await api.syncAllGraphicsToTarget(targetId);
                setBoot(next);
                const label =
                  next.state.fmTargets?.find((ft) => ft.id === targetId)?.label ??
                  targetId.toUpperCase();
                showToast(
                  count > 0
                    ? t.extra.syncedGraphicsCount(count, label)
                    : t.extra.allGraphicsAlreadyLinked(label)
                );
              } catch (e) {
                showToast(String(e));
              }
            }}
            onUninstallMod={async (id) => {
              try {
                const next = await api.uninstallMod(id);
                setBoot(next);
                showToast(t.toasts.modUninstalled);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onSwitchVersion={async (id, ver) => {
              try {
                const next = await api.switchModVersion(id, ver);
                setBoot(next);
                showToast(t.toasts.versionSwitched(ver));
              } catch (e) {
                showToast(String(e));
              }
            }}
            onInstallBepInEx={runInstallBepInEx}
            onToggleExternalMod={handleToggleExternalMod}
            onRescanExternalMods={async () => {
              try {
                const refreshed = await api.getBootstrap();
                setBoot(refreshed);
                showToast(t.toasts.externalRescanned(refreshed.externalMods.length));
              } catch (e) {
                showToast(String(e));
              }
            }}
            onRollback={handleRollback}
            onDropLocalPath={(path) => {
              void startLocalModFlow(path);
            }}
            onClearFmCache={handleClearFmCache}
            onOpenDiagnostics={() => setDiagOpen(true)}
            onOpenHotkeys={() => setHotkeysOpen(true)}
            onOpenSettingsSection={openSettingsSection}
            onFixBepInExProxy={handleFixBepInExProxy}
            onEnableDoorstop={handleEnableDoorstop}
            autoBackupCount={autoBackups.length}
            latestAutoBackupName={autoBackups[0]?.careerName ?? null}
            onTriggerAutoSaveBackup={handleTriggerAutoSaveBackup}
            entitlements={entitlements}
            authRole={auth.user.role}
            customOrders={customOrders}
            onInstallCustomOrder={handleInstallCustomOrder}
            onRefreshCustomOrders={refreshCustomOrders}
            onOpenRedeem={() => setRedeemOpen(true)}
            onOpenProPlans={() => navigate("store")}
            showcase={showcase}
            onOpenShowcase={(idx = 0) => setShowcaseState({ open: true, initialIndex: idx })}
            onToast={showToast}
          />
        )}

        {tab === "store" && (
          <Suspense fallback={<div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">{lang === "tr" ? "Yükleniyor..." : "Loading..."}</div>}>
          <SteamStoreView
            t={t}
            boot={effectiveBoot}
            user={auth.user}
            detectedCountry={detectedCountry}
            entitlements={entitlements}
            customOrders={customOrders}
            busyId={busyId}
            progress={progress}
            onInstallCustomOrder={handleInstallCustomOrder}
            onRefreshCustomOrders={refreshCustomOrders}
            onRefreshAuth={() => {
              void refreshAuthSession(true);
              refreshEntitlements(true);
            }}
            onOpenRedeem={() => setRedeemOpen(true)}
            onOpenLegal={(legalTab) => {
              setAboutTab(legalTab);
              setAboutOpen(true);
            }}
            onOpenInLibrary={(modId) => {
              setSelectedModId(modId);
              navigate("library");
            }}
            onToast={showToast}
          />
          </Suspense>
        )}

        {tab === "downloads" && (
          <Suspense fallback={<div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">{lang === "tr" ? "Yükleniyor..." : "Loading..."}</div>}>
          <DownloadsView
            t={t}
            boot={effectiveBoot}
            authUser={auth?.user ?? null}
            catalog={catalog}
            progress={progress}
            installQueue={installQueue}
            onRemoveQueued={removeFromInstallQueue}
            onMoveQueuedTop={moveQueuedToTop}
            onPauseDownload={handlePauseDownload}
            onCancelDownload={handleCancelDownload}
            updates={updates}
            onRefreshUpdates={refreshUpdates}
            onFlushPending={async () => {
              try {
                const next = await api.flushPendingQueue();
                setBoot(next);
                showToast(t.toasts.pendingApplied);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onUpdateMod={handleUpdateMod}
            onToast={showToast}
          />
          </Suspense>
        )}

        {tab === "profiles" && (
          <Suspense fallback={<div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">{lang === "tr" ? "Yükleniyor..." : "Loading..."}</div>}>
          <ProfilesView
            t={t}
            boot={effectiveBoot}
            catalog={catalog}
            onCreateProfile={async (name, clone) => {
              try {
                const next = await api.createProfile(name, clone);
                setBoot(next);
                showToast(t.toasts.profileCreated);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onSwitchProfile={async (id) => {
              try {
                const { queued, boot: next } = await api.switchProfile(id);
                setBoot(next);
                showToast(queued ? t.toasts.profileQueued : t.toasts.profileActivated);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onDeleteProfile={async (id) => {
              try {
                const next = await api.deleteProfile(id);
                setBoot(next);
                showToast(t.toasts.profileDeleted);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onImportCode={async (code) => {
              try {
                const next = await api.importProfile(code);
                setBoot(next);
                showToast(t.toasts.profileImported);
              } catch (e) {
                showToast(String(e));
              }
            }}
            onOpenMod={(modId) => {
              setSelectedModId(modId);
              navigate("library");
            }}
            onToast={showToast}
          />
          </Suspense>
        )}

        {tab === "community" && (
          <Suspense fallback={<div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">{lang === "tr" ? "Yükleniyor..." : "Loading..."}</div>}>
          <CommunityView t={t} news={news} user={auth.user} onToast={showToast} />
          </Suspense>
        )}

        {tab === "settings" && (
          <Suspense fallback={<div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">{lang === "tr" ? "Yükleniyor..." : "Loading..."}</div>}>
          <SettingsView
            t={t}
            boot={effectiveBoot}
            user={auth.user}
            offlineCached={auth.offlineCached}
            initialSection={settingsSection}
            autoBackups={autoBackups}
            onAutoBackupsChange={setAutoBackups}
            onOpenDiagnostics={() => setDiagOpen(true)}
            onRefreshAuth={() => void refreshAuthSession(true)}
            onLogout={handleLogout}
            onUpdateBoot={setBoot}
            onToast={showToast}
          />
          </Suspense>
        )}
      </div>

      <SteamFooterBar
        t={t}
        lang={lang}
        fmRunning={boot.fmRunning}
        pendingCount={boot.state.pendingQueue.length}
        queuedCount={installQueue.length}
        progress={progress}
        updates={updates}
        activeTab={tab}
        activeGameLabel={activeLaunchGameLabel}
        onSelectTab={navigate}
        onAddLocalZip={() => handleAddLocal(false)}
        onAddLocalFolder={() => handleAddLocal(true)}
        onInstallGraphicsZip={(kind) => void handleInstallGraphicsZip(kind)}
        onOpenDiagnostics={() => setDiagOpen(true)}
        onOpenBugReport={() => setBugOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
      />

      <Suspense fallback={null}>
      {hotkeysOpen && (
        <HotkeysModal
          lang={lang}
          onClose={() => setHotkeysOpen(false)}
          onOpenDiagnostics={() => setDiagOpen(true)}
          onClearCache={handleClearFmCache}
        />
      )}

      {redeemOpen && (
        <RedeemCodeModal
          lang={lang}
          user={auth.user}
          entitlements={entitlements}
          onRefreshAuth={() => {
            void refreshAuthSession(true);
            refreshEntitlements(true);
          }}
          onOpenLegal={(legalTab) => {
            setAboutTab(legalTab);
            setAboutOpen(true);
          }}
          onOpenProPlans={() => navigate("store")}
          onClose={() => setRedeemOpen(false)}
          onSuccess={() => {
            refreshEntitlements();
            api.getCatalog().then(setRawCatalog).catch(() => {});
          }}
          onToast={showToast}
        />
      )}

      {diagOpen && (
        <DiagnosticsModal
          t={t}
          lang={lang}
          onClose={() => setDiagOpen(false)}
          onOpenBugReport={() => setBugOpen(true)}
          onUpdateBoot={setBoot}
          onToast={showToast}
        />
      )}

      {bugOpen && (
        <BugReportModal
          t={t}
          user={auth.user}
          diagnosticsSummary={diagnosticsSummaryText}
          onClose={() => setBugOpen(false)}
          onToast={showToast}
        />
      )}

      {aboutOpen && (
        <AboutLegalModal
          t={t}
          initialTab={aboutTab}
          onClose={() => setAboutOpen(false)}
        />
      )}

      {whatsNewOpen.open && (
        <WhatsNewModal
          t={t}
          lang={lang}
          justUpdated={whatsNewOpen.justUpdated}
          onClose={() => {
            setWhatsNewOpen({ open: false, justUpdated: false });
            if (boot.state.settings.lastSeenVersion !== APP_VERSION) {
              api
                .saveSettings({
                  ...boot.state.settings,
                  lastSeenVersion: APP_VERSION,
                })
                .then(setBoot)
                .catch(() => {});
            }
          }}
        />
      )}

      {showcaseState.open && (
        <LaunchShowcaseModal
          manifest={showcase}
          initialSlideIndex={showcaseState.initialIndex}
          lang={lang}
          detectedCountry={detectedCountry}
          installedMods={boot.state.installedMods}
          entitlements={entitlements}
          authRole={auth.user.role}
          appVersion={APP_VERSION}
          onClose={() => {
            setShowcaseState((prev) => ({ ...prev, open: false }));
            markShowcaseSeen();
          }}
          onOpenMod={(modId) => {
            setShowcaseState((prev) => ({ ...prev, open: false }));
            markShowcaseSeen();
            setSelectedModId(modId);
            navigate("library");
          }}
          onOpenProPlans={() => {
            setShowcaseState((prev) => ({ ...prev, open: false }));
            markShowcaseSeen();
            navigate("store");
          }}
          onOpenRedeem={() => {
            setShowcaseState((prev) => ({ ...prev, open: false }));
            markShowcaseSeen();
            setRedeemOpen(true);
          }}
          onOpenWhatsNew={() => {
            setShowcaseState((prev) => ({ ...prev, open: false }));
            markShowcaseSeen();
            setWhatsNewOpen({ open: true, justUpdated: false });
          }}
          onToast={showToast}
        />
      )}
      </Suspense>

      {pendingDllInstall && (
        <DllSecurityModal
          t={t}
          modName={pendingDllInstall.name}
          verified={pendingDllInstall.verified}
          onCancel={() => setPendingDllInstall(null)}
          onConfirm={async () => {
            const target = pendingDllInstall;
            setPendingDllInstall(null);
            if (target.item) {
              await executeCatalogInstall(target.item);
            } else if (target.localPath) {
              try {
                const { installed, boot: next } = await api.installLocalModFull(target.localPath);
                setBoot(next);
                setSelectedModId(installed.id);
                navigate("library");
                showToast(t.toasts.localInstalled);
              } catch (e) {
                showToast(String(e));
              }
            }
          }}
        />
      )}

      {!boot.state.settings.onboardingCompleted && (
        <Suspense fallback={null}>
        <OnboardingModal
          t={t}
          boot={boot}
          catalog={catalog}
          onPickGameDir={async () => {
            try {
              const p = await api.pickFolder();
              if (p) {
                const next = await api.setGameDir(p);
                setBoot(next);
                showToast(t.toasts.gameDirUpdated);
              }
            } catch (e) {
              showToast(String(e));
            }
          }}
          onInstallBepInEx={runInstallBepInEx}
          onInstallSpiker={runInstallSpiker}
          onInstallLocalZip={async () => {
            await handleAddLocal(false);
          }}
          onFinish={async () => {
            try {
              const next = await api.saveSettings({
                ...boot.state.settings,
                telemetryEnabled: false,
                crashReportsEnabled: false,
                onboardingCompleted: true,
                lastSeenVersion: APP_VERSION,
              });
              setBoot(next);
            } catch (e) {
              showToast(String(e));
            }
          }}
        />
        </Suspense>
      )}

      {windowDragHover && !bugOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 border-2 border-dashed border-[var(--accent)] flex flex-col items-center justify-center gap-3 pointer-events-none">
          <UploadCloud className="w-12 h-12 text-[var(--accent)]" />
          <div className="font-display font-black text-lg text-white px-6 text-center">
            {t.library.dropTitle}
          </div>
        </div>
      )}

      {updates?.launcher.hasUpdate &&
        updates.launcher.mandatory &&
        updates.launcher.downloadUrl && (
          <div className="fixed inset-0 z-[60] bg-black/85 backdrop-blur-md flex items-center justify-center p-6">
            <div className="surface-card rounded-[28px] w-full max-w-md border border-[var(--accent)]/50 p-7 shadow-[0_32px_90px_-15px_rgba(242,27,45,0.45)] space-y-5 text-center">
              <div className="w-16 h-16 mx-auto rounded-2xl bg-[var(--accent)]/15 border border-[var(--accent)]/40 flex items-center justify-center">
                <Rocket className="w-8 h-8 text-[var(--accent)]" />
              </div>
              <div className="space-y-2">
                <div className="inline-flex items-center gap-1.5 px-3 py-0.5 rounded-full bg-[var(--accent)]/20 text-[var(--accent)] font-label text-[11px] font-extrabold uppercase tracking-[0.16em]">
                  {t.extra.requiredUpdateBadge}
                </div>
                <h2 className="font-display font-black text-xl text-white">
                  FMRedux Launcher v{updates.launcher.latestVersion}
                </h2>
                <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                  {t.extra.outdatedDesc(APP_VERSION)}
                </p>
                {updates.launcher.notes && (
                  <div className="rounded-xl bg-white/[0.04] border border-white/[0.07] p-3 text-[11px] text-[var(--text-secondary)] text-left leading-relaxed">
                    {updates.launcher.notes}
                  </div>
                )}
              </div>

              {progress?.modId === "fmredux.launcher" && (
                <div className="space-y-1.5 text-left">
                  <div className="flex justify-between text-[11px] font-bold text-[var(--text-secondary)]">
                    <span>{t.extra.downloadingUpdate}</span>
                    <span className="text-[var(--accent)]">%{progress.percent.toFixed(0)}</span>
                  </div>
                  <div className="w-full h-2 rounded-full bg-white/[0.07] overflow-hidden">
                    <div
                      className="h-full bg-[var(--accent)] transition-all"
                      style={{ width: `${Math.min(100, progress.percent)}%` }}
                    />
                  </div>
                </div>
              )}

              {boot.fmRunning ? (
                <div className="rounded-xl bg-amber-500/15 border border-amber-400/35 px-4 py-3 text-xs font-semibold text-amber-200">
                  {t.updateBanner.fmRunningSafe}
                </div>
              ) : (
                <button
                  disabled={updatingSelf}
                  onClick={async () => {
                    setUpdatingSelf(true);
                    try {
                      const msg = await api.applyLauncherUpdate(
                        updates.launcher.downloadUrl!,
                        updates.launcher.sha256
                      );
                      showToast(msg);
                    } catch (e) {
                      showToast(String(e));
                    } finally {
                      setUpdatingSelf(false);
                    }
                  }}
                  className="w-full fmredux-launch-btn py-3 rounded-full text-white text-sm font-display font-extrabold flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
                >
                  <Rocket className="w-4 h-4" />
                  {updatingSelf ? t.updateBanner.updatingBtn : t.updateBanner.updateNowBtn}
                </button>
              )}
            </div>
          </div>
        )}

      {announcementModalOpen && activeAnnouncement && (
        <div
          className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
          onClick={() => setAnnouncementModalOpen(false)}
        >
          <div
            className="w-full max-w-xl rounded-3xl bg-[#101624] border border-[var(--accent)]/40 shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-6 py-4 bg-gradient-to-r from-[var(--accent)]/20 via-[#151B2B] to-[#101624] border-b border-white/[0.08] flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-[var(--accent)] text-white font-label text-[10px] font-extrabold uppercase tracking-wider shrink-0">
                  <Megaphone className="w-3 h-3" />
                  {lang === "tr" ? "DUYURU" : "ANNOUNCEMENT"}
                </span>
                <span className="text-[11px] font-semibold text-[var(--text-muted)]">
                  {activeAnnouncement.publishedAt}
                </span>
              </div>
              <button
                onClick={() => setAnnouncementModalOpen(false)}
                className="p-1.5 rounded-full text-[var(--text-muted)] hover:text-white hover:bg-white/10 transition cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="px-6 py-5 space-y-4">
              <h3 className="font-display font-black text-xl text-white leading-snug">
                {activeAnnouncement.title}
              </h3>
              <div className="text-sm text-[var(--text-secondary)] leading-relaxed whitespace-pre-line">
                {activeAnnouncement.body || activeAnnouncement.summary}
              </div>
            </div>
            <div className="px-6 py-4 bg-white/[0.02] border-t border-white/[0.06] flex items-center justify-between gap-3">
              <button
                onClick={() => {
                  void api.openExternal(
                    `https://fmredux.com/haberler/${activeAnnouncement.slug}`
                  );
                }}
                className="text-xs font-semibold text-[var(--text-secondary)] hover:text-white transition cursor-pointer"
              >
                fmredux.com ↗
              </button>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => dismissAnnouncement(activeAnnouncement.slug)}
                  className="px-4 py-2 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-xs font-bold text-white transition cursor-pointer"
                >
                  {lang === "tr" ? "Bir Daha Gösterme" : "Don't Show Again"}
                </button>
                <button
                  onClick={() => setAnnouncementModalOpen(false)}
                  className="fmredux-launch-btn px-5 py-2 rounded-full text-white text-xs font-display font-bold cursor-pointer"
                >
                  {lang === "tr" ? "Tamam" : "Got It"}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {toast && (
        <div className="fixed bottom-12 right-5 z-50 max-w-lg px-4 py-3 rounded-xl bg-[var(--bg-surface-elevated)] border border-[var(--accent)] text-xs font-semibold text-[var(--text-primary)] shadow-2xl flex items-start gap-3 leading-relaxed">
          <span className="flex-1">{toast}</span>
          <button
            onClick={() => setToast(null)}
            className="p-0.5 rounded-full text-[var(--text-muted)] hover:text-white hover:bg-white/10 transition shrink-0 cursor-pointer"
            aria-label="Kapat"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}

export default App;
