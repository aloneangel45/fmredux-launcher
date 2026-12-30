import React, { useEffect, useState } from "react";
import { ExternalLink, ShieldCheck, X } from "lucide-react";
import { APP_VERSION, api } from "../lib/tauri";
import type { LegalDocsBundle } from "../types";
import type { Translation } from "../i18n/tr";

interface AboutLegalModalProps {
  t: Translation;
  initialTab?: keyof LegalDocsBundle;
  onClose: () => void;
}

export const AboutLegalModal: React.FC<AboutLegalModalProps> = ({
  t,
  initialTab = "terms",
  onClose,
}) => {
  const [docs, setDocs] = useState<LegalDocsBundle | null>(null);
  const [active, setActive] = useState<keyof LegalDocsBundle>(initialTab);

  useEffect(() => {
    setActive(initialTab);
  }, [initialTab]);

  useEffect(() => {
    api.getLegalDocs().then(setDocs).catch(() => {});
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const tabs: Array<{ id: keyof LegalDocsBundle; label: string }> = [
    { id: "terms", label: t.about.tabTerms },
    { id: "disclaimer", label: t.about.tabDisclaimer },
    { id: "privacy", label: t.about.tabPrivacy },
    { id: "license", label: t.about.tabLicense },
    { id: "thirdParty", label: t.about.tabThirdParty },
  ];

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-[70] bg-black/80 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-2xl max-h-[85vh] flex flex-col overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-3.5">
            <img src="/brand/app-icon.png" alt="FR" className="h-10 w-10 rounded-2xl object-cover border border-white/15 shadow-lg" />
            <div>
              <h2 className="font-display font-black text-base">FMRedux Launcher v{APP_VERSION}</h2>
              <div className="text-[11px] text-emerald-400 flex items-center gap-1 font-semibold">
                <ShieldCheck className="w-3.5 h-3.5" /> {t.about.officialTitle}
              </div>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="px-6 py-4 bg-white/[0.025] border-b border-white/[0.06] space-y-3 text-xs">
          <div className="font-display text-[11px] font-bold uppercase tracking-wider text-[var(--accent)]">
            {t.about.appAndMaker}
          </div>
          <p className="text-[var(--text-secondary)] leading-relaxed">{t.about.desc}</p>
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5 pt-1">
            <div className="p-3 rounded-2xl surface-elevated">
              <div className="text-[10px] uppercase text-[var(--text-muted)]">{t.about.makerLabel}</div>
              <div className="font-bold mt-0.5">FMRedux</div>
            </div>
            <button
              onClick={() => api.openExternal("https://fmredux.com").catch(() => {})}
              className="p-3 rounded-2xl surface-elevated hover:border-[var(--accent)]/50 text-left transition cursor-pointer"
            >
              <div className="text-[10px] uppercase text-[var(--text-muted)]">{t.about.webLabel}</div>
              <div className="font-bold text-[var(--accent)] flex items-center gap-1 mt-0.5">
                fmredux.com <ExternalLink className="w-3 h-3" />
              </div>
            </button>
            <button
              onClick={() => api.openExternal("https://x.com/aloneangel20_1").catch(() => {})}
              className="p-3 rounded-2xl surface-elevated hover:border-[var(--accent)]/50 text-left transition cursor-pointer"
            >
              <div className="text-[10px] uppercase text-[var(--text-muted)]">{t.about.xLabel}</div>
              <div className="font-bold flex items-center gap-1 mt-0.5">
                @aloneangel20_1 <ExternalLink className="w-3 h-3 text-[var(--text-muted)]" />
              </div>
            </button>
            <div className="p-3 rounded-2xl surface-elevated">
              <div className="text-[10px] uppercase text-[var(--text-muted)]">{t.about.versionLabel}</div>
              <div className="font-bold mt-0.5">v{APP_VERSION} (MIT)</div>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1.5 px-6 py-2.5 border-b border-white/[0.06] bg-[var(--bg-header)]">
          {tabs.map((tb) => (
            <button
              key={tb.id}
              onClick={() => setActive(tb.id)}
              className={`px-3.5 py-1.5 rounded-full text-xs font-semibold transition cursor-pointer ${
                active === tb.id
                  ? "bg-white/[0.10] text-white border border-white/15"
                  : "text-[var(--text-muted)] hover:text-white hover:bg-white/[0.04] border border-transparent"
              }`}
            >
              {tb.label}
            </button>
          ))}
        </div>

        <div className="overflow-y-auto p-6 text-xs text-[var(--text-secondary)] leading-relaxed whitespace-pre-wrap">
          {docs ? docs[active] : t.about.loading}
        </div>
      </div>
    </div>
  );
};
