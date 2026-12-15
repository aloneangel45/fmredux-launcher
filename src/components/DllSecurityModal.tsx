import React, { useEffect } from "react";
import { ShieldAlert, ShieldCheck, X } from "lucide-react";
import type { Translation } from "../i18n/tr";

interface DllSecurityModalProps {
  t: Translation;
  modName: string;
  verified: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export const DllSecurityModal: React.FC<DllSecurityModalProps> = ({
  t,
  modName,
  verified,
  onConfirm,
  onCancel,
}) => {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onCancel();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-md p-6 space-y-4 border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-2xl bg-amber-500/15 text-amber-400 flex items-center justify-center shrink-0">
              <ShieldAlert className="w-5 h-5" />
            </div>
            <div>
              <h3 className="font-display font-black text-base">{t.securityModal.title}</h3>
              <p className="text-xs text-[var(--text-muted)]">{modName}</p>
            </div>
          </div>
          <button
            onClick={onCancel}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <p className="text-sm text-[var(--text-secondary)] leading-relaxed">{t.securityModal.body}</p>

        <div
          className={`p-3.5 rounded-2xl border text-xs flex items-center gap-2 ${
            verified
              ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-300"
              : "bg-red-500/10 border-red-500/30 text-red-300"
          }`}
        >
          <ShieldCheck className="w-4 h-4 shrink-0" />
          {verified
            ? t.securityModal.verifiedBanner
            : t.securityModal.unsignedBanner}
        </div>

        <div className="flex items-center justify-end gap-2 pt-2">
          <button
            onClick={onCancel}
            className="px-4 py-2 rounded-full text-xs font-semibold text-[var(--text-secondary)] hover:bg-white/[0.06] transition cursor-pointer"
          >
            {t.securityModal.cancel}
          </button>
          <button
            onClick={onConfirm}
            className="fmredux-launch-btn px-5 py-2 rounded-full text-xs font-display font-bold text-white cursor-pointer"
          >
            {t.securityModal.confirm}
          </button>
        </div>
      </div>
    </div>
  );
};
