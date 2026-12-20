import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Camera,
  ChevronDown,
  ChevronRight,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  Gamepad2,
  History,
  Home,
  Pause,
  Play,
  Puzzle,
  Radio,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  ShieldCheck,
  Sliders,
  Tag,
  Trash2,
  UploadCloud,
  User,
  Volume2,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import { formatByteSize } from "../lib/format";
import { ManagerPhotoCard } from "./ManagerPhotoCard";
import {
  FMREDUX_PATREON_URL,
  getMacOsGuide,
  isMacOS,
  isMacOsUnsupportedCodeMod,
} from "../lib/platform";
import type {
  BootstrapResponse,
  CatalogItem,
  CfgDocument,
  DownloadProgress,
  ExternalModItem,
  ExternalModKind,
  InstalledMod,
  LanguageCode,
  UpdateReport,
} from "../types";
import type { Translation } from "../i18n/tr";

interface SteamLibraryViewProps {
  t: Translation;
  lang: LanguageCode;
  boot: BootstrapResponse;
  catalog: CatalogItem[];
  updates: UpdateReport | null;
  selectedModId: string;
  onSelectModId: (id: string) => void;
  busyId: string | null;
  queuedIds?: string[];
  progress?: DownloadProgress | null;
  onRemoveQueued?: (modId: string) => void;
  onPauseDownload?: (modId: string) => void;
  onCancelDownload?: (modId: string) => void;
  onPlay: (targetId?: string) => void;
  onSelectLaunchGame?: (targetId: string) => void;
  onUpdateMod: (
    modId: string,
    downloadUrl?: string,
    localDir?: string,
    sha256?: string
  ) => Promise<void>;
  onSwitchProfile: (profileId: string) => void;
  onInstallItem: (item: CatalogItem) => void;
  onToggleMod: (modId: string, enabled: boolean) => void;
  onToggleFmTarget?: (modId: string, targetId: string, enabled: boolean) => Promise<void>;
  onSyncAllToTarget?: (targetId: string) => Promise<void>;
  onUninstallMod: (modId: string) => void;
  onSwitchVersion: (modId: string, version: string) => void;
  onInstallBepInEx: () => Promise<void>;
  onToggleExternalMod: (
    kind: ExternalModKind,
    targets: string[],
    displayName: string,
    enable: boolean
  ) => Promise<void>;
  onRescanExternalMods: () => Promise<void>;
  onRollback: () => void;
  onDropLocalPath: (path: string) => void;
  onToast: (msg: string) => void;
}

type SubTab = "overview" | "demos" | "screens" | "config" | "manager";

export const SteamLibraryView: React.FC<SteamLibraryViewProps> = ({
  t,
  lang,
  boot,
  catalog,
  updates,
  selectedModId,
  onSelectModId,
  busyId,
  queuedIds = [],
  progress = null,
  onRemoveQueued,
  onPauseDownload,
  onCancelDownload,
  onPlay,
  onSelectLaunchGame,
  onUpdateMod,
  onSwitchProfile,
  onInstallItem,
  onToggleMod,
  onToggleFmTarget,
  onSyncAllToTarget,
  onUninstallMod,
  onSwitchVersion,
  onInstallBepInEx,
  onToggleExternalMod,
  onRescanExternalMods,
  onRollback,
  onDropLocalPath,
  onToast,
}) => {
  const [filterText, setFilterText] = useState("");
  const [filterMode, setFilterMode] = useState<"all" | "installed" | "active">("all");
  const [collapseInstalled, setCollapseInstalled] = useState(false);
  const [collapseCatalog, setCollapseCatalog] = useState(false);
  const [collapseComingSoon, setCollapseComingSoon] = useState(false);
  const [collapseExternal, setCollapseExternal] = useState(false);
  const [extCatFilter, setExtCatFilter] = useState<"all" | "plugin" | "graphics" | "skin" | "editorData">("all");
  const [expandedExtIds, setExpandedExtIds] = useState<Record<string, boolean>>({});
  const [subTab, setSubTab] = useState<SubTab>("overview");
  const [playingIdx, setPlayingIdx] = useState<number | null>(null);
  const [heroPlaying, setHeroPlaying] = useState(false);
  const [lightboxSrc, setLightboxSrc] = useState<string | null>(null);
  const [dragHover, setDragHover] = useState(false);

  const [cfgDoc, setCfgDoc] = useState<CfgDocument | null>(null);
  const [cfgVals, setCfgVals] = useState<Record<string, string>>({});
  const [cfgSaving, setCfgSaving] = useState(false);
  const [launchMenuOpen, setLaunchMenuOpen] = useState(false);

  const launchableGames = boot.launchableGames ?? [];
  const activeLaunchGame =
    launchableGames.find((g) => g.id === boot.state.activeLaunchGameId) ??
    launchableGames.find((g) => g.id === "fm27") ??
    launchableGames[0];

  const playButtonLabel = (() => {
    if (boot.fmRunning) return t.running;
    const id = activeLaunchGame?.id ?? "fm27";
    if (lang !== "tr") {
      return t.extra.launchTargetGame(activeLaunchGame?.label ?? "FM27");
    }
    switch (id) {
      case "fm26":
        return "FM26'YI BAŞLAT";
      case "fm24":
        return "FM24'Ü BAŞLAT";
      case "fm23":
        return "FM23'Ü BAŞLAT";
      case "fm22":
        return "FM22'Yİ BAŞLAT";
      default:
        return "FM27'Yİ BAŞLAT";
    }
  })();

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const externalSectionRef = useRef<HTMLElement | null>(null);

  const jumpToExternalSection = () => {
    onSelectModId("__home__");
    setTimeout(() => {
      externalSectionRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
    }, 60);
  };

  const activeProfile = boot.state.profiles.find((p) => p.id === boot.state.activeProfileId);
  const enabledIds = activeProfile?.enabledMods ?? [];

  const allEntries = useMemo(() => {
    const map = new Map<
      string,
      { id: string; name: string; installed?: InstalledMod; catalog?: CatalogItem }
    >();
    for (const m of boot.state.installedMods) {
      map.set(m.id, { id: m.id, name: m.name, installed: m });
    }
    for (const c of catalog) {
      const ex = map.get(c.id);
      if (ex) ex.catalog = c;
      else map.set(c.id, { id: c.id, name: c.name, catalog: c });
    }
    return Array.from(map.values()).filter((e) => {
      if (filterMode === "installed" && !e.installed) return false;
      if (filterMode === "active" && !enabledIds.includes(e.id)) return false;
      if (filterText.trim()) {
        return e.name.toLowerCase().includes(filterText.toLowerCase());
      }
      return true;
    });
  }, [boot.state.installedMods, catalog, filterMode, filterText, enabledIds]);

  const installedEntries = allEntries
    .filter((e) => e.installed)
    .sort((a, b) => Number(enabledIds.includes(b.id)) - Number(enabledIds.includes(a.id)));
  const catalogEntries = allEntries.filter((e) => !e.installed);

  const filteredExternalMods = useMemo(() => {
    return (boot.externalMods ?? []).filter((ext) => {
      if (filterMode === "active" && !ext.enabled) return false;
      if (filterText.trim()) {
        const q = filterText.trim().toLowerCase();
        return (
          ext.displayName.toLowerCase().includes(q) ||
          ext.locationLabel.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [boot.externalMods, filterMode, filterText]);

  const externalKindLabel = (kind: ExternalModKind) => {
    switch (kind) {
      case "pluginDir":
      case "pluginDll":
        return t.library.externalKindPlugin;
      case "skin":
        return t.library.externalKindSkin;
      case "editorData":
        return t.library.externalKindData;
      case "graphics":
        return t.library.externalKindGraphics;
    }
  };

  const externalBucket = (kind: ExternalModKind): "plugin" | "graphics" | "skin" | "editorData" => {
    if (kind === "pluginDir" || kind === "pluginDll") return "plugin";
    return kind;
  };

  const extCategoryCounts = useMemo(() => {
    const counts = { all: 0, plugin: 0, graphics: 0, skin: 0, editorData: 0 };
    for (const ext of filteredExternalMods) {
      counts.all += 1;
      counts[externalBucket(ext.kind)] += 1;
    }
    return counts;
  }, [filteredExternalMods]);

  const homeExternalMods = useMemo(() => {
    if (extCatFilter === "all") return filteredExternalMods;
    return filteredExternalMods.filter((ext) => externalBucket(ext.kind) === extCatFilter);
  }, [filteredExternalMods, extCatFilter]);

  const formatExtSize = (bytes: number) => {
    if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    if (bytes >= 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
    return `${bytes} B`;
  };

  const effectiveSelectedId =
    selectedModId === "__home__" ||
    boot.state.installedMods.some((m) => m.id === selectedModId) ||
    catalog.some((c) => c.id === selectedModId)
      ? selectedModId
      : (boot.state.installedMods[0]?.id ?? catalog[0]?.id ?? "__home__");

  const selectedInstalled = boot.state.installedMods.find((m) => m.id === effectiveSelectedId);
  const selectedCatalog = catalog.find((c) => c.id === effectiveSelectedId);
  const selectedActiveVer = selectedInstalled?.versions.find(
    (v) => v.version === selectedInstalled.activeVersion
  );
  const selectedEnabled = enabledIds.includes(effectiveSelectedId);
  const selectedQueued = boot.state.pendingQueue.some((q) => q.modId === effectiveSelectedId);

  useEffect(() => {
    if (subTab === "config" && selectedInstalled && selectedActiveVer?.manifest.configFile) {
      api
        .readModCfg(selectedInstalled.id)
        .then((res) => {
          setCfgDoc(res);
          const map: Record<string, string> = {};
          for (const sec of res.sections) {
            for (const ent of sec.entries) {
              map[`${sec.name}::${ent.key}`] = ent.value;
            }
          }
          setCfgVals(map);
        })
        .catch((e) => {
          setCfgDoc(null);
          onToast(String(e));
        });
    }
  }, [subTab, selectedInstalled?.id, selectedActiveVer?.version]);

  useEffect(() => {
    setSubTab("overview");
    setCfgDoc(null);
  }, [selectedModId]);

  useEffect(() => {
    return () => {
      audioRef.current?.pause();
      audioRef.current = null;
    };
  }, []);

  const toggleAudio = (idx: number, src: string, isHero = false) => {
    if ((isHero && heroPlaying) || (!isHero && playingIdx === idx)) {
      audioRef.current?.pause();
      setPlayingIdx(null);
      setHeroPlaying(false);
      return;
    }
    audioRef.current?.pause();
    const el = new Audio(src);
    el.onended = () => {
      setPlayingIdx(null);
      setHeroPlaying(false);
    };
    el.play().catch(() => {
      setPlayingIdx(null);
      setHeroPlaying(false);
    });
    audioRef.current = el;
    setHeroPlaying(isHero);
    setPlayingIdx(isHero ? null : idx);
  };

  const handleSaveCfg = async () => {
    if (!selectedInstalled) return;
    setCfgSaving(true);
    try {
      const updates = Object.entries(cfgVals).map(([k, value]) => {
        const [section, key] = k.split("::");
        return { section, key, value };
      });
      const updated = await api.saveModCfg(selectedInstalled.id, updates);
      setCfgDoc(updated);
      onToast(t.toasts.cfgSaved);
    } catch (e) {
      onToast(String(e));
    } finally {
      setCfgSaving(false);
    }
  };

  const heroImg =
    selectedCatalog?.heroUrl ?? selectedCatalog?.screenshots[0] ?? "/art/cat_graphics.jpg";
  const iconImg = selectedCatalog?.iconUrl ?? "/brand/logo-mark.png";
  const displayName = selectedInstalled?.name ?? selectedCatalog?.name ?? "";
  const displayAuthor = selectedInstalled?.author ?? selectedCatalog?.author ?? "FMRedux";
  const displayVer = selectedInstalled?.activeVersion ?? selectedCatalog?.version ?? "1.0.0";
  const manifestFilesBytes =
    selectedActiveVer?.manifest.files.reduce((acc, f) => acc + f.size, 0) ?? 0;
  const sizeBytes =
    manifestFilesBytes > 0 ? manifestFilesBytes : (selectedCatalog?.sizeBytes ?? 0);
  const formattedSize = formatByteSize(sizeBytes);
  const activeModId = selectedInstalled?.id ?? selectedCatalog?.id ?? selectedModId;
  const isBroadcastUi = activeModId === "fmredux.manager-portrait";
  const trust = selectedActiveVer?.trust ?? selectedCatalog?.trust ?? "localUnsigned";

  return (
    <div
      className="h-full flex min-h-0 relative"
      onDragOver={(e) => {
        e.preventDefault();
        setDragHover(true);
      }}
      onDragLeave={() => setDragHover(false)}
      onDrop={(e) => {
        e.preventDefault();
        setDragHover(false);
        const f = e.dataTransfer.files?.[0] as (File & { path?: string }) | undefined;
        if (f?.path) {
          onDropLocalPath(f.path);
        } else {
          onToast(t.library.dropError);
        }
      }}
    >
      {/* LEFT FMREDUX MATCHDAY SQUAD RAIL */}
      <aside className="w-[280px] shrink-0 bg-[var(--bg-rail)] border-r border-[var(--border-subtle)] flex flex-col min-h-0">
        {/* Matchday Squad Header + Quick Profile Switcher */}
        <div className="p-3.5 space-y-3 border-b border-[var(--border-subtle)] bg-[var(--bg-deep)]/60">
          <div className="flex items-center justify-between">
            <span className="font-label text-[11px] font-extrabold tracking-[0.16em] uppercase text-[var(--accent)]">
              {t.library.pitchActive(enabledIds.length)}
            </span>
            <button
              onClick={() => onSelectModId("__home__")}
              className={`px-3 py-1 rounded-full text-[11px] font-bold flex items-center gap-1.5 transition cursor-pointer ${
                selectedModId === "__home__"
                  ? "bg-[var(--accent)] text-white shadow-[0_6px_16px_-4px_var(--accent-glow)]"
                  : "bg-white/[0.05] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-white/[0.09]"
              }`}
            >
              <Home className="w-3 h-3" /> {t.library.homeBtn}
            </button>
          </div>

          <select
            value={boot.state.activeProfileId}
            onChange={(e) => onSwitchProfile(e.target.value)}
            className="w-full px-3 py-2 rounded-2xl bg-white/[0.04] border border-white/[0.08] focus:border-[var(--accent)] text-xs font-semibold outline-none cursor-pointer"
          >
            {boot.state.profiles.map((p) => (
              <option key={p.id} value={p.id} className="bg-[#101624]">
                {t.library.profilePrefix}: {p.name} ({p.enabledMods.length})
              </option>
            ))}
          </select>

          <div className="relative">
            <Search className="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={filterText}
              onChange={(e) => setFilterText(e.target.value)}
              placeholder={t.library.searchPlaceholder}
              className="w-full pl-9 pr-3 py-2 rounded-full bg-white/[0.04] border border-white/[0.08] focus:border-[var(--accent)] text-xs outline-none transition"
            />
          </div>

          <div className="grid grid-cols-3 gap-1 p-1 rounded-full bg-white/[0.04] border border-white/[0.06]">
            {(["all", "installed", "active"] as const).map((m) => (
              <button
                key={m}
                onClick={() => setFilterMode(m)}
                className={`py-1 rounded-full text-[11px] font-semibold transition cursor-pointer ${
                  filterMode === m
                    ? "bg-[var(--accent)] text-white shadow-sm"
                    : "text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                }`}
              >
                {m === "all"
                  ? t.library.filterAll
                  : m === "installed"
                    ? t.library.filterInstalled
                    : t.library.filterActive}
              </button>
            ))}
          </div>
        </div>

        {/* Scrollable Mod Rack with Direct Inline Toggle */}
        <div className="flex-1 overflow-y-auto p-2.5 space-y-4 text-xs">
          {/* Installed Group (Active mods sorted first) */}
          <div>
            <button
              onClick={() => setCollapseInstalled(!collapseInstalled)}
              className="w-full flex items-center justify-between px-2 py-1 font-label font-extrabold text-[11px] tracking-wider text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              <span className="flex items-center gap-1.5">
                {collapseInstalled ? <ChevronRight className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
                {t.library.sectionInstalled} ({installedEntries.length})
              </span>
            </button>
            {!collapseInstalled && (
              <div className="space-y-1 mt-1">
                {installedEntries.map((entry) => {
                  const cat = entry.catalog ?? catalog.find((c) => c.id === entry.id);
                  const sel = selectedModId === entry.id;
                  const on = enabledIds.includes(entry.id);
                  const hasModUpdate = Boolean(
                    updates?.modUpdates.some((u) => u.modId === entry.id)
                  );
                  return (
                    <div
                      key={`inst-${entry.id}`}
                      onClick={() => onSelectModId(entry.id)}
                      className={`group flex items-center gap-2.5 px-2.5 py-2 rounded-2xl transition cursor-pointer ${
                        sel
                          ? "bg-[var(--accent-soft)] border border-[var(--accent)]/35 text-[var(--text-primary)] font-bold shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]"
                          : "text-[var(--text-secondary)] hover:bg-white/[0.04] border border-transparent"
                      }`}
                    >
                      <img
                        src={cat?.iconUrl ?? "/brand/app-icon.png"}
                        alt=""
                        className="w-6 h-6 rounded-xl object-cover shrink-0"
                      />
                      <span className="truncate flex-1">{entry.name}</span>
                      {hasModUpdate && (
                        <span
                          title={t.library.updateBadgeShort}
                          className="px-1.5 py-0.5 rounded-full bg-sky-500/20 border border-sky-400/50 text-[9px] font-extrabold uppercase tracking-wider text-sky-300 shrink-0"
                        >
                          ↑
                        </span>
                      )}
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onToggleMod(entry.id, !on);
                        }}
                        title={on ? t.library.disable : t.library.enable}
                        className={`w-8 h-4.5 rounded-full p-0.5 flex items-center shrink-0 transition cursor-pointer ${
                          on ? "bg-emerald-500/85 justify-end" : "bg-white/15 justify-start"
                        }`}
                      >
                        <span className="w-3.5 h-3.5 rounded-full bg-white shadow" />
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* 2. Ready-to-Install Catalog Group */}
          {(() => {
            const readyCatalogEntries = catalogEntries.filter(
              (e) => e.catalog?.status !== "coming_soon"
            );
            const comingSoonEntries = catalogEntries.filter(
              (e) => e.catalog?.status === "coming_soon"
            );
            const renderCatalogRow = (entry: (typeof catalogEntries)[number]) => {
              const sel = selectedModId === entry.id;
              const isDownloading = busyId === entry.id;
              const qIdx = queuedIds.indexOf(entry.id);
              const isSoon = entry.catalog?.status === "coming_soon";
              return (
                <button
                  key={`cat-${entry.id}`}
                  onClick={() => onSelectModId(entry.id)}
                  className={`w-full flex items-center gap-2.5 px-2.5 py-2 rounded-2xl text-left transition cursor-pointer ${
                    sel
                      ? "bg-white/[0.08] border border-white/15 text-[var(--text-primary)] font-bold"
                      : "text-[var(--text-muted)] hover:text-[var(--text-secondary)] hover:bg-white/[0.04] border border-transparent"
                  }`}
                >
                  <img
                    src={entry.catalog?.iconUrl ?? "/brand/app-icon.png"}
                    alt=""
                    className={`w-6 h-6 rounded-xl object-cover shrink-0 ${
                      isSoon ? "opacity-55 grayscale-[30%]" : "opacity-85"
                    }`}
                  />
                  <span className="truncate flex-1">{entry.name}</span>
                  {isDownloading ? (
                    <span className="px-1.5 py-0.5 rounded-full bg-emerald-500/20 border border-emerald-400/40 text-[9px] font-extrabold text-emerald-300 shrink-0">
                      {progress?.modId === entry.id ? `%${progress.percent.toFixed(0)}` : "..."}
                    </span>
                  ) : qIdx >= 0 ? (
                    <span className="px-1.5 py-0.5 rounded-full bg-amber-500/20 border border-amber-400/40 text-[9px] font-extrabold text-amber-300 shrink-0">
                      #{qIdx + 1}
                    </span>
                  ) : null}
                </button>
              );
            };

            return (
              <>
                {readyCatalogEntries.length > 0 && (
                  <div>
                    <button
                      onClick={() => setCollapseCatalog(!collapseCatalog)}
                      className="w-full flex items-center justify-between px-2 py-1 font-label font-extrabold text-[11px] tracking-wider text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5">
                        {collapseCatalog ? <ChevronRight className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
                        {lang === "tr" ? "KURULMAYA HAZIR" : t.library.installable.toUpperCase()} ({readyCatalogEntries.length})
                      </span>
                    </button>
                    {!collapseCatalog && (
                      <div className="space-y-1 mt-1">
                        {readyCatalogEntries.map(renderCatalogRow)}
                      </div>
                    )}
                  </div>
                )}

                {comingSoonEntries.length > 0 && (
                  <div>
                    <button
                      onClick={() => setCollapseComingSoon(!collapseComingSoon)}
                      className="w-full flex items-center justify-between px-2 py-1 font-label font-extrabold text-[11px] tracking-wider text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5">
                        {collapseComingSoon ? <ChevronRight className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
                        {lang === "tr" ? "YAKINDA ÇIKACAKLAR" : t.store.comingSoon.toUpperCase()} ({comingSoonEntries.length})
                      </span>
                    </button>
                    {!collapseComingSoon && (
                      <div className="space-y-1 mt-1">
                        {comingSoonEntries.map(renderCatalogRow)}
                      </div>
                    )}
                  </div>
                )}
              </>
            );
          })()}

          {/* 4. External (User's Own) Mods Group — At the Bottom */}
          <div>
            <div className="flex items-center justify-between px-2 py-1">
              <button
                onClick={() => setCollapseExternal(!collapseExternal)}
                className="flex items-center gap-1.5 font-label font-extrabold text-[11px] tracking-wider text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {collapseExternal ? <ChevronRight className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
                {t.library.sectionExternal} ({filteredExternalMods.length})
              </button>
              <button
                onClick={() => void onRescanExternalMods()}
                title={t.library.externalRescan}
                className="p-1 rounded-full text-[var(--text-muted)] hover:text-[var(--accent)] hover:bg-white/[0.05] transition cursor-pointer"
              >
                <RefreshCw className="w-3 h-3" />
              </button>
            </div>
            {!collapseExternal && (
              <div className="space-y-1 mt-1">
                {filteredExternalMods.length === 0 ? (
                  <div className="px-2.5 py-2 rounded-2xl bg-white/[0.02] border border-white/[0.05] text-[11px] text-[var(--text-muted)] leading-relaxed">
                    {t.library.externalEmptyHint}
                  </div>
                ) : (
                  filteredExternalMods.map((ext: ExternalModItem) => (
                    <div
                      key={ext.id}
                      onClick={jumpToExternalSection}
                      className="group flex items-center gap-2 px-2.5 py-2 rounded-2xl text-[var(--text-secondary)] hover:bg-white/[0.04] border border-transparent transition cursor-pointer"
                    >
                      <Puzzle className="w-4 h-4 text-[var(--accent)] shrink-0" />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-medium">{ext.displayName}</div>
                        <div className="text-[10px] text-[var(--text-muted)] truncate">
                          {externalKindLabel(ext.kind)}
                          {ext.totalCount > 1 ? ` · ${t.library.externalPackCount(ext.totalCount)}` : ""}
                        </div>
                      </div>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onToggleExternalMod(ext.kind, ext.targets, ext.displayName, !ext.enabled);
                        }}
                        title={ext.enabled ? t.library.disable : t.library.enable}
                        aria-label={`toggle-${ext.id}`}
                        className={`w-8 h-4.5 rounded-full p-0.5 flex items-center shrink-0 transition cursor-pointer ${
                          ext.enabled ? "bg-emerald-500/85 justify-end" : "bg-white/15 justify-start"
                        }`}
                      >
                        <span className="w-3.5 h-3.5 rounded-full bg-white shadow" />
                      </button>
                    </div>
                  ))
                )}
              </div>
            )}
          </div>
        </div>
      </aside>

      {/* RIGHT FMREDUX BROADCAST CANVAS */}
      <main className="flex-1 overflow-y-auto bg-[var(--bg-page)] stadium-ambient">
        {selectedModId === "__home__" ? (
          <div className="p-6 max-w-6xl mx-auto space-y-6">
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div>
                <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                  {t.library.showcaseKicker}
                </div>
                <h2 className="font-display font-black text-2xl">{t.library.showcaseTitle}</h2>
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                {onSyncAllToTarget &&
                  boot.state.installedMods.some((m) => m.multiFmGraphics) &&
                  (boot.state.fmTargets ?? [])
                    .filter((ft) => ft.id !== "fm27" && ft.detected)
                    .map((ft) => (
                      <button
                        key={ft.id}
                        disabled={boot.fmRunning}
                        onClick={() => void onSyncAllToTarget(ft.id)}
                        className="px-4 py-2 rounded-full text-xs font-bold bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/35 text-emerald-300 flex items-center gap-1.5 transition cursor-pointer disabled:opacity-45"
                      >
                        <Gamepad2 className="w-3.5 h-3.5" />
                        {lang === "tr"
                          ? `Tüm Grafikleri ${ft.label}'e Bağla (0 MB)`
                          : `-> ${ft.label} (0 MB)`}
                      </button>
                    ))}
                <button
                  onClick={onRollback}
                  disabled={boot.state.snapshots.length === 0}
                  className="px-4 py-2 rounded-full text-xs font-semibold surface-card hover:border-[var(--accent)] disabled:opacity-40 flex items-center gap-1.5 transition cursor-pointer"
                >
                  <History className="w-3.5 h-3.5" /> {t.library.rollbackBtn}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
              {allEntries.map((entry) => {
                const cat = entry.catalog ?? catalog.find((c) => c.id === entry.id);
                const on = enabledIds.includes(entry.id);
                return (
                  <button
                    key={entry.id}
                    onClick={() => onSelectModId(entry.id)}
                    className="surface-card surface-card-hover rounded-[24px] overflow-hidden text-left group cursor-pointer"
                  >
                    <div className="relative aspect-[16/9] bg-black overflow-hidden">
                      <img
                        src={cat?.heroUrl ?? cat?.screenshots[0] ?? "/art/cat_graphics.jpg"}
                        alt={entry.name}
                        className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                      />
                      <div className="absolute inset-0 bg-gradient-to-t from-black/95 via-black/30 to-transparent" />
                      <div className="absolute top-3 right-3">
                        <span
                          className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold backdrop-blur-md ${
                            entry.installed
                              ? on
                                ? "bg-emerald-500/85 text-white"
                                : "bg-black/65 text-slate-300 border border-white/15"
                              : "bg-black/65 text-slate-200 border border-white/15"
                          }`}
                        >
                          {entry.installed
                            ? on
                              ? t.library.active
                              : t.library.disabled
                            : isMacOsUnsupportedCodeMod(cat)
                              ? getMacOsGuide(lang).comingSoonBadge
                              : cat?.status === "coming_soon"
                                ? t.store.comingSoon
                                : t.library.installable}
                        </span>
                      </div>
                      <div className="absolute bottom-3 left-3.5 right-3.5 flex items-center gap-3">
                        <img
                          src={cat?.iconUrl ?? "/brand/app-icon.png"}
                          alt=""
                          className="w-9 h-9 rounded-xl object-cover border border-white/20 shrink-0"
                        />
                        <div className="min-w-0">
                          <div className="font-display text-sm font-bold text-white truncate">{entry.name}</div>
                          <div className="text-[11px] text-slate-300 flex items-center gap-1.5">
                            <span>{cat?.author ?? "FMRedux"}</span>
                            {cat && cat.sizeBytes > 0 && (
                              <>
                                <span>·</span>
                                <span>{formatByteSize(cat.sizeBytes)}</span>
                              </>
                            )}
                          </div>
                        </div>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>

            {filteredExternalMods.length > 0 && (
              <section
                id="external-mods-section"
                ref={externalSectionRef}
                className="pt-4 border-t border-white/[0.07] space-y-4"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <h3 className="font-display font-bold text-base text-white flex items-center gap-2">
                      <Puzzle className="w-4 h-4 text-[var(--accent)]" />
                      {t.library.externalHeading}
                    </h3>
                    <p className="text-xs text-[var(--text-secondary)] mt-0.5">
                      {t.library.externalSubtitle}
                    </p>
                  </div>
                  <button
                    onClick={onRescanExternalMods}
                    className="px-3.5 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5 text-[var(--accent)]" />
                    {t.library.externalRescan}
                  </button>
                </div>

                {/* Category Filter Pills */}
                <div className="flex flex-wrap items-center gap-1.5">
                  {(
                    [
                      { id: "all", label: t.library.externalFilterAll, count: extCategoryCounts.all },
                      { id: "plugin", label: t.library.externalKindPlugin, count: extCategoryCounts.plugin },
                      { id: "graphics", label: t.library.externalKindGraphics, count: extCategoryCounts.graphics },
                      { id: "skin", label: t.library.externalKindSkin, count: extCategoryCounts.skin },
                      { id: "editorData", label: t.library.externalKindData, count: extCategoryCounts.editorData },
                    ] as const
                  )
                    .filter((p) => p.id === "all" || p.count > 0)
                    .map((pill) => (
                      <button
                        key={pill.id}
                        onClick={() => setExtCatFilter(pill.id)}
                        className={`px-3 py-1 rounded-full text-xs font-semibold transition cursor-pointer ${
                          extCatFilter === pill.id
                            ? "bg-[var(--accent)] text-white"
                            : "bg-white/[0.05] text-[var(--text-secondary)] hover:bg-white/[0.09] hover:text-white"
                        }`}
                      >
                        {pill.label} ({pill.count})
                      </button>
                    ))}
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {homeExternalMods.map((ext: ExternalModItem) => {
                    const isExpanded = Boolean(expandedExtIds[ext.id]);
                    const hasSubs = (ext.subItems?.length ?? 0) > 1;
                    return (
                      <div
                        key={ext.id}
                        className="rounded-2xl bg-white/[0.03] border border-white/[0.07] px-4 py-3 space-y-2.5"
                      >
                        <div className="flex items-center justify-between gap-3">
                          <div className="min-w-0 space-y-1">
                            <div className="flex items-center gap-2 flex-wrap">
                              <span className="font-display font-bold text-sm text-white truncate">
                                {ext.displayName}
                              </span>
                              <span
                                className={`px-2 py-0.5 rounded-full text-[10px] font-bold shrink-0 ${
                                  ext.enabled
                                    ? "bg-emerald-500/20 text-emerald-300"
                                    : "bg-white/[0.07] text-[var(--text-muted)]"
                                }`}
                              >
                                {ext.totalCount > 1 && ext.enabled && ext.activeCount < ext.totalCount
                                  ? t.library.externalPartial(ext.activeCount, ext.totalCount)
                                  : ext.enabled
                                    ? t.library.active
                                    : t.library.disabled}
                              </span>
                            </div>
                            <div className="flex items-center gap-2 flex-wrap text-[11px] text-[var(--text-muted)]">
                              <span className="px-2 py-0.5 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-semibold">
                                {externalKindLabel(ext.kind)}
                              </span>
                              {ext.totalCount > 1 && (
                                <span className="px-2 py-0.5 rounded-full bg-white/[0.06] text-[var(--text-secondary)] font-semibold">
                                  {t.library.externalPackCount(ext.totalCount)}
                                </span>
                              )}
                              {ext.companionNote && (
                                <span className="text-emerald-300/90 font-semibold">
                                  {ext.companionNote}
                                </span>
                              )}
                              <span>{ext.locationLabel}</span>
                              <span>·</span>
                              <span>{formatExtSize(ext.sizeBytes)}</span>
                            </div>
                          </div>

                          <div className="flex items-center gap-2 shrink-0">
                            <button
                              onClick={() => api.openFolder(ext.parentDir).catch((e) => onToast(String(e)))}
                              title={t.library.externalOpenFolder}
                              className="p-2 rounded-full bg-white/[0.05] hover:bg-white/[0.1] text-[var(--text-secondary)] hover:text-white transition cursor-pointer"
                            >
                              <FolderOpen className="w-3.5 h-3.5" />
                            </button>
                            <button
                              onClick={() =>
                                onToggleExternalMod(ext.kind, ext.targets, ext.displayName, !ext.enabled)
                              }
                              className={`px-3.5 py-1.5 rounded-full text-xs font-bold transition cursor-pointer ${
                                ext.enabled
                                  ? "bg-emerald-500/20 border border-emerald-500/35 text-emerald-300 hover:bg-red-500/20 hover:border-red-500/35 hover:text-red-300"
                                  : "bg-white/[0.07] border border-white/[0.12] text-white hover:bg-emerald-500/25 hover:border-emerald-500/40"
                              }`}
                            >
                              {ext.enabled ? t.library.disable : t.library.enable}
                            </button>
                          </div>
                        </div>

                        {hasSubs && (
                          <div className="pt-1 border-t border-white/[0.05]">
                            <button
                              onClick={() =>
                                setExpandedExtIds((prev) => ({ ...prev, [ext.id]: !isExpanded }))
                              }
                              className="text-[11px] font-semibold text-[var(--text-secondary)] hover:text-white flex items-center gap-1 cursor-pointer"
                            >
                              {isExpanded ? (
                                <ChevronDown className="w-3 h-3" />
                              ) : (
                                <ChevronRight className="w-3 h-3" />
                              )}
                              {isExpanded
                                ? t.library.externalHideContents
                                : t.library.externalShowContents(ext.totalCount)}
                            </button>

                            {isExpanded && (
                              <div className="mt-2 max-h-44 overflow-y-auto space-y-1 pr-1">
                                {ext.subItems!.map((sub) => (
                                  <div
                                    key={sub.target}
                                    className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-xl bg-black/25 text-xs"
                                  >
                                    <span className="truncate text-[var(--text-secondary)]">
                                      {sub.displayName}
                                    </span>
                                    <button
                                      onClick={() =>
                                        onToggleExternalMod(
                                          ext.kind,
                                          [sub.target],
                                          sub.displayName,
                                          !sub.enabled
                                        )
                                      }
                                      className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold shrink-0 cursor-pointer ${
                                        sub.enabled
                                          ? "bg-emerald-500/25 text-emerald-300"
                                          : "bg-white/[0.08] text-[var(--text-muted)]"
                                      }`}
                                    >
                                      {sub.enabled ? t.library.active : t.library.disabled}
                                    </button>
                                  </div>
                                ))}
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </section>
            )}
          </div>
        ) : (
          <div className="pb-12">
            {/* 1. Full-Bleed Stadium Hero */}
            <div className="relative h-[300px] w-full overflow-hidden">
              <img src={heroImg} alt={displayName} className="w-full h-full object-cover" />
              <div className="absolute inset-0 bg-gradient-to-r from-[#060910] via-[#060910]/72 to-transparent" />
              <div className="absolute inset-0 bg-gradient-to-t from-[var(--bg-page)] via-[var(--bg-page)]/20 to-black/20" />

              {/* Top-Right Instant Hero Listen Button */}
              {selectedModId === "fmredux.turkce-spiker" && (
                <div className="absolute top-5 right-6 flex items-center gap-2">
                  <button
                    onClick={() => toggleAudio(-1, "/media/demos/live_kante_goal.mp3", true)}
                    className="px-4 py-2 rounded-full bg-black/60 hover:bg-[var(--accent)] border border-white/15 text-white text-[11px] font-bold flex items-center gap-2 backdrop-blur-md shadow-xl transition cursor-pointer"
                  >
                    <div className="flex items-end gap-0.5 h-3">
                      {[0, 0.14, 0.28, 0.08, 0.2].map((d, i) => (
                        <span
                          key={i}
                          style={{ animationDelay: `${d}s` }}
                          className="w-0.5 h-full rounded-full bg-[var(--accent)] eq-bar"
                        />
                      ))}
                    </div>
                    {heroPlaying ? (
                      <>
                        <Pause className="w-3 h-3" /> {t.library.stopAudio}
                      </>
                    ) : (
                      <>
                        <Volume2 className="w-3 h-3 text-[var(--accent)]" /> {t.library.liveListen}
                      </>
                    )}
                  </button>
                </div>
              )}

              <div className="absolute bottom-6 left-7 right-7 flex items-end gap-4">
                <img
                  src={iconImg}
                  alt=""
                  className="w-16 h-16 rounded-2xl object-cover border border-white/20 shadow-2xl shrink-0"
                />
                <div className="space-y-2 min-w-0">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="font-label text-[11px] font-extrabold uppercase tracking-wider px-3 py-0.5 rounded-full bg-[var(--accent)] text-white">
                      FM27 · v{displayVer}
                    </span>
                    {(selectedInstalled?.multiFmGraphics ?? selectedCatalog?.multiFmGraphics) ? (
                      <span className="inline-flex items-center gap-1 text-[11px] font-bold px-3 py-0.5 rounded-full bg-sky-500/25 border border-sky-400/45 text-sky-200">
                        {lang === "tr" ? "Çoklu FM Uyumlu" : "FM27 + FM26/24/23/22"}
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-[11px] font-bold px-3 py-0.5 rounded-full bg-black/55 border border-white/15 text-slate-300">
                        {t.extra.onlyFm27Label}
                      </span>
                    )}
                    {trust === "verified" ? (
                      <span className="inline-flex items-center gap-1 text-[11px] font-bold px-3 py-0.5 rounded-full bg-emerald-500/90 text-white">
                        <ShieldCheck className="w-3 h-3" /> {t.badges.verified}
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-[11px] font-bold px-3 py-0.5 rounded-full bg-red-500/85 text-white">
                        {t.badges.localUnsigned}
                      </span>
                    )}
                  </div>
                  <h1 className="font-display font-black text-2xl sm:text-3xl text-white truncate drop-shadow">
                    {displayName}
                  </h1>
                </div>
              </div>
            </div>

            {/* 2. Integrated Steam-Style Seamless Action Band */}
            <div className="px-7 py-4 bg-white/[0.025] border-b border-white/[0.06] flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-4 flex-wrap">
                {selectedInstalled ? (
                  <>
                    {(() => {
                      const modUpdate = updates?.modUpdates.find(
                        (u) => u.modId === selectedInstalled.id
                      );
                      if (!modUpdate) return null;
                      const isUpdating = busyId === selectedInstalled.id;
                      return (
                        <button
                          disabled={isUpdating || boot.fmRunning}
                          onClick={() =>
                            void onUpdateMod(
                              modUpdate.modId,
                              modUpdate.downloadUrl,
                              modUpdate.localSourceDir,
                              modUpdate.sha256
                            )
                          }
                          title={boot.fmRunning ? t.updateBanner.fmRunningSafe : undefined}
                          className="px-6 py-2.5 rounded-full bg-sky-500 hover:bg-sky-400 text-white font-display font-extrabold text-xs sm:text-sm tracking-wide flex items-center gap-2 shadow-[0_10px_28px_-6px_rgba(14,165,233,0.65)] disabled:opacity-50 transition cursor-pointer"
                        >
                          <Download className={`w-4 h-4 ${isUpdating ? "animate-bounce" : ""}`} />
                          {isUpdating
                            ? t.library.updatingModBtn
                            : modUpdate.sizeBytes && modUpdate.sizeBytes > 0
                              ? `${t.library.updateModBtn(modUpdate.latestVersion)} (${formatByteSize(modUpdate.sizeBytes)})`
                              : t.library.updateModBtn(modUpdate.latestVersion)}
                        </button>
                      );
                    })()}
                    <div className="relative inline-flex items-stretch">
                      <button
                        onClick={() => onPlay(activeLaunchGame?.id)}
                        disabled={boot.fmRunning}
                        className={`fmredux-launch-btn h-10 px-7 text-white font-display font-extrabold text-xs sm:text-sm leading-none tracking-wide flex items-center gap-2 disabled:opacity-50 cursor-pointer ${
                          launchableGames.length > 1 ? "rounded-l-full pr-5" : "rounded-full"
                        }`}
                      >
                        <Play className="w-4 h-4 fill-current shrink-0" />
                        {playButtonLabel}
                      </button>
                      {launchableGames.length > 1 && (
                        <>
                          <button
                            disabled={boot.fmRunning}
                            onClick={() => setLaunchMenuOpen((o) => !o)}
                            title={t.extra.selectFmVersionTitle}
                            className="fmredux-launch-btn h-10 pl-2.5 pr-3.5 rounded-r-full border-l border-white/20 text-white disabled:opacity-50 cursor-pointer flex items-center justify-center"
                          >
                            <ChevronDown className="w-4 h-4 shrink-0" />
                          </button>
                          {launchMenuOpen && (
                            <div className="absolute left-0 top-full mt-2 w-56 rounded-2xl bg-[#111726]/95 backdrop-blur-xl border border-white/15 shadow-2xl p-1.5 z-50">
                              <div className="px-3 py-1.5 font-label text-[10px] font-extrabold uppercase tracking-wider text-[var(--text-muted)]">
                                {t.extra.selectFmVersionTitle}
                              </div>
                              {launchableGames.map((g) => {
                                const isSel = g.id === activeLaunchGame?.id;
                                return (
                                  <button
                                    key={g.id}
                                    onClick={() => {
                                      setLaunchMenuOpen(false);
                                      onSelectLaunchGame?.(g.id);
                                    }}
                                    className={`w-full px-3 py-2 rounded-xl text-left text-xs font-semibold flex items-center justify-between transition cursor-pointer ${
                                      isSel
                                        ? "bg-[var(--accent)] text-white"
                                        : "text-[var(--text-secondary)] hover:bg-white/[0.08] hover:text-white"
                                    }`}
                                  >
                                    <span>{g.name}</span>
                                    <span className="text-[10px] uppercase opacity-80">{g.label}</span>
                                  </button>
                                );
                              })}
                            </div>
                          )}
                        </>
                      )}
                    </div>

                    <button
                      onClick={() => onToggleMod(selectedInstalled.id, !selectedEnabled)}
                      className={`px-4 py-2 rounded-full border text-xs font-label font-extrabold tracking-wider uppercase flex items-center gap-2 transition cursor-pointer ${
                        selectedEnabled
                          ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-400"
                          : "bg-white/[0.04] border-white/10 text-[var(--text-muted)]"
                      }`}
                    >
                      <Radio className={`w-3.5 h-3.5 ${selectedEnabled ? "animate-pulse" : ""}`} />
                      {selectedQueued
                        ? t.library.queued
                        : selectedEnabled
                          ? t.library.onAir
                          : t.library.passive}
                    </button>
                  </>
                ) : isMacOsUnsupportedCodeMod(selectedCatalog) ? (
                  <span className="px-6 py-2.5 rounded-full bg-white/[0.04] border border-white/10 text-xs font-display font-bold uppercase tracking-wider text-[var(--text-muted)]">
                    {getMacOsGuide(lang).comingSoonBadge}
                  </span>
                ) : selectedCatalog?.status === "coming_soon" ? (
                  <span className="px-6 py-2.5 rounded-full bg-white/[0.04] border border-white/10 text-xs font-display font-bold uppercase tracking-wider text-[var(--text-muted)]">
                    {t.store.comingSoon}
                  </span>
                ) : selectedCatalog ? (
                  busyId === selectedCatalog.id ? (
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="px-5 py-2.5 rounded-full bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 font-display font-extrabold text-sm tracking-wide flex items-center gap-2">
                        <Download className="w-4 h-4 animate-bounce" />
                        {progress?.modId === selectedCatalog.id
                          ? progress.stage === "installing"
                            ? t.extra.installingPct(progress.percent.toFixed(0))
                            : t.extra.downloadingPct(progress.percent.toFixed(0))
                          : t.library.installing}
                      </span>
                      {progress?.stage !== "installing" && progress?.stage !== "verifying" && (
                        <>
                          {onPauseDownload && (
                            <button
                              onClick={() => onPauseDownload(selectedCatalog.id)}
                              title={lang === "tr" ? "İndirmeyi duraklat (kaldığı yerden devam eder)" : "Pause download (resumable)"}
                              className="px-4 py-2.5 rounded-full bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/35 text-amber-200 font-display font-bold text-xs flex items-center gap-1.5 transition cursor-pointer"
                            >
                              <Pause className="w-3.5 h-3.5" />
                              {lang === "tr" ? "Duraklat" : "Pause"}
                            </button>
                          )}
                          {onCancelDownload && (
                            <button
                              onClick={() => onCancelDownload(selectedCatalog.id)}
                              title={lang === "tr" ? "İndirmeyi iptal et ve geçici dosyayı sil" : "Cancel download"}
                              className="px-3.5 py-2.5 rounded-full bg-red-500/12 hover:bg-red-500/25 border border-red-400/35 text-red-300 font-display font-bold text-xs flex items-center gap-1.5 transition cursor-pointer"
                            >
                              <X className="w-3.5 h-3.5" />
                              {lang === "tr" ? "İptal" : "Cancel"}
                            </button>
                          )}
                          {progress?.speedLimited && (
                            <button
                              onClick={() => void api.openExternal(FMREDUX_PATREON_URL)}
                              title={lang === "tr" ? "Patreon veya Shopier ile sınırsız hız aç" : "Unlock unlimited speed via Patreon or Shopier"}
                              className="px-3.5 py-2.5 rounded-full bg-[var(--accent)]/20 hover:bg-[var(--accent)]/35 border border-[var(--accent)]/45 text-white font-display font-bold text-xs flex items-center gap-1.5 transition cursor-pointer"
                            >
                              ⚡ {lang === "tr" ? "Hızlandır (2 MB/s)" : "Boost Speed (2 MB/s)"}
                            </button>
                          )}
                        </>
                      )}
                    </div>
                  ) : queuedIds.includes(selectedCatalog.id) ? (
                    <button
                      onClick={() => onRemoveQueued?.(selectedCatalog.id)}
                      title={t.extra.removeFromQueueTitle}
                      className="px-6 py-2.5 rounded-full bg-amber-500/15 hover:bg-red-500/20 border border-amber-400/40 hover:border-red-400/50 text-amber-300 hover:text-red-300 font-display font-extrabold text-sm tracking-wide flex items-center gap-2 transition cursor-pointer"
                    >
                      {t.extra.queuedTag(queuedIds.indexOf(selectedCatalog.id) + 1)}
                    </button>
                  ) : (
                    <button
                      onClick={() => onInstallItem(selectedCatalog)}
                      className="fmredux-launch-btn px-6 py-2.5 rounded-full text-white font-display font-extrabold text-sm tracking-wide flex items-center gap-2 cursor-pointer"
                    >
                      <Download className="w-4 h-4" />
                      {busyId ? `+ ${t.library.queued}` : t.library.installNow}
                    </button>
                  )
                ) : null}

                <div className="flex items-center gap-6 text-xs border-l border-white/[0.08] pl-6">
                  <div>
                    <div className="font-label text-[10px] font-bold tracking-widest uppercase text-[var(--text-muted)]">
                      {t.library.versionLabel}
                    </div>
                    {selectedInstalled && selectedInstalled.versions.length > 1 ? (
                      <select
                        value={selectedInstalled.activeVersion}
                        onChange={(e) => onSwitchVersion(selectedInstalled.id, e.target.value)}
                        className="bg-transparent font-bold text-[var(--text-primary)] outline-none cursor-pointer"
                      >
                        {selectedInstalled.versions.map((v) => (
                          <option key={v.version} value={v.version} className="bg-[#101624]">
                            v{v.version}
                          </option>
                        ))}
                      </select>
                    ) : (
                      <div className="font-bold">v{displayVer}</div>
                    )}
                  </div>
                  <div>
                    <div className="font-label text-[10px] font-bold tracking-widest uppercase text-[var(--text-muted)]">
                      {t.library.sizeLabel}
                    </div>
                    <div className="font-bold">{formattedSize}</div>
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                {isBroadcastUi && (
                  <button
                    onClick={() => setSubTab("manager")}
                    className={`px-3.5 py-2 rounded-full text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer ${
                      subTab === "manager"
                        ? "bg-[var(--accent)] text-white shadow-sm"
                        : "bg-[var(--accent)]/15 hover:bg-[var(--accent)]/25 border border-[var(--accent)]/40 text-white"
                    }`}
                  >
                    <Camera className="w-3.5 h-3.5" />
                    {t.extra.managerPhoto}
                  </button>
                )}
                {selectedActiveVer?.manifest.configFile && (
                  <button
                    onClick={() => setSubTab("config")}
                    className="px-3.5 py-2 rounded-full bg-white/[0.04] hover:bg-white/[0.09] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <Sliders className="w-3.5 h-3.5 text-[var(--accent)]" />
                    {t.library.tabConfig}
                  </button>
                )}
                {(selectedInstalled?.supportUrl ?? selectedCatalog?.supportUrl) && (
                  <button
                    onClick={() =>
                      api.openExternal(
                        (selectedInstalled?.supportUrl ?? selectedCatalog?.supportUrl)!
                      )
                    }
                    className="px-3.5 py-2 rounded-full bg-white/[0.04] hover:bg-white/[0.09] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
                  >
                    <ExternalLink className="w-3.5 h-3.5" /> {t.library.supportBtn}
                  </button>
                )}
                {selectedInstalled && (
                  <button
                    onClick={() => onUninstallMod(selectedInstalled.id)}
                    title={t.library.removeBtn}
                    className="p-2.5 rounded-full bg-white/[0.04] hover:bg-red-500/20 hover:text-red-400 text-[var(--text-muted)] transition cursor-pointer"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                )}
              </div>
            </div>

            {/* 2a. FM27-only notice when user runs in FM24/23/22/26 Graphics Mode without FM27 */}
            {boot.state.gameDir.trim().length === 0 &&
              !(selectedInstalled?.multiFmGraphics ?? selectedCatalog?.multiFmGraphics) && (
                <div className="px-7 py-2.5 bg-amber-500/12 border-b border-amber-400/25 flex items-center gap-2.5 text-xs text-amber-200 font-semibold">
                  <AlertTriangle className="w-4 h-4 shrink-0 text-amber-300" />
                  <span>
                    {lang === "tr"
                      ? "Yalnızca FM27 gerektirir. FM26/24/23/22 kullanıcıları Yüz, Logo, 2D Forma ve Kupa paketlerini FM27 olmadan kurabilir."
                      : "Requires FM27 only. FM26/24/23/22 players can install Face, Logo, 2D Kit, and Trophy packs without FM27."}
                  </span>
                </div>
              )}

            {/* 2b. Multi-FM 0-Byte 1ms Shared Junction Toggle Strip */}
            {selectedInstalled &&
              selectedInstalled.multiFmGraphics &&
              onToggleFmTarget &&
              (boot.state.fmTargets?.length ?? 0) > 0 && (
                <div className="px-7 py-3 bg-[#0A101B]/80 border-b border-white/[0.06] flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="font-label text-[10px] font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)] mr-1">
                      {t.extra.activeInGames}
                    </span>
                    {(boot.state.fmTargets ?? []).map((ft) => {
                      const active =
                        ft.id === "fm27"
                          ? selectedEnabled
                          : (selectedInstalled.enabledTargets ?? ["fm27"]).includes(ft.id);
                      return (
                        <button
                          key={ft.id}
                          disabled={boot.fmRunning}
                          onClick={() => void onToggleFmTarget(selectedInstalled.id, ft.id, !active)}
                          title={ft.docsDir}
                          className={`px-3.5 py-1.5 rounded-full text-xs font-bold border transition cursor-pointer disabled:opacity-45 ${
                            active
                              ? "bg-emerald-500/20 border-emerald-400/45 text-emerald-300 hover:bg-red-500/15 hover:border-red-400/40 hover:text-red-300"
                              : "bg-white/[0.04] border-white/10 text-[var(--text-secondary)] hover:bg-sky-500/20 hover:border-sky-400/45 hover:text-white"
                          }`}
                        >
                          {active
                            ? `✓ ${ft.label}`
                            : t.extra.enableInTarget(ft.label)}
                        </button>
                      );
                    })}
                  </div>
                  <span className="text-[11px] text-[var(--text-muted)]">
                    {t.extra.zeroMbShareHint}
                  </span>
                </div>
              )}

            {/* 3. Steam-Style Clean Horizontal Sub-Tabs */}
            {boot.fmRunning && boot.bepinex.installed && boot.bepinex.interopReady === false && (
              <div className="px-7 py-2.5 bg-amber-500/12 border-b border-amber-400/30 flex items-center gap-2.5 text-xs text-amber-200 font-semibold">
                <RefreshCw className="w-3.5 h-3.5 animate-spin shrink-0 text-amber-300" />
                <span>{t.library.firstLaunchWarmup}</span>
              </div>
            )}
            <div className="px-7 border-b border-white/[0.06] flex items-center gap-6 text-xs">
              {(
                [
                  { id: "overview", label: t.library.tabOverview, show: true },
                  {
                    id: "demos",
                    label: `${t.library.tabDemos} (${selectedCatalog?.audioDemos.length ?? 0})`,
                    show: (selectedCatalog?.audioDemos.length ?? 0) > 0,
                  },
                  {
                    id: "screens",
                    label: `${t.library.tabScreens} (${selectedCatalog?.screenshots.length ?? 0})`,
                    show: (selectedCatalog?.screenshots.length ?? 0) > 0,
                  },
                  {
                    id: "config",
                    label: t.library.tabConfig,
                    show: !!selectedActiveVer?.manifest.configFile,
                  },
                  {
                    id: "manager",
                    label: t.extra.managerProfile,
                    show: isBroadcastUi,
                  },
                ] as const
              )
                .filter((tb) => tb.show)
                .map((tb) => (
                  <button
                    key={tb.id}
                    onClick={() => setSubTab(tb.id)}
                    className={`py-3 font-semibold border-b-2 transition cursor-pointer ${
                      subTab === tb.id
                        ? "border-[var(--accent)] text-white"
                        : "border-transparent text-[var(--text-muted)] hover:text-white"
                    }`}
                  >
                    {tb.label}
                  </button>
                ))}
            </div>

            {/* 4. Sub-Tab Content (Open Steam Editorial Flow) */}
            <div className="px-7 py-7 max-w-6xl space-y-6">
              {(selectedCatalog?.executesCode || selectedActiveVer?.manifest.executesCode) &&
                !boot.bepinex.installed &&
                boot.state.gameDir.trim().length > 0 && (
                  <div className="p-4 rounded-2xl bg-amber-500/12 border border-amber-500/35 text-xs text-amber-200 flex items-center justify-between gap-4">
                    <div className="flex items-center gap-2.5">
                      <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
                      <span>{t.library.bepRequiredBanner}</span>
                    </div>
                    <button
                      disabled={busyId === "bep"}
                      onClick={onInstallBepInEx}
                      className="fmredux-launch-btn px-4 py-1.5 rounded-full text-white text-xs font-bold shrink-0 cursor-pointer disabled:opacity-50"
                    >
                      {busyId === "bep" ? t.settings.bepInstalling : t.library.installBepNow}
                    </button>
                  </div>
                )}

              {isMacOS() &&
                (selectedCatalog?.executesCode || selectedActiveVer?.manifest.executesCode) &&
                boot.bepinex.installed && (() => {
                  const macGuide = getMacOsGuide(lang);
                  return (
                    <div className="p-4 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 text-xs text-white flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                      <div className="space-y-1">
                        <div className="font-bold">{macGuide.title}</div>
                        <div className="text-[var(--text-secondary)]">{macGuide.onboardingStepHint}</div>
                      </div>
                      <div className="flex items-center gap-2 shrink-0">
                        <span className="px-3 py-1.5 rounded-lg bg-black/40 border border-white/10 font-bold select-all">
                          {macGuide.launchOptionsCmd}
                        </span>
                        <button
                          onClick={() => {
                            navigator.clipboard?.writeText(macGuide.launchOptionsCmd).catch(() => {});
                            onToast(macGuide.copiedToast);
                          }}
                          className="px-3.5 py-1.5 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white font-bold cursor-pointer"
                        >
                          {macGuide.copyBtn}
                        </button>
                      </div>
                    </div>
                  );
                })()}

              {(selectedInstalled?.id === "fmredux.real-name-fix" ||
                selectedCatalog?.id === "fmredux.real-name-fix") &&
                boot.state.gameDir.trim().length > 0 && (
                  <div className="p-4 rounded-2xl bg-sky-500/10 border border-sky-400/30 text-xs text-sky-100 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                    <div className="space-y-1">
                      <div className="font-bold text-white">
                        {lang === "tr"
                          ? "Real Name Fix — Doğrudan Kurulum & Kariyer Notu"
                          : "Real Name Fix — Direct Patch & Save Note"}
                      </div>
                      <div className="text-[11px] text-sky-200/90 leading-relaxed">
                        {lang === "tr"
                          ? "BepInEx kurulu değilse sağdaki butonla doğrudan oyun dosyalarına tek tıkla uygulayabilirsin. Kulüp ve lig isimleri mevcut kariyerde de düzelir; Almanya/Japonya milli takımları yeni kariyerde tam oturur."
                          : "If BepInEx is not installed, click the button to patch FM27 database files directly in one click. Club & league names update in existing saves; Germany/Japan national teams take full effect in new saves."}
                      </div>
                    </div>
                    <button
                      disabled={boot.fmRunning}
                      onClick={async () => {
                        try {
                          const msg = await api.toggleRealNameFix(true);
                          onToast(msg);
                        } catch (e) {
                          onToast(String(e));
                        }
                      }}
                      className="px-4 py-2 rounded-full bg-sky-500 hover:bg-sky-400 text-white text-xs font-bold shrink-0 cursor-pointer disabled:opacity-45 transition"
                    >
                      {t.settings.rnfInstall}
                    </button>
                  </div>
                )}

              {boot.conflicts.length > 0 && (
                <div className="p-4 rounded-2xl bg-amber-500/12 border border-amber-500/35 text-xs text-amber-200 flex items-center gap-2.5">
                  <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
                  <span>
                    {t.library.conflictsTitle}: {boot.conflicts[0].targetRel} (
                    {boot.conflicts[0].modIds.join(" vs ")})
                  </span>
                </div>
              )}

              {subTab === "overview" && (
                <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
                  {/* Main Activity Stream (8 cols, borderless on dark canvas) */}
                  <div className="lg:col-span-8 space-y-8">
                    <section className="space-y-3.5">
                      <div className="pb-2 border-b border-white/[0.06] font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                        {t.library.overviewNotesTitle}
                      </div>
                      <p className="text-[14px] text-[var(--text-secondary)] leading-relaxed">
                        {selectedActiveVer?.manifest.summary ?? selectedCatalog?.summary}
                      </p>
                      {(selectedActiveVer?.manifest.changelog ?? selectedCatalog?.changelog) && (
                        <div className="border-l-2 border-[var(--accent)] pl-4 py-1 text-xs text-[var(--text-secondary)] leading-relaxed">
                          {selectedActiveVer?.manifest.changelog ?? selectedCatalog?.changelog}
                        </div>
                      )}
                    </section>

                    {isBroadcastUi && (
                      <section className="rounded-2xl bg-[var(--accent)]/10 border border-[var(--accent)]/30 p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                        <div className="flex items-center gap-3 min-w-0">
                          <div className="w-10 h-10 rounded-xl bg-[var(--accent)]/20 text-[var(--accent)] flex items-center justify-center shrink-0">
                            <Camera className="w-5 h-5" />
                          </div>
                          <div className="min-w-0">
                            <div className="font-display font-bold text-sm text-white">
                              {t.extra.scoreboardManagerTitle}
                            </div>
                            <div className="text-xs text-[var(--text-secondary)]">
                              {t.extra.scoreboardManagerDesc}
                            </div>
                          </div>
                        </div>
                        <button
                          onClick={() => setSubTab("manager")}
                          className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-display font-bold shrink-0 cursor-pointer"
                        >
                          {t.extra.configurePhoto}
                        </button>
                      </section>
                    )}

                    {selectedCatalog && selectedCatalog.audioDemos.length > 0 && (
                      <section className="space-y-3">
                        <div className="pb-2 border-b border-white/[0.06] flex items-center justify-between">
                          <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)] flex items-center gap-2">
                            <Volume2 className="w-3.5 h-3.5" /> {t.library.demosTitle}
                          </span>
                          <button
                            onClick={() => setSubTab("demos")}
                            className="text-xs font-semibold text-[var(--accent)] hover:underline cursor-pointer"
                          >
                            {t.library.seeAll(selectedCatalog.audioDemos.length)}
                          </button>
                        </div>
                        <div className="divide-y divide-white/[0.05]">
                          {selectedCatalog.audioDemos.slice(0, 4).map((demo, i) => {
                            const playing = playingIdx === i;
                            return (
                              <button
                                key={demo.src}
                                onClick={() => toggleAudio(i, demo.src)}
                                className={`w-full flex items-center justify-between px-3 py-3 rounded-xl text-xs font-semibold transition cursor-pointer ${
                                  playing
                                    ? "bg-[var(--accent-soft)] text-white"
                                    : "hover:bg-white/[0.04] text-[var(--text-secondary)]"
                                }`}
                              >
                                <div className="flex items-center gap-3.5 min-w-0">
                                  <span className="text-[11px] font-bold text-[var(--text-muted)] w-5">
                                    0{i + 1}
                                  </span>
                                  <span className="truncate">{demo.title}</span>
                                </div>
                                <span className="w-7 h-7 rounded-full bg-[var(--accent)] text-white flex items-center justify-center shrink-0">
                                  {playing ? <Pause className="w-3 h-3" /> : <Play className="w-3 h-3 fill-current" />}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </section>
                    )}

                    {selectedCatalog && selectedCatalog.screenshots.length > 0 && (
                      <section className="space-y-3">
                        <div className="pb-2 border-b border-white/[0.06] flex items-center justify-between">
                          <span className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)]">
                            {t.library.screensTitle}
                          </span>
                          <button
                            onClick={() => setSubTab("screens")}
                            className="text-xs font-semibold text-[var(--accent)] hover:underline cursor-pointer"
                          >
                            {t.library.seeAll(selectedCatalog.screenshots.length)}
                          </button>
                        </div>
                        <div className="grid grid-cols-3 gap-3">
                          {selectedCatalog.screenshots.slice(0, 6).map((shot) => (
                            <button
                              key={shot}
                              onClick={() => setLightboxSrc(shot)}
                              className="rounded-xl overflow-hidden aspect-video group cursor-pointer bg-black"
                            >
                              <img
                                src={shot}
                                alt=""
                                className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                              />
                            </button>
                          ))}
                        </div>
                      </section>
                    )}
                  </div>

                  {/* Right Steam Info Rail (4 cols, subtle seamless column) */}
                  <aside className="lg:col-span-4 space-y-6 bg-white/[0.02] rounded-2xl p-5">
                    <div className="space-y-2 text-xs">
                      <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)] pb-2 border-b border-white/[0.06]">
                        {t.library.modInfoTitle}
                      </div>
                      <div className="divide-y divide-white/[0.05]">
                        <div className="py-2.5 flex items-center justify-between">
                          <span className="flex items-center gap-2 text-[var(--text-muted)]">
                            <User className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.library.authorLabel}
                          </span>
                          <span className="font-bold text-white">{displayAuthor}</span>
                        </div>
                        <div className="py-2.5 flex items-center justify-between">
                          <span className="flex items-center gap-2 text-[var(--text-muted)]">
                            <Gamepad2 className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.library.compatLabel}
                          </span>
                          <span className="font-bold text-white">FM27</span>
                        </div>
                        <div className="py-2.5 flex items-center justify-between">
                          <span className="flex items-center gap-2 text-[var(--text-muted)]">
                            <Tag className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.library.versionLabel}
                          </span>
                          <span className="font-bold text-white">v{displayVer}</span>
                        </div>
                        <div className="py-2.5 flex items-center justify-between">
                          <span className="flex items-center gap-2 text-[var(--text-muted)]">
                            <Database className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.library.sizeLabel}
                          </span>
                          <span className="font-bold text-white">{formattedSize}</span>
                        </div>
                      </div>
                    </div>

                    <div className="space-y-1.5 text-xs">
                      <div className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--text-muted)] pb-2 border-b border-white/[0.06]">
                        {t.library.quickLinksTitle}
                      </div>
                      {isBroadcastUi && (
                        <button
                          onClick={() => setSubTab("manager")}
                          className="w-full px-3 py-2 rounded-xl hover:bg-white/[0.05] text-left font-semibold text-[var(--text-secondary)] hover:text-white flex items-center justify-between transition cursor-pointer"
                        >
                          <span className="flex items-center gap-2">
                            <Camera className="w-3.5 h-3.5 text-[var(--accent)]" />{" "}
                            {t.extra.managerProfile}
                          </span>
                          <ChevronRight className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                        </button>
                      )}
                      {selectedActiveVer?.manifest.configFile && (
                        <button
                          onClick={() => setSubTab("config")}
                          className="w-full px-3 py-2 rounded-xl hover:bg-white/[0.05] text-left font-semibold text-[var(--text-secondary)] hover:text-white flex items-center justify-between transition cursor-pointer"
                        >
                          <span className="flex items-center gap-2">
                            <Sliders className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.library.tabConfig}
                          </span>
                          <ChevronRight className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                        </button>
                      )}
                      <button
                        onClick={() => api.openExternal("https://fmredux.com")}
                        className="w-full px-3 py-2 rounded-xl hover:bg-white/[0.05] text-left font-semibold text-[var(--text-secondary)] hover:text-white flex items-center justify-between transition cursor-pointer"
                      >
                        <span>fmredux.com</span>
                        <ExternalLink className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                      </button>
                      <button
                        onClick={() => api.openExternal("https://x.com/aloneangel20_1")}
                        className="w-full px-3 py-2 rounded-xl hover:bg-white/[0.05] text-left font-semibold text-[var(--text-secondary)] hover:text-white flex items-center justify-between transition cursor-pointer"
                      >
                        <span>X · @aloneangel20_1</span>
                        <ExternalLink className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                      </button>
                    </div>
                  </aside>
                </div>
              )}

              {subTab === "demos" && selectedCatalog && (
                <div className="max-w-4xl divide-y divide-white/[0.06]">
                  {selectedCatalog.audioDemos.map((demo, i) => {
                    const playing = playingIdx === i;
                    return (
                      <button
                        key={demo.src}
                        onClick={() => toggleAudio(i, demo.src)}
                        className={`w-full flex items-center justify-between px-4 py-3.5 rounded-xl text-sm font-semibold transition cursor-pointer ${
                          playing
                            ? "bg-[var(--accent-soft)] text-white"
                            : "hover:bg-white/[0.04] text-[var(--text-secondary)]"
                        }`}
                      >
                        <div className="flex items-center gap-4">
                          <span className="text-xs text-[var(--text-muted)] w-6">0{i + 1}</span>
                          <span>{demo.title}</span>
                        </div>
                        <span className="w-8 h-8 rounded-full bg-[var(--accent)] text-white flex items-center justify-center shrink-0">
                          {playing ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4 fill-current" />}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}

              {subTab === "screens" && selectedCatalog && (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  {selectedCatalog.screenshots.map((shot) => (
                    <button
                      key={shot}
                      onClick={() => setLightboxSrc(shot)}
                      className="rounded-2xl overflow-hidden aspect-video group cursor-pointer bg-black"
                    >
                      <img
                        src={shot}
                        alt=""
                        className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                      />
                    </button>
                  ))}
                </div>
              )}

              {subTab === "config" && (
                <div className="max-w-4xl space-y-8">
                  <div className="flex items-center justify-between border-b border-white/[0.07] pb-4">
                    <h3 className="font-display font-extrabold text-lg">{t.library.tabConfig}</h3>
                    <div className="flex items-center gap-2.5">
                      <button
                        onClick={() => {
                          if (!cfgDoc) return;
                          const next = { ...cfgVals };
                          for (const sec of cfgDoc.sections) {
                            for (const ent of sec.entries) {
                              if (ent.defaultValue) next[`${sec.name}::${ent.key}`] = ent.defaultValue;
                            }
                          }
                          setCfgVals(next);
                        }}
                        className="px-4 py-2 rounded-full text-xs font-semibold bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] flex items-center gap-1.5 transition cursor-pointer"
                      >
                        <RotateCcw className="w-3.5 h-3.5" /> {t.library.defaultsBtn}
                      </button>
                      <button
                        onClick={handleSaveCfg}
                        disabled={cfgSaving || !cfgDoc}
                        className="fmredux-launch-btn px-5 py-2 rounded-full text-white text-xs font-display font-bold flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
                      >
                        <Save className="w-3.5 h-3.5" /> {cfgSaving ? t.library.savingBtn : t.library.saveBtn}
                      </button>
                    </div>
                  </div>

                  {cfgDoc && !cfgDoc.exists && (
                    <div className="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.08] text-xs text-[var(--text-secondary)]">
                      {t.library.cfgSeedBanner}
                    </div>
                  )}

                  {cfgDoc?.sections.map((sec) => {
                    const schemaSec = selectedActiveVer?.manifest.configSchema?.sections.find(
                      (s) => s.name === sec.name
                    );
                    const secTitle =
                      (lang !== "tr" ? schemaSec?.labelEn : schemaSec?.label) ??
                      t.library.cfgSectionLabels[sec.name] ??
                      sec.name;
                    return (
                      <section key={sec.name} className="space-y-1">
                        <div className="pb-2 border-b border-white/[0.06] font-label text-xs font-extrabold uppercase tracking-wider text-[var(--accent)]">
                          {secTitle}
                        </div>
                        <div className="divide-y divide-white/[0.05]">
                          {sec.entries.map((entry) => {
                            const k = `${sec.name}::${entry.key}`;
                            const val = cfgVals[k] ?? entry.value;
                            const sf = schemaSec?.fields.find((f) => f.key === entry.key);
                            const isBool = sf?.type === "boolean" || entry.settingType.toLowerCase() === "boolean";
                            const opts = sf?.options?.length ? sf.options : entry.options;
                            const isSlider =
                              sf?.type === "slider" ||
                              (entry.settingType.toLowerCase() === "single" && !Number.isNaN(Number(val)));
                            const entryLabel =
                              (lang !== "tr" ? sf?.labelEn : sf?.label) ??
                              t.library.cfgKeyLabels[entry.key] ??
                              entry.key;

                            return (
                              <div
                                key={k}
                                className="flex items-center justify-between gap-6 py-4"
                              >
                                <div>
                                  <div className="text-sm font-semibold text-white">{entryLabel}</div>
                                  {(sf?.description ?? entry.description) && (
                                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                                      {sf?.description ?? entry.description}
                                    </div>
                                  )}
                                </div>
                                <div>
                                  {isBool ? (
                                    <button
                                      onClick={() =>
                                        setCfgVals((p) => ({
                                          ...p,
                                          [k]: val.toLowerCase() === "true" ? "false" : "true",
                                        }))
                                      }
                                      className={`w-11 h-6 rounded-full p-0.5 transition cursor-pointer ${
                                        val.toLowerCase() === "true" ? "bg-[var(--accent)]" : "bg-white/15"
                                      }`}
                                    >
                                      <div
                                        className={`w-5 h-5 rounded-full bg-white shadow transition-transform ${
                                          val.toLowerCase() === "true" ? "translate-x-5" : "translate-x-0"
                                        }`}
                                      />
                                    </button>
                                  ) : opts.length > 0 ? (
                                    <select
                                      value={val}
                                      onChange={(e) => setCfgVals((p) => ({ ...p, [k]: e.target.value }))}
                                      className="px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/[0.04] border border-white/10 outline-none focus:border-[var(--accent)] cursor-pointer"
                                    >
                                      {opts.map((o) => (
                                        <option key={o} value={o} className="bg-[#0B0F18]">
                                          {o}
                                        </option>
                                      ))}
                                    </select>
                                  ) : isSlider ? (
                                    <div className="flex items-center gap-3">
                                      <input
                                        type="range"
                                        min={sf?.min ?? 0}
                                        max={sf?.max ?? (Number(val) > 5 ? 30 : 2)}
                                        step={sf?.step ?? 0.05}
                                        value={Number(val) || 0}
                                        onChange={(e) => setCfgVals((p) => ({ ...p, [k]: e.target.value }))}
                                        className="w-32 accent-[var(--accent)]"
                                      />
                                      <span className="text-xs font-bold w-9 text-right">{val}</span>
                                    </div>
                                  ) : (
                                    <input
                                      type="text"
                                      value={val}
                                      onChange={(e) => setCfgVals((p) => ({ ...p, [k]: e.target.value }))}
                                      className="px-3.5 py-2 rounded-xl text-xs bg-white/[0.04] border border-white/10 outline-none focus:border-[var(--accent)] w-32"
                                    />
                                  )}
                                </div>
                              </div>
                            );
                          })}
                        </div>
                      </section>
                    );
                  })}
                </div>
              )}

              {subTab === "manager" && isBroadcastUi && (
                <div className="max-w-3xl">
                  <ManagerPhotoCard
                    lang={lang}
                    gameDir={boot.state.gameDir}
                    onToast={onToast}
                  />
                </div>
              )}
            </div>
          </div>
        )}
      </main>

      {dragHover && (
        <div className="absolute inset-0 z-40 bg-black/75 border-2 border-dashed border-[var(--accent)] flex flex-col items-center justify-center gap-3 pointer-events-none">
          <UploadCloud className="w-12 h-12 text-[var(--accent)]" />
          <div className="font-display font-black text-lg text-white">{t.library.dropTitle}</div>
        </div>
      )}

      {lightboxSrc && (
        <div
          onClick={() => setLightboxSrc(null)}
          className="fixed inset-0 z-50 bg-black/85 flex items-center justify-center p-8 cursor-pointer"
        >
          <img
            src={lightboxSrc}
            alt=""
            className="max-w-full max-h-full rounded-lg border border-white/20 shadow-2xl"
          />
        </div>
      )}
    </div>
  );
};
