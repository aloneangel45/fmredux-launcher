import React, { useState } from "react";
import { Bug, ExternalLink, Eye, EyeOff, Lock, Mail, Minus, Rocket, ShieldCheck, Square, User, X } from "lucide-react";
import { APP_VERSION, api } from "../lib/tauri";
import type { AuthSessionStatus } from "../types";
import type { Translation } from "../i18n/tr";

interface AuthGateViewProps {
  t: Translation;
  lang: "tr" | "en";
  onToggleLang: () => void;
  onOpenBugReport: () => void;
  onAuthenticated: (status: AuthSessionStatus) => void;
}

export const AuthGateView: React.FC<AuthGateViewProps> = ({
  t,
  lang,
  onToggleLang,
  onOpenBugReport,
  onAuthenticated,
}) => {
  const [mode, setMode] = useState<"login" | "register">("login");
  const [displayName, setDisplayName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const res =
        mode === "login"
          ? await api.login(email.trim(), password)
          : await api.register(displayName.trim(), email.trim(), password, lang);
      if (res.authenticated && res.user) {
        onAuthenticated(res);
      } else {
        setError(lang === "en" ? "Authentication failed." : "Kimlik doğrulama başarısız.");
      }
    } catch (err) {
      setError(String(err));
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
          <button
            type="button"
            onClick={onToggleLang}
            className="px-3 py-1.5 rounded-full bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[10px] font-label font-extrabold uppercase tracking-wider text-[var(--text-secondary)] hover:text-white transition cursor-pointer"
          >
            {lang.toUpperCase()}
          </button>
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

            {error && (
              <div className="p-3 rounded-xl bg-red-500/15 border border-red-500/35 text-xs font-semibold text-red-300">
                {error}
              </div>
            )}

            <button
              type="submit"
              disabled={busy}
              className="fmredux-launch-btn w-full py-3 rounded-full text-white font-display font-extrabold text-sm flex items-center justify-center gap-2 disabled:opacity-60 cursor-pointer"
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
            <span>{mode === "login" ? t.auth.needAccountHint : t.auth.alreadyAccountHint}</span>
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
