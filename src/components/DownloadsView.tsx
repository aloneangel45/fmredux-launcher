import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  ArrowUp,
  CheckCircle2,
  Clock,
  Download,
  Gauge,
  HardDrive,
  History,
  Pause,
  RefreshCw,
  Rocket,
  ShieldCheck,
  Sparkles,
  X,
  Zap,
} from "lucide-react";
import { APP_VERSION, api } from "../lib/tauri";
import { formatByteSize } from "../lib/format";
import {
  FMREDUX_PATREON_URL,
  FMREDUX_SHOPIER_URL,
  FREE_DOWNLOAD_LIMIT_MBPS,
  isFastDownloadRole,
} from "../lib/platform";
import type { AuthUser, BootstrapResponse, CatalogItem, DownloadProgress, UpdateReport } from "../types";
import type { Translation } from "../i18n/tr";

interface DownloadsViewProps {
  t: Translation;
  boot: BootstrapResponse;
  authUser?: AuthUser | null;
  catalog: CatalogItem[];
  progress: DownloadProgress | null;
  installQueue: CatalogItem[];
  onRemoveQueued: (modId: string) => void;
  onMoveQueuedTop?: (modId: string) => void;
  onPauseDownload?: (modId: string) => void;
  onCancelDownload?: (modId: string) => void;
  updates: UpdateReport | null;
  onRefreshUpdates: () => Promise<void>;
  onFlushPending: () => Promise<void>;
  onUpdateMod: (modId: string, downloadUrl?: string, localDir?: string, sha256?: string) => Promise<void>;
  onToast: (msg: string) => void;
}

const SPARK_BARS = 28;

export const DownloadsView: React.FC<DownloadsViewProps> = ({
  t,
  boot,
  authUser,
  catalog,
  progress,
  installQueue,
  onRemoveQueued,
  onMoveQueuedTop,
  onPauseDownload,
  onCancelDownload,
  updates,
  onRefreshUpdates,
  onFlushPending,
  onUpdateMod,
  onToast,
}) => {
  const [checking, setChecking] = useState(false);
  const [updatingSelf, setUpdatingSelf] = useState(false);
  const [updatingModId, setUpdatingModId] = useState<string | null>(null);
  const [speedSamples, setSpeedSamples] = useState<number[]>(() => Array(SPARK_BARS).fill(0));
  const peakSpeedRef = useRef(0);
  const [peakSpeed, setPeakSpeed] = useState(0);

  useEffect(() => {
    if (!progress) return;
    const spd = Math.max(0, progress.speedMbps || 0);
    if (spd > peakSpeedRef.current) {
      peakSpeedRef.current = spd;
      setPeakSpeed(spd);
    }
    setSpeedSamples((prev) => [...prev.slice(1), spd]);
  }, [progress?.downloaded, progress?.speedMbps, progress?.stage]);

  const modLookup = useMemo(() => {
    const map = new Map<string, { name: string; hero?: string; icon?: string }>();
    for (const c of catalog) {
      map.set(c.id, {
        name: c.name,
        hero: c.heroUrl ?? c.screenshots[0],
        icon: c.iconUrl ?? c.heroUrl,
      });
    }
    for (const m of boot.state.installedMods) {
      const existing = map.get(m.id);
      map.set(m.id, {
        name: existing?.name ?? m.name,
        hero: existing?.hero,
        icon: existing?.icon,
      });
    }
    return map;
  }, [catalog, boot.state.installedMods]);

  const checkNow = async () => {
    setChecking(true);
    try {
      await onRefreshUpdates();
      onToast(t.downloads.checkedToast);
    } finally {
      setChecking(false);
    }
  };

  const updateAllMods = async () => {
    if (!updates || updates.modUpdates.length === 0) return;
    for (const mu of updates.modUpdates) {
      void onUpdateMod(mu.modId, mu.downloadUrl, mu.localSourceDir, mu.sha256);
    }
  };

  const humanizeSnapshot = (reason: string) => {
    const trimmed = reason.trim();
    const parseMod = (prefix: string, badge: string, tone: "emerald" | "amber" | "sky" | "slate") => {
      const rest = trimmed.slice(prefix.length).trim();
      const modId = rest.split(/\s+/)[0] ?? rest;
      const meta = modLookup.get(modId);
      return {
        title: meta?.name ?? modId,
        badge,
        tone,
        icon: meta?.icon ?? "/brand/app-icon.png",
      };
    };

    if (trimmed.startsWith("enable ")) return parseMod("enable ", "Aktif Edildi", "emerald");
    if (trimmed.startsWith("disable ")) return parseMod("disable ", "Devre Dışı", "slate");
    if (trimmed.startsWith("install ")) return parseMod("install ", "Kuruldu", "emerald");
    if (trimmed.startsWith("uninstall ")) return parseMod("uninstall ", "Kaldırıldı", "amber");
    if (trimmed.startsWith("delta patch ")) return parseMod("delta patch ", "Delta Güncelleme", "sky");
    if (trimmed.startsWith("switch profile ")) {
      return {
        title: "Mod Profili Değiştirildi",
        badge: "Profil",
        tone: "sky" as const,
        icon: "/brand/app-icon.png",
      };
    }
    if (trimmed.includes("health repair")) {
      return {
        title: "VFS & Mod Bağlantıları Onarıldı",
        badge: "Onarım",
        tone: "emerald" as const,
        icon: "/brand/app-icon.png",
      };
    }
    return {
      title: trimmed,
      badge: "Sistem",
      tone: "slate" as const,
      icon: "/brand/app-icon.png",
    };
  };

  const activeMeta = progress ? modLookup.get(progress.modId) : undefined;
  const maxSample = Math.max(10, ...speedSamples);
  const currentSpeed = progress?.stage === "downloading" ? progress.speedMbps : 0;
  const updateCount =
    (updates?.launcher.hasUpdate ? 1 : 0) + (updates?.modUpdates.length ?? 0);

  return (
    <div className="h-full overflow-y-auto bg-[var(--bg-page)] stadium-ambient px-7 py-6">
      <div className="max-w-6xl mx-auto space-y-6 pb-12">
        {/* 1. Steam-Style Telemetry Header Strip */}
        <section className="rounded-[24px] bg-[#0B101B]/90 border border-white/[0.07] p-5 shadow-2xl space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <div className="font-label text-[11px] font-extrabold uppercase tracking-[0.18em] text-[var(--accent)]">
                FMREDUX İNDİRME YÖNETİCİSİ
              </div>
              <h1 className="font-display font-black text-2xl text-white mt-0.5">
                {t.downloads.title}
              </h1>
            </div>
            <div className="flex items-center gap-2.5">
              {updates && updates.modUpdates.length > 1 && (
                <button
                  onClick={() => void updateAllMods()}
                  className="px-4 py-2.5 rounded-full bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-sky-200 text-xs font-display font-bold flex items-center gap-1.5 transition cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  Tümünü Güncelle ({updates.modUpdates.length})
                </button>
              )}
              <button
                disabled={checking}
                onClick={checkNow}
                className="fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-display font-bold flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`} />
                {t.downloads.checkBtn}
              </button>
            </div>
          </div>

          {/* Live Steam-Style Speed Graph + Metrics */}
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-center pt-3 border-t border-white/[0.06]">
            <div className="lg:col-span-5 h-14 rounded-2xl bg-black/35 border border-white/[0.05] px-3 py-2 flex items-end gap-1 overflow-hidden">
              {speedSamples.map((val, i) => {
                const hPct = progress ? Math.max(8, Math.round((val / maxSample) * 100)) : 8;
                return (
                  <div
                    key={i}
                    className={`flex-1 rounded-t-sm transition-all duration-200 ${
                      val > 0
                        ? "bg-gradient-to-t from-[var(--accent)]/60 to-[var(--accent)]"
                        : "bg-white/[0.07]"
                    }`}
                    style={{ height: `${hPct}%` }}
                  />
                );
              })}
            </div>

            <div className="lg:col-span-7 grid grid-cols-3 gap-3 text-xs">
              <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] px-3.5 py-2.5">
                <div className="flex items-center gap-1.5 text-[10px] font-label font-extrabold uppercase tracking-wider text-[var(--text-muted)]">
                  <Gauge className="w-3.5 h-3.5 text-[var(--accent)]" /> ANLIK HIZ
                </div>
                <div className="font-display font-black text-base text-white mt-0.5">
                  {currentSpeed.toFixed(1)}{" "}
                  <span className="text-[11px] font-semibold text-[var(--text-muted)]">MB/s</span>
                </div>
              </div>

              <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] px-3.5 py-2.5">
                <div className="flex items-center gap-1.5 text-[10px] font-label font-extrabold uppercase tracking-wider text-[var(--text-muted)]">
                  <Activity className="w-3.5 h-3.5 text-emerald-400" /> ZİRVE HIZ
                </div>
                <div className="font-display font-black text-base text-white mt-0.5">
                  {peakSpeed.toFixed(1)}{" "}
                  <span className="text-[11px] font-semibold text-[var(--text-muted)]">MB/s</span>
                </div>
              </div>

              <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] px-3.5 py-2.5">
                <div className="flex items-center gap-1.5 text-[10px] font-label font-extrabold uppercase tracking-wider text-[var(--text-muted)]">
                  <HardDrive className="w-3.5 h-3.5 text-sky-400" /> DURUM
                </div>
                <div className="font-display font-bold text-sm text-white mt-1 truncate">
                  {progress
                    ? "Aktif Aktarım"
                    : installQueue.length > 0
                      ? `${installQueue.length} Sırada`
                      : updateCount > 0
                        ? `${updateCount} Güncelleme`
                        : "Her Şey Güncel"}
                </div>
              </div>
            </div>
          </div>

          {/* Free (2 MB/s) vs Supporter (Unlimited — Patreon / Shopier) Speed Tier Card */}
          {(() => {
            const isFast = isFastDownloadRole(authUser?.role);
            const isTr = (boot.state.settings.language ?? "tr").toLowerCase().startsWith("tr");
            if (isFast) {
              return (
                <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/30 px-4 py-3 flex items-center justify-between gap-3 text-xs">
                  <div className="flex items-center gap-2.5 text-emerald-200 font-semibold">
                    <Zap className="w-4 h-4 text-emerald-400 shrink-0" />
                    <span>
                      {isTr
                        ? "Destekçi Hızı Aktif — Sınırsız yüksek hızlı R2 CDN indirmesi açık."
                        : "Supporter Speed Active — Unlimited high-speed R2 CDN downloads unlocked."}
                    </span>
                  </div>
                  <span className="px-2.5 py-0.5 rounded-full bg-emerald-500/20 border border-emerald-400/40 text-[10px] font-bold uppercase tracking-wider text-emerald-300 shrink-0">
                    {isTr ? "Sınırsız Hız" : "Unlimited"}
                  </span>
                </div>
              );
            }
            return (
              <div className="rounded-2xl bg-gradient-to-r from-[var(--accent)]/12 via-white/[0.03] to-amber-500/10 border border-[var(--accent)]/30 px-4 py-3.5 flex flex-col md:flex-row md:items-center justify-between gap-3 text-xs">
                <div className="space-y-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="px-2.5 py-0.5 rounded-full bg-white/[0.07] border border-white/10 text-[10px] font-bold uppercase tracking-wider text-[var(--text-secondary)]">
                      {isTr
                        ? `Ücretsiz Hız: ${FREE_DOWNLOAD_LIMIT_MBPS.toFixed(1)} MB/s`
                        : `Free Speed: ${FREE_DOWNLOAD_LIMIT_MBPS.toFixed(1)} MB/s`}
                    </span>
                    <span className="font-display font-extrabold text-white flex items-center gap-1">
                      <Zap className="w-3.5 h-3.5 text-[var(--accent)]" />
                      {isTr
                        ? "Hızlı İndirme (Sınırsız) — Destekçi Ol"
                        : "Fast Download (Unlimited) — Become a Supporter"}
                    </span>
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] leading-relaxed">
                    {isTr
                      ? "Ücretsiz indirmeler 2 MB/s ile sınırlandırılır. Patreon veya Shopier üzerinden destek olduğunda tüm Windows & macOS paketlerini sınırsız hızda indirirsin."
                      : "Free downloads are capped at 2 MB/s. Support FMRedux via Patreon or Shopier to unlock unlimited download speeds on both Windows & macOS."}
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0 flex-wrap">
                  <button
                    onClick={() => void api.openExternal(FMREDUX_PATREON_URL)}
                    className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-display font-bold flex items-center gap-1.5 cursor-pointer"
                  >
                    <Zap className="w-3.5 h-3.5" />
                    Patreon
                  </button>
                  <button
                    onClick={() => void api.openExternal(FMREDUX_SHOPIER_URL)}
                    className="px-4 py-2 rounded-full bg-white/[0.07] hover:bg-white/[0.14] border border-white/15 text-white text-xs font-display font-bold flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <Zap className="w-3.5 h-3.5 text-amber-300" />
                    Shopier
                  </button>
                </div>
              </div>
            );
          })()}
        </section>

        {/* 2. Hero Active Download / Verify / Install Card */}
        {progress && (
          <section className="rounded-[24px] bg-gradient-to-r from-[#111828] via-[#0E1422] to-[#0B101B] border border-[var(--accent)]/40 p-5 shadow-2xl space-y-4">
            <div className="flex items-center gap-4">
              <img
                src={activeMeta?.hero ?? activeMeta?.icon ?? "/brand/app-icon.png"}
                alt=""
                className="w-28 h-16 rounded-2xl object-cover border border-white/10 shrink-0"
              />
              <div className="min-w-0 flex-1 space-y-1">
                <div className="flex items-center gap-2 flex-wrap">
                  <span
                    className={`px-2.5 py-0.5 rounded-full text-[10px] font-extrabold uppercase tracking-wider ${
                      progress.stage === "installing"
                        ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/35"
                        : progress.stage === "verifying"
                          ? "bg-amber-500/20 text-amber-300 border border-amber-500/35"
                          : "bg-[var(--accent)]/20 text-[var(--accent)] border border-[var(--accent)]/40"
                    }`}
                  >
                    {progress.stage === "installing"
                      ? "KURULUYOR (PNG8)"
                      : progress.stage === "verifying"
                        ? "SHA-256 DOĞRULANIYOR"
                        : "İNDİRİLİYOR"}
                  </span>
                  <span className="text-[11px] text-[var(--text-muted)] font-semibold">
                    {progress.stage === "installing"
                      ? progress.total > 0
                        ? `${progress.downloaded.toLocaleString("tr-TR")} / ${progress.total.toLocaleString("tr-TR")} görsel`
                        : "Dosyalar hazırlanıyor..."
                      : progress.stage === "verifying"
                        ? "Bütünlük imzası kontrol ediliyor..."
                        : progress.total > 0
                          ? `${formatByteSize(progress.downloaded)} / ${formatByteSize(progress.total)}`
                          : formatByteSize(progress.downloaded)}
                  </span>
                </div>
                <div className="font-display font-black text-base text-white truncate">
                  {activeMeta?.name ?? progress.modId}
                </div>
              </div>
              <div className="text-right shrink-0 flex items-center gap-3">
                {progress.stage === "downloading" && (
                  <div className="flex items-center gap-1.5">
                    {onPauseDownload && (
                      <button
                        onClick={() => onPauseDownload(progress.modId)}
                        title="Duraklat (kaldığı yerden devam eder)"
                        className="px-3 py-1.5 rounded-full bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/35 text-amber-200 text-xs font-bold flex items-center gap-1 transition cursor-pointer"
                      >
                        <Pause className="w-3.5 h-3.5" />
                        Duraklat
                      </button>
                    )}
                    {onCancelDownload && (
                      <button
                        onClick={() => onCancelDownload(progress.modId)}
                        title="İndirmeyi iptal et"
                        className="px-3 py-1.5 rounded-full bg-red-500/12 hover:bg-red-500/25 border border-red-400/35 text-red-300 text-xs font-bold flex items-center gap-1 transition cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" />
                        İptal
                      </button>
                    )}
                  </div>
                )}
                <div>
                  <div className="font-display font-black text-2xl text-white">
                    %{progress.stage === "verifying" ? "100" : progress.percent.toFixed(0)}
                  </div>
                  {progress.stage === "downloading" && (
                    <div className="text-xs font-semibold text-[var(--accent)]">
                      {progress.speedMbps.toFixed(1)} MB/s
                    </div>
                  )}
                </div>
              </div>
            </div>

            <div className="w-full h-2.5 rounded-full bg-black/50 overflow-hidden">
              <div
                className={`h-full rounded-full transition-all duration-200 ${
                  progress.stage === "installing"
                    ? "bg-emerald-400"
                    : progress.stage === "verifying"
                      ? "bg-amber-400 animate-pulse"
                      : "bg-gradient-to-r from-[#A30E1C] to-[var(--accent)]"
                }`}
                style={{
                  width: `${
                    progress.stage === "verifying"
                      ? 100
                      : Math.min(100, Math.max(progress.stage === "installing" && progress.total === 0 ? 8 : 0, progress.percent))
                  }%`,
                }}
              />
            </div>
          </section>
        )}

        {/* 3. Up Next — Download Queue */}
        {installQueue.length > 0 && (
          <section className="rounded-[24px] bg-white/[0.025] border border-white/[0.07] p-5 space-y-3">
            <div className="flex items-center justify-between pb-2.5 border-b border-white/[0.06]">
              <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-amber-400 flex items-center gap-1.5">
                <Clock className="w-4 h-4" /> Sırada Bekleyenler ({installQueue.length})
              </span>
              <span className="text-[11px] text-[var(--text-muted)]">
                Aktif kurulum bitince sıradaki otomatik başlar
              </span>
            </div>
            <div className="divide-y divide-white/[0.05]">
              {installQueue.map((q, idx) => (
                <div key={q.id} className="py-3 flex items-center justify-between gap-3">
                  <div className="flex items-center gap-3 min-w-0">
                    <span className="w-7 h-7 rounded-xl bg-amber-500/15 border border-amber-400/30 font-display font-black text-xs text-amber-300 flex items-center justify-center shrink-0">
                      #{idx + 1}
                    </span>
                    <img
                      src={q.heroUrl ?? q.iconUrl ?? "/brand/app-icon.png"}
                      alt=""
                      className="w-16 h-10 rounded-xl object-cover border border-white/10 shrink-0"
                    />
                    <div className="min-w-0">
                      <div className="text-sm font-bold text-white truncate">{q.name}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {q.sizeBytes > 0 ? formatByteSize(q.sizeBytes) : "Sırada"}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {idx > 0 && onMoveQueuedTop && (
                      <button
                        onClick={() => onMoveQueuedTop(q.id)}
                        title="En öne al"
                        className="p-2 rounded-full bg-white/[0.05] hover:bg-white/[0.12] text-[var(--text-secondary)] hover:text-white transition cursor-pointer"
                      >
                        <ArrowUp className="w-3.5 h-3.5" />
                      </button>
                    )}
                    <button
                      onClick={() => onRemoveQueued(q.id)}
                      className="px-3 py-1.5 rounded-full bg-white/[0.05] hover:bg-red-500/20 text-[var(--text-muted)] hover:text-red-300 text-xs font-semibold flex items-center gap-1 transition cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" /> Kaldır
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* 4. Updates Grid: Launcher + Mod Updates */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
          {/* Launcher Update Card (5 cols) */}
          <section className="lg:col-span-5 rounded-[24px] bg-white/[0.025] border border-white/[0.07] p-5 space-y-3.5">
            <div className="flex items-center justify-between pb-2.5 border-b border-white/[0.06]">
              <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)] flex items-center gap-1.5">
                <ShieldCheck className="w-4 h-4" /> {t.downloads.launcherVerTitle}
              </span>
              <span className="px-3 py-0.5 rounded-full bg-white/[0.07] text-xs font-bold text-white">
                v{updates?.launcher.currentVersion ?? APP_VERSION}
              </span>
            </div>

            {updates?.launcher.hasUpdate && updates.launcher.downloadUrl ? (
              <div className="space-y-3">
                <div>
                  <div className="font-display font-bold text-sm text-emerald-400">
                    {t.downloads.newVersionReady(updates.launcher.latestVersion)}
                  </div>
                  <div className="text-xs text-[var(--text-secondary)] mt-1 leading-relaxed">
                    {updates.launcher.notes ?? t.downloads.defaultReleaseNotes}
                  </div>
                  {boot.fmRunning && (
                    <div className="text-[11px] font-semibold text-amber-300 mt-1.5">
                      {t.updateBanner.fmRunningSafe}
                    </div>
                  )}
                </div>
                <button
                  disabled={boot.fmRunning || updatingSelf}
                  onClick={async () => {
                    setUpdatingSelf(true);
                    try {
                      const msg = await api.applyLauncherUpdate(
                        updates.launcher.downloadUrl!,
                        updates.launcher.sha256
                      );
                      onToast(msg);
                    } catch (e) {
                      onToast(String(e));
                    } finally {
                      setUpdatingSelf(false);
                    }
                  }}
                  className="w-full fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-display font-bold flex items-center justify-center gap-1.5 disabled:opacity-45 cursor-pointer"
                >
                  <Rocket className="w-4 h-4" />{" "}
                  {updatingSelf ? t.updateBanner.updatingBtn : t.downloads.updateNow}
                </button>
              </div>
            ) : (
              <div className="py-2 text-xs text-[var(--text-secondary)] flex items-center gap-2.5">
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                <span>{t.downloads.upToDate}</span>
              </div>
            )}
          </section>

          {/* Mod Updates List (7 cols) */}
          <section className="lg:col-span-7 rounded-[24px] bg-white/[0.025] border border-white/[0.07] p-5 space-y-3">
            <div className="flex items-center justify-between pb-2.5 border-b border-white/[0.06]">
              <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)] flex items-center gap-1.5">
                <Sparkles className="w-4 h-4" /> {t.downloads.modUpdatesTitle} (
                {updates?.modUpdates.length ?? 0})
              </span>
            </div>

            {!updates || updates.modUpdates.length === 0 ? (
              <div className="py-2 text-xs text-[var(--text-muted)] flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 text-emerald-400/80" />
                {t.downloads.noModUpdates}
              </div>
            ) : (
              <div className="divide-y divide-white/[0.06]">
                {updates.modUpdates.map((mu) => {
                  const meta = modLookup.get(mu.modId);
                  return (
                    <div
                      key={mu.modId}
                      className="py-3.5 flex items-center justify-between gap-3"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <img
                          src={meta?.hero ?? meta?.icon ?? "/brand/app-icon.png"}
                          alt=""
                          className="w-16 h-10 rounded-xl object-cover border border-white/10 shrink-0"
                        />
                        <div className="min-w-0">
                          <div className="text-sm font-bold text-white truncate">{mu.name}</div>
                          <div className="text-xs text-[var(--text-muted)] flex items-center gap-2 flex-wrap mt-0.5">
                            <span>
                              v{mu.installedVersion} → v{mu.latestVersion}
                            </span>
                            {mu.sizeBytes && mu.sizeBytes > 0 && (
                              <>
                                <span>·</span>
                                {mu.isDelta ? (
                                  <span className="inline-flex items-center gap-1.5">
                                    <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 font-bold text-[11px]">
                                      {formatByteSize(mu.sizeBytes)} güncelleme
                                    </span>
                                    {mu.fullSizeBytes && mu.fullSizeBytes > mu.sizeBytes && (
                                      <span className="line-through text-[11px] text-[var(--text-muted)]">
                                        {formatByteSize(mu.fullSizeBytes)}
                                      </span>
                                    )}
                                  </span>
                                ) : (
                                  <span className="text-[var(--text-secondary)] font-semibold">
                                    {formatByteSize(mu.sizeBytes)}
                                  </span>
                                )}
                              </>
                            )}
                          </div>
                        </div>
                      </div>
                      <button
                        disabled={updatingModId === mu.modId}
                        onClick={async () => {
                          setUpdatingModId(mu.modId);
                          try {
                            await onUpdateMod(mu.modId, mu.downloadUrl, mu.localSourceDir, mu.sha256);
                          } finally {
                            setUpdatingModId(null);
                          }
                        }}
                        className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-bold flex items-center gap-1.5 disabled:opacity-50 shrink-0 cursor-pointer"
                      >
                        <Download className="w-3.5 h-3.5" />{" "}
                        {updatingModId === mu.modId
                          ? t.library.installing
                          : progress
                            ? "+ Sıraya Ekle"
                            : t.downloads.updateNow}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </div>

        {/* 5. Pending Queue (while fm.exe open) */}
        {boot.state.pendingQueue.length > 0 && (
          <section className="rounded-[24px] bg-amber-500/10 border border-amber-500/30 p-5 space-y-3">
            <div className="flex items-center justify-between pb-2 border-b border-amber-400/20">
              <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-amber-300 flex items-center gap-1.5">
                <Clock className="w-4 h-4" /> {t.downloads.pendingTitle}
              </span>
              {!boot.fmRunning && (
                <button
                  onClick={onFlushPending}
                  className="px-4 py-1.5 rounded-full bg-amber-500 text-black text-xs font-bold cursor-pointer"
                >
                  {t.pendingApply}
                </button>
              )}
            </div>
            <div className="divide-y divide-amber-400/15">
              {boot.state.pendingQueue.map((q, idx) => {
                const meta = modLookup.get(q.modId);
                return (
                  <div key={idx} className="py-2 text-xs text-amber-100 flex items-center gap-2">
                    <span className="px-2 py-0.5 rounded-full bg-amber-500/20 text-[10px] font-bold uppercase">
                      {q.action}
                    </span>
                    <span className="font-semibold">{meta?.name ?? q.modId}</span>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* 6. Completed / Recent Activity (Humanized Steam-Style Feed) */}
        <section className="rounded-[24px] bg-white/[0.02] border border-white/[0.06] p-5 space-y-3">
          <div className="pb-2.5 border-b border-white/[0.06] font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)] flex items-center gap-1.5">
            <History className="w-4 h-4 text-[var(--accent)]" /> {t.downloads.historyTitle}
          </div>
          {boot.state.snapshots.length === 0 ? (
            <div className="py-2 text-xs text-[var(--text-muted)]">{t.downloads.noHistory}</div>
          ) : (
            <div className="divide-y divide-white/[0.05]">
              {boot.state.snapshots
                .slice()
                .reverse()
                .slice(0, 8)
                .map((s) => {
                  const info = humanizeSnapshot(s.reason);
                  const pillTone =
                    info.tone === "emerald"
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                      : info.tone === "sky"
                        ? "bg-sky-500/15 text-sky-300 border-sky-500/30"
                        : info.tone === "amber"
                          ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
                          : "bg-white/[0.06] text-[var(--text-muted)] border-white/10";
                  return (
                    <div
                      key={s.id}
                      className="flex items-center justify-between gap-3 py-3 text-xs"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <img
                          src={info.icon}
                          alt=""
                          className="w-8 h-8 rounded-xl object-cover border border-white/10 shrink-0"
                        />
                        <div className="min-w-0 flex items-center gap-2.5 flex-wrap">
                          <span className="font-semibold text-white truncate">{info.title}</span>
                          <span
                            className={`px-2 py-0.5 rounded-full border text-[10px] font-bold shrink-0 ${pillTone}`}
                          >
                            {info.badge}
                          </span>
                        </div>
                      </div>
                      <span className="text-[11px] text-[var(--text-muted)] shrink-0">
                        {s.createdAt.slice(0, 16).replace("T", " · ")}
                      </span>
                    </div>
                  );
                })}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
