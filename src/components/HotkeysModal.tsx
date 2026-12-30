import React, { useEffect, useState } from "react";
import { Keyboard, Sparkles, Stethoscope, X } from "lucide-react";
import type { LanguageCode } from "../types";

interface HotkeysModalProps {
  lang: LanguageCode;
  onClose: () => void;
  onOpenDiagnostics: () => void;
  onClearCache: () => Promise<void>;
}

interface HotkeyRow {
  key: string;
  modTr: string;
  modEn: string;
  descTr: string;
  descEn: string;
  accent?: boolean;
}

const HOTKEY_ROWS: HotkeyRow[] = [
  {
    key: "F1",
    modTr: "3D Stadyum Yaması",
    modEn: "3D Stadiums",
    descTr: "Canlı Stadyum Kontrol Paneli (Kamera, Koreografi, Yarışma, LED, Atmosfer)",
    descEn: "Live Stadium Control Panel (Camera, Choreo, Competition, LED, Atmosphere)",
    accent: true,
  },
  {
    key: "F2",
    modTr: "Real Pitch & Weather",
    modEn: "Real Pitch & Weather",
    descTr: "Fotoğrafik Çim & Hava Durumu canlı ayar panelini aç / kapat",
    descEn: "Toggle live Photorealistic Turf & Weather control panel",
  },
  {
    key: "Shift+F2",
    modTr: "Real Pitch & Weather",
    modEn: "Real Pitch & Weather",
    descTr: "Anında Vanilya / Modlu saha A/B kıyas geçişi",
    descEn: "Instant Vanilla vs. Modded pitch A/B comparison toggle",
  },
  {
    key: "F3",
    modTr: "Süper Lig Atmosfer",
    modEn: "Süper Lig Atmosphere",
    descTr: "Canlı ses, tezahürat ve seremoni mikserini aç / kapat",
    descEn: "Toggle live crowd audio, chants & ceremony mixer",
  },
  {
    key: "F4 / Shift+F4",
    modTr: "Real Pitch & Weather",
    modEn: "Real Pitch & Weather",
    descTr: "Sinematik çim & hava fragman turu / manuel sahne geçişi",
    descEn: "Cinematic turf & weather showcase tour / manual scene cycle",
  },
  {
    key: "Ctrl+F4",
    modTr: "Real Pitch & Weather",
    modEn: "Real Pitch & Weather",
    descTr: "Vitrin & fragman üst etiketini gizle / göster",
    descEn: "Hide / show showcase overlay label",
  },
  {
    key: "F6",
    modTr: "TV Yayın & Skorbord",
    modEn: "Broadcast UI & Scoreboard",
    descTr: "Maç önü 4K yayın kartları (01→08) önizleme testi",
    descEn: "Preview 4K pre-match broadcast cards (01→08)",
  },
  {
    key: "F7",
    modTr: "Spiker + TV Yayın",
    modEn: "Commentary + Broadcast UI",
    descTr: "Maç önü TV Jeneriği & gece drone girişi önizlemesi",
    descEn: "Preview pre-match TV Intro & stadium drone flyover",
  },
  {
    key: "F8",
    modTr: "TV Yayın & Skorbord",
    modEn: "Broadcast UI & Scoreboard",
    descTr: "Canlı yayın bantları turu önizleme döngüsü",
    descEn: "Cycle live broadcast graphic banners",
  },
  {
    key: "Ctrl+F7 / F8",
    modTr: "TV Yayın Paketi",
    modEn: "Broadcast UI",
    descTr: "FB (Ctrl+F7) / BJK (Ctrl+F8) 80'+ maç sonu özel drama testi",
    descEn: "Test FB (Ctrl+F7) / BJK (Ctrl+F8) 80'+ full-time special drama",
  },
  {
    key: "Ctrl+F9",
    modTr: "Modüler Süper Lig Skorbord",
    modEn: "Modular Süper Lig Scoreboard",
    descTr: "17 canlı skorbord modülü önizleme turu",
    descEn: "Cycle through all 17 live scoreboard modules",
    accent: true,
  },
  {
    key: "Ctrl+Shift+F9",
    modTr: "Modüler Süper Lig Skorbord",
    modEn: "Modular Süper Lig Scoreboard",
    descTr: "11 yerleşim şablonu (V0–V10) arasında maç içi canlı geçiş",
    descEn: "Live-switch between all 11 layout presets (V0–V10)",
    accent: true,
  },
  {
    key: "F9",
    modTr: "Türkçe & İngilizce Spiker",
    modEn: "TR & EN Commentary",
    descTr: "Oyun içi Spiker Ayar Menüsünü aç / kapat",
    descEn: "Toggle the in-game Commentary Settings Menu",
    accent: true,
  },
  {
    key: "0",
    modTr: "Türkçe & İngilizce Spiker",
    modEn: "TR & EN Commentary",
    descTr: "Anında sessize al / geri aç (Hızlı Mute)",
    descEn: "Instant mute / unmute commentary audio",
    accent: true,
  },
  {
    key: "F10",
    modTr: "Club HUD",
    modEn: "Club HUD",
    descTr: "Görünüm modu geçişi (Akıllı → Her Zaman Açık → Kapalı)",
    descEn: "Cycle HUD mode (Smart → Always On → Off)",
  },
];

export const HotkeysModal: React.FC<HotkeysModalProps> = ({
  lang,
  onClose,
  onOpenDiagnostics,
  onClearCache,
}) => {
  const isTr = lang === "tr";
  const [busyCache, setBusyCache] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-2xl overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-2.5">
            <Keyboard className="w-5 h-5 text-[var(--accent)]" />
            <div>
              <h2 className="font-display font-black text-base text-white">
                {isTr ? "Oyun İçi Kısayollar & Hızlı Yardım" : "In-Game Hotkeys & Quick Help"}
              </h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                {isTr
                  ? "FM27 açıkken tüm mod menülerini ve önizlemeleri tek tuşla kontrol et."
                  : "Control mod menus and live previews directly inside FM27."}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label={isTr ? "Kapat" : "Close"}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-6 space-y-5">
          <div className="max-h-[56vh] overflow-y-auto divide-y divide-white/[0.06] rounded-2xl bg-white/[0.025] border border-white/[0.07]">
            {HOTKEY_ROWS.map((row) => (
              <div
                key={row.key}
                className="px-4 py-3 flex items-center justify-between gap-4 hover:bg-white/[0.03] transition"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="text-xs font-bold text-white flex items-center gap-2 flex-wrap">
                    <span>{isTr ? row.descTr : row.descEn}</span>
                  </div>
                  <div className="text-[11px] font-semibold text-[var(--text-muted)]">
                    {isTr ? row.modTr : row.modEn}
                  </div>
                </div>
                <span
                  className={`min-w-[52px] h-9 px-3 rounded-xl font-display font-black text-sm flex items-center justify-center shrink-0 border ${
                    row.accent
                      ? "bg-[var(--accent)]/18 border-[var(--accent)]/50 text-white shadow-[0_6px_18px_-8px_var(--accent-glow)]"
                      : "bg-white/[0.06] border-white/[0.14] text-slate-100"
                  }`}
                >
                  {row.key}
                </span>
              </div>
            ))}
          </div>

          {/* Quick Troubleshooter Strip */}
          <div className="rounded-2xl bg-[#0A101B] border border-white/[0.08] p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
            <div className="text-xs">
              <div className="font-bold text-white">
                {isTr ? "Hızlı Sorun Çözücü" : "Quick Troubleshooter"}
              </div>
              <div className="text-[11px] text-[var(--text-muted)] mt-0.5">
                {isTr
                  ? "Yüz/logo görünmüyorsa önbelleği temizle, mod açılmıyorsa Sağlık Doktorunu çalıştır."
                  : "Reset cache if graphics don't appear, or run Health Doctor if a mod isn't loading."}
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0 flex-wrap">
              <button
                disabled={busyCache}
                onClick={async () => {
                  setBusyCache(true);
                  try {
                    await onClearCache();
                  } finally {
                    setBusyCache(false);
                  }
                }}
                className="px-3.5 py-2 rounded-full bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/35 text-amber-200 text-xs font-bold flex items-center gap-1.5 transition cursor-pointer disabled:opacity-45"
              >
                <Sparkles className="w-3.5 h-3.5" />
                {isTr ? "Grafik Önbelleğini Temizle" : "Clear Graphics Cache"}
              </button>
              <button
                onClick={() => {
                  onClose();
                  onOpenDiagnostics();
                }}
                className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-bold flex items-center gap-1.5 cursor-pointer"
              >
                <Stethoscope className="w-3.5 h-3.5" />
                {isTr ? "Sağlık Doktoru" : "Health Doctor"}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
