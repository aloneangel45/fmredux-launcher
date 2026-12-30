import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  KeyRound,
  Loader2,
  Mail,
  RefreshCw,
  Sparkles,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import { planTierLabel } from "../lib/platform";
import type {
  AuthUser,
  LanguageCode,
  LegalDocsBundle,
  RedeemCodeResult,
  UserEntitlements,
} from "../types";

interface RedeemCodeModalProps {
  lang: LanguageCode;
  user: AuthUser;
  entitlements: UserEntitlements | null;
  onRefreshAuth: () => void;
  onOpenLegal: (tab: keyof LegalDocsBundle) => void;
  onOpenProPlans?: () => void;
  onClose: () => void;
  onSuccess: (res: RedeemCodeResult) => void;
  onToast: (msg: string) => void;
}

function formatCodeInput(raw: string): string {
  const cleaned = raw.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 12);
  if (cleaned.length <= 4) return cleaned;
  if (cleaned.length <= 8) return `${cleaned.slice(0, 4)}-${cleaned.slice(4)}`;
  return `${cleaned.slice(0, 4)}-${cleaned.slice(4, 8)}-${cleaned.slice(8)}`;
}

export const RedeemCodeModal: React.FC<RedeemCodeModalProps> = ({
  lang,
  user,
  entitlements,
  onRefreshAuth,
  onOpenLegal,
  onOpenProPlans,
  onClose,
  onSuccess,
  onToast,
}) => {
  const isTr = lang === "tr";
  const [code, setCode] = useState("");
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [resendState, setResendState] = useState<"idle" | "sending" | "sent" | "error">("idle");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<RedeemCodeResult | null>(null);

  const emailVerified = Boolean(user.emailVerified || user.role === "admin");

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  const handleResend = async () => {
    setResendState("sending");
    try {
      await api.resendVerification(user.email);
      setResendState("sent");
      onToast(
        isTr
          ? `Doğrulama bağlantısı ${user.email} adresine tekrar gönderildi.`
          : `Verification email sent again to ${user.email}.`
      );
    } catch {
      setResendState("error");
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!emailVerified) {
      setError(
        isTr
          ? "Kod aktive etmek için önce e-posta adresini doğrulamalısın."
          : "Please verify your email address before redeeming a code."
      );
      return;
    }
    if (!termsAccepted) {
      setError(
        isTr
          ? "Devam etmek için Üyelik, 1 PC Cihaz Kilidi ve Dijital İade Sözleşmesi'ni onaylamalısın."
          : "Please accept the Membership, 1-PC License & Refund Terms to continue."
      );
      return;
    }
    const trimmed = code.trim();
    if (trimmed.replace(/[^A-Z0-9]/gi, "").length < 8) {
      setError(
        isTr
          ? "Lütfen geçerli bir aktivasyon kodu girin (örn. FMRX-XXXX-XXXX)."
          : "Please enter a valid activation code (e.g. FMRX-XXXX-XXXX)."
      );
      return;
    }
    setBusy(true);
    try {
      const res = await api.redeemProCode(trimmed);
      setResult(res);
      setCode("");
      onSuccess(res);
      onToast(res.message);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const currentTier = entitlements?.planTier ?? "free";

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-md overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-2.5">
            <div className="w-9 h-9 rounded-xl bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center shrink-0">
              <KeyRound className="w-4 h-4" />
            </div>
            <div>
              <h2 className="font-display font-black text-base text-white">
                {isTr ? "Kod Aktive Et" : "Redeem Code"}
              </h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                {isTr
                  ? "Shopier veya Patreon aktivasyon kodunu gir"
                  : "Enter your Shopier or Patreon activation code"}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={isTr ? "Kapat" : "Close"}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-6 space-y-4">
          {currentTier !== "free" && (
            <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/30 px-4 py-2.5 flex items-center justify-between gap-2 text-xs">
              <span className="text-emerald-200 font-semibold flex items-center gap-1.5">
                <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
                {isTr ? "Mevcut Üyelik:" : "Active Plan:"} {planTierLabel(currentTier, isTr)}
              </span>
              {entitlements?.planExpiresAt && (
                <span className="text-[11px] text-emerald-300/90">
                  {new Date(entitlements.planExpiresAt).toLocaleDateString(
                    isTr ? "tr-TR" : "en-US"
                  )}
                </span>
              )}
            </div>
          )}

          {!emailVerified && (
            <div className="rounded-2xl bg-amber-500/12 border border-amber-400/40 p-3.5 space-y-2.5 text-xs">
              <div className="flex items-start gap-2">
                <Mail className="w-4 h-4 text-amber-300 shrink-0 mt-0.5" />
                <div className="space-y-0.5">
                  <div className="font-bold text-amber-200">
                    {isTr ? "E-Posta Doğrulaması Zorunlu" : "Email Verification Required"}
                  </div>
                  <p className="text-[11px] text-amber-100/85 leading-relaxed">
                    {isTr
                      ? `${user.email} adresini doğrulamadan kod aktive edilemez.`
                      : `Verify ${user.email} before redeeming a code.`}
                  </p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={resendState === "sending"}
                  onClick={handleResend}
                  className="px-3 py-1 rounded-full bg-amber-500/20 hover:bg-amber-500/30 border border-amber-400/40 text-amber-100 font-bold text-[11px] transition cursor-pointer disabled:opacity-50"
                >
                  {resendState === "sending"
                    ? isTr ? "Gönderiliyor..." : "Sending..."
                    : resendState === "sent"
                      ? isTr ? "Gönderildi!" : "Sent!"
                      : isTr ? "Tekrar Gönder" : "Resend Email"}
                </button>
                <button
                  type="button"
                  onClick={onRefreshAuth}
                  className="px-3 py-1 rounded-full bg-white/[0.08] hover:bg-white/[0.14] border border-white/15 text-white font-bold text-[11px] inline-flex items-center gap-1 transition cursor-pointer"
                >
                  <RefreshCw className="w-3 h-3" />
                  {isTr ? "Doğruladım, Kontrol Et" : "Check Status"}
                </button>
              </div>
            </div>
          )}

          {result ? (
            <div className="rounded-2xl bg-emerald-500/12 border border-emerald-500/30 p-5 space-y-3 text-center">
              <CheckCircle2 className="w-10 h-10 text-emerald-400 mx-auto" />
              <div className="font-display font-black text-base text-white">
                {planTierLabel(result.tier, isTr)} {isTr ? "Aktif!" : "Unlocked!"}
              </div>
              <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                {result.message}
              </p>
              <button
                type="button"
                onClick={onClose}
                className="fmredux-launch-btn w-full py-2.5 rounded-full text-white text-xs font-display font-bold cursor-pointer"
              >
                {isTr ? "Tamam" : "Done"}
              </button>
            </div>
          ) : (
            <form onSubmit={handleSubmit} className="space-y-4">
              <div className="space-y-1.5">
                <label className="text-[11px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
                  {isTr ? "Aktivasyon Kodu" : "Activation Code"}
                </label>
                <input
                  type="text"
                  autoFocus
                  disabled={!emailVerified}
                  value={code}
                  onChange={(e) => setCode(formatCodeInput(e.target.value))}
                  placeholder="FMRX-XXXX-XXXX"
                  maxLength={14}
                  className="w-full px-4 py-3 rounded-2xl bg-black/40 border border-white/15 focus:border-[var(--accent)] outline-none text-center font-display font-extrabold text-base tracking-[0.18em] text-white placeholder:text-white/25 disabled:opacity-45"
                />
              </div>

              <label className="flex items-start gap-2.5 rounded-xl bg-white/[0.03] border border-white/10 p-3 text-[11px] text-[var(--text-secondary)] cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={termsAccepted}
                  onChange={(e) => setTermsAccepted(e.target.checked)}
                  className="mt-0.5 w-3.5 h-3.5 accent-[#F21B2D] cursor-pointer shrink-0"
                />
                <span className="leading-relaxed">
                  {isTr ? (
                    <>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("terms");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Üyelik, 1 PC Cihaz Kilidi ve İade Sözleşmesi
                      </button>
                      &apos;ni okudum, kabul ediyorum.
                    </>
                  ) : (
                    <>
                      I accept the{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("terms");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Membership, 1-PC License & Refund Terms
                      </button>
                      .
                    </>
                  )}
                </span>
              </label>

              {error && (
                <div className="px-3.5 py-2.5 rounded-xl bg-red-500/15 border border-red-500/35 text-xs font-semibold text-red-300">
                  {error}
                </div>
              )}

              <button
                type="submit"
                disabled={busy || !emailVerified || !termsAccepted}
                className="fmredux-launch-btn w-full py-3 rounded-full text-white text-xs font-display font-extrabold flex items-center justify-center gap-2 disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
              >
                {busy ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    {isTr ? "Doğrulanıyor..." : "Activating..."}
                  </>
                ) : (
                  <>
                    <KeyRound className="w-4 h-4" />
                    {isTr ? "Kodu Aktive Et" : "Activate Code"}
                  </>
                )}
              </button>

              <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                <span>
                  {isTr ? "Henüz kodun yok mu?" : "Don't have a code yet?"}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    onClose();
                    onOpenProPlans?.();
                  }}
                  className="font-semibold text-[var(--accent)] hover:underline inline-flex items-center gap-1 cursor-pointer"
                >
                  {isTr ? "FMRedux Pro Planları" : "View Pro Plans"}
                  <ExternalLink className="w-3 h-3" />
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </div>
  );
};
