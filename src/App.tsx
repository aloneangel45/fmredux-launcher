import { useEffect, useMemo, useRef, useState } from "react";
import { APP_VERSION, api } from "./lib/tauri";
import { getTranslation, isRtlLanguage, normalizeLanguage } from "./i18n";
import { localizeCatalogItem, localizeNewsItem } from "./i18n/catalog";
import type {
  AuthSessionStatus,
  BootstrapResponse,
  CatalogItem,
  DownloadProgress,
  LanguageCode,
  NavTab,
  NewsItem,
  UpdateReport,
} from "./types";
import { AuthGateView } from "./components/AuthGateView";
import { SteamTopBar } from "./components/SteamTopBar";
import { SteamFooterBar } from "./components/SteamFooterBar";
import { SteamLibraryView } from "./components/SteamLibraryView";
import { SteamStoreView } from "./components/SteamStoreView";
import { DownloadsView } from "./components/DownloadsView";
import { ProfilesView } from "./components/ProfilesView";
import { CommunityView } from "./components/CommunityView";
import { SettingsView } from "./components/SettingsView";
import { DllSecurityModal } from "./components/DllSecurityModal";
import { OnboardingModal } from "./components/OnboardingModal";
import { DiagnosticsModal } from "./components/DiagnosticsModal";
import { AboutLegalModal } from "./components/AboutLegalModal";
import { BugReportModal } from "./components/BugReportModal";
import { WhatsNewModal } from "./components/WhatsNewModal";
import { Megaphone, Rocket, UploadCloud, X } from "lucide-react";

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
  const installQueueRef = useRef<CatalogItem[]>([]);
  const installBusyRef = useRef(false);
  const activeInstallIdRef = useRef<string | null>(null);
  const tabRef = useRef<NavTab>("library");

  const [diagOpen, setDiagOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [bugOpen, setBugOpen] = useState(false);
  const [whatsNewOpen, setWhatsNewOpen] = useState<{ open: boolean; justUpdated: boolean }>({
    open: false,
    justUpdated: false,
  });
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [dismissedAnnouncementSlug, setDismissedAnnouncementSlug] = useState<string>(() => {
    try {
      return window.localStorage.getItem("fmredux_dismissed_announcement") ?? "";
    } catch {
      return "";
    }
  });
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

  const refreshUpdates = async () => {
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
    refreshUpdates();

    let unlisten: (() => void) | undefined;
    api.listenDownloadProgress((ev) => setProgress(ev)).then((fn) => {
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
    if (!auth?.authenticated) return;
    api.getCatalog().then(setRawCatalog).catch(() => {});
    void refreshUpdates();
  }, [auth?.authenticated, auth?.user?.role, boot?.state.settings.betaChannelEnabled]);

  useEffect(() => {
    if (
      auth?.authenticated &&
      boot?.state.settings.onboardingCompleted &&
      boot.state.settings.lastSeenVersion !== APP_VERSION
    ) {
      setWhatsNewOpen({ open: true, justUpdated: true });
    }
  }, [
    auth?.authenticated,
    boot?.state.settings.onboardingCompleted,
    boot?.state.settings.lastSeenVersion,
  ]);

  const catalog = useMemo(
    () => rawCatalog.map((item) => localizeCatalogItem(item, lang)),
    [rawCatalog, lang]
  );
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
    `Screen: ${auth.authenticated ? tab : "authGate"}`,
    `FMRunning: ${boot.fmRunning}`,
    `BepInEx: ${boot.bepinex.installed} (conflict=${boot.bepinex.proxyConflict})`,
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
          onAuthenticated={(status) => {
            setAuth(status);
            if (status.user) {
              showToast(
                status.user.emailVerified
                  ? t.auth.welcomeToast(status.user.displayName)
                  : t.auth.welcomeVerifyToast(status.user.displayName)
              );
            }
          }}
        />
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
          } else if (target.downloadUrl) {
            const updated = await api.installRemoteMod(target.id, target.downloadUrl, target.sha256);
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
          const nextIsUpdate = Boolean(
            boot?.state.installedMods.some((m) => m.id === nextItem.id)
          );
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
          deltaPatches: updateEntry?.deltaPatches,
        }
      : {
          id: modId,
          slug: modId,
          name: updateEntry?.name ?? installedMod?.name ?? modId,
          summary: "",
          author: installedMod?.author ?? "FMRedux",
          version: updateEntry?.latestVersion ?? installedMod?.activeVersion ?? "1.0.0",
          category: installedMod?.category ?? "plugin",
          gameTarget: "FM27",
          executesCode: false,
          trust: "verified",
          sizeBytes: updateEntry?.sizeBytes ?? 0,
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

  const handleToggleMod = async (modId: string, enabled: boolean) => {
    try {
      const { queued, autoDisabledMod, boot: nextBoot } = await api.toggleMod(modId, enabled);
      setBoot(nextBoot);
      if (autoDisabledMod) {
        showToast(t.extra.conflictAutoDisabled(autoDisabledMod));
      } else if (queued) showToast(t.toasts.queuedAction);
      else showToast(enabled ? t.toasts.modEnabled : t.toasts.modDisabled);
    } catch (e) {
      showToast(String(e));
    }
  };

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
        offlineCached={auth.offlineCached}
        onRefreshAuth={() => void refreshAuthSession(true)}
        onLogout={handleLogout}
        onSelectLang={selectLanguage}
        onOpenDiagnostics={() => setDiagOpen(true)}
        onOpenBugReport={() => setBugOpen(true)}
        onOpenWhatsNew={() => setWhatsNewOpen({ open: true, justUpdated: false })}
        onOpenAbout={() => setAboutOpen(true)}
        onCheckUpdates={async () => {
          await refreshUpdates();
          navigate("downloads");
          showToast(t.toasts.updatesChecked);
        }}
        onAddLocalZip={() => handleAddLocal(false)}
        onAddLocalFolder={() => handleAddLocal(true)}
        onRollback={handleRollback}
        onBackupSaves={handleBackupSaves}
        gameDir={boot.state.gameDir}
        libraryDir={boot.state.libraryDir}
      />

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
            boot={boot}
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
            onToggleExternalMod={async (kind, targets, displayName, enable) => {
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
              }
            }}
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
            onToast={showToast}
          />
        )}

        {tab === "store" && (
          <SteamStoreView
            t={t}
            boot={boot}
            catalog={catalog}
            user={auth.user}
            activeInstallId={busyId}
            queuedIds={installQueue.map((q) => q.id)}
            progress={progress}
            onInstallItem={handleInstallCatalogItem}
            onRemoveQueued={removeFromInstallQueue}
            onOpenInLibrary={(modId) => {
              setSelectedModId(modId);
              navigate("library");
            }}
            onToast={showToast}
          />
        )}

        {tab === "downloads" && (
          <DownloadsView
            t={t}
            boot={boot}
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
        )}

        {tab === "profiles" && (
          <ProfilesView
            t={t}
            boot={boot}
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
        )}

        {tab === "community" && (
          <CommunityView t={t} news={news} user={auth.user} onToast={showToast} />
        )}

        {tab === "settings" && (
          <SettingsView
            t={t}
            boot={boot}
            user={auth.user}
            offlineCached={auth.offlineCached}
            onRefreshAuth={() => void refreshAuthSession(true)}
            onLogout={handleLogout}
            onUpdateBoot={setBoot}
            onToast={showToast}
          />
        )}
      </div>

      <SteamFooterBar
        t={t}
        fmRunning={boot.fmRunning}
        pendingCount={boot.state.pendingQueue.length}
        queuedCount={installQueue.length}
        progress={progress}
        updates={updates}
        activeTab={tab}
        onSelectTab={navigate}
        onAddLocalZip={() => handleAddLocal(false)}
        onAddLocalFolder={() => handleAddLocal(true)}
        onOpenBugReport={() => setBugOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
      />

      {diagOpen && (
        <DiagnosticsModal
          t={t}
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

      {aboutOpen && <AboutLegalModal t={t} onClose={() => setAboutOpen(false)} />}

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
