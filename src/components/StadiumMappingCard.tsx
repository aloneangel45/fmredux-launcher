import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  Building2,
  CheckCircle2,
  Info,
  Layers,
  Plus,
  RefreshCw,
  RotateCcw,
  Shield,
  Trash2,
  Zap,
} from "lucide-react";
import { api } from "../lib/tauri";
import type {
  CustomStadiumMappings,
  ExternalStadiumPriority,
  LanguageCode,
  StadiumKey,
  StadiumMappingsResponse,
} from "../types";

interface StadiumMappingCardProps {
  lang: LanguageCode;
  gameDir: string;
  onToast: (msg: string) => void;
}

const STADIUM_META: Array<{
  key: StadiumKey;
  title: string;
  club: string;
  defaultClubId: number;
  defaultStadiumId?: number;
  accentClass: string;
}> = [
  {
    key: "kadikoy",
    title: "Chobani Stadyumu Şükrü Saracoğlu",
    club: "Fenerbahçe",
    defaultClubId: 1870,
    defaultStadiumId: 1301242,
    accentClass: "text-amber-300",
  },
  {
    key: "rams_park",
    title: "RAMS Park",
    club: "Galatasaray",
    defaultClubId: 1871,
    accentClass: "text-red-300",
  },
  {
    key: "tupras",
    title: "Tüpraş Stadyumu",
    club: "Beşiktaş",
    defaultClubId: 1866,
    accentClass: "text-slate-200",
  },
  {
    key: "papara_park",
    title: "Turkcell Park / Şenol Güneş",
    club: "Trabzonspor",
    defaultClubId: 1879,
    accentClass: "text-sky-300",
  },
];

function stadiumLabel(key: string): string {
  const found = STADIUM_META.find((s) => s.key === key);
  return found ? `${found.title} (${found.club})` : key;
}

export const StadiumMappingCard: React.FC<StadiumMappingCardProps> = ({
  lang,
  gameDir,
  onToast,
}) => {
  const isEn = lang !== "tr";
  const [state, setState] = useState<StadiumMappingsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);

  const [mapType, setMapType] = useState<"club" | "stadium">("club");
  const [idInput, setIdInput] = useState("");
  const [targetStadium, setTargetStadium] = useState<StadiumKey>("kadikoy");
  const [disabledClubInput, setDisabledClubInput] = useState("");
  const [confirmReset, setConfirmReset] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const res = await api.getStadiumMappings();
      setState(res);
    } catch (e) {
      onToast(String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [gameDir]);

  const persist = async (next: CustomStadiumMappings, toastOk: string, key = "save") => {
    setBusy(key);
    try {
      const res = await api.saveStadiumMappings(next);
      setState(res);
      setConfirmReset(false);
      onToast(toastOk);
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleAddMapping = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!state) return;
    const raw = idInput.trim();
    if (!/^\d+$/.test(raw) || Number(raw) <= 0) {
      onToast(
        isEn
          ? "Please enter a valid positive numeric ID."
          : "Lütfen yalnızca pozitif tam sayı bir ID girin."
      );
      return;
    }
    const cleanId = String(Number(raw));
    const current = state.mappings;
    const next: CustomStadiumMappings =
      mapType === "club"
        ? {
            ...current,
            version: 1,
            clubMappings: {
              ...current.clubMappings,
              [cleanId]: targetStadium,
            },
          }
        : {
            ...current,
            version: 1,
            stadiumMappings: {
              ...current.stadiumMappings,
              [cleanId]: targetStadium,
            },
          };
    await persist(
      next,
      isEn
        ? `Mapped ${mapType === "club" ? "Club" : "Stadium"} #${cleanId} → ${targetStadium} (hot-reload active).`
        : `${mapType === "club" ? "Kulüp" : "Stadyum"} #${cleanId} → ${targetStadium} eşleştirildi (anında aktif).`,
      "add_map"
    );
    setIdInput("");
  };

  const handleDeleteMapping = async (type: "club" | "stadium", id: string) => {
    if (!state) return;
    const current = state.mappings;
    if (type === "club") {
      const nextMap = { ...current.clubMappings };
      delete nextMap[id];
      await persist(
        { ...current, version: 1, clubMappings: nextMap },
        isEn ? `Removed Club #${id} mapping.` : `Kulüp #${id} eşleştirmesi silindi.`,
        `del_club_${id}`
      );
    } else {
      const nextMap = { ...current.stadiumMappings };
      delete nextMap[id];
      await persist(
        { ...current, version: 1, stadiumMappings: nextMap },
        isEn ? `Removed Stadium #${id} mapping.` : `Stadyum #${id} eşleştirmesi silindi.`,
        `del_stad_${id}`
      );
    }
  };

  const handleToggleDisabledStadium = async (key: StadiumKey) => {
    if (!state) return;
    const current = state.mappings;
    const isDisabled = current.disabledStadiums.includes(key);
    const nextDisabled = isDisabled
      ? current.disabledStadiums.filter((k) => k !== key)
      : [...current.disabledStadiums, key];
    await persist(
      { ...current, version: 1, disabledStadiums: nextDisabled },
      isDisabled
        ? isEn
          ? `${key} enabled.`
          : `${key} tekrar aktif edildi.`
        : isEn
          ? `${key} disabled.`
          : `${key} devre dışı bırakıldı.`,
      `stad_${key}`
    );
  };

  const handleToggleDisabledClub = async (clubId: number) => {
    if (!state) return;
    const current = state.mappings;
    const isDisabled = current.disabledClubs.includes(clubId);
    const nextClubs = isDisabled
      ? current.disabledClubs.filter((id) => id !== clubId)
      : [...current.disabledClubs, clubId];
    await persist(
      { ...current, version: 1, disabledClubs: nextClubs },
      isDisabled
        ? isEn
          ? `Club #${clubId} re-enabled for FMRedux stadiums.`
          : `Kulüp #${clubId} tekrar FMRedux stadyumlarına açıldı.`
        : isEn
          ? `Club #${clubId} handed over to vanilla / external mod.`
          : `Kulüp #${clubId} vanilya / harici moda bırakıldı.`,
      `club_${clubId}`
    );
  };

  const handleAddDisabledClub = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!state) return;
    const raw = disabledClubInput.trim();
    if (!/^\d+$/.test(raw) || Number(raw) <= 0) {
      onToast(
        isEn
          ? "Please enter a valid positive ClubID."
          : "Lütfen pozitif tam sayı bir ClubID girin."
      );
      return;
    }
    const id = Number(raw);
    if (state.mappings.disabledClubs.includes(id)) {
      setDisabledClubInput("");
      return;
    }
    await persist(
      {
        ...state.mappings,
        version: 1,
        disabledClubs: [...state.mappings.disabledClubs, id],
      },
      isEn
        ? `Club #${id} added to disabled list.`
        : `Kulüp #${id} devre dışı kulüpler listesine eklendi.`,
      "add_dis_club"
    );
    setDisabledClubInput("");
  };

  const handlePriorityChange = async (priority: ExternalStadiumPriority) => {
    if (!state || state.externalStadiumPriority === priority) return;
    setBusy("priority");
    try {
      const res = await api.setExternalStadiumPriority(priority);
      setState(res);
      onToast(
        priority === "FMReduxFirst"
          ? isEn
            ? "Priority set to FMRedux First."
            : "Harici mod önceliği: Önce FMRedux olarak kaydedildi."
          : isEn
            ? "Priority set to External Mod First (Tigrotto / BassyBoy)."
            : "Harici mod önceliği: Önce Harici Mod (Tigrotto / BassyBoy) olarak kaydedildi."
      );
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleResetAll = async () => {
    setBusy("reset");
    try {
      const res = await api.resetStadiumMappings();
      setState(res);
      setConfirmReset(false);
      onToast(
        isEn
          ? "All custom stadium mappings reset to defaults."
          : "Tüm özel stadyum eşleştirmeleri sıfırlandı."
      );
    } catch (e) {
      onToast(String(e));
    } finally {
      setBusy(null);
    }
  };

  if (loading && !state) {
    return (
      <div className="rounded-2xl bg-white/[0.03] border border-white/[0.08] p-6 text-xs text-[var(--text-muted)] flex items-center gap-2.5">
        <RefreshCw className="w-4 h-4 animate-spin text-[var(--accent)]" />
        <span>{isEn ? "Loading stadium mappings..." : "Stadyum eşleştirmeleri yükleniyor..."}</span>
      </div>
    );
  }

  if (!state?.gameDirConfigured) {
    return (
      <div className="rounded-2xl bg-amber-500/10 border border-amber-400/30 p-5 text-xs text-amber-100 flex items-center gap-3">
        <AlertTriangle className="w-5 h-5 text-amber-300 shrink-0" />
        <div>
          <div className="font-bold text-white">
            {isEn ? "FM27 Game Folder Not Set" : "FM27 Oyun Klasörü Seçilmedi"}
          </div>
          <div className="mt-0.5 text-amber-200/85">
            {isEn
              ? "Please select your FM27 folder in Settings to edit custom_mappings.json."
              : "Özel stadyum eşleştirmelerini düzenlemek için önce Ayarlar'dan FM27 oyun klasörünü seçin."}
          </div>
        </div>
      </div>
    );
  }

  const clubEntries = Object.entries(state.mappings.clubMappings).sort(
    ([a], [b]) => Number(a) - Number(b)
  );
  const stadiumEntries = Object.entries(state.mappings.stadiumMappings).sort(
    ([a], [b]) => Number(a) - Number(b)
  );
  const totalRules =
    clubEntries.length +
    stadiumEntries.length +
    state.mappings.disabledClubs.length +
    state.mappings.disabledStadiums.length;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="rounded-2xl bg-gradient-to-br from-[#121828] via-[#0D121F] to-[#0A0D16] border border-white/[0.08] p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1.5 min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="font-label text-[11px] font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
              {isEn ? "CUSTOM STADIUM MAPPING" : "ÖZEL STADYUM EŞLEŞTİRME"}
            </span>
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-400/35 text-[10px] font-bold text-emerald-300">
              <Zap className="w-3 h-3" />
              {isEn ? "Live Hot-Reload" : "Oyunu Kapatmadan Anında Aktif"}
            </span>
            {!state.pluginInstalled && (
              <span className="px-2 py-0.5 rounded-full bg-amber-500/15 border border-amber-400/35 text-[10px] font-bold text-amber-200">
                {isEn ? "Plugin DLL Not Detected" : "FMReduxStadiums.dll Henüz Kurulu Değil"}
              </span>
            )}
          </div>
          <h3 className="font-display font-black text-lg text-white">
            {isEn
              ? "Map Clubs & Stadiums to FMRedux 3D Venues"
              : "Kulüp ve Stadyumları 3D Stadyumlarla Eşleştir"}
          </h3>
          <p className="text-xs text-[var(--text-secondary)]">
            {isEn
              ? "Writes UTF-8 custom_mappings.json atomically for FMReduxStadiums v5.6.4+. Changes apply immediately without restarting FM27."
              : "FMReduxStadiums v5.6.4+ için custom_mappings.json dosyasını atomik (UTF-8, BOMsuz) kaydeder. Oyun açıkken bile anında okunur."}
          </p>
        </div>

        <button
          onClick={() => void load()}
          disabled={loading || busy !== null}
          className="px-3.5 py-2 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.10] text-xs font-semibold text-white flex items-center gap-1.5 transition cursor-pointer disabled:opacity-45"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          {isEn ? "Refresh" : "Yenile"}
        </button>
      </div>

      {/* Corrupt JSON Banner */}
      {state.corruptError && (
        <div className="rounded-2xl bg-red-500/12 border border-red-500/40 p-4 flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-start gap-3 min-w-0">
            <AlertTriangle className="w-5 h-5 text-red-400 shrink-0 mt-0.5" />
            <div className="text-xs space-y-1 min-w-0">
              <div className="font-bold text-white">
                {isEn
                  ? "custom_mappings.json is Corrupted or Invalid"
                  : "custom_mappings.json Bozuk veya Okunamadı"}
              </div>
              <div className="text-red-200/90 break-words">{state.corruptError}</div>
            </div>
          </div>
          <button
            disabled={busy !== null}
            onClick={() => void handleResetAll()}
            className="px-4 py-2 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-bold shrink-0 cursor-pointer disabled:opacity-50"
          >
            {isEn ? "Reset to Clean Default" : "Dosyayı Sıfırla"}
          </button>
        </div>
      )}

      {/* External Mod Priority Toggle */}
      <section className="rounded-2xl bg-white/[0.03] border border-white/[0.08] p-5 space-y-3.5">
        <div className="flex items-center gap-2 pb-2 border-b border-white/[0.06]">
          <Layers className="w-4 h-4 text-[var(--accent)]" />
          <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-white">
            {isEn
              ? "External Mod Priority (Tigrotto / BassyBoy)"
              : "Harici Mod Önceliği (Tigrotto / BassyBoy)"}
          </div>
        </div>
        <p className="text-xs text-[var(--text-secondary)]">
          {isEn
            ? "Updates [Compatibility] ExternalStadiumPriority in tr.fmredux.stadiums.cfg when another 3D stadium pack is installed."
            : "tr.fmredux.stadiums.cfg içindeki [Compatibility] ExternalStadiumPriority ayarını günceller. Tigrotto veya BassyBoy paketiyle birlikte kullanım içindir."}
        </p>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          {(
            [
              {
                val: "FMReduxFirst" as ExternalStadiumPriority,
                title: isEn ? "FMRedux First" : "Önce FMRedux",
                sub: isEn
                  ? "Use FMRedux stadiums whenever available; leave other matches to external packs."
                  : "Bizim stadyumumuz olan maçlarda FMRedux açılır, diğer tüm maçlar harici pakete kalır.",
              },
              {
                val: "ExternalFirst" as ExternalStadiumPriority,
                title: isEn
                  ? "External Mod First (Tigrotto / BassyBoy)"
                  : "Önce Harici Mod (Tigrotto / BassyBoy)",
                sub: isEn
                  ? "Prefer Tigrotto / BassyBoy for default 4 clubs; explicit custom ClubID/StadiumID rules always win."
                  : "Varsayılan 4 kulüpte harici pakete bırakır; aşağıda eklediğin özel ClubID / StadiumID kuralları her zaman önceliklidir.",
              },
            ] as const
          ).map((opt) => {
            const active = state.externalStadiumPriority === opt.val;
            return (
              <button
                key={opt.val}
                type="button"
                disabled={busy !== null}
                onClick={() => void handlePriorityChange(opt.val)}
                className={`p-3.5 rounded-2xl border text-left transition cursor-pointer disabled:opacity-50 ${
                  active
                    ? "bg-[var(--accent)]/15 border-[var(--accent)] text-white shadow-[0_6px_20px_-10px_var(--accent-glow)]"
                    : "bg-white/[0.02] hover:bg-white/[0.06] border-white/[0.08] text-[var(--text-secondary)]"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-bold text-white">{opt.title}</span>
                  {active && <CheckCircle2 className="w-4 h-4 text-[var(--accent)] shrink-0" />}
                </div>
                <div className="text-[11px] text-[var(--text-muted)] mt-1 leading-snug">
                  {opt.sub}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* MVP 4 Stadium Toggles (disabledStadiums) */}
      <section className="rounded-2xl bg-white/[0.03] border border-white/[0.08] p-5 space-y-3.5">
        <div className="flex items-center justify-between gap-2 pb-2 border-b border-white/[0.06]">
          <div className="flex items-center gap-2">
            <Building2 className="w-4 h-4 text-[var(--accent)]" />
            <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-white">
              {isEn ? "FMRedux 3D Stadiums (4 Venues)" : "FMRedux 3D Stadyumları (Aktif / Kapalı)"}
            </div>
          </div>
          <span className="text-[11px] text-[var(--text-muted)]">disabledStadiums</span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          {STADIUM_META.map((st) => {
            const disabled = state.mappings.disabledStadiums.includes(st.key);
            return (
              <div
                key={st.key}
                className={`p-3.5 rounded-2xl border flex items-center justify-between gap-3 transition ${
                  disabled
                    ? "bg-white/[0.01] border-white/[0.06] opacity-70"
                    : "bg-white/[0.03] border-white/[0.10]"
                }`}
              >
                <div className="min-w-0">
                  <div className={`text-xs font-bold truncate ${st.accentClass}`}>{st.club}</div>
                  <div className="text-xs font-semibold text-white truncate mt-0.5">{st.title}</div>
                  <div className="text-[10px] text-[var(--text-muted)] mt-0.5">
                    {st.key} · ClubID {st.defaultClubId}
                    {st.defaultStadiumId ? ` · StadiumID ${st.defaultStadiumId}` : ""}
                  </div>
                </div>
                <button
                  type="button"
                  disabled={busy !== null}
                  onClick={() => void handleToggleDisabledStadium(st.key)}
                  aria-label={`toggle-stadium-${st.key}`}
                  className={`w-11 h-6 rounded-full p-0.5 shrink-0 transition cursor-pointer disabled:opacity-45 ${
                    !disabled ? "bg-[var(--accent)]" : "bg-white/15"
                  }`}
                >
                  <div
                    className={`w-5 h-5 rounded-full bg-white shadow transition-transform ${
                      !disabled ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>
            );
          })}
        </div>
      </section>

      {/* Add Custom ClubID / StadiumID Mapping */}
      <section className="rounded-2xl bg-white/[0.03] border border-white/[0.08] p-5 space-y-4">
        <div className="flex items-center justify-between gap-2 pb-2 border-b border-white/[0.06]">
          <div className="flex items-center gap-2">
            <Plus className="w-4 h-4 text-[var(--accent)]" />
            <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-white">
              {isEn ? "Add ClubID / StadiumID Mapping" : "Özel ClubID / StadiumID Eşleştirmesi Ekle"}
            </div>
          </div>
          <span className="text-[11px] text-[var(--text-muted)]">
            {clubEntries.length + stadiumEntries.length}{" "}
            {isEn ? "active rules" : "aktif kural"}
          </span>
        </div>

        <div className="rounded-xl bg-sky-500/[0.08] border border-sky-400/25 px-3.5 py-2.5 flex items-start gap-2.5 text-[11px] text-sky-100/90 leading-relaxed">
          <Info className="w-4 h-4 text-sky-300 shrink-0 mt-0.5" />
          <div>
            {isEn
              ? "Rules apply when entering a match where the club is the Home team or played at that StadiumID (if added mid-match, no restart is needed — it triggers on your next match). Explicit ClubID / StadiumID rules added here always override External Mod First."
              : "Kurallar maça girerken Ev Sahibi (Home) kulübün ClubID veya maçın StadiumID değerine göre devreye girer (maç ortasındayken eklersen FM27'yi kapatmadan bir sonraki maçta aktif olur). Buraya eklediğin özel kurallar Önce Harici Mod seçili olsa bile her zaman önceliklidir."}
          </div>
        </div>

        {state.lastMatch && (state.lastMatch.homeTeamId > 0 || state.lastMatch.stadiumId > 0) && (
          <div className="rounded-xl bg-white/[0.03] border border-white/[0.08] px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2 text-[11px]">
            <div className="text-[var(--text-secondary)]">
              <span className="font-bold text-white mr-1.5">
                {isEn ? "Last match IDs:" : "Son maçtan okunan ID'ler:"}
              </span>
              {state.lastMatch.homeTeamId > 0 && (
                <span className="mr-2">
                  {isEn ? "Home ClubID" : "Ev Sahibi ClubID"}{" "}
                  <span className="font-bold text-white">{state.lastMatch.homeTeamId}</span>
                </span>
              )}
              {state.lastMatch.stadiumId > 0 && (
                <span>
                  StadiumID{" "}
                  <span className="font-bold text-white">{state.lastMatch.stadiumId}</span>
                </span>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {state.lastMatch.homeTeamId > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    setMapType("club");
                    setIdInput(String(state.lastMatch!.homeTeamId));
                  }}
                  className="px-2.5 py-1 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.12] font-bold text-white transition cursor-pointer"
                >
                  {isEn ? "Use Home ClubID" : "Ev Sahibi ClubID Seç"}
                </button>
              )}
              {state.lastMatch.stadiumId > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    setMapType("stadium");
                    setIdInput(String(state.lastMatch!.stadiumId));
                  }}
                  className="px-2.5 py-1 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.12] font-bold text-white transition cursor-pointer"
                >
                  {isEn ? "Use StadiumID" : "StadiumID Seç"}
                </button>
              )}
            </div>
          </div>
        )}

        <form onSubmit={handleAddMapping} className="grid grid-cols-1 sm:grid-cols-12 gap-2.5">
          <select
            value={mapType}
            onChange={(e) => setMapType(e.target.value === "stadium" ? "stadium" : "club")}
            className="sm:col-span-3 px-3 py-2.5 rounded-xl bg-[#0A0D16] border border-white/15 text-xs font-semibold text-white outline-none focus:border-[var(--accent)] cursor-pointer"
          >
            <option value="club" className="bg-[#0A0D16]">
              {isEn ? "ClubID (Priority)" : "ClubID (Öncelikli)"}
            </option>
            <option value="stadium" className="bg-[#0A0D16]">
              {isEn ? "StadiumID" : "StadiumID"}
            </option>
          </select>

          <input
            type="text"
            inputMode="numeric"
            pattern="[0-9]*"
            value={idInput}
            onChange={(e) => setIdInput(e.target.value.replace(/\D/g, ""))}
            placeholder={mapType === "club" ? (isEn ? "e.g. 1878" : "Örn: 1878") : (isEn ? "e.g. 1301242" : "Örn: 1301242")}
            className="sm:col-span-3 px-3.5 py-2.5 rounded-xl bg-[#0A0D16] border border-white/15 text-xs font-semibold text-white placeholder:text-[var(--text-muted)] outline-none focus:border-[var(--accent)]"
          />

          <select
            value={targetStadium}
            onChange={(e) => setTargetStadium(e.target.value as StadiumKey)}
            className="sm:col-span-4 px-3 py-2.5 rounded-xl bg-[#0A0D16] border border-white/15 text-xs font-semibold text-white outline-none focus:border-[var(--accent)] cursor-pointer"
          >
            {STADIUM_META.map((st) => (
              <option key={st.key} value={st.key} className="bg-[#0A0D16]">
                {st.key} — {st.club} ({st.title})
              </option>
            ))}
          </select>

          <button
            type="submit"
            disabled={busy !== null || !idInput.trim()}
            className="sm:col-span-2 fmredux-launch-btn px-4 py-2.5 rounded-xl text-white text-xs font-display font-bold flex items-center justify-center gap-1.5 disabled:opacity-45 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            {isEn ? "Add" : "Ekle"}
          </button>
        </form>

        {/* Active Mappings List */}
        {clubEntries.length === 0 && stadiumEntries.length === 0 ? (
          <div className="rounded-xl bg-white/[0.02] border border-dashed border-white/[0.10] px-4 py-4 text-xs text-[var(--text-muted)]">
            {isEn
              ? "No custom mappings added yet. Default clubs (1870 FB, 1871 GS, 1866 BJK, 1879 TS) work automatically."
              : "Henüz özel eşleştirme eklenmedi. Varsayılan 4 kulüp (1870 FB, 1871 GS, 1866 BJK, 1879 TS) otomatik çalışır."}
          </div>
        ) : (
          <div className="divide-y divide-white/[0.06] rounded-xl border border-white/[0.08] bg-[#0A0D16]/60 overflow-hidden">
            {clubEntries.map(([id, key]) => {
              const conflictDisabled = state.mappings.disabledClubs.includes(Number(id));
              return (
                <div
                  key={`club-${id}`}
                  className="px-4 py-3 flex items-center justify-between gap-3 text-xs"
                >
                  <div className="flex items-center gap-2.5 flex-wrap min-w-0">
                    <span className="px-2 py-0.5 rounded-md bg-[var(--accent)]/20 border border-[var(--accent)]/40 text-[10px] font-bold text-red-200 uppercase">
                      ClubID
                    </span>
                    <span className="font-bold text-white">{id}</span>
                    <span className="text-[var(--text-muted)]">→</span>
                    <span className="font-semibold text-[var(--text-primary)] truncate">
                      {key} · {stadiumLabel(key)}
                    </span>
                    {conflictDisabled && (
                      <span className="px-2 py-0.5 rounded-full bg-amber-500/15 border border-amber-400/35 text-[10px] font-semibold text-amber-200">
                        {isEn
                          ? "Overridden by disabledClubs"
                          : "disabledClubs nedeniyle pasif"}
                      </span>
                    )}
                  </div>
                  <button
                    type="button"
                    disabled={busy !== null}
                    onClick={() => void handleDeleteMapping("club", id)}
                    className="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-red-300 hover:bg-red-500/15 transition cursor-pointer shrink-0 disabled:opacity-45"
                    title={isEn ? "Delete mapping" : "Eşleştirmeyi sil"}
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              );
            })}
            {stadiumEntries.map(([id, key]) => (
              <div
                key={`stadium-${id}`}
                className="px-4 py-3 flex items-center justify-between gap-3 text-xs"
              >
                <div className="flex items-center gap-2.5 flex-wrap min-w-0">
                  <span className="px-2 py-0.5 rounded-md bg-sky-500/20 border border-sky-400/40 text-[10px] font-bold text-sky-200 uppercase">
                    StadiumID
                  </span>
                  <span className="font-bold text-white">{id}</span>
                  <span className="text-[var(--text-muted)]">→</span>
                  <span className="font-semibold text-[var(--text-primary)] truncate">
                    {key} · {stadiumLabel(key)}
                  </span>
                </div>
                <button
                  type="button"
                  disabled={busy !== null}
                  onClick={() => void handleDeleteMapping("stadium", id)}
                  className="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-red-300 hover:bg-red-500/15 transition cursor-pointer shrink-0 disabled:opacity-45"
                  title={isEn ? "Delete mapping" : "Eşleştirmeyi sil"}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Disabled Clubs */}
      <section className="rounded-2xl bg-white/[0.03] border border-white/[0.08] p-5 space-y-4">
        <div className="flex items-center justify-between gap-2 pb-2 border-b border-white/[0.06]">
          <div className="flex items-center gap-2">
            <Shield className="w-4 h-4 text-[var(--accent)]" />
            <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-white">
              {isEn ? "Disabled Clubs (Vanilla / External)" : "Devre Dışı Kulüpler (disabledClubs)"}
            </div>
          </div>
          <span className="text-[11px] text-[var(--text-muted)]">
            {isEn
              ? "Hand home matches to Tigrotto / BassyBoy"
              : "Ev maçlarını vanilya / harici moda bırak"}
          </span>
        </div>

        <div className="flex flex-wrap gap-2">
          {STADIUM_META.map((st) => {
            const isOff = state.mappings.disabledClubs.includes(st.defaultClubId);
            return (
              <button
                key={st.defaultClubId}
                type="button"
                disabled={busy !== null}
                onClick={() => void handleToggleDisabledClub(st.defaultClubId)}
                className={`px-3 py-1.5 rounded-full border text-xs font-bold transition cursor-pointer disabled:opacity-45 ${
                  isOff
                    ? "bg-red-500/20 border-red-400/50 text-red-200"
                    : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.10] text-[var(--text-secondary)]"
                }`}
              >
                {st.defaultClubId} · {st.club} {isOff ? (isEn ? "(Off)" : "(Kapalı)") : ""}
              </button>
            );
          })}
        </div>

        <form onSubmit={handleAddDisabledClub} className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            inputMode="numeric"
            pattern="[0-9]*"
            value={disabledClubInput}
            onChange={(e) => setDisabledClubInput(e.target.value.replace(/\D/g, ""))}
            placeholder={isEn ? "Add ClubID (e.g. 1866)" : "ClubID ekle (örn: 1866)"}
            className="w-52 px-3.5 py-2 rounded-xl bg-[#0A0D16] border border-white/15 text-xs font-semibold text-white placeholder:text-[var(--text-muted)] outline-none focus:border-[var(--accent)]"
          />
          <button
            type="submit"
            disabled={busy !== null || !disabledClubInput.trim()}
            className="px-4 py-2 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] border border-white/15 text-xs font-bold text-white transition cursor-pointer disabled:opacity-45"
          >
            {isEn ? "Disable Club" : "Kulübü Kapat"}
          </button>
        </form>

        {state.mappings.disabledClubs.length > 0 && (
          <div className="flex flex-wrap gap-2 pt-1">
            {state.mappings.disabledClubs.map((id) => (
              <span
                key={id}
                className="inline-flex items-center gap-1.5 pl-3 pr-1.5 py-1 rounded-full bg-red-500/15 border border-red-400/35 text-xs font-bold text-red-200"
              >
                <span>ClubID {id}</span>
                <button
                  type="button"
                  disabled={busy !== null}
                  onClick={() => void handleToggleDisabledClub(id)}
                  className="p-0.5 rounded-full hover:bg-red-500/30 text-red-200 cursor-pointer"
                  title={isEn ? "Remove" : "Kaldır"}
                >
                  <Trash2 className="w-3 h-3" />
                </button>
              </span>
            ))}
          </div>
        )}
      </section>

      {/* Priority Reference & Confirmed Reset */}
      <div className="rounded-2xl bg-white/[0.02] border border-white/[0.07] p-4 flex flex-col sm:flex-row sm:items-end justify-between gap-4">
        <div className="space-y-1 text-[11px] text-[var(--text-muted)] leading-relaxed">
          <div className="font-bold text-[var(--text-secondary)]">
            {isEn ? "Plugin Priority Order (Locked)" : "Öncelik Sırası (Plugin Tarafında Kilitli)"}
          </div>
          <div>
            1. tr.fmredux.stadiums.cfg → ForceStadiumSlug / ForceKadikoyEveryMatch
          </div>
          <div>2. custom_mappings.json → disabledClubs</div>
          <div>3. custom_mappings.json → clubMappings</div>
          <div>4. custom_mappings.json → stadiumMappings</div>
          <div>
            5.{" "}
            {isEn
              ? "Default 4 clubs (1870 / 1871 / 1866 / 1879)"
              : "Varsayılan 4 kulüp/stadyum (1870 / 1871 / 1866 / 1879)"}
          </div>
          <div>6. DisabledStadiums cfg & custom_mappings.json → disabledStadiums</div>
        </div>

        <div className="shrink-0">
          {!confirmReset ? (
            <button
              type="button"
              disabled={busy !== null || (totalRules === 0 && !state.corruptError)}
              onClick={() => setConfirmReset(true)}
              className="px-4 py-2 rounded-full bg-white/[0.05] hover:bg-red-500/20 border border-white/[0.12] hover:border-red-400/40 text-xs font-bold text-[var(--text-secondary)] hover:text-red-200 flex items-center gap-1.5 transition cursor-pointer disabled:opacity-40"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              {isEn ? "Reset All Mappings" : "Tüm Eşleştirmeleri Sıfırla"}
            </button>
          ) : (
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={busy !== null}
                onClick={() => void handleResetAll()}
                className="px-4 py-2 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-bold cursor-pointer disabled:opacity-50"
              >
                {isEn ? "Yes, Reset All" : "Evet, Tümünü Sıfırla"}
              </button>
              <button
                type="button"
                onClick={() => setConfirmReset(false)}
                className="px-3 py-2 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-xs font-semibold text-white cursor-pointer"
              >
                {isEn ? "Cancel" : "Vazgeç"}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
