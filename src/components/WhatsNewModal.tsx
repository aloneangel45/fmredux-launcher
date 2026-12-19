import React, { useEffect, useState } from "react";
import { CheckCircle2, ChevronDown, ChevronRight, Sparkles, X } from "lucide-react";
import { APP_VERSION } from "../lib/tauri";
import { LAUNCHER_CHANGELOG } from "../data/changelog";
import type { LanguageCode } from "../types";
import type { Translation } from "../i18n/tr";

interface WhatsNewModalProps {
  t: Translation;
  lang: LanguageCode;
  justUpdated: boolean;
  onClose: () => void;
}

export const WhatsNewModal: React.FC<WhatsNewModalProps> = ({
  t,
  lang,
  justUpdated,
  onClose,
}) => {
  const [showPrev, setShowPrev] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const currentRelease =
    LAUNCHER_CHANGELOG.find((r) => r.version === APP_VERSION) ?? LAUNCHER_CHANGELOG[0];
  const prevReleases = LAUNCHER_CHANGELOG.filter(
    (r) => r.version !== currentRelease.version
  );

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-xl max-h-[86vh] flex flex-col overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-3.5">
            <div className="w-10 h-10 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent)]/40 text-[var(--accent)] flex items-center justify-center shrink-0">
              <Sparkles className="w-5 h-5" />
            </div>
            <div>
              <div className="font-label text-[10px] font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                {justUpdated ? t.whatsNew.badgeUpdated : t.whatsNew.badgeHistory}
              </div>
              <h2 className="font-display font-black text-base text-white">
                {t.whatsNew.title(currentRelease.version)}
              </h2>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-6 py-5 space-y-5">
          <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
            {justUpdated ? t.whatsNew.subtitleUpdated : t.whatsNew.subtitleHistory}
          </p>

          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <span className="font-display font-extrabold text-sm text-white">
                {lang !== "tr" ? currentRelease.headlineEn : currentRelease.headlineTr}
              </span>
              <span className="text-[11px] font-semibold text-[var(--text-muted)]">
                {currentRelease.date}
              </span>
            </div>

            <div className="space-y-2.5">
              {currentRelease.items.map((item, idx) => (
                <div
                  key={idx}
                  className="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.07] flex items-start gap-3"
                >
                  <CheckCircle2 className="w-4 h-4 text-[var(--accent)] shrink-0 mt-0.5" />
                  <div className="space-y-0.5">
                    <div className="text-xs font-bold text-white">
                      {lang !== "tr" ? item.titleEn : item.titleTr}
                    </div>
                    <div className="text-xs text-[var(--text-secondary)] leading-relaxed">
                      {lang !== "tr" ? item.descEn : item.descTr}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {prevReleases.length > 0 && (
            <div className="pt-2 border-t border-white/[0.06] space-y-3">
              <button
                onClick={() => setShowPrev(!showPrev)}
                className="text-xs font-semibold text-[var(--text-secondary)] hover:text-white flex items-center gap-1.5 transition cursor-pointer"
              >
                {showPrev ? (
                  <ChevronDown className="w-3.5 h-3.5" />
                ) : (
                  <ChevronRight className="w-3.5 h-3.5" />
                )}
                {showPrev ? t.whatsNew.hidePrevBtn : t.whatsNew.prevVersionsBtn}
              </button>

              {showPrev && (
                <div className="space-y-4">
                  {prevReleases.map((rel) => (
                    <div key={rel.version} className="space-y-2">
                      <div className="flex items-center justify-between text-xs">
                        <span className="font-bold text-white">
                          v{rel.version} — {lang !== "tr" ? rel.headlineEn : rel.headlineTr}
                        </span>
                        <span className="text-[11px] text-[var(--text-muted)]">{rel.date}</span>
                      </div>
                      <ul className="space-y-1.5 pl-1">
                        {rel.items.map((it, i) => (
                          <li
                            key={i}
                            className="text-xs text-[var(--text-muted)] flex items-start gap-2"
                          >
                            <span className="w-1.5 h-1.5 rounded-full bg-[var(--accent)] shrink-0 mt-1.5" />
                            <span>
                              <strong className="text-[var(--text-secondary)]">
                                {lang !== "tr" ? it.titleEn : it.titleTr}:
                              </strong>{" "}
                              {lang !== "tr" ? it.descEn : it.descTr}
                            </span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="px-6 py-4 border-t border-white/[0.06] bg-[#070A12] flex justify-end">
          <button
            onClick={onClose}
            className="fmredux-launch-btn px-6 py-2.5 rounded-full text-white text-xs font-display font-bold cursor-pointer"
          >
            {t.whatsNew.continueBtn}
          </button>
        </div>
      </div>
    </div>
  );
};
