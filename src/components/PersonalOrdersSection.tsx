import React, { useState } from "react";
import {
  CheckCircle2,
  Clock,
  Crown,
  Download,
  Lock,
  PackageCheck,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { formatByteSize } from "../lib/format";
import type { CustomOrderItem, DownloadProgress, InstalledMod, LanguageCode } from "../types";

interface PersonalOrdersSectionProps {
  lang: LanguageCode | string;
  orders: CustomOrderItem[];
  installedMods: InstalledMod[];
  enabledIds: string[];
  busyId: string | null;
  progress?: DownloadProgress | null;
  fmRunning: boolean;
  onInstallOrder: (order: CustomOrderItem) => Promise<void>;
  onRefreshOrders?: () => Promise<void>;
  onOpenInstalled?: (modId: string) => void;
  showEmptyRefresh?: boolean;
}

const ORDER_TYPE_META: Record<
  string,
  { tr: string; en: string; img: string }
> = {
  streamer: {
    tr: "Yayıncı Özel Stüdyo",
    en: "Streamer Studio Pack",
    img: "/art/broadcast_ui_hero.jpg",
  },
  voice: {
    tr: "Kişiye Özel Menajer Sesi",
    en: "Custom Manager Voice",
    img: "/art/spiker_hero.jpg",
  },
  squad_voice: {
    tr: "Takım & Kanka Kadrosu Spiker",
    en: "Squad Commentary Pack",
    img: "/art/english_commentary_hero.jpg",
  },
  scoreboard: {
    tr: "Özel TV Skorboard Teması",
    en: "Custom TV Scoreboard",
    img: "/art/broadcast_ui_hero.jpg",
  },
  create_club: {
    tr: "Create-a-Club Forma & Arma",
    en: "Create-a-Club Kits & Crest",
    img: "/art/pack_kits_2d_hero.jpg",
  },
  atmosphere: {
    tr: "Özel Kulüp Atmosfer & Beste",
    en: "Custom Club Atmosphere",
    img: "/art/superlig_atmosfer_hero.jpg",
  },
  stadium: {
    tr: "Özel 3D Stadyum",
    en: "Custom 3D Stadium",
    img: "/art/superlig_stadyum_3d_hero.jpg",
  },
};

export const PersonalOrdersSection: React.FC<PersonalOrdersSectionProps> = ({
  lang,
  orders,
  installedMods,
  enabledIds,
  busyId,
  progress = null,
  fmRunning,
  onInstallOrder,
  onRefreshOrders,
  onOpenInstalled,
  showEmptyRefresh = false,
}) => {
  const isTr = lang === "tr";
  const [refreshing, setRefreshing] = useState(false);

  const handleRefresh = async () => {
    if (!onRefreshOrders || refreshing) return;
    setRefreshing(true);
    try {
      await onRefreshOrders();
    } finally {
      setRefreshing(false);
    }
  };

  if (orders.length === 0) {
    if (!showEmptyRefresh || !onRefreshOrders) return null;
    return (
      <div className="rounded-2xl bg-white/[0.03] border border-white/[0.08] px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs">
        <div className="flex items-center gap-2.5 text-[var(--text-secondary)]">
          <PackageCheck className="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span>
            {isTr
              ? "Özel siparişin teslim edildiğinde doğrudan burada ve Kitaplıkta tek tıkla kuruluma hazır görünür."
              : "Once your custom commission is delivered, it appears right here and in your Library ready for one-click install."}
          </span>
        </div>
        <button
          type="button"
          disabled={refreshing}
          onClick={() => void handleRefresh()}
          className="px-3.5 py-1.5 rounded-full bg-white/[0.07] hover:bg-white/[0.14] border border-white/15 text-white font-bold text-xs inline-flex items-center gap-1.5 transition cursor-pointer disabled:opacity-45"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
          {isTr ? "Siparişlerimi Kontrol Et" : "Check My Orders"}
        </button>
      </div>
    );
  }

  return (
    <section className="rounded-[24px] bg-gradient-to-br from-[#140B13] via-[#0C111E] to-[#0A0E18] border border-[var(--accent)]/40 p-5 space-y-4 shadow-[0_24px_64px_-28px_rgba(242,27,45,0.45)]">
      <div className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b border-white/[0.07]">
        <div className="space-y-0.5">
          <div className="inline-flex items-center gap-1.5 text-[10px] font-label font-extrabold uppercase tracking-[0.18em] text-[var(--accent)]">
            <Crown className="w-3.5 h-3.5" />
            {isTr ? "SANA ÖZEL PAKETLER" : "YOUR PERSONAL PACKS"}
          </div>
          <h3 className="font-display font-black text-lg text-white">
            {isTr
              ? `Hesabına Tanımlı Özel Siparişler (${orders.length})`
              : `Personal Commissions Assigned to You (${orders.length})`}
          </h3>
        </div>
        {onRefreshOrders && (
          <button
            type="button"
            disabled={refreshing}
            onClick={() => void handleRefresh()}
            className="px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/12 text-white font-bold text-xs inline-flex items-center gap-1.5 transition cursor-pointer disabled:opacity-45"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
            {isTr ? "Yenile" : "Refresh"}
          </button>
        )}
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {orders.map((ord) => {
          const meta = ORDER_TYPE_META[ord.orderType] ?? {
            tr: "Özel Paket",
            en: "Custom Pack",
            img: "/art/broadcast_ui_hero.jpg",
          };
          const targetModId = ord.modId ?? `fmredux.custom-${ord.orderRef.toLowerCase()}`;
          const installed = installedMods.find(
            (m) => m.id.toLowerCase() === targetModId.toLowerCase()
          );
          const isEnabled = installed ? enabledIds.includes(installed.id) : false;
          const hasNewVer =
            Boolean(installed && ord.version) &&
            installed!.activeVersion !== ord.version;
          const isDelivered = ord.status === "delivered" && Boolean(ord.downloadEndpoint);
          const isBusy = busyId === targetModId || busyId === ord.orderRef;
          const isActiveProgress = progress?.modId === targetModId;

          return (
            <div
              key={ord.orderRef}
              className="rounded-2xl bg-[#0A0F1A]/90 border border-white/[0.09] overflow-hidden flex flex-col justify-between"
            >
              <div>
                <div className="relative h-24 w-full overflow-hidden">
                  <img
                    src={meta.img}
                    alt={ord.title}
                    className="w-full h-full object-cover opacity-75"
                  />
                  <div className="absolute inset-0 bg-gradient-to-t from-[#0A0F1A] via-[#0A0F1A]/55 to-transparent" />
                  <div className="absolute top-2.5 left-3 flex items-center gap-1.5 flex-wrap">
                    <span className="px-2.5 py-0.5 rounded-full bg-black/70 border border-white/15 text-[10px] font-label font-extrabold uppercase tracking-wider text-white">
                      {isTr ? meta.tr : meta.en}
                    </span>
                    {ord.requiresLicense && (
                      <span className="px-2 py-0.5 rounded-full bg-[var(--accent)]/20 border border-[var(--accent)]/45 text-[10px] font-bold text-white inline-flex items-center gap-1">
                        <Lock className="w-2.5 h-2.5" /> 1 PC
                      </span>
                    )}
                  </div>
                  <div className="absolute top-2.5 right-3">
                    {isDelivered ? (
                      <span className="px-2.5 py-0.5 rounded-full bg-emerald-500/20 border border-emerald-400/45 text-emerald-200 text-[10px] font-bold inline-flex items-center gap-1">
                        <CheckCircle2 className="w-3 h-3" />
                        {isTr ? "Teslim Edildi" : "Ready"}
                      </span>
                    ) : ord.status === "in_progress" ? (
                      <span className="px-2.5 py-0.5 rounded-full bg-amber-500/20 border border-amber-400/45 text-amber-200 text-[10px] font-bold inline-flex items-center gap-1">
                        <Sparkles className="w-3 h-3" />
                        {isTr ? "Hazırlanıyor" : "In Production"}
                      </span>
                    ) : (
                      <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/20 text-slate-200 text-[10px] font-bold inline-flex items-center gap-1">
                        <Clock className="w-3 h-3" />
                        {isTr ? "Sırada" : "Queued"}
                      </span>
                    )}
                  </div>
                </div>

                <div className="px-4 pt-2 pb-3 space-y-1.5">
                  <div className="font-display font-extrabold text-sm text-white leading-snug">
                    {ord.title}
                  </div>
                  {ord.summary && (
                    <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                      {ord.summary}
                    </p>
                  )}
                  <div className="flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-muted)] pt-0.5">
                    <span>#{ord.orderRef}</span>
                    {ord.version && <span>· v{ord.version}</span>}
                    {ord.fileSizeBytes && ord.fileSizeBytes > 0 && (
                      <span>· {formatByteSize(ord.fileSizeBytes)}</span>
                    )}
                  </div>
                  {ord.notes && (
                    <div className="text-[11px] text-sky-200/90 bg-sky-500/10 border border-sky-400/25 rounded-xl px-3 py-1.5 mt-1">
                      {ord.notes}
                    </div>
                  )}
                </div>
              </div>

              <div className="px-4 pb-4 pt-1 flex flex-wrap items-center justify-between gap-2">
                {isDelivered ? (
                  <>
                    <button
                      type="button"
                      disabled={isBusy || fmRunning}
                      onClick={() => void onInstallOrder(ord)}
                      className="fmredux-launch-btn flex-1 py-2 px-4 rounded-full text-white text-xs font-display font-extrabold inline-flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
                    >
                      <Download className="w-3.5 h-3.5" />
                      {isBusy
                        ? isActiveProgress
                          ? progress?.stage === "installing"
                            ? isTr
                              ? `Kuruluyor %${progress.percent.toFixed(0)}`
                              : `Installing ${progress.percent.toFixed(0)}%`
                            : isTr
                              ? `İndiriliyor %${progress?.percent.toFixed(0)}`
                              : `Downloading ${progress?.percent.toFixed(0)}%`
                          : isTr
                            ? "Hazırlanıyor..."
                            : "Installing..."
                        : installed
                          ? hasNewVer
                            ? isTr
                              ? `Güncelle · v${ord.version}`
                              : `Update · v${ord.version}`
                            : isTr
                              ? "Yeniden Kur / Lisansı Yenile"
                              : "Reinstall / Refresh License"
                          : isTr
                            ? "Tek Tıkla Kur"
                            : "One-Click Install"}
                    </button>
                    {installed && onOpenInstalled && (
                      <button
                        type="button"
                        onClick={() => onOpenInstalled(installed.id)}
                        className="px-3.5 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] border border-white/15 text-white text-xs font-bold inline-flex items-center gap-1.5 transition cursor-pointer"
                      >
                        <ShieldCheck className="w-3.5 h-3.5 text-emerald-300" />
                        {isEnabled
                          ? isTr
                            ? "Aktif"
                            : "Active"
                          : isTr
                            ? "Aç"
                            : "Open"}
                      </button>
                    )}
                  </>
                ) : (
                  <div className="w-full py-2 px-3 rounded-full bg-white/[0.04] border border-white/[0.08] text-center text-[11px] font-semibold text-[var(--text-muted)]">
                    {isTr
                      ? "Paketin stüdyoda hazırlanıyor — teslim edildiğinde Tek Tıkla Kur butonu otomatik açılır."
                      : "Your pack is being crafted — the One-Click Install button will unlock automatically once delivered."}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
};
