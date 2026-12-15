import React from "react";
import { ArrowRight, HeartHandshake, Library, ShieldCheck, Store } from "lucide-react";
import type { AuthUser, BootstrapResponse, CatalogItem, DownloadProgress } from "../types";
import type { Translation } from "../i18n/tr";
import { CreatorApplySection } from "./CreatorApplySection";

interface SteamStoreViewProps {
  t: Translation;
  boot: BootstrapResponse;
  catalog: CatalogItem[];
  user: AuthUser;
  activeInstallId?: string | null;
  queuedIds?: string[];
  progress?: DownloadProgress | null;
  onInstallItem: (item: CatalogItem) => void;
  onRemoveQueued?: (modId: string) => void;
  onOpenInLibrary: (modId: string) => void;
  onToast: (msg: string) => void;
}

export const SteamStoreView: React.FC<SteamStoreViewProps> = ({
  t,
  boot,
  user,
  onOpenInLibrary,
  onToast,
}) => {
  const isEn = boot.state.settings.language === "en";

  return (
    <div className="h-full overflow-y-auto bg-[var(--bg-page)] stadium-ambient">
      <div className="max-w-5xl mx-auto px-6 py-8 space-y-7 pb-14">
        {/* FMRedux Store Coming Soon Hero */}
        <section className="rounded-[28px] bg-gradient-to-br from-[#121828] via-[#0B101B] to-[#080B12] border border-white/[0.08] p-7 shadow-2xl space-y-5 relative overflow-hidden">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="space-y-2.5 max-w-2xl">
              <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-[var(--accent)]/15 border border-[var(--accent)]/35 text-[11px] font-label font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                <Store className="w-3.5 h-3.5" />
                {isEn ? "FMREDUX STORE · COMING SOON" : "FMREDUX MAĞAZA · YAKINDA"}
              </div>
              <h1 className="font-display font-black text-2xl sm:text-3xl text-white">
                {isEn
                  ? "Community Mod Store & Creator Hub"
                  : "Topluluk Mod Mağazası & Yapımcı Merkezi"}
              </h1>
              <p className="text-sm text-[var(--text-secondary)] leading-relaxed">
                {isEn
                  ? "All FMRedux mods can already be installed directly from your Library. Soon, verified community creators will be able to publish their own skins, databases, facepacks, tactics, and plugins right here — free with custom creator donation bars, and optional paid releases later."
                  : "FMRedux'un tüm resmi modlarını doğrudan Kitaplık sekmesinden tek tıkla kurabilirsin. Çok yakında topluluk yapımcıları kendi skin, veritabanı, yüz/forma paketi, taktik ve eklentilerini buradan yayınlayabilecek; ücretsiz modlarda kendi bağış/destek barlarını ekleyebilecek ve ileride isteğe bağlı ücretli mod satışı yapabilecek."}
              </p>
            </div>

            <button
              onClick={() => onOpenInLibrary("__home__")}
              className="fmredux-launch-btn px-5 py-2.5 rounded-full text-white text-xs font-display font-bold flex items-center gap-2 shrink-0 cursor-pointer"
            >
              <Library className="w-4 h-4" />
              {isEn ? "Open Library" : "Kitaplığa Git"}
              <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 pt-2 border-t border-white/[0.06] text-xs">
            <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] p-3.5 flex items-start gap-2.5">
              <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
              <div>
                <div className="font-bold text-white">
                  {isEn ? "Verified & Safe" : "Doğrulanmış & Güvenli"}
                </div>
                <div className="text-[11px] text-[var(--text-muted)] mt-0.5">
                  {isEn
                    ? "Every mod is SHA-256 checked and installed cleanly via one-click."
                    : "Tüm modlar imza/hash kontrolünden geçer, tek tıkla kurulur."}
                </div>
              </div>
            </div>
            <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] p-3.5 flex items-start gap-2.5">
              <HeartHandshake className="w-4 h-4 text-[var(--accent)] shrink-0 mt-0.5" />
              <div>
                <div className="font-bold text-white">
                  {isEn ? "Creator Support Bars" : "Yapımcı Destek Barları"}
                </div>
                <div className="text-[11px] text-[var(--text-muted)] mt-0.5">
                  {isEn
                    ? "Publish free mods with your own Patreon, Shopier or BuyMeACoffee links."
                    : "Ücretsiz mod paylaş, kendi bağış ve destek linklerini doğrudan ekle."}
                </div>
              </div>
            </div>
            <div className="rounded-2xl bg-white/[0.03] border border-white/[0.06] p-3.5 flex items-start gap-2.5">
              <Store className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
              <div>
                <div className="font-bold text-white">
                  {isEn ? "Optional Paid Support" : "İleride Satın Alma Desteği"}
                </div>
                <div className="text-[11px] text-[var(--text-muted)] mt-0.5">
                  {isEn
                    ? "Paid mod distribution will roll out for verified creators next."
                    : "İsteyen onaylı yapımcılar için ücretli mod satışı da eklenecek."}
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* Full Creator / Modder Application Form */}
        <CreatorApplySection t={t} user={user} onToast={onToast} />
      </div>
    </div>
  );
};
