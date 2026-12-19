import React, { useEffect, useState } from "react";
import {
  Camera,
  CheckCircle2,
  ImagePlus,
  RefreshCw,
  Save,
  Sparkles,
  Trash2,
  Tv,
  User,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { LanguageCode, ManagerPhotoState } from "../types";

interface ManagerPhotoCardProps {
  lang: LanguageCode;
  gameDir: string;
  onToast: (msg: string) => void;
}

export const ManagerPhotoCard: React.FC<ManagerPhotoCardProps> = ({
  lang,
  gameDir,
  onToast,
}) => {
  const isEn = lang !== "tr";
  const [state, setState] = useState<ManagerPhotoState | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [customName, setCustomName] = useState("");
  const [manualUid, setManualUid] = useState("");
  const [enabled, setEnabled] = useState(true);
  const [syncGameFaces, setSyncGameFaces] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const s = await api.getManagerPhotoState();
      setState(s);
      setCustomName(s.customName || "");
      setManualUid(s.manualUid > 0 ? String(s.manualUid) : "");
      setEnabled(s.enabled);
      setSyncGameFaces(s.syncGameFaces);
    } catch (e) {
      onToast(String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [gameDir]);

  const handleUpload = async () => {
    const picked = await api.pickImageFile();
    if (!picked) return;
    setBusy("upload");
    try {
      const next = await api.uploadManagerPhoto(picked);
      setState(next);
      setEnabled(next.enabled);
      setSyncGameFaces(next.syncGameFaces);
      onToast(
        isEn
          ? "Manager photo uploaded and activated across Broadcast UI & FM27!"
          : "Menajer fotoğrafı yüklendi ve tüm kartlarda aktif edildi!"
      );
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleSave = async (overrides?: {
    enabled?: boolean;
    syncGameFaces?: boolean;
  }) => {
    const nextEnabled = overrides?.enabled ?? enabled;
    const nextSync = overrides?.syncGameFaces ?? syncGameFaces;
    const parsedUid = Number.parseInt(manualUid.trim(), 10);
    const safeUid = Number.isFinite(parsedUid) && parsedUid > 0 ? parsedUid : 0;

    setBusy("save");
    try {
      const next = await api.saveManagerPhotoSettings(
        nextEnabled,
        customName.trim(),
        nextSync,
        safeUid
      );
      setState(next);
      setEnabled(next.enabled);
      setSyncGameFaces(next.syncGameFaces);
      onToast(
        isEn ? "Manager photo settings saved." : "Menajer fotoğrafı ayarları kaydedildi."
      );
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleRemove = async () => {
    setBusy("remove");
    try {
      const next = await api.removeManagerPhoto();
      setState(next);
      setEnabled(false);
      onToast(isEn ? "Manager photo removed." : "Menajer fotoğrafı kaldırıldı.");
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const displayName =
    customName.trim() ||
    state?.detectedName ||
    (isEn ? "YOUR MANAGER" : "TEKNİK DİREKTÖRÜN");
  const displayClub =
    state?.detectedClub || (isEn ? "YOUR CLUB" : "KARİYER KULÜBÜN");

  return (
    <div className="space-y-8">
      {/* Header */}
      <section>
        <div className="pb-3 border-b border-white/[0.07] flex items-center justify-between gap-4">
          <div>
            <h2 className="font-display font-extrabold text-lg text-white flex items-center gap-2">
              <Camera className="w-5 h-5 text-[var(--accent)]" />
              {isEn ? "Manager Portrait" : "Teknik Direktör Fotoğrafın"}
            </h2>
            <p className="text-xs text-[var(--text-muted)] mt-1">
              {isEn
                ? "Upload a PNG, JPG or WebP once — it activates automatically on Broadcast UI scorebug, pre-match coach cards, and FM27 in-game profile."
                : "PNG, JPG veya WebP fotoğrafını bir kez yükle — Broadcast UI skorbordunda, maç önü teknik direktör kartlarında ve FM27 oyun içi profilinde otomatik aktif olur."}
            </p>
          </div>
          <button
            onClick={load}
            disabled={loading}
            className="px-3 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold text-[var(--text-secondary)] hover:text-white inline-flex items-center gap-1.5 transition cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            {isEn ? "Refresh" : "Yenile"}
          </button>
        </div>

        {state && !state.gameDirConfigured && (
          <div className="mt-4 rounded-xl bg-amber-500/10 border border-amber-500/30 px-4 py-3 text-xs text-amber-200 font-medium">
            {isEn
              ? "Select your FM27 game folder under Settings → General first to activate your manager portrait."
              : "Menajer portreni aktif etmek için önce Ayarlar → Genel bölümünden FM27 oyun klasörünü seç."}
          </div>
        )}

        {/* Live Broadcast Preview + Upload CTA */}
        <div className="mt-5 grid grid-cols-1 md:grid-cols-12 gap-5 items-stretch">
          {/* Pre-Match Coach Card Preview */}
          <div className="md:col-span-5 rounded-2xl bg-gradient-to-b from-[#111625] to-[#0A0D16] border border-white/[0.08] p-4 flex flex-col justify-between relative overflow-hidden">
            <div className="absolute inset-x-0 top-0 h-1 bg-[#F21B2D]" />
            <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
              <span className="inline-flex items-center gap-1 text-white/80">
                <Tv className="w-3 h-3 text-[#F21B2D]" />
                {isEn ? "BROADCAST PREVIEW" : "YAYIN KARTI ÖNİZLEME"}
              </span>
              {state?.hasPhoto && enabled ? (
                <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400">
                  {isEn ? "ACTIVE" : "AKTİF"}
                </span>
              ) : (
                <span className="px-2 py-0.5 rounded-full bg-white/[0.06] text-[var(--text-muted)]">
                  {isEn ? "SILHOUETTE" : "BOŞ SİLÜET"}
                </span>
              )}
            </div>

            <div className="my-4 flex flex-col items-center">
              <div className="w-36 h-36 rounded-2xl bg-white/[0.03] border border-white/[0.08] flex items-end justify-center overflow-hidden relative">
                {state?.photoDataUrl && enabled ? (
                  <img
                    src={state.photoDataUrl}
                    alt="Manager Portrait"
                    className="w-full h-full object-contain object-bottom"
                  />
                ) : (
                  <div className="w-full h-full flex flex-col items-center justify-center text-white/20">
                    <User className="w-16 h-16" />
                  </div>
                )}
              </div>
              <div className="mt-3 text-center">
                <div className="text-[10px] font-bold uppercase tracking-wider text-[#F21B2D]">
                  {displayClub}
                </div>
                <div className="font-display font-black text-base text-white tracking-tight uppercase mt-0.5">
                  {displayName}
                </div>
              </div>
            </div>

            {/* Mini Scorebug Dropdown Preview */}
            <div className="rounded-xl bg-black/50 border border-white/[0.08] p-2.5 flex items-center gap-3">
              <div className="w-10 h-10 rounded-lg bg-white/[0.05] border border-white/[0.08] overflow-hidden shrink-0 flex items-center justify-center">
                {state?.photoDataUrl && enabled ? (
                  <img
                    src={state.photoDataUrl}
                    alt="Scorebug Avatar"
                    className="w-full h-full object-cover object-top"
                  />
                ) : (
                  <User className="w-5 h-5 text-white/25" />
                )}
              </div>
              <div className="min-w-0">
                <div className="text-[9px] font-extrabold uppercase tracking-wider text-[#F21B2D]">
                  {isEn ? "MANAGER · SCOREBUG" : "TEKNİK DİREKTÖR · SKORBORD"}
                </div>
                <div className="text-xs font-bold text-white truncate uppercase">
                  {displayName}
                </div>
              </div>
            </div>
          </div>

          {/* Upload & Controls */}
          <div className="md:col-span-7 rounded-2xl bg-white/[0.02] border border-white/[0.07] p-5 flex flex-col justify-between gap-4">
            <div className="space-y-4">
              <div>
                <div className="text-sm font-bold text-white">
                  {isEn ? "Upload Portrait Photo" : "Fotoğraf Yükle"}
                </div>
                <p className="text-xs text-[var(--text-muted)] mt-1 leading-relaxed">
                  {isEn
                    ? "Transparent background PNG looks sharpest on TV broadcast cards, but JPG and WebP are also converted automatically."
                    : "Arka planı şeffaf (cut-out) PNG TV kartlarında en keskin sonucu verir; JPG ve WebP dosyaları da otomatik PNG'ye dönüştürülür."}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2.5">
                <button
                  onClick={handleUpload}
                  disabled={busy !== null || !state?.gameDirConfigured}
                  className="px-4 py-2.5 rounded-xl bg-[#F21B2D] hover:bg-[#d91626] disabled:opacity-50 text-white text-xs font-bold inline-flex items-center gap-2 transition cursor-pointer shadow-lg shadow-[#F21B2D]/20"
                >
                  <ImagePlus className="w-4 h-4" />
                  {busy === "upload"
                    ? isEn
                      ? "Uploading..."
                      : "Yükleniyor..."
                    : state?.hasPhoto
                    ? isEn
                      ? "Change Photo (PNG/JPG)"
                      : "Fotoğrafı Değiştir (PNG/JPG)"
                    : isEn
                    ? "Select Photo & Activate"
                    : "Fotoğraf Seç ve Aktif Et"}
                </button>

                {state?.hasPhoto && (
                  <button
                    onClick={handleRemove}
                    disabled={busy !== null}
                    className="px-3.5 py-2.5 rounded-xl bg-white/[0.05] hover:bg-red-500/20 border border-white/[0.08] hover:border-red-500/40 text-xs font-semibold text-[var(--text-secondary)] hover:text-red-300 inline-flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    {isEn ? "Remove" : "Kaldır"}
                  </button>
                )}
              </div>

              {/* Active Toggle */}
              <div className="pt-3 border-t border-white/[0.06] space-y-3">
                <label className="flex items-center justify-between gap-3 cursor-pointer">
                  <div>
                    <div className="text-xs font-bold text-white">
                      {isEn ? "Show on Broadcast UI Cards & Scorebug" : "Broadcast UI Kartlarında ve Skorbordda Göster"}
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {isEn
                        ? "Applies instantly (even while FM27 is running)."
                        : "Oyun açıkken bile anında güncellenir, mod güncellemelerinde silinmez."}
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={enabled}
                    disabled={!state?.hasPhoto || busy !== null}
                    onChange={(e) => {
                      setEnabled(e.target.checked);
                      handleSave({ enabled: e.target.checked });
                    }}
                    className="w-4 h-4 accent-[#F21B2D] cursor-pointer"
                  />
                </label>

                <label className="flex items-center justify-between gap-3 cursor-pointer">
                  <div>
                    <div className="text-xs font-bold text-white flex items-center gap-1.5">
                      <Sparkles className="w-3.5 h-3.5 text-[#F21B2D]" />
                      {isEn ? "Sync to FM27 In-Game Profile (graphics/faces)" : "FM27 Oyun İçi Profile de Senkronla (Her Yerde Aktif)"}
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {isEn
                        ? "Automatically writes FMRedux_Manager/config.xml for your career UID."
                        : "Kariyer Menajer UID'in algılandığında Documents\\...\\graphics\\faces\\FMRedux_Manager klasörünü otomatik oluşturur."}
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={syncGameFaces}
                    disabled={busy !== null}
                    onChange={(e) => {
                      setSyncGameFaces(e.target.checked);
                      handleSave({ syncGameFaces: e.target.checked });
                    }}
                    className="w-4 h-4 accent-[#F21B2D] cursor-pointer"
                  />
                </label>
              </div>
            </div>

            {/* Detection Status Badge */}
            <div className="rounded-xl bg-black/30 border border-white/[0.06] px-3.5 py-2.5 flex items-center justify-between gap-3 text-[11px]">
              {state?.effectiveUid ? (
                <div className="flex items-center gap-2 text-emerald-400 font-semibold">
                  <CheckCircle2 className="w-4 h-4 shrink-0" />
                  <span>
                    {isEn
                      ? `Career UID Ready: ${state.effectiveUid}${state.gameFaceSynced ? " · In-Game Synced" : ""}`
                      : `Kariyer UID Hazır: ${state.effectiveUid}${state.gameFaceSynced ? " · Oyun İçi Senkronlu" : ""}`}
                  </span>
                </div>
              ) : (
                <div className="text-[var(--text-muted)]">
                  {isEn
                    ? "Enter a match once to auto-detect your FM27 Manager UID, or enter it below."
                    : "Oyun içi profil senkronu için bir maça gir (UID otomatik algılanır) veya aşağıya manuel yaz."}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>

      {/* Optional Name & Manual UID */}
      <section className="rounded-2xl bg-white/[0.02] border border-white/[0.07] p-5 space-y-4">
        <div className="text-sm font-bold text-white">
          {isEn ? "Optional Overrides" : "İsteğe Bağlı Özelleştirmeler"}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div>
            <label className="block text-[11px] font-semibold text-[var(--text-secondary)] mb-1.5">
              {isEn ? "Custom Manager Name (optional)" : "Özel Teknik Direktör Adı (opsiyonel)"}
            </label>
            <input
              type="text"
              value={customName}
              onChange={(e) => setCustomName(e.target.value)}
              placeholder={isEn ? "Leave empty to use in-game name" : "Boş bırakırsan oyundaki adın kullanılır"}
              maxLength={60}
              className="w-full px-3.5 py-2 rounded-xl bg-black/40 border border-white/[0.09] focus:border-[#F21B2D] outline-none text-xs text-white placeholder:text-white/25"
            />
          </div>

          <div>
            <label className="block text-[11px] font-semibold text-[var(--text-secondary)] mb-1.5">
              {isEn ? "FM27 Manager UID (optional)" : "FM27 Menajer UID (opsiyonel / otomatik algılanır)"}
            </label>
            <input
              type="text"
              inputMode="numeric"
              value={manualUid}
              onChange={(e) => setManualUid(e.target.value.replace(/[^0-9]/g, ""))}
              placeholder={
                state?.detectedUid
                  ? `${isEn ? "Auto-detected" : "Otomatik"}: ${state.detectedUid}`
                  : "Örn: 2002042100"
              }
              className="w-full px-3.5 py-2 rounded-xl bg-black/40 border border-white/[0.09] focus:border-[#F21B2D] outline-none text-xs text-white placeholder:text-white/25"
            />
          </div>
        </div>

        <div className="flex justify-end">
          <button
            onClick={() => handleSave()}
            disabled={busy !== null || !state?.gameDirConfigured}
            className="px-4 py-2 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] border border-white/[0.10] text-xs font-bold text-white inline-flex items-center gap-1.5 transition cursor-pointer disabled:opacity-50"
          >
            <Save className="w-3.5 h-3.5" />
            {busy === "save"
              ? isEn
                ? "Saving..."
                : "Kaydediliyor..."
              : isEn
              ? "Save Settings"
              : "Ayarları Kaydet"}
          </button>
        </div>
      </section>
    </div>
  );
};
