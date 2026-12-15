import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  Bug,
  CheckCircle2,
  Copy,
  FileArchive,
  FolderOpen,
  RefreshCw,
  Sparkles,
  Stethoscope,
  Wrench,
  X,
  XCircle,
} from "lucide-react";
import { api } from "../lib/tauri";
import { formatByteSize } from "../lib/format";
import type { BootstrapResponse, DiagnosticReport, SupportBundleResult } from "../types";
import type { Translation } from "../i18n/tr";

interface DiagnosticsModalProps {
  t: Translation;
  onClose: () => void;
  onOpenBugReport: () => void;
  onUpdateBoot: (b: BootstrapResponse) => void;
  onToast: (msg: string) => void;
}

export const DiagnosticsModal: React.FC<DiagnosticsModalProps> = ({
  t,
  onClose,
  onOpenBugReport,
  onUpdateBoot,
  onToast,
}) => {
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [lastBundle, setLastBundle] = useState<SupportBundleResult | null>(null);

  const run = async () => {
    setBusy(true);
    try {
      const r = await api.runDiagnostics();
      setReport(r);
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    run();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  const handleFix = async (action: string) => {
    setBusy(true);
    try {
      if (action === "repair_vfs") {
        const boot = await api.repairVfs();
        onUpdateBoot(boot);
        onToast(t.diagnostics.repairedVfsToast);
      } else if (action === "install_bepinex") {
        await api.installBepInEx();
        const boot = await api.getBootstrap();
        onUpdateBoot(boot);
        onToast(t.diagnostics.repairedBepToast);
      } else if (action === "fix_proxy") {
        await api.fixBepInExProxy();
        const boot = await api.getBootstrap();
        onUpdateBoot(boot);
        onToast(t.diagnostics.fixedProxyToast);
      } else if (action === "enable_doorstop") {
        await api.enableDoorstop();
        const boot = await api.getBootstrap();
        onUpdateBoot(boot);
        onToast(t.diagnostics.enabledDoorstopToast);
      } else if (action === "clear_fm_cache") {
        const res = await api.clearFmCache();
        onToast(
          res.removedFiles > 0
            ? `FM27 grafik önbelleği temizlendi (${res.removedFiles} dosya · ${formatByteSize(res.freedBytes)}).`
            : "FM27 önbelleği zaten temiz."
        );
      }
      await run();
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleClearCache = async () => {
    setBusy(true);
    try {
      const res = await api.clearFmCache();
      onToast(
        res.removedFiles > 0
          ? `FM27 önbelleği temizlendi (${res.removedFiles} dosya · ${formatByteSize(res.freedBytes)}). Oyunu açtığında grafikler yenilenecek.`
          : "FM27 grafik önbelleği zaten temiz."
      );
      await run();
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleExportSupportBundle = async () => {
    setBusy(true);
    try {
      const res = await api.exportSupportLogBundle();
      setLastBundle(res);
      onToast(
        `Destek log paketi oluşturuldu (${res.fileCount} dosya · ${formatByteSize(res.sizeBytes)}). Discord ticket'a direkt sürükleyebilirsin!`
      );
      await api.openFolder(res.parentDir).catch(() => {});
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCopySummary = async () => {
    if (!lastBundle?.summaryText) return;
    try {
      await navigator.clipboard.writeText(lastBundle.summaryText);
      onToast("Tanılama özeti panoya kopyalandı!");
    } catch {
      onToast("Panoya kopyalanamadı.");
    }
  };

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-2xl max-h-[86vh] flex flex-col overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-2.5">
            <Stethoscope className="w-5 h-5 text-[var(--accent)]" />
            <h2 className="font-display font-black text-base">{t.diagnostics.title}</h2>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={() => {
                onClose();
                onOpenBugReport();
              }}
              className="px-3.5 py-1.5 rounded-full text-xs font-semibold surface-elevated hover:border-[var(--accent)]/50 flex items-center gap-1.5 transition cursor-pointer"
            >
              <Bug className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.bugReport.btnLabel}
            </button>
            <button
              onClick={run}
              disabled={busy}
              className="px-3.5 py-1.5 rounded-full text-xs font-semibold surface-elevated hover:border-[var(--accent)]/50 flex items-center gap-1.5 transition cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${busy ? "animate-spin" : ""}`} /> {t.diagnostics.rescan}
            </button>
            <button
              onClick={onClose}
              className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="overflow-y-auto p-6 space-y-3">
          {/* Quick Doctor Actions: FM27 Cache Reset & 1-Click Support Log ZIP */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pb-1">
            <button
              disabled={busy}
              onClick={handleClearCache}
              className="surface-elevated hover:border-[var(--accent)]/50 rounded-2xl p-3.5 text-left flex items-center gap-3 transition cursor-pointer disabled:opacity-50"
            >
              <div className="w-9 h-9 rounded-xl bg-amber-500/15 text-amber-300 flex items-center justify-center shrink-0">
                <Sparkles className="w-4 h-4" />
              </div>
              <div className="min-w-0">
                <div className="text-xs font-bold text-white">FM27 Grafik Önbelleğini Temizle</div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  Yüz, logo veya forma görünmüyorsa tek tıkla sıfırla
                </div>
              </div>
            </button>

            <button
              disabled={busy}
              onClick={handleExportSupportBundle}
              className="surface-elevated hover:border-[var(--accent)]/50 rounded-2xl p-3.5 text-left flex items-center gap-3 transition cursor-pointer disabled:opacity-50"
            >
              <div className="w-9 h-9 rounded-xl bg-[var(--accent)]/15 text-[var(--accent)] flex items-center justify-center shrink-0">
                <FileArchive className="w-4 h-4" />
              </div>
              <div className="min-w-0">
                <div className="text-xs font-bold text-white">Destek Log Paketi Oluştur (.zip)</div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  BepInEx + Unity Player.log + mod listesini paketle
                </div>
              </div>
            </button>
          </div>

          {lastBundle && (
            <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/30 p-3.5 flex flex-wrap items-center justify-between gap-3 text-xs">
              <div className="min-w-0">
                <div className="font-bold text-emerald-300">
                  Log Paketi Hazır ({lastBundle.fileCount} dosya · {formatByteSize(lastBundle.sizeBytes)})
                </div>
                <div className="text-[11px] text-[var(--text-secondary)] truncate">
                  {lastBundle.zipPath}
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={handleCopySummary}
                  className="px-3 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-white font-semibold flex items-center gap-1 cursor-pointer"
                >
                  <Copy className="w-3.5 h-3.5" /> Özeti Kopyala
                </button>
                <button
                  onClick={() => api.openFolder(lastBundle.parentDir).catch(() => {})}
                  className="px-3 py-1.5 rounded-full bg-emerald-500/20 hover:bg-emerald-500/30 text-emerald-200 font-semibold flex items-center gap-1 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" /> Klasörü Aç
                </button>
              </div>
            </div>
          )}

          {report?.checks.map((c) => (
            <div
              key={c.id}
              className="surface-elevated rounded-2xl p-4 flex items-center justify-between gap-3"
            >
              <div className="flex items-start gap-3">
                {c.status === "ok" ? (
                  <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                ) : c.status === "warn" ? (
                  <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                ) : (
                  <XCircle className="w-4 h-4 text-red-400 shrink-0 mt-0.5" />
                )}
                <div>
                  <div className="text-xs font-bold text-[var(--text-primary)]">{c.title}</div>
                  <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">{c.detail}</div>
                </div>
              </div>

              {c.fixAction && (
                <button
                  disabled={busy}
                  onClick={() => handleFix(c.fixAction!)}
                  className="fmredux-launch-btn px-3.5 py-1.5 rounded-full text-white text-xs font-bold flex items-center gap-1 shrink-0 cursor-pointer"
                >
                  <Wrench className="w-3.5 h-3.5" /> {t.diagnostics.repairBtn}
                </button>
              )}
            </div>
          ))}

          {report && report.recentErrors.length > 0 && (
            <div className="surface-elevated rounded-2xl p-4 space-y-2 border border-amber-500/30">
              <div className="font-display text-xs font-bold uppercase tracking-wider text-amber-400">
                {t.diagnostics.recentErrorsTitle}
              </div>
              <div className="space-y-1 text-[11px] text-[var(--text-secondary)] max-h-40 overflow-y-auto">
                {report.recentErrors.map((line, i) => (
                  <div key={i} className="truncate" title={line}>
                    {line}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
