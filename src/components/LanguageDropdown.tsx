import React, { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, Globe } from "lucide-react";
import { SUPPORTED_LANGUAGES } from "../i18n";
import type { LanguageCode } from "../types";

interface LanguageDropdownProps {
  lang: LanguageCode;
  onSelectLang: (next: LanguageCode) => void;
  title?: string;
}

export const LanguageDropdown: React.FC<LanguageDropdownProps> = ({
  lang,
  onSelectLang,
  title,
}) => {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const current = SUPPORTED_LANGUAGES.find((l) => l.code === lang) ?? SUPPORTED_LANGUAGES[0];

  return (
    <div className="relative" ref={rootRef}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        title={title ?? current.nativeName}
        className="px-2.5 py-1.5 rounded-full bg-white/[0.04] hover:bg-white/[0.09] border border-white/[0.07] text-[10px] font-label font-extrabold uppercase tracking-wider text-[var(--text-secondary)] hover:text-white flex items-center gap-1 transition cursor-pointer"
      >
        <Globe className="w-3 h-3 opacity-60 text-current" />
        <span>{current.shortCode}</span>
        <ChevronDown className={`w-3 h-3 opacity-60 transition-transform ${open ? "rotate-180" : ""}`} />
      </button>

      {open && (
        <div
          dir="ltr"
          className="absolute right-0 top-full mt-2 w-56 rounded-2xl bg-[#0D1322]/98 backdrop-blur-xl border border-white/12 shadow-[0_24px_60px_-10px_rgba(0,0,0,0.85)] p-1.5 z-50 max-h-80 overflow-y-auto"
        >
          {SUPPORTED_LANGUAGES.map((item) => {
            const active = item.code === lang;
            return (
              <button
                key={item.code}
                type="button"
                onClick={() => {
                  setOpen(false);
                  if (item.code !== lang) {
                    onSelectLang(item.code);
                  }
                }}
                className={`w-full px-3 py-2 rounded-xl text-left text-xs flex items-center justify-between gap-2 transition cursor-pointer ${
                  active
                    ? "bg-[var(--accent)] text-white font-bold"
                    : "text-[var(--text-secondary)] hover:bg-white/[0.08] hover:text-white font-medium"
                }`}
              >
                <span className="flex items-center gap-2 min-w-0">
                  <span
                    className={`w-6 text-[10px] font-label font-extrabold tracking-wider shrink-0 ${
                      active ? "text-white" : "text-[var(--text-muted)]"
                    }`}
                  >
                    {item.shortCode}
                  </span>
                  <span className="truncate">{item.nativeName}</span>
                </span>
                {active && <Check className="w-3.5 h-3.5 shrink-0" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
};
