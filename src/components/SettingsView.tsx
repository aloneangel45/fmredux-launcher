import React, { useEffect, useState } from "react";
import {
  Archive,
  Camera,
  CheckCircle2,
  ExternalLink,
  FolderOpen,
  LogOut,
  RefreshCw,
  ShieldAlert,
  Sliders,
  User,
  Wrench,
} from "lucide-react";
import { api } from "../lib/tauri";
import { getMacOsGuide, isMacOS } from "../lib/platform";
import { ManagerPhotoCard } from "./ManagerPhotoCard";
import { SUPPORTED_LANGUAGES, normalizeLanguage } from "../i18n";
import type {
  AuthUser,
  AutoSaveBackupEntry,
  BootstrapResponse,
  LanguageCode,
  LauncherSettings,
} from "../types";
import type { Translation } from "../i18n/tr";

interface SettingsViewProps {
  t: Translation;
  boot: BootstrapResponse;
  user: AuthUser;
  offlineCached: boolean;
  onRefreshAuth: () => void;
  onLogout: () => void;
  onUpdateBoot: (b: BootstrapResponse) => void;
  onToast: (msg: string) => void;
}

type SettingsCategory = "general" | "manager" | "performance" | "framework";

export const SettingsView: React.FC<SettingsViewProps> = ({
  t,
  boot,
  user,
  offlineCached,
  onRefreshAuth,
  onLogout,
  onUpdateBoot,
  onToast,
}) => {
  const [section, setSection] = useState<SettingsCategory>("general");
  const [logText, setLogText] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [rnfInstalled, setRnfInstalled] = useState(false);
  const [perfProfile, setPerfProfile] = useState<"Lite" | "Standard" | "Ultra">("Standard");
  const [nihatFreq, setNihatFreq] = useState<number>(1.0);
  const [lastBackupDir, setLastBackupDir] = useState<string | null>(null);
  const [autoBackups, setAutoBackups] = useState<AutoSaveBackupEntry[]>([]);
  const [confirmRestoreId, setConfirmRestoreId] = useState<string | null>(null);

  const loadAutoBackups = async () => {
    try {
      const list = await api.listAutoSaveBackups();
      setAutoBackups(list);
    } catch {
      // ignore
    }
  };

  const loadLog = async () => {
    try {
      const txt = await api.readBepInExLog();
      setLogText(txt);
    } catch (e) {
      setLogText(String(e));
    }
  };

  useEffect(() => {
    loadLog();
    loadAutoBackups();
    api
      .getExtrasStatus()
      .then((ex) => {
        setRnfInstalled(ex.realNameFixInstalled);
        setPerfProfile(ex.performanceProfile);
        setNihatFreq(ex.nihatFreq);
      })
      .catch(() => {});
  }, [boot.state.gameDir]);

  const updatePref = async (patch: Partial<LauncherSettings>) => {
    try {
      const next: LauncherSettings = { ...boot.state.settings, ...patch };
      const updated = await api.saveSettings(next);
      onUpdateBoot(updated);
    } catch (e) {
      onToast(String(e));
    }
  };

  const safeOpenFolder = async (folderPath: string) => {
    if (!folderPath.trim()) {
      onToast(t.settings.gameMissingHint);
      return;
    }
    try {
      await api.openFolder(folderPath);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handlePickGameDir = async () => {
    const p = await api.pickFolder();
    if (!p) return;
    try {
      const updated = await api.setGameDir(p);
      onUpdateBoot(updated);
      onToast(t.settings.gameDirToast);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handlePickLibDir = async () => {
    const p = await api.pickFolder();
    if (!p) return;
    try {
      const updated = await api.setLibraryDir(p);
      onUpdateBoot(updated);
      onToast(t.settings.libDirToast);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleInstallBepInEx = async (fromZip: boolean) => {
    let zipPath: string | undefined;
    if (fromZip) {
      const picked = await api.pickModSource(false);
      if (!picked) return;
      zipPath = picked;
    }
    setBusy("bep");
    try {
      await api.installBepInEx(zipPath);
      const updated = await api.getBootstrap();
      onUpdateBoot(updated);
      onToast(t.settings.bepInstalledToast);
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleBackupSaves = async () => {
    setBusy("save");
    try {
      const res = await api.backupSaves();
      setLastBackupDir(res.backupDir);
      const mb = (res.sizeBytes / (1024 * 1024)).toFixed(1);
      onToast(t.toasts.saveBackedUp(res.count, mb));
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const navItems: Array<{ id: SettingsCategory; label: string; icon: React.ReactNode }> = [
    { id: "general", label: t.settings.tabGeneral, icon: <Sliders className="w-4 h-4" /> },
    {
      id: "manager",
      label: t.extra.managerProfile,
      icon: <Camera className="w-4 h-4" />,
    },
    { id: "performance", label: t.settings.tabPerformance, icon: <CheckCircle2 className="w-4 h-4" /> },
    { id: "framework", label: t.settings.tabFramework, icon: <Wrench className="w-4 h-4" /> },
  ];

  return (
    <div className="h-full flex min-h-0">
      {/* Left Settings Rail */}
      <aside className="w-[240px] shrink-0 bg-[var(--bg-rail)] border-r border-white/[0.06] p-4 space-y-1">
        <div className="px-3 pb-3 font-display font-extrabold text-xs tracking-wider uppercase text-[var(--text-muted)]">
          {t.settings.title}
        </div>
        {navItems.map((item) => {
          const active = section === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setSection(item.id)}
              className={`w-full flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-xs font-semibold transition cursor-pointer ${
                active
                  ? "bg-white/[0.08] text-white"
                  : "text-[var(--text-secondary)] hover:text-white hover:bg-white/[0.04]"
              }`}
            >
              <span className={active ? "text-[var(--accent)]" : "text-[var(--text-muted)]"}>
                {item.icon}
              </span>
              {item.label}
            </button>
          );
        })}
      </aside>

      {/* Right Settings Canvas */}
      <main className="flex-1 overflow-y-auto bg-[var(--bg-page)] stadium-ambient px-10 py-8">
        <div className="max-w-3xl space-y-10 pb-12">
          {section === "manager" && (
            <ManagerPhotoCard
              lang={normalizeLanguage(boot.state.settings.language)}
              gameDir={boot.state.gameDir}
              onToast={onToast}
            />
          )}

          {section === "general" && (
            <>
              {/* Account Card */}
              <section>
                <div className="pb-3 border-b border-white/[0.07]">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.accountTitle}
                  </h2>
                </div>
                <div className="py-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                  <div className="flex items-center gap-3.5">
                    <div className="w-11 h-11 rounded-2xl bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center shrink-0">
                      <User className="w-5 h-5" />
                    </div>
                    <div>
                      <div className="text-sm font-bold text-white flex items-center gap-2 flex-wrap">
                        {user.displayName}
                        <span className="px-2.5 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 text-[10px] font-bold">
                          {offlineCached ? t.auth.offlineBadge : t.auth.connectedBadge}
                        </span>
                        {user.emailVerified ? (
                          <span className="px-2.5 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 text-[10px] font-bold">
                            ✓ {t.auth.emailVerifiedBadge}
                          </span>
                        ) : (
                          <button
                            onClick={onRefreshAuth}
                            className="px-2.5 py-0.5 rounded-full bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-amber-300 text-[10px] font-bold inline-flex items-center gap-1 transition cursor-pointer"
                          >
                            <RefreshCw className="w-2.5 h-2.5" /> {t.auth.emailRefreshBtn}
                          </button>
                        )}
                      </div>
                      <div className="text-xs text-[var(--text-muted)] mt-0.5">{user.email}</div>
                      {!user.emailVerified && (
                        <div className="text-[11px] text-amber-300 mt-1">{t.auth.emailVerifyPending}</div>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      onClick={() => api.openExternal("https://fmredux.com/hesap").catch(() => {})}
                      className="px-3.5 py-2 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                    >
                      <ExternalLink className="w-3.5 h-3.5" /> {t.auth.myProfileWeb}
                    </button>
                    <button
                      onClick={onLogout}
                      className="px-3.5 py-2 rounded-full bg-red-500/15 hover:bg-red-500 border border-red-500/30 text-red-300 hover:text-white text-xs font-bold flex items-center gap-1.5 transition cursor-pointer"
                    >
                      <LogOut className="w-3.5 h-3.5" /> {t.auth.signOut}
                    </button>
                  </div>
                </div>
              </section>

              {/* Language */}
              <section>
                <div className="pb-3 border-b border-white/[0.07]">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.prefsTitle}
                  </h2>
                </div>
                <div className="py-4 space-y-3">
                  <div>
                    <div className="text-sm font-semibold text-white">{t.settings.language}</div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {t.settings.languageDesc}
                    </div>
                  </div>
                  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-2">
                    {SUPPORTED_LANGUAGES.map((item) => {
                      const active = normalizeLanguage(boot.state.settings.language) === item.code;
                      return (
                        <button
                          key={item.code}
                          type="button"
                          onClick={() => updatePref({ language: item.code as LanguageCode })}
                          className={`px-3 py-2.5 rounded-xl border text-left transition cursor-pointer flex items-center justify-between gap-2 ${
                            active
                              ? "bg-[var(--accent)]/15 border-[var(--accent)] text-white"
                              : "bg-white/[0.03] hover:bg-white/[0.07] border-white/[0.08] text-[var(--text-secondary)] hover:text-white"
                          }`}
                        >
                          <span className="text-xs font-semibold truncate">{item.nativeName}</span>
                          <span
                            className={`text-[10px] font-label font-extrabold tracking-wider shrink-0 ${
                              active ? "text-[var(--accent)]" : "text-[var(--text-muted)]"
                            }`}
                          >
                            {item.shortCode}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </section>

              {/* Paths */}
              <section>
                <div className="pb-3 border-b border-white/[0.07]">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.pathsTitle}
                  </h2>
                </div>
                <div className="divide-y divide-white/[0.05]">
                  <div className="py-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-semibold text-white">Football Manager 27</div>
                      <div className="text-xs text-[var(--text-muted)] mt-0.5 truncate">
                        {boot.state.gameDir || t.settings.gameMissingHint}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        onClick={handlePickGameDir}
                        className="px-4 py-2 rounded-full text-xs font-semibold bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] transition cursor-pointer"
                      >
                        {t.settings.changeBtn}
                      </button>
                      <button
                        disabled={!boot.state.gameDir.trim()}
                        onClick={() => safeOpenFolder(boot.state.gameDir)}
                        className="p-2 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] disabled:opacity-40 transition cursor-pointer"
                        title={t.settings.openBtn}
                      >
                        <FolderOpen className="w-4 h-4" />
                      </button>
                    </div>
                  </div>

                  <div className="py-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-semibold text-white">FMReduxLibrary</div>
                      <div className="text-xs text-[var(--text-muted)] mt-0.5 truncate">
                        {boot.state.libraryDir}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        onClick={handlePickLibDir}
                        className="px-4 py-2 rounded-full text-xs font-semibold bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] transition cursor-pointer"
                      >
                        {t.settings.changeBtn}
                      </button>
                      <button
                        onClick={() => safeOpenFolder(boot.state.libraryDir)}
                        className="p-2 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] transition cursor-pointer"
                        title={t.settings.openBtn}
                      >
                        <FolderOpen className="w-4 h-4" />
                      </button>
                    </div>
                  </div>
                </div>
              </section>

              {/* Multi-FM Shared Graphics Section (0 MB · 1ms NTFS Junction) */}
              <section>
                <div className="pb-3 border-b border-white/[0.07] flex items-center justify-between gap-3">
                  <div>
                    <h2 className="font-display font-extrabold text-lg text-white">
                      {boot.state.settings.language === "en"
                        ? "Multi-FM Graphics Sharing (0 MB · 1ms)"
                        : "Çoklu FM Grafik Paylaşımı (0 MB · 1ms)"}
                    </h2>
                    <p className="text-xs text-[var(--text-muted)] mt-0.5">
                      {boot.state.settings.language === "en"
                        ? "Share installed Faces, Logos, 2D Kits & Trophies with FM24/FM23/FM22 instantly without extra disk usage."
                        : "Kurulu Yüz, Logo, 2D Forma ve Kupa paketlerini ekstra alan kaplamadan tek tıkla FM24 / FM23 / FM22'ye bağla."}
                    </p>
                  </div>
                  <button
                    disabled={busy === "custom-fm"}
                    onClick={async () => {
                      const picked = await api.pickFolder();
                      if (!picked) return;
                      const guess = picked.split(/[\\/]/).filter(Boolean).pop() || "FM Özel";
                      setBusy("custom-fm");
                      try {
                        const next = await api.addCustomFmTarget(guess, picked);
                        onUpdateBoot(next);
                        onToast(`FM hedef klasörü eklendi: ${guess}`);
                      } catch (e) {
                        onToast(String(e));
                      } finally {
                        setBusy(null);
                      }
                    }}
                    className="px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-xs font-semibold text-white shrink-0 cursor-pointer"
                  >
                    + {boot.state.settings.language === "en" ? "Add FM Folder" : "Özel FM Klasörü"}
                  </button>
                </div>

                <div className="divide-y divide-white/[0.05] mt-2">
                  {(boot.state.fmTargets ?? []).map((ft) => (
                    <div
                      key={ft.id}
                      className="py-3.5 flex flex-wrap items-center justify-between gap-3"
                    >
                      <div className="min-w-0">
                        <div className="text-sm font-bold text-white flex items-center gap-2">
                          <span>{ft.label}</span>
                          <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 text-[10px] font-bold">
                            {boot.state.settings.language === "en" ? "Detected" : "Algılandı"}
                          </span>
                        </div>
                        <div className="text-[11px] text-[var(--text-muted)] truncate max-w-md mt-0.5">
                          {ft.docsDir}
                        </div>
                      </div>
                      {ft.id !== "fm27" ? (
                        <button
                          disabled={boot.fmRunning || busy === `sync-${ft.id}`}
                          onClick={async () => {
                            setBusy(`sync-${ft.id}`);
                            try {
                              const { count, boot: next } = await api.syncAllGraphicsToTarget(ft.id);
                              onUpdateBoot(next);
                              onToast(
                                count > 0
                                  ? `${count} grafik paketi ${ft.label} klasörüne bağlandı (0 MB ekstra alan)!`
                                  : "Henüz kurulu çoklu FM grafik paketi yok."
                              );
                            } catch (e) {
                              onToast(String(e));
                            } finally {
                              setBusy(null);
                            }
                          }}
                          className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-display font-bold disabled:opacity-45 cursor-pointer"
                        >
                          {boot.state.settings.language === "en"
                            ? `Link All Graphics to ${ft.label}`
                            : `Tüm FM27 Grafiklerini ${ft.label} Klasörüne Bağla`}
                        </button>
                      ) : (
                        <span className="text-xs font-semibold text-emerald-400">
                          {boot.state.settings.language === "en" ? "Primary Game" : "Ana Oyun"}
                        </span>
                      )}
                    </div>
                  ))}
                </div>
              </section>
            </>
          )}

          {section === "performance" && (
            <section className="space-y-6">
              <div className="pb-3 border-b border-white/[0.07]">
                <h2 className="font-display font-extrabold text-lg text-white">
                  {t.settings.perfTitle}
                </h2>
                <p className="text-xs text-[var(--text-muted)] mt-1">{t.settings.perfDesc}</p>
              </div>

              <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] space-y-3">
                <div>
                  <div className="text-sm font-bold text-white">{t.settings.perfProfileTitle}</div>
                  <div className="text-xs text-[var(--text-muted)] mt-0.5">{t.settings.perfProfileDesc}</div>
                </div>
                <div className="flex flex-wrap gap-2">
                  {(["Lite", "Standard", "Ultra"] as const).map((p) => {
                    const active = perfProfile === p;
                    return (
                      <button
                        key={p}
                        disabled={busy === "perf"}
                        onClick={async () => {
                          setBusy("perf");
                          try {
                            const msg = await api.applyPerformanceProfile(p);
                            setPerfProfile(p);
                            onToast(msg);
                          } catch (e) {
                            onToast(String(e));
                          } finally {
                            setBusy(null);
                          }
                        }}
                        className={`px-4 py-2 rounded-xl text-white text-xs font-bold transition cursor-pointer ${
                          active
                            ? "bg-[var(--accent)] shadow-[0_8px_20px_-6px_var(--accent-glow)]"
                            : "bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08]"
                        }`}
                      >
                        {p === "Lite"
                          ? t.settings.perfLite
                          : p === "Standard"
                            ? t.settings.perfStandard
                            : t.settings.perfUltra}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] space-y-3">
                <div>
                  <div className="text-sm font-bold text-white">{t.settings.spikerModeTitle}</div>
                  <div className="text-xs text-[var(--text-muted)] mt-0.5">{t.settings.spikerModeDesc}</div>
                </div>
                <div className="flex flex-wrap gap-2">
                  {[
                    { label: t.settings.spikerSolo, val: 0 },
                    { label: t.settings.spikerLow, val: 0.5 },
                    { label: t.settings.spikerNormal, val: 1.0 },
                    { label: t.settings.spikerHigh, val: 2.0 },
                  ].map((opt) => {
                    const active = Math.abs(nihatFreq - opt.val) < 0.15;
                    return (
                      <button
                        key={opt.val}
                        disabled={busy === "spiker"}
                        onClick={async () => {
                          setBusy("spiker");
                          try {
                            const msg = await api.setCommentatorMode(opt.val);
                            setNihatFreq(opt.val);
                            onToast(msg);
                          } catch (e) {
                            onToast(String(e));
                          } finally {
                            setBusy(null);
                          }
                        }}
                        className={`px-4 py-2 rounded-xl text-white text-xs font-bold transition cursor-pointer ${
                          active
                            ? "bg-[var(--accent)] shadow-[0_8px_20px_-6px_var(--accent-glow)]"
                            : "bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08]"
                        }`}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] flex items-center justify-between gap-4">
                <div>
                  <div className="text-sm font-bold text-white">{t.settings.rnfTitle}</div>
                  <div className="text-xs text-[var(--text-muted)] mt-0.5">{t.settings.rnfDesc}</div>
                </div>
                <button
                  disabled={busy === "rnf"}
                  onClick={async () => {
                    setBusy("rnf");
                    try {
                      const msg = await api.toggleRealNameFix(!rnfInstalled);
                      setRnfInstalled(!rnfInstalled);
                      onToast(msg);
                    } catch (e) {
                      onToast(String(e));
                    } finally {
                      setBusy(null);
                    }
                  }}
                  className="fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-bold shrink-0 cursor-pointer"
                >
                  {rnfInstalled ? t.settings.rnfRestore : t.settings.rnfInstall}
                </button>
              </div>

              <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] space-y-3">
                <div>
                  <div className="text-sm font-bold text-white">{t.settings.gfxTitle}</div>
                  <div className="text-xs text-[var(--text-muted)] mt-0.5">{t.settings.gfxDesc}</div>
                </div>
                <div className="flex flex-wrap gap-2">
                  {(["kits", "faces", "logos"] as const).map((kind) => (
                    <button
                      key={kind}
                      disabled={busy === "gfx"}
                      onClick={async () => {
                        const picked = await api.pickModSource(false);
                        if (!picked) return;
                        setBusy("gfx");
                        try {
                          onToast(await api.installGraphicsPack(picked, kind));
                          onUpdateBoot(await api.getBootstrap());
                        } catch (e) {
                          onToast(String(e));
                        } finally {
                          setBusy(null);
                        }
                      }}
                      className="px-4 py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] text-white text-xs font-bold transition cursor-pointer"
                    >
                      {kind === "kits"
                        ? t.settings.gfxKits
                        : kind === "faces"
                          ? t.settings.gfxFaces
                          : t.settings.gfxLogos}
                    </button>
                  ))}
                </div>
              </div>
            </section>
          )}

          {section === "framework" && (
            <div className="space-y-10">
              {/* BepInEx Section */}
              <section className="space-y-4">
                <div className="pb-3 border-b border-white/[0.07] flex items-center justify-between gap-3">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.bepTitle}
                  </h2>
                  <div className="flex items-center gap-2">
                    {boot.bepinex.proxyConflict ? (
                      <button
                        disabled={busy === "bep"}
                        onClick={async () => {
                          setBusy("bep");
                          try {
                            await api.fixBepInExProxy();
                            onUpdateBoot(await api.getBootstrap());
                            onToast(t.diagnostics.fixedProxyToast);
                          } catch (e) {
                            onToast(String(e));
                          } finally {
                            setBusy(null);
                          }
                        }}
                        className="px-3 py-1 rounded-full bg-red-500/20 hover:bg-red-500/30 border border-red-500/40 text-xs font-bold text-red-300 flex items-center gap-1 cursor-pointer"
                      >
                        <ShieldAlert className="w-3.5 h-3.5" /> {t.settings.bepFixProxyBtn}
                      </button>
                    ) : boot.bepinex.doorstopOk && !boot.bepinex.doorstopEnabled ? (
                      <button
                        disabled={busy === "bep"}
                        onClick={async () => {
                          setBusy("bep");
                          try {
                            await api.enableDoorstop();
                            onUpdateBoot(await api.getBootstrap());
                            onToast(t.diagnostics.enabledDoorstopToast);
                          } catch (e) {
                            onToast(String(e));
                          } finally {
                            setBusy(null);
                          }
                        }}
                        className="px-3 py-1 rounded-full bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-xs font-bold text-amber-300 flex items-center gap-1 cursor-pointer"
                      >
                        <ShieldAlert className="w-3.5 h-3.5" /> {t.settings.bepEnableDoorstopBtn}
                      </button>
                    ) : boot.bepinex.installed ? (
                      <span className="px-3 py-1 rounded-full bg-emerald-500/15 text-xs font-bold text-emerald-400 flex items-center gap-1">
                        <CheckCircle2 className="w-3.5 h-3.5" />{" "}
                        {boot.bepinex.versionHint ?? t.settings.bepReadyBadge}
                      </span>
                    ) : boot.bepinex.coreOk && !boot.bepinex.dotnetOk ? (
                      <span className="px-3 py-1 rounded-full bg-amber-500/15 text-xs font-bold text-amber-300 flex items-center gap-1">
                        <ShieldAlert className="w-3.5 h-3.5" /> {t.settings.bepDotnetMissing}
                      </span>
                    ) : null}
                  </div>
                </div>

                <div className="py-2 flex items-center justify-between gap-6">
                  <div>
                    <div className="text-sm font-semibold text-white">{t.settings.bepSetupTitle}</div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {t.settings.bepSetupDesc}
                    </div>
                  </div>
                  <div className="flex items-center gap-2.5 shrink-0">
                    <button
                      disabled={busy === "bep"}
                      onClick={() => handleInstallBepInEx(false)}
                      className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-bold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Wrench className="w-3.5 h-3.5" />
                      {busy === "bep" ? t.settings.bepInstalling : t.settings.bepAutoInstall}
                    </button>
                    <button
                      disabled={busy === "bep"}
                      onClick={() => handleInstallBepInEx(true)}
                      className="px-4 py-2 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold transition cursor-pointer"
                    >
                      {t.settings.bepZipInstall}
                    </button>
                  </div>
                </div>

                {isMacOS() && (() => {
                  const macGuide = getMacOsGuide(boot.state.settings.language);
                  return (
                    <div className="p-4 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 space-y-2.5">
                      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                        <div>
                          <div className="text-sm font-bold text-white">{macGuide.title}</div>
                          <div className="text-xs text-[var(--text-secondary)] mt-0.5 leading-relaxed">
                            {macGuide.desc}
                          </div>
                        </div>
                        <button
                          onClick={() => {
                            navigator.clipboard?.writeText(macGuide.launchOptionsCmd).catch(() => {});
                            onToast(macGuide.copiedToast);
                          }}
                          className="px-4 py-2 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-bold shrink-0 transition cursor-pointer"
                        >
                          {macGuide.copyBtn}
                        </button>
                      </div>
                      <div className="px-3.5 py-2 rounded-xl bg-black/40 border border-white/10 text-xs font-bold text-white select-all">
                        {macGuide.launchOptionsCmd}
                      </div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {macGuide.gatekeeperHint}
                      </div>
                    </div>
                  );
                })()}

                <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] flex items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {t.settings.bepHideConsoleTitle}
                    </div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {t.settings.bepHideConsoleDesc}
                    </div>
                  </div>
                  <button
                    onClick={async () => {
                      const nextHide = !(boot.state.settings.hideBepinexConsole ?? true);
                      await updatePref({ hideBepinexConsole: nextHide });
                      onToast(t.settings.bepConsoleUpdatedToast);
                    }}
                    className={`w-11 h-6 rounded-full p-0.5 shrink-0 transition cursor-pointer ${
                      (boot.state.settings.hideBepinexConsole ?? true)
                        ? "bg-[var(--accent)]"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full bg-white shadow transition-transform ${
                        (boot.state.settings.hideBepinexConsole ?? true)
                          ? "translate-x-5"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/[0.07] flex items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {t.settings.discordRpcTitle}
                    </div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {t.settings.discordRpcDesc}
                    </div>
                  </div>
                  <button
                    onClick={async () => {
                      const nextRpc = !(boot.state.settings.discordRpcEnabled ?? true);
                      await updatePref({ discordRpcEnabled: nextRpc });
                      onToast(t.settings.discordRpcUpdatedToast);
                    }}
                    className={`w-11 h-6 rounded-full p-0.5 shrink-0 transition cursor-pointer ${
                      (boot.state.settings.discordRpcEnabled ?? true)
                        ? "bg-[var(--accent)]"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full bg-white shadow transition-transform ${
                        (boot.state.settings.discordRpcEnabled ?? true)
                          ? "translate-x-5"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                {(user?.role === "tester" || user?.role === "admin") && (
                  <div className="p-4 rounded-2xl bg-violet-500/[0.07] border border-violet-400/25 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white flex items-center gap-2">
                        <span>{t.settings.betaChannelTitle}</span>
                        <span className="px-2 py-0.5 rounded-full bg-violet-500/25 border border-violet-400/40 text-[10px] font-extrabold uppercase tracking-wider text-violet-200">
                          TESTER
                        </span>
                      </div>
                      <div className="text-xs text-[var(--text-muted)] mt-0.5">
                        {t.settings.betaChannelDesc}
                      </div>
                    </div>
                    <button
                      onClick={async () => {
                        const nextBeta = !(boot.state.settings.betaChannelEnabled ?? true);
                        await updatePref({ betaChannelEnabled: nextBeta });
                        onToast(t.settings.betaChannelUpdatedToast);
                      }}
                      className={`w-11 h-6 rounded-full p-0.5 shrink-0 transition cursor-pointer ${
                        (boot.state.settings.betaChannelEnabled ?? true)
                          ? "bg-violet-500"
                          : "bg-white/15"
                      }`}
                    >
                      <div
                        className={`w-5 h-5 rounded-full bg-white shadow transition-transform ${
                          (boot.state.settings.betaChannelEnabled ?? true)
                            ? "translate-x-5"
                            : "translate-x-0"
                        }`}
                      />
                    </button>
                  </div>
                )}
              </section>

              {/* Save Backup Section */}
              <section className="space-y-4">
                <div className="pb-3 border-b border-white/[0.07]">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.saveBackupTitle}
                  </h2>
                </div>
                <div className="py-2 flex items-center justify-between gap-6">
                  <div>
                    <div className="text-sm font-semibold text-white">{t.settings.saveBackupTitle}</div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {t.settings.saveBackupDesc}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      disabled={busy === "save"}
                      onClick={handleBackupSaves}
                      className="fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-bold flex items-center gap-2 cursor-pointer"
                    >
                      <Archive className="w-4 h-4" />
                      {busy === "save" ? t.settings.saveBackingUp : t.settings.saveBackupBtn}
                    </button>
                    {lastBackupDir && (
                      <button
                        onClick={() => safeOpenFolder(lastBackupDir)}
                        className="px-4 py-2.5 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                      >
                        <FolderOpen className="w-3.5 h-3.5" /> {t.settings.saveOpenFolder}
                      </button>
                    )}
                  </div>
                </div>

                {/* Auto-Save Guardian (Last 5 Career Snapshots + 1-Click Restore) */}
                <div className="rounded-2xl bg-white/[0.025] border border-white/[0.08] p-4 space-y-4">
                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-bold text-white">
                        {normalizeLanguage(boot.state.settings.language) === "tr"
                          ? "Otomatik Kariyer Save Koruyucu (Son 5 Yedek)"
                          : "Auto-Save Career Guardian (Last 5 Backups)"}
                      </div>
                      <div className="text-xs text-[var(--text-muted)] mt-0.5">
                        {normalizeLanguage(boot.state.settings.language) === "tr"
                          ? "FM27 her kapandığında son oynadığın kariyeri sessizce yedekler, en fazla 5 sürüm saklar. Save bozulursa 1 tıkla geri dön."
                          : "Silently backs up your latest career whenever FM27 closes, keeping the latest 5 snapshots for 1-click recovery."}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        type="button"
                        disabled={busy === "autosave"}
                        onClick={async () => {
                          setBusy("autosave");
                          try {
                            const entry = await api.triggerAutoSaveBackup();
                            await loadAutoBackups();
                            onToast(
                              entry
                                ? normalizeLanguage(boot.state.settings.language) === "tr"
                                  ? `Kariyer yedeklendi: ${entry.careerName}`
                                  : `Career backed up: ${entry.careerName}`
                                : normalizeLanguage(boot.state.settings.language) === "tr"
                                  ? "Son kariyer zaten güncel yedekte."
                                  : "Latest career is already backed up."
                            );
                          } catch (e) {
                            onToast(String(e));
                          } finally {
                            setBusy(null);
                          }
                        }}
                        className="px-3.5 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/10 text-xs font-semibold text-white transition cursor-pointer disabled:opacity-45"
                      >
                        {normalizeLanguage(boot.state.settings.language) === "tr"
                          ? "Anlık Al"
                          : "Backup Now"}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          updatePref({
                            autoSaveBackupEnabled: !(boot.state.settings.autoSaveBackupEnabled ?? true),
                          })
                        }
                        className={`w-11 h-6 rounded-full transition relative cursor-pointer ${
                          (boot.state.settings.autoSaveBackupEnabled ?? true)
                            ? "bg-emerald-500"
                            : "bg-white/15"
                        }`}
                      >
                        <span
                          className={`absolute top-0.5 w-5 h-5 rounded-full bg-white transition-all ${
                            (boot.state.settings.autoSaveBackupEnabled ?? true)
                              ? "left-[22px]"
                              : "left-0.5"
                          }`}
                        />
                      </button>
                    </div>
                  </div>

                  {autoBackups.length > 0 && (
                    <div className="divide-y divide-white/[0.05] border-t border-white/[0.06] pt-2">
                      {autoBackups.map((bk) => (
                        <div
                          key={bk.id}
                          className="py-2.5 flex items-center justify-between gap-3 text-xs"
                        >
                          <div className="min-w-0">
                            <div className="font-semibold text-white truncate">{bk.careerName}</div>
                            <div className="text-[11px] text-[var(--text-muted)]">
                              {new Date(bk.createdAt).toLocaleString()} ·{" "}
                              {(bk.sizeBytes / (1024 * 1024)).toFixed(1)} MB
                            </div>
                          </div>
                          <button
                            type="button"
                            disabled={boot.fmRunning || busy === bk.id}
                            onClick={async () => {
                              if (confirmRestoreId !== bk.id) {
                                setConfirmRestoreId(bk.id);
                                return;
                              }
                              setConfirmRestoreId(null);
                              setBusy(bk.id);
                              try {
                                const msg = await api.restoreAutoSaveBackup(bk.id);
                                onToast(msg);
                              } catch (e) {
                                onToast(String(e));
                              } finally {
                                setBusy(null);
                              }
                            }}
                            className={`px-3.5 py-1.5 rounded-full text-xs font-bold shrink-0 cursor-pointer disabled:opacity-45 transition border ${
                              confirmRestoreId === bk.id
                                ? "bg-amber-500/25 hover:bg-amber-500/35 border-amber-400/60 text-amber-200"
                                : "bg-emerald-500/15 hover:bg-emerald-500/25 border-emerald-400/35 text-emerald-300"
                            }`}
                          >
                            {confirmRestoreId === bk.id
                              ? normalizeLanguage(boot.state.settings.language) === "tr"
                                ? "Emin misin? Onayla"
                                : "Confirm Restore"
                              : normalizeLanguage(boot.state.settings.language) === "tr"
                                ? "Geri Yükle"
                                : "Restore"}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </section>

              {/* BepInEx Log Section */}
              <section className="space-y-4">
                <div className="pb-3 border-b border-white/[0.07] flex items-center justify-between">
                  <h2 className="font-display font-extrabold text-lg text-white">
                    {t.settings.logTitle}
                  </h2>
                  <button
                    onClick={loadLog}
                    className="px-4 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5" /> {t.settings.refreshLog}
                  </button>
                </div>
                <div className="p-5 rounded-2xl bg-black/40 border border-white/[0.06] max-h-[360px] overflow-y-auto text-xs leading-relaxed whitespace-pre-wrap text-[var(--text-secondary)]">
                  {logText}
                </div>
              </section>
            </div>
          )}
        </div>
      </main>
    </div>
  );
};
