import React from "react";
import { ExternalLink, Globe, MessageSquare, Newspaper } from "lucide-react";
import { api } from "../lib/tauri";
import type { AuthUser, NewsItem } from "../types";
import type { Translation } from "../i18n/tr";
import { CreatorApplySection } from "./CreatorApplySection";

interface CommunityViewProps {
  t: Translation;
  news: NewsItem[];
  user: AuthUser;
  onToast: (msg: string) => void;
}

export const CommunityView: React.FC<CommunityViewProps> = ({
  t,
  news,
  user,
  onToast,
}) => {
  const lead = news[0];
  return (
    <div className="h-full overflow-y-auto bg-[var(--bg-page)] stadium-ambient">
      {/* Cinematic Steam News Hub Hero Banner */}
      <div className="relative h-[260px] w-full overflow-hidden">
        <img
          src="/art/spiker_hero.jpg"
          alt="FMRedux Topluluk"
          className="w-full h-full object-cover"
        />
        <div className="absolute inset-0 bg-gradient-to-r from-[#060910] via-[#060910]/82 to-[#060910]/30" />
        <div className="absolute inset-0 bg-gradient-to-t from-[var(--bg-page)] via-transparent to-black/25" />

        <div className="absolute inset-0 max-w-6xl mx-auto px-8 flex flex-col justify-end pb-7 space-y-2">
          <div className="flex items-center gap-2.5">
            <span className="px-3 py-0.5 rounded-full bg-[var(--accent)] text-white font-label text-[11px] font-extrabold tracking-widest uppercase">
              {t.community.featuredBadge}
            </span>
            {lead && (
              <span className="text-xs text-[var(--text-secondary)] font-semibold">
                {lead.publishedAt}
              </span>
            )}
          </div>
          <h1 className="font-display font-black text-2xl sm:text-3xl text-white max-w-2xl">
            {lead ? lead.title : t.community.title}
          </h1>
          <p className="text-xs sm:text-sm text-[var(--text-secondary)] max-w-2xl leading-relaxed">
            {lead ? lead.summary : t.community.subtitle}
          </p>
        </div>
      </div>

      {/* Open 2-Column Steam News & Channels Layout */}
      <div className="max-w-6xl mx-auto px-8 py-8 grid grid-cols-1 lg:grid-cols-12 gap-9 pb-14">
        {/* Left: Editorial News Feed */}
        <div className="lg:col-span-8 space-y-4">
          <div className="pb-2 border-b border-white/[0.07] flex items-center gap-2 font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
            <Newspaper className="w-3.5 h-3.5" />
            {t.community.latestHeading}
          </div>

          <div className="divide-y divide-white/[0.06]">
            {news.map((item, idx) => (
              <article key={item.slug} className="py-5 flex flex-col sm:flex-row gap-4 items-start">
                <img
                  src={idx === 0 ? "/art/spiker_hero.jpg" : "/art/broadcast_ui_hero.jpg"}
                  alt=""
                  className="w-full sm:w-44 aspect-video rounded-xl object-cover shrink-0"
                />
                <div className="space-y-1.5 min-w-0">
                  <div className="text-[11px] font-semibold text-[var(--accent)]">
                    {item.publishedAt}
                  </div>
                  <h3 className="font-display font-bold text-base text-white">{item.title}</h3>
                  <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                    {item.summary}
                  </p>
                </div>
              </article>
            ))}
          </div>
        </div>

        {/* Right: Borderless Official Channels & Creator Note Rail */}
        <aside className="lg:col-span-4 space-y-6">
          <div className="space-y-2">
            <div className="pb-2 border-b border-white/[0.07] font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)]">
              {t.community.officialChannels}
            </div>

            <div className="divide-y divide-white/[0.06]">
              <button
                onClick={() => api.openExternal("https://x.com/aloneangel20_1")}
                className="w-full py-3.5 px-2.5 rounded-xl hover:bg-white/[0.04] text-left flex items-start justify-between gap-3 transition cursor-pointer"
              >
                <div className="flex items-start gap-3">
                  <div className="w-9 h-9 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-display font-black text-sm flex items-center justify-center shrink-0">
                    𝕏
                  </div>
                  <div>
                    <div className="font-display font-bold text-xs text-white">
                      {t.community.xTitle}
                    </div>
                    <p className="text-[11px] text-[var(--text-muted)] mt-0.5 leading-relaxed">
                      {t.community.xDesc}
                    </p>
                  </div>
                </div>
                <ExternalLink className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0 mt-1" />
              </button>

              <button
                onClick={() => api.openExternal("https://fmredux.com")}
                className="w-full py-3.5 px-2.5 rounded-xl hover:bg-white/[0.04] text-left flex items-start justify-between gap-3 transition cursor-pointer"
              >
                <div className="flex items-start gap-3">
                  <div className="w-9 h-9 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center shrink-0">
                    <Globe className="w-4 h-4" />
                  </div>
                  <div>
                    <div className="font-display font-bold text-xs text-white">
                      {t.community.webTitle}
                    </div>
                    <p className="text-[11px] text-[var(--text-muted)] mt-0.5 leading-relaxed">
                      {t.community.webDesc}
                    </p>
                  </div>
                </div>
                <ExternalLink className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0 mt-1" />
              </button>
            </div>
          </div>

          <div className="border-l-2 border-[var(--accent)] pl-4 py-1 space-y-1.5">
            <div className="font-display font-bold text-xs text-white flex items-center gap-1.5">
              <MessageSquare className="w-3.5 h-3.5 text-[var(--accent)]" />
              {t.community.forumNoteTitle}
            </div>
            <p className="text-[11px] text-[var(--text-secondary)] leading-relaxed">
              {t.community.forumNoteDesc}
            </p>
          </div>
        </aside>
      </div>

      <div className="max-w-6xl mx-auto px-8 pb-16">
        <CreatorApplySection t={t} user={user} onToast={onToast} />
      </div>
    </div>
  );
};
