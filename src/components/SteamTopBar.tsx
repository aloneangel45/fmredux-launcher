import React, { useState, useRef, useEffect } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Bell,
  Bug,
  ChevronDown,
  Crown,
  ExternalLink,
  KeyRound,
  Keyboard,
  LogOut,
  Menu,
  Minus,
  RefreshCw,
  Settings,
  Square,
  User,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type {
  AuthUser,
  BepInExStatus,
  LanguageCode,
  NavTab,
  UpdateReport,
  UserEntitlements,
} from "../types";
import type { Translation } from "../i18n/tr";
import { LanguageDropdown } from "./LanguageDropdown";
import { SHOPIER_STORE_URL, planTierLabel } from "../lib/platform";

const GO_PRO_LABEL: Record<LanguageCode, string> = {
  tr: "Pro'lu Olmak İster misin?",
  en: "Want to Go Pro?",
  de: "Pro werden?",
  fr: "Passer à Pro ?",
  es: "¿Quieres ser Pro?",
  pt: "Quer ser Pro?",
  it: "Vuoi passare a Pro?",
  pl: "Chcesz przejść na Pro?",
  ar: "هل تريد الترقية إلى Pro؟",
  id: "Mau Jadi Pro?",
  ja: "Proになりませんか？",
};

interface SteamTopBarProps {
  t: Translation;
  lang: LanguageCode;
  activeTab: NavTab;
  canGoBack: boolean;
  canGoForward: boolean;
  onBack: () => void;
  onForward: () => void;
  onSelectTab: (tab: NavTab) => void;
  bepinex: BepInExStatus;
  updates: UpdateReport | null;
  pendingCount: number;
  user: AuthUser;
  entitlements?: UserEntitlements | null;
  offlineCached: boolean;
  onRefreshAuth: () => void;
  onOpenRedeem?: () => void;
  onOpenProPlans?: () => void;
  onLogout: () => void;
  onSelectLang: (next: LanguageCode) => void;
  onOpenDiagnostics: () => void;
  onOpenHotkeys?: () => void;
  onOpenBugReport: () => void;
  onOpenWhatsNew: () => void;
  onOpenAbout: () => void;
  onCheckUpdates: () => void;
  onAddLocalZip: () => void;
  onAddLocalFolder: () => void;
  onRollback: () => void;
  onBackupSaves: () => void;
  onToast?: (msg: string) => void;
  gameDir: string;
  libraryDir: string;
}

export const SteamTopBar: React.FC<SteamTopBarProps> = ({
  t,
  lang,
  activeTab,
  canGoBack,
  canGoForward,
  onBack,
  onForward,
  onSelectTab,
  bepinex,
  updates,
  pendingCount,
  user,
  entitlements,
  offlineCached,
  onRefreshAuth,
  onOpenRedeem,
  onOpenProPlans,
  onLogout,
  onSelectLang,
  onOpenDiagnostics,
  onOpenHotkeys,
  onOpenBugReport,
  onOpenWhatsNew,
  onOpenAbout,
  onCheckUpdates,
  onAddLocalZip,
  onAddLocalFolder,
  onRollback,
  onBackupSaves,
  onToast,
  gameDir,
  libraryDir,
}) => {
  const [menuOpen, setMenuOpen] = useState(false);
  const [notifOpen, setNotifOpen] = useState(false);
  const [accountOpen, setAccountOpen] = useState(false);
  const barRef = useRef<HTMLDivElement>(null);

  const updateTotal =
    (updates?.launcher.hasUpdate ? 1 : 0) + (updates?.modUpdates.length ?? 0);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (barRef.current && !barRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
        setNotifOpen(false);
        setAccountOpen(false);
      }
    };
    document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, []);

  const primaryTabs: Array<{ id: NavTab; label: string }> = [
    { id: "library", label: t.nav.library },
    { id: "store", label: t.nav.store },
    { id: "profiles", label: t.nav.profiles },
    { id: "community", label: t.nav.community },
  ];

  const closeAnd = (fn: () => void) => {
    setMenuOpen(false);
    fn();
  };

  return (
    <header
      ref={barRef}
      onMouseDown={(e) => {
        if ((e.target as HTMLElement).closest("button, input, select")) return;
        api.windowControls.startDrag();
      }}
      className="h-14 shrink-0 flex items-center justify-between px-4 bg-[var(--bg-header)] border-b border-[var(--border-subtle)] select-none z-40"
    >
      {/* Left: Brand Lockup + Menu + History + Nav Tabs */}
      <div className="flex items-center gap-4">
        <div className="flex items-center gap-2.5">
          <img
            src="/brand/wordmark-dark.svg"
            alt="FMREDUX"
            className="h-5 w-auto object-contain pointer-events-none"
          />

          <div className="relative">
            <button
              onClick={() => setMenuOpen(!menuOpen)}
              className="px-2.5 py-1.5 rounded-full bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[11px] font-bold text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 transition cursor-pointer"
            >
              <Menu className="w-3.5 h-3.5 text-[var(--accent)]" />
              <ChevronDown className="w-3 h-3 opacity-60" />
            </button>

            {menuOpen && (
              <div className="absolute left-0 top-full mt-2 w-60 rounded-2xl bg-[#111726]/95 backdrop-blur-xl border border-white/10 shadow-2xl p-1.5 z-50 text-xs">
                <button
                  onClick={() => closeAnd(onCheckUpdates)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.checkUpdates}
                </button>
                <button
                  onClick={() => closeAnd(onOpenDiagnostics)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.healthDoctor}
                </button>
                {onOpenHotkeys && (
                  <button
                    onClick={() => closeAnd(onOpenHotkeys)}
                    className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white flex items-center gap-2 transition cursor-pointer"
                  >
                    <Keyboard className="w-3.5 h-3.5" />
                    <span>{lang === "tr" ? "Oyun İçi Kısayollar" : "In-Game Hotkeys"}</span>
                  </button>
                )}
                <button
                  onClick={() => closeAnd(onOpenBugReport)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white flex items-center gap-2 transition cursor-pointer"
                >
                  <Bug className="w-3.5 h-3.5" /> {t.bugReport.btnLabel}
                </button>
                <div className="my-1.5 border-t border-white/[0.06]" />
                <button
                  onClick={() => closeAnd(onAddLocalZip)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.addLocalZip}
                </button>
                <button
                  onClick={() => closeAnd(onAddLocalFolder)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.addLocalFolder}
                </button>
                <button
                  onClick={() => closeAnd(onRollback)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.rollback}
                </button>
                <button
                  onClick={() => closeAnd(onBackupSaves)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.backupSaves}
                </button>
                <div className="my-1.5 border-t border-white/[0.06]" />
                <button
                  onClick={() =>
                    closeAnd(async () => {
                      try {
                        await api.openFolder(libraryDir);
                      } catch (e) {
                        onToast?.(String(e));
                      }
                    })
                  }
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.openLibraryFolder}
                </button>
                <button
                  disabled={!gameDir.trim()}
                  onClick={() =>
                    closeAnd(async () => {
                      if (!gameDir.trim()) return;
                      try {
                        await api.openFolder(gameDir);
                      } catch (e) {
                        onToast?.(String(e));
                      }
                    })
                  }
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                >
                  {t.menu.openGameFolder}
                </button>
                <button
                  onClick={() => closeAnd(onOpenWhatsNew)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.whatsNew}
                </button>
                <button
                  onClick={() => closeAnd(onOpenAbout)}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)] hover:text-white transition cursor-pointer"
                >
                  {t.menu.aboutLegal}
                </button>
                <div className="my-1.5 border-t border-white/[0.06]" />
                <button
                  onClick={() => closeAnd(() => api.windowControls.close())}
                  className="w-full px-3 py-2 rounded-xl text-left text-red-400 hover:bg-red-500 hover:text-white transition cursor-pointer"
                >
                  {t.menu.exit}
                </button>
              </div>
            )}
          </div>
        </div>

        <div className="h-5 w-px bg-[var(--border-subtle)]" />

        <div className="flex items-center gap-1">
          <button
            onClick={onBack}
            disabled={!canGoBack}
            className="p-2 rounded-full bg-white/[0.03] hover:bg-white/[0.08] disabled:opacity-30 text-[var(--text-secondary)] transition cursor-pointer"
            aria-label={t.topbar.backLabel}
          >
            <ArrowLeft className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={onForward}
            disabled={!canGoForward}
            className="p-2 rounded-full bg-white/[0.03] hover:bg-white/[0.08] disabled:opacity-30 text-[var(--text-secondary)] transition cursor-pointer"
            aria-label={t.topbar.forwardLabel}
          >
            <ArrowRight className="w-3.5 h-3.5" />
          </button>
        </div>

        <nav className="flex items-center gap-1 xl:gap-1.5">
          {primaryTabs.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                className={`relative px-2.5 xl:px-4 py-1.5 rounded-full font-display font-bold text-[11px] xl:text-xs tracking-wide whitespace-nowrap transition cursor-pointer ${
                  active
                    ? "bg-[var(--accent)] text-white shadow-[0_8px_20px_-6px_var(--accent-glow)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-white/[0.06]"
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Right: PRO + Account + Notifications + Settings + Lang + Window */}
      <div className="flex items-center gap-1.5">
        {onOpenProPlans && (
          <button
            type="button"
            onClick={onOpenProPlans}
            className={`px-3 py-1.5 rounded-full text-[11px] font-display font-extrabold flex items-center gap-1.5 whitespace-nowrap shrink-0 border transition cursor-pointer ${
              entitlements && entitlements.planTier !== "free"
                ? "bg-emerald-500/15 hover:bg-emerald-500/25 border-emerald-500/40 text-emerald-200"
                : "bg-[var(--accent)]/18 hover:bg-[var(--accent)] border-[var(--accent)]/55 text-white"
            }`}
          >
            <Crown className="w-3.5 h-3.5 shrink-0" />
            <span className="hidden xl:inline">
              {entitlements && entitlements.planTier !== "free"
                ? planTierLabel(entitlements.planTier, lang === "tr")
                : GO_PRO_LABEL[lang] ?? GO_PRO_LABEL.en}
            </span>
            <span className="xl:hidden">
              {entitlements && entitlements.planTier !== "free"
                ? planTierLabel(entitlements.planTier, lang === "tr")
                : "PRO"}
            </span>
          </button>
        )}

        {/* Account Pill */}
        <div className="relative">
          <button
            onClick={() => {
              const nextOpen = !accountOpen;
              setAccountOpen(nextOpen);
              if (nextOpen) {
                onRefreshAuth();
              }
            }}
            className="px-3 py-1.5 rounded-full bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[11px] font-bold text-white flex items-center gap-1.5 transition cursor-pointer"
          >
            <span className="w-2 h-2 rounded-full bg-emerald-400 shrink-0" />
            <span className="max-w-[78px] xl:max-w-[110px] truncate">{user.displayName}</span>
            <ChevronDown className="w-3 h-3 opacity-60" />
          </button>
          {accountOpen && (
            <div className="absolute right-0 top-full mt-2 w-60 rounded-2xl bg-[#111726]/95 backdrop-blur-xl border border-white/10 shadow-2xl p-2 space-y-1 z-50 text-xs">
              <div className="px-3 py-2 border-b border-white/[0.06] space-y-1">
                <div className="font-bold text-white truncate flex items-center gap-1.5">
                  <User className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                  <span className="truncate">{user.displayName}</span>
                </div>
                {(entitlements?.planTier && entitlements.planTier !== "free") ||
                user.role === "tester" ||
                user.role === "admin" ? (
                  <div className="flex flex-wrap items-center gap-1 pt-0.5">
                    {entitlements && entitlements.planTier !== "free" && (
                      <span
                        className={`px-1.5 py-0.5 rounded border text-[9px] font-extrabold uppercase tracking-wider ${
                          entitlements.planTier === "vip"
                            ? "bg-amber-500/20 border-amber-400/50 text-amber-200"
                            : entitlements.planTier === "pro"
                              ? "bg-[var(--accent)]/25 border-[var(--accent)]/55 text-white"
                              : "bg-sky-500/20 border-sky-400/45 text-sky-200"
                        }`}
                      >
                        {planTierLabel(entitlements.planTier, lang === "tr")}
                      </span>
                    )}
                    {(user.role === "tester" || user.role === "admin") && (
                      <span className="px-1.5 py-0.5 rounded bg-violet-500/25 border border-violet-400/40 text-[9px] font-extrabold uppercase tracking-wider text-violet-200">
                        {user.role === "admin" ? "ADMIN" : "TESTER"}
                      </span>
                    )}
                  </div>
                ) : null}
                <div className="text-[11px] text-[var(--text-muted)] truncate">{user.email}</div>
                <div className="text-[10px] text-emerald-400 font-semibold">
                  {offlineCached ? t.auth.offlineBadge : t.auth.connectedBadge}
                </div>
                {user.emailVerified ? (
                  <div className="text-[10px] text-emerald-300/90 font-semibold pt-0.5">
                    ✓ {t.auth.emailVerifiedBadge}
                  </div>
                ) : (
                  <div className="pt-1 space-y-1">
                    <div className="text-[10px] text-amber-300 font-semibold">
                      {t.auth.emailVerifyPending}
                    </div>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onRefreshAuth();
                      }}
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-[10px] font-bold text-amber-200 transition cursor-pointer"
                    >
                      <RefreshCw className="w-2.5 h-2.5" /> {t.auth.emailRefreshBtn}
                    </button>
                  </div>
                )}
              </div>
              {onOpenRedeem && (
                <button
                  onClick={() => {
                    setAccountOpen(false);
                    onOpenRedeem();
                  }}
                  className="w-full px-3 py-2 rounded-xl text-left hover:bg-[var(--accent)]/20 text-white flex items-center gap-2 transition cursor-pointer font-semibold"
                >
                  <KeyRound className="w-3.5 h-3.5 text-[var(--accent)]" />
                  <span>{lang === "tr" ? "Kod Aktive Et" : "Redeem Code"}</span>
                </button>
              )}
              <button
                onClick={() => {
                  setAccountOpen(false);
                  if (onOpenProPlans) {
                    onOpenProPlans();
                  } else {
                    api.openExternal(SHOPIER_STORE_URL).catch(() => {});
                  }
                }}
                className="w-full px-3 py-2 rounded-xl text-left hover:bg-white/[0.06] flex items-center justify-between transition cursor-pointer"
              >
                <span>{lang === "tr" ? "FMRedux Pro Planları" : "FMRedux Pro Plans"}</span>
                <ExternalLink className="w-3 h-3 text-[var(--text-muted)]" />
              </button>
              <button
                onClick={() => {
                  setAccountOpen(false);
                  api.openExternal("https://fmredux.com/hesap").catch(() => {});
                }}
                className="w-full px-3 py-2 rounded-xl text-left hover:bg-white/[0.06] flex items-center justify-between transition cursor-pointer"
              >
                <span>{t.auth.myProfileWeb}</span>
                <ExternalLink className="w-3 h-3 text-[var(--text-muted)]" />
              </button>
              <button
                onClick={() => {
                  setAccountOpen(false);
                  onLogout();
                }}
                className="w-full px-3 py-2 rounded-xl text-left text-red-400 hover:bg-red-500 hover:text-white flex items-center gap-2 transition cursor-pointer"
              >
                <LogOut className="w-3.5 h-3.5" /> {t.auth.signOut}
              </button>
            </div>
          )}
        </div>

        {/* Notifications (merged updates count + health alerts) */}
        <div className="relative">
          <button
            onClick={() => setNotifOpen(!notifOpen)}
            className={`p-2 rounded-full border relative transition cursor-pointer ${
              bepinex.proxyConflict
                ? "bg-amber-500/15 hover:bg-amber-500/25 border-amber-500/40 text-amber-300"
                : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-[var(--text-secondary)] hover:text-white"
            }`}
            aria-label={t.topbar.notifAria}
          >
            <Bell className="w-3.5 h-3.5" />
            {updateTotal > 0 ? (
              <span className="absolute -top-1 -right-1 min-w-[16px] h-4 px-1 rounded-full bg-[var(--accent)] text-white text-[9px] font-extrabold leading-4 text-center shadow">
                {updateTotal}
              </span>
            ) : (pendingCount > 0 || !bepinex.installed || bepinex.proxyConflict) ? (
              <span className="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-amber-400" />
            ) : null}
          </button>
          {notifOpen && (
            <div className="absolute right-0 top-full mt-2 w-72 rounded-2xl bg-[#111726]/95 backdrop-blur-xl border border-white/10 shadow-2xl p-4 space-y-2.5 z-50 text-xs">
              <div className="font-label font-extrabold uppercase tracking-wider text-[11px] text-[var(--accent)]">
                {t.topbar.notificationsTitle}
              </div>
              {bepinex.proxyConflict ? (
                <button
                  onClick={() => {
                    setNotifOpen(false);
                    onOpenDiagnostics();
                  }}
                  className="w-full text-left px-2.5 py-1.5 rounded-xl bg-red-500/15 hover:bg-red-500/25 border border-red-500/35 text-red-200 font-semibold transition cursor-pointer"
                >
                  • {t.bepinexConflict}
                </button>
              ) : !bepinex.installed ? (
                <button
                  onClick={() => {
                    setNotifOpen(false);
                    onOpenDiagnostics();
                  }}
                  className="w-full text-left px-2.5 py-1.5 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-amber-200 font-semibold transition cursor-pointer"
                >
                  • {t.bepinexMissing}
                </button>
              ) : (
                <div className="text-[var(--text-secondary)]">• {t.bepinexReady}</div>
              )}
              {pendingCount > 0 && (
                <button
                  onClick={() => {
                    setNotifOpen(false);
                    onSelectTab("downloads");
                  }}
                  className="w-full text-left px-2.5 py-1.5 rounded-xl bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 font-semibold transition cursor-pointer"
                >
                  • {t.pendingCount(pendingCount)}
                </button>
              )}
              {updateTotal > 0 ? (
                <button
                  onClick={() => {
                    setNotifOpen(false);
                    onSelectTab("downloads");
                  }}
                  className="w-full py-2 rounded-full bg-[var(--accent)] text-white font-bold cursor-pointer"
                >
                  {t.topbar.updatesReadyBtn(updateTotal)}
                </button>
              ) : (
                <div className="text-[var(--text-muted)]">• {t.footer.allUpToDate}</div>
              )}
            </div>
          )}
        </div>

        <button
          onClick={() => onSelectTab("settings")}
          title={t.nav.settings}
          className={`p-2 rounded-full border transition cursor-pointer ${
            activeTab === "settings"
              ? "bg-[var(--accent-soft)] border-[var(--accent)]/60 text-[var(--accent)]"
              : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          }`}
        >
          <Settings className="w-3.5 h-3.5" />
        </button>

        <LanguageDropdown
          lang={lang}
          onSelectLang={onSelectLang}
          title={t.extra.chooseLanguageLabel}
        />

        <div className="w-px h-4 bg-[var(--border-subtle)] mx-1" />

        <button
          onClick={() => api.windowControls.minimize()}
          className="p-2 rounded-full hover:bg-white/[0.08] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition cursor-pointer"
          aria-label={t.topbar.minimizeAria}
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => api.windowControls.toggleMax()}
          className="p-2 rounded-full hover:bg-white/[0.08] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition cursor-pointer"
          aria-label={t.topbar.maximizeAria}
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          onClick={() => api.windowControls.close()}
          className="p-2 rounded-full hover:bg-[var(--accent)] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          aria-label={t.topbar.closeAria}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
};
