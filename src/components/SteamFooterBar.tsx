import React, { useState, useRef, useEffect } from "react";
import { Bug, Download, FolderPlus, Plus, ShieldCheck } from "lucide-react";
import { APP_VERSION } from "../lib/tauri";
import type { DownloadProgress, NavTab, UpdateReport } from "../types";
import type { Translation } from "../i18n/tr";

interface SteamFooterBarProps {
  t: Translation;
  fmRunning: boolean;
  pendingCount: number;
  queuedCount?: number;
  progress: DownloadProgress | null;
  updates: UpdateReport | null;
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  onAddLocalZip: () => void;
  onAddLocalFolder: () => void;
  onOpenBugReport: () => void;
  onOpenAbout: () => void;
}

export const SteamFooterBar: React.FC<SteamFooterBarProps> = ({
  t,
  fmRunning,
  pendingCount,
  queuedCount = 0,
  progress,
  updates,
  activeTab,
  onSelectTab,
  onAddLocalZip,
  onAddLocalFolder,
  onOpenBugReport,
  onOpenAbout,
}) => {
  const [addOpen, setAddOpen] = useState(false);
  const popRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const fn = (e: MouseEvent) => {
      if (popRef.current && !popRef.current.contains(e.target as Node)) {
        setAddOpen(false);
      }
    };
    document.addEventListener("mousedown", fn);
    return () => document.removeEventListener("mousedown", fn);
  }, []);

  const updateTotal =
    (updates?.launcher.hasUpdate ? 1 : 0) + (updates?.modUpdates.length ?? 0);

  return (
    <footer className="h-10 shrink-0 flex items-center justify-between px-3.5 bg-[var(--bg-chrome)] border-t border-[var(--border-subtle)] text-[11px] select-none z-30">
      {/* Left: Add Mod */}
      <div ref={popRef} className="relative">
        <button
          onClick={() => setAddOpen(!addOpen)}
          className="px-3 py-1 rounded-full font-label font-extrabold tracking-wider uppercase text-[var(--text-secondary)] hover:text-[var(--text-primary)] bg-white/[0.03] hover:bg-white/[0.07] border border-white/[0.06] flex items-center gap-1.5 transition cursor-pointer"
        >
          <Plus className="w-3.5 h-3.5 text-[var(--accent)]" />
          {t.footer.addMod}
        </button>
        {addOpen && (
          <div className="absolute left-0 bottom-full mb-2 w-56 rounded-2xl bg-[#111726]/95 backdrop-blur-xl border border-white/10 shadow-2xl p-1.5 z-50">
            <button
              onClick={() => {
                setAddOpen(false);
                onAddLocalZip();
              }}
              className="w-full px-3 py-2 rounded-xl text-left text-xs hover:bg-[var(--accent)] hover:text-white flex items-center gap-2 transition cursor-pointer"
            >
              <FolderPlus className="w-3.5 h-3.5" /> {t.menu.addLocalZip}
            </button>
            <button
              onClick={() => {
                setAddOpen(false);
                onAddLocalFolder();
              }}
              className="w-full px-3 py-2 rounded-xl text-left text-xs hover:bg-[var(--accent)] hover:text-white flex items-center gap-2 transition cursor-pointer"
            >
              <FolderPlus className="w-3.5 h-3.5" /> {t.menu.addLocalFolder}
            </button>
            <button
              onClick={() => {
                setAddOpen(false);
                onSelectTab("store");
              }}
              className="w-full px-3 py-2 rounded-xl text-left text-xs hover:bg-[var(--accent)] hover:text-white flex items-center gap-2 transition cursor-pointer"
            >
              <Download className="w-3.5 h-3.5" /> {t.nav.store}
            </button>
          </div>
        )}
      </div>

      {/* Center: Broadcast Queue & Update Bar */}
      <button
        onClick={() => onSelectTab("downloads")}
        className={`flex items-center gap-2.5 px-3.5 py-1 rounded-full transition cursor-pointer ${
          activeTab === "downloads"
            ? "bg-white/[0.08] text-[var(--text-primary)] border border-white/10"
            : "hover:bg-white/[0.05] text-[var(--text-secondary)] border border-transparent"
        }`}
      >
        <Download className="w-3.5 h-3.5 text-[var(--accent)]" />
        <span className="font-label font-extrabold uppercase tracking-wider text-[11px]">
          {t.footer.manageDownloads}
        </span>
        {progress ? (
          <span className="flex items-center gap-2">
            <span className="w-24 h-1.5 rounded-full bg-[var(--bg-deep)] overflow-hidden">
              <span
                className={`block h-full ${
                  progress.stage === "installing"
                    ? "bg-emerald-400"
                    : progress.stage === "verifying"
                    ? "bg-amber-400 animate-pulse"
                    : "bg-[var(--accent)]"
                }`}
                style={{
                  width: `${
                    progress.stage === "verifying" ? 100 : Math.min(100, progress.percent)
                  }%`,
                }}
              />
            </span>
            <span
              className={
                progress.stage === "installing"
                  ? "text-emerald-400 font-semibold"
                  : progress.stage === "verifying"
                  ? "text-amber-300 font-semibold"
                  : "text-[var(--accent)] font-semibold"
              }
            >
              {progress.stage === "installing"
                ? `Kuruluyor %${progress.percent.toFixed(0)}`
                : progress.stage === "verifying"
                ? "Doğrulanıyor..."
                : `${progress.percent.toFixed(0)}% (${progress.speedMbps.toFixed(1)} MB/s)`}
            </span>
            {queuedCount > 0 && (
              <span className="text-amber-300 font-semibold">+{queuedCount} sırada</span>
            )}
          </span>
        ) : queuedCount > 0 ? (
          <span className="text-amber-300 font-semibold">{queuedCount} mod sırada</span>
        ) : pendingCount > 0 ? (
          <span className="text-amber-300 font-semibold">{t.footer.queuedShort(pendingCount)}</span>
        ) : updateTotal > 0 ? (
          <span className="text-emerald-400 font-semibold">{t.footer.updatesReady(updateTotal)}</span>
        ) : (
          <span className="text-[var(--text-muted)]">{t.footer.allUpToDate}</span>
        )}
      </button>

      {/* Right: Link Engine + Bug Report + Version + Licenses */}
      <div className="flex items-center gap-2 text-[var(--text-muted)]">
        <span className="hidden sm:flex items-center gap-1">
          <span
            className={`w-1.5 h-1.5 rounded-full ${
              fmRunning ? "bg-amber-400" : "bg-emerald-400"
            }`}
          />
          {fmRunning ? t.running : "FM27"}
        </span>
        <button
          onClick={onOpenBugReport}
          className="px-2.5 py-1 rounded-full hover:bg-white/[0.06] text-[var(--text-secondary)] hover:text-white flex items-center gap-1 transition cursor-pointer"
        >
          <Bug className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.bugReport.btnLabel}
        </button>
        <button
          onClick={onOpenAbout}
          className="px-2.5 py-1 rounded-full hover:bg-white/[0.06] hover:text-[var(--text-primary)] flex items-center gap-1.5 transition cursor-pointer"
        >
          <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" /> v{APP_VERSION} · {t.footer.about}
        </button>
      </div>
    </footer>
  );
};
