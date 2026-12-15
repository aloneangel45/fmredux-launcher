import React, { useEffect, useState } from "react";
import { CheckCircle2, Heart, Loader2, Send, Sparkles, Store } from "lucide-react";
import { api } from "../lib/tauri";
import type { AuthUser } from "../types";
import type { Translation } from "../i18n/tr";

interface CreatorApplySectionProps {
  t: Translation;
  user: AuthUser;
  onToast: (msg: string) => void;
}

export const CreatorApplySection: React.FC<CreatorApplySectionProps> = ({
  t,
  user,
  onToast,
}) => {
  const c = t.creatorApply;
  const [creatorName, setCreatorName] = useState(user.displayName || "");
  const [category, setCategory] = useState(c.categories[0] ?? "Skin / UI");
  const [contactEmail, setContactEmail] = useState(user.email || "");
  const [socialHandle, setSocialHandle] = useState(user.discordUsername || "");
  const [portfolioUrl, setPortfolioUrl] = useState("");
  const [description, setDescription] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [submittedId, setSubmittedId] = useState<number | null>(null);

  useEffect(() => {
    if (!c.categories.includes(category)) {
      setCategory(c.categories[0] ?? "Skin / UI");
    }
  }, [c.categories, category]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (creatorName.trim().length < 2) {
      setError(c.validationShortName);
      return;
    }
    if (description.trim().length < 10) {
      setError(c.validationShortDesc);
      return;
    }
    setSubmitting(true);
    try {
      const res = await api.submitCreatorApplication({
        creatorName: creatorName.trim(),
        category,
        contactEmail: contactEmail.trim(),
        socialHandle: socialHandle.trim(),
        portfolioUrl: portfolioUrl.trim(),
        description: description.trim(),
      });
      setSubmittedId(res.id || 1);
      setDescription("");
      setPortfolioUrl("");
      onToast(t.toasts.creatorAppSent);
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section className="relative overflow-hidden rounded-3xl bg-gradient-to-br from-[#121726]/95 via-[#0D111D]/95 to-[#180B12]/90 border border-white/[0.08] p-6 sm:p-8">
      <div
        className="pointer-events-none absolute -top-24 -right-24 w-72 h-72 rounded-full opacity-25 blur-3xl"
        style={{ background: "radial-gradient(circle, #F21B2D 0%, transparent 70%)" }}
      />

      <div className="relative grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        {/* Left Pitch: Store Coming Soon & Creator Economics */}
        <div className="lg:col-span-5 space-y-4">
          <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-label text-[11px] font-extrabold tracking-[0.14em] uppercase">
            <Store className="w-3.5 h-3.5" />
            {c.badge}
          </div>

          <h2 className="font-display font-black text-2xl sm:text-3xl text-white leading-tight">
            {c.title}
          </h2>

          <p className="text-xs sm:text-sm text-[var(--text-secondary)] leading-relaxed">
            {c.subtitle}
          </p>

          <div className="flex flex-wrap gap-2 pt-1">
            <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-emerald-500/12 border border-emerald-500/25 text-emerald-300 text-[11px] font-bold">
              <Sparkles className="w-3 h-3" />
              {c.pillFree}
            </span>
            <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[var(--accent-soft)] border border-[var(--accent)]/30 text-white text-[11px] font-bold">
              <Heart className="w-3 h-3 text-[var(--accent)]" />
              {c.pillDonate}
            </span>
            <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-white/[0.05] border border-white/[0.08] text-[var(--text-secondary)] text-[11px] font-bold">
              {c.pillMarketSoon}
            </span>
          </div>
        </div>

        {/* Right Form: Live Submission to fmredux.com/panel */}
        <div className="lg:col-span-7 bg-[#080B12]/75 border border-white/[0.07] rounded-2xl p-5 sm:p-6">
          <div className="mb-4">
            <h3 className="font-display font-bold text-base text-white">{c.formTitle}</h3>
            <p className="text-[11px] text-[var(--text-muted)] mt-0.5">{c.formHint}</p>
          </div>

          {submittedId !== null ? (
            <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/25 p-5 space-y-3">
              <div className="flex items-center gap-2.5 text-emerald-300 font-display font-bold text-sm">
                <CheckCircle2 className="w-5 h-5 shrink-0" />
                <span>{c.successTitle}</span>
              </div>
              <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                {c.successBody}
              </p>
              <button
                type="button"
                onClick={() => setSubmittedId(null)}
                className="px-4 py-2 rounded-full bg-white/[0.07] hover:bg-white/[0.12] text-xs font-bold text-white transition cursor-pointer"
              >
                {c.submitAnother}
              </button>
            </div>
          ) : (
            <form onSubmit={handleSubmit} className="space-y-3.5">
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {c.nameLabel} *
                  </span>
                  <input
                    type="text"
                    value={creatorName}
                    onChange={(e) => setCreatorName(e.target.value)}
                    placeholder={c.namePlaceholder}
                    maxLength={80}
                    required
                    className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {c.categoryLabel}
                  </span>
                  <select
                    value={category}
                    onChange={(e) => setCategory(e.target.value)}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-[#101522] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white"
                  >
                    {c.categories.map((cat) => (
                      <option key={cat} value={cat} className="bg-[#0D111D] text-white">
                        {cat}
                      </option>
                    ))}
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {c.emailLabel}
                  </span>
                  <input
                    type="email"
                    value={contactEmail}
                    onChange={(e) => setContactEmail(e.target.value)}
                    placeholder={c.emailPlaceholder}
                    maxLength={160}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {c.socialLabel}
                  </span>
                  <input
                    type="text"
                    value={socialHandle}
                    onChange={(e) => setSocialHandle(e.target.value)}
                    placeholder={c.socialPlaceholder}
                    maxLength={120}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                  />
                </label>
              </div>

              <label className="block space-y-1">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {c.portfolioLabel}
                </span>
                <input
                  type="url"
                  value={portfolioUrl}
                  onChange={(e) => setPortfolioUrl(e.target.value)}
                  placeholder={c.portfolioPlaceholder}
                  maxLength={300}
                  className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                />
              </label>

              <label className="block space-y-1">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {c.descLabel} *
                </span>
                <textarea
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder={c.descPlaceholder}
                  rows={3}
                  maxLength={2400}
                  required
                  className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)] resize-none"
                />
              </label>

              {error && (
                <div className="px-3.5 py-2 rounded-xl bg-red-500/12 border border-red-500/30 text-red-300 text-xs">
                  {error}
                </div>
              )}

              <div className="flex justify-end pt-1">
                <button
                  type="submit"
                  disabled={submitting}
                  className="fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-bold flex items-center gap-2 disabled:opacity-60 cursor-pointer"
                >
                  {submitting ? (
                    <>
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      {c.submittingBtn}
                    </>
                  ) : (
                    <>
                      <Send className="w-3.5 h-3.5" />
                      {c.submitBtn}
                    </>
                  )}
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </section>
  );
};
