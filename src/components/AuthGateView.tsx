import React, { useState } from "react";
import { Bug, CheckCircle2, ExternalLink, Eye, EyeOff, Lock, Mail, Minus, Rocket, ShieldCheck, Square, User, X } from "lucide-react";
import { APP_VERSION, api } from "../lib/tauri";
import type { AuthSessionStatus, LanguageCode, LegalDocsBundle } from "../types";
import type { Translation } from "../i18n/tr";
import { LanguageDropdown } from "./LanguageDropdown";

interface AuthGateViewProps {
  t: Translation;
  lang: LanguageCode;
  onSelectLang: (next: LanguageCode) => void;
  onOpenBugReport: () => void;
  onOpenLegal: (tab: keyof LegalDocsBundle) => void;
  onAuthenticated: (status: AuthSessionStatus) => void;
}

export const AuthGateView: React.FC<AuthGateViewProps> = ({
  t,
  lang,
  onSelectLang,
  onOpenBugReport,
  onOpenLegal,
  onAuthenticated,
}) => {
  const [mode, setMode] = useState<"login" | "register">("login");
  const [displayName, setDisplayName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pendingVerifyEmail, setPendingVerifyEmail] = useState<string | null>(null);
  const [resendState, setResendState] = useState<"idle" | "sending" | "sent" | "error">("idle");

  const handleResend = async (targetEmail: string) => {
    setResendState("sending");
    try {
      await api.resendVerification(targetEmail);
      setResendState("sent");
    } catch {
      setResendState("error");
    }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setPendingVerifyEmail(null);
    setResendState("idle");
    if (mode === "register" && !termsAccepted) {
      setError(
        lang === "tr"
          ? "Hesap oluşturmak için Üyelik Sözleşmesi ve Gizlilik Politikası'nı onaylamalısın."
          : "Please accept the Terms and Privacy Policy to create an account."
      );
      return;
    }
    setBusy(true);
    try {
      const res =
        mode === "login"
          ? await api.login(email.trim(), password)
          : await api.register(displayName.trim(), email.trim(), password, lang);
      if (res.verificationRequired) {
        setPendingVerifyEmail(res.pendingEmail || email.trim());
        setMode("login");
        return;
      }
      if (res.authenticated && res.user) {
        onAuthenticated(res);
      } else {
        setError(lang === "tr" ? "Kimlik doğrulama başarısız." : "Authentication failed.");
      }
    } catch (err) {
      const msg = String(err);
      if (msg.toLowerCase().includes("doğrulanmamış") || msg.toLowerCase().includes("not verified")) {
        setPendingVerifyEmail(email.trim());
      }
      setError(msg);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-[var(--bg-page)] text-[var(--text-primary)] overflow-hidden stadium-ambient">
      {/* Frameless Top Bar with Drag, TR/EN toggle, Window Controls */}
      <header
        onMouseDown={(e) => {
          if ((e.target as HTMLElement).closest("button")) return;
          api.windowControls.startDrag();
        }}
        className="h-14 shrink-0 flex items-center justify-between px-5 bg-[var(--bg-header)]/90 border-b border-white/[0.06] select-none"
      >
        <div className="flex items-center gap-3">
          <img
            src="/brand/wordmark-dark.svg"
            alt="FMREDUX"
            className="h-5 w-auto object-contain pointer-events-none"
          />
          <span className="px-2.5 py-0.5 rounded-full bg-white/[0.06] text-[10px] font-bold text-[var(--text-secondary)]">
            v{APP_VERSION}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={onOpenBugReport}
            className="px-3 py-1.5 rounded-full bg-white/[0.04] hover:bg-[var(--accent)] border border-white/[0.07] text-[10px] font-bold text-[var(--text-secondary)] hover:text-white flex items-center gap-1.5 transition cursor-pointer"
          >
            <Bug className="w-3 h-3 text-[var(--accent)]" />
            <span>{t.bugReport.btnLabel}</span>
          </button>
          <LanguageDropdown
            lang={lang}
            onSelectLang={onSelectLang}
            title={t.extra.chooseLanguageLabel}
          />
          <div className="w-px h-4 bg-white/10 mx-1" />
          <button
            type="button"
            onClick={() => api.windowControls.minimize()}
            className="p-2 rounded-full hover:bg-white/[0.08] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
            aria-label={t.topbar.minimizeAria}
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => api.windowControls.toggleMax()}
            className="p-2 rounded-full hover:bg-white/[0.08] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
            aria-label={t.topbar.maximizeAria}
          >
            <Square className="w-3 h-3" />
          </button>
          <button
            type="button"
            onClick={() => api.windowControls.close()}
            className="p-2 rounded-full hover:bg-[var(--accent)] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
            aria-label={t.topbar.closeAria}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </header>

      {/* Main Centered Login Card */}
      <main className="flex-1 flex items-center justify-center p-6 overflow-y-auto">
        <div className="surface-card rounded-[28px] w-full max-w-md p-8 space-y-6 border border-white/10 shadow-[0_32px_90px_-24px_rgba(0,0,0,0.85)]">
          <div className="space-y-2 text-center">
            <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-label text-[11px] font-extrabold uppercase tracking-[0.16em]">
              <ShieldCheck className="w-3.5 h-3.5" /> {t.auth.badge}
            </div>
            <h1 className="font-display font-black text-2xl text-white">{t.auth.headline}</h1>
            <p className="text-xs text-[var(--text-secondary)] leading-relaxed">{t.auth.subhead}</p>
          </div>

          {/* Login / Register Mode Switch */}
          <div className="grid grid-cols-2 gap-1.5 p-1 rounded-full bg-white/[0.04] border border-white/[0.07]">
            <button
              type="button"
              onClick={() => {
                setMode("login");
                setError(null);
              }}
              className={`py-2 rounded-full text-xs font-display font-bold transition cursor-pointer ${
                mode === "login"
                  ? "bg-[var(--accent)] text-white shadow"
                  : "text-[var(--text-muted)] hover:text-white"
              }`}
            >
              {t.auth.loginTab}
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("register");
                setError(null);
              }}
              className={`py-2 rounded-full text-xs font-display font-bold transition cursor-pointer ${
                mode === "register"
                  ? "bg-[var(--accent)] text-white shadow"
                  : "text-[var(--text-muted)] hover:text-white"
              }`}
            >
              {t.auth.registerTab}
            </button>
          </div>

          <form onSubmit={submit} className="space-y-4">
            {mode === "register" && (
              <div className="space-y-1.5">
                <label className="text-[11px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
                  {t.auth.displayNameLabel}
                </label>
                <div className="relative">
                  <User className="w-4 h-4 text-[var(--text-muted)] absolute left-3.5 top-1/2 -translate-y-1/2" />
                  <input
                    type="text"
                    required
                    minLength={2}
                    maxLength={50}
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    placeholder={t.auth.displayNamePlaceholder}
                    className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-white/[0.04] border border-white/10 focus:border-[var(--accent)] text-xs text-white outline-none transition"
                  />
                </div>
              </div>
            )}

            <div className="space-y-1.5">
              <label className="text-[11px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
                {t.auth.emailLabel}
              </label>
              <div className="relative">
                <Mail className="w-4 h-4 text-[var(--text-muted)] absolute left-3.5 top-1/2 -translate-y-1/2" />
                <input
                  type="email"
                  required
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder={t.auth.emailPlaceholder}
                  className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-white/[0.04] border border-white/10 focus:border-[var(--accent)] text-xs text-white outline-none transition"
                />
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <label className="text-[11px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
                  {t.auth.passwordLabel}
                </label>
                {mode === "login" && (
                  <button
                    type="button"
                    onClick={() => api.openExternal("https://fmredux.com/sifremi-unuttum").catch(() => {})}
                    className="text-[11px] font-semibold text-[var(--accent)] hover:underline cursor-pointer"
                  >
                    {t.auth.forgotPassword}
                  </button>
                )}
              </div>
              <div className="relative">
                <Lock className="w-4 h-4 text-[var(--text-muted)] absolute left-3.5 top-1/2 -translate-y-1/2" />
                <input
                  type={showPass ? "text" : "password"}
                  required
                  minLength={mode === "register" ? 8 : 1}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={t.auth.passwordPlaceholder}
                  className="w-full pl-10 pr-10 py-2.5 rounded-xl bg-white/[0.04] border border-white/10 focus:border-[var(--accent)] text-xs text-white outline-none transition"
                />
                <button
                  type="button"
                  onClick={() => setShowPass(!showPass)}
                  className="absolute right-3 top-1/2 -translate-y-1/2 text-[var(--text-muted)] hover:text-white cursor-pointer"
                >
                  {showPass ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                </button>
              </div>
            </div>

            {pendingVerifyEmail && (
              <div className="p-3 rounded-xl bg-emerald-500/12 border border-emerald-500/35 text-xs text-emerald-200 space-y-2">
                <div className="flex items-start gap-2 font-semibold">
                  <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400 mt-0.5" />
                  <span>
                    {lang === "tr"
                      ? "Doğrulama bağlantısı e-postana gönderildi. Gelen kutundaki bağlantıya tıklayıp aşağıdan giriş yap."
                      : "A verification link was sent to your email. Click the link in your inbox, then sign in below."}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11px] text-emerald-100/80 truncate">{pendingVerifyEmail}</span>
                  <button
                    type="button"
                    disabled={resendState === "sending"}
                    onClick={() => handleResend(pendingVerifyEmail)}
                    className="px-2.5 py-1 rounded-full bg-emerald-500/20 hover:bg-emerald-500/30 text-[11px] font-bold text-emerald-100 shrink-0 transition cursor-pointer disabled:opacity-50"
                  >
                    {resendState === "sending"
                      ? lang === "tr" ? "Gönderiliyor..." : "Sending..."
                      : resendState === "sent"
                        ? lang === "tr" ? "Gönderildi!" : "Sent!"
                        : lang === "tr" ? "Tekrar Gönder" : "Resend"}
                  </button>
                </div>
                {resendState === "error" && (
                  <p className="text-[11px] text-red-300">
                    {lang === "tr" ? "Tekrar gönderilemedi. Birkaç dakika sonra dene." : "Could not resend email. Try again shortly."}
                  </p>
                )}
              </div>
            )}

            {error && (
              <div className="p-3 rounded-xl bg-red-500/15 border border-red-500/35 text-xs font-semibold text-red-300">
                {error}
              </div>
            )}

            {mode === "register" && (
              <label className="flex items-start gap-2.5 rounded-xl bg-white/[0.03] border border-white/10 p-3 text-[11px] text-[var(--text-secondary)] cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={termsAccepted}
                  onChange={(e) => setTermsAccepted(e.target.checked)}
                  className="mt-0.5 w-3.5 h-3.5 accent-[#F21B2D] cursor-pointer shrink-0"
                />
                <span className="leading-relaxed">
                  {lang === "tr" ? (
                    <>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("terms");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Üyelik &amp; Satış Sözleşmesi
                      </button>
                      {" "}ve{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("privacy");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Gizlilik Politikası (KVKK)
                      </button>
                      &apos;nı okudum, kabul ediyorum.
                    </>
                  ) : (
                    <>
                      I agree to the{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("terms");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Terms &amp; Refund Policy
                      </button>
                      {" "}and{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          onOpenLegal("privacy");
                        }}
                        className="font-bold text-white underline decoration-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        Privacy Policy
                      </button>
                      .
                    </>
                  )}
                </span>
              </label>
            )}

            <button
              type="submit"
              disabled={busy || (mode === "register" && !termsAccepted)}
              className="fmredux-launch-btn w-full py-3 rounded-full text-white font-display font-extrabold text-sm flex items-center justify-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
            >
              <Rocket className="w-4 h-4" />
              {busy
                ? mode === "login"
                  ? t.auth.loggingIn
                  : t.auth.registering
                : mode === "login"
                  ? t.auth.loginBtn
                  : t.auth.registerBtn}
            </button>
          </form>

          <div className="pt-3 border-t border-white/[0.06] flex items-center justify-between text-[11px] text-[var(--text-muted)]">
            <button
              type="button"
              onClick={() => onOpenLegal("terms")}
              className="font-semibold text-[var(--text-secondary)] hover:text-white hover:underline cursor-pointer"
            >
              {t.about.tabTerms}
            </button>
            <button
              type="button"
              onClick={() => api.openExternal("https://fmredux.com").catch(() => {})}
              className="shrink-0 ml-3 font-semibold text-white hover:text-[var(--accent)] flex items-center gap-1 transition cursor-pointer"
            >
              {t.auth.openWebsite} <ExternalLink className="w-3 h-3" />
            </button>
          </div>
        </div>
      </main>
    </div>
  );
};
