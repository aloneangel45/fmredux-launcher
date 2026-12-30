import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Crown,
  ExternalLink,
  FileText,
  Gift,
  KeyRound,
  Maximize2,
  Pause,
  Play,
  ShieldCheck,
  Sparkles,
  Volume2,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import { canAccessTier, resolvePaymentProvider } from "../lib/platform";
import { shortShowcaseLabel } from "../data/showcase";
import type {
  InstalledMod,
  LanguageCode,
  ShowcaseManifest,
  ShowcaseSlide,
  UserEntitlements,
} from "../types";

interface LaunchShowcaseModalProps {
  manifest: ShowcaseManifest;
  initialSlideIndex?: number;
  lang: LanguageCode;
  detectedCountry?: string;
  installedMods: InstalledMod[];
  entitlements: UserEntitlements | null;
  authRole?: string | null;
  appVersion: string;
  onClose: () => void;
  onOpenMod: (modId: string) => void;
  onOpenProPlans: () => void;
  onOpenRedeem?: () => void;
  onOpenWhatsNew: () => void;
  onToast: (msg: string) => void;
}

type ShowcasePage =
  | { kind: "mod"; id: string; slide: ShowcaseSlide }
  | { kind: "free_bundle"; id: "__free_bundle__"; slides: ShowcaseSlide[] }
  | { kind: "plans"; id: "__plans__" };

const EASE_OUT_EXPO: [number, number, number, number] = [0.22, 1, 0.36, 1];

const XIcon: React.FC<{ className?: string }> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
    <path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z" />
  </svg>
);

function formatSeconds(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "0:00";
  const whole = Math.floor(sec);
  const m = Math.floor(whole / 60);
  const s = whole % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

const slideVariants = {
  enter: (dir: number) => ({
    x: dir >= 0 ? 22 : -22,
    opacity: 0,
  }),
  center: {
    x: 0,
    opacity: 1,
  },
  exit: (dir: number) => ({
    x: dir >= 0 ? -22 : 22,
    opacity: 0,
  }),
};

function computeInitialTarget(
  rawSlides: ShowcaseSlide[],
  eaSlides: ShowcaseSlide[],
  freeSlides: ShowcaseSlide[],
  pages: ShowcasePage[],
  initialSlideIndex: number
): { pageIdx: number; freePickIdx: number } {
  const plansIdx = Math.max(0, pages.length - 1);
  if (rawSlides.length === 0) {
    return { pageIdx: 0, freePickIdx: 0 };
  }
  if (initialSlideIndex < 0 || initialSlideIndex >= rawSlides.length) {
    return { pageIdx: plansIdx, freePickIdx: 0 };
  }
  const target = rawSlides[initialSlideIndex];
  if (!target) {
    return { pageIdx: 0, freePickIdx: 0 };
  }
  if (target.tier === "early_access") {
    const idx = eaSlides.findIndex((s) => s.id === target.id);
    return { pageIdx: idx >= 0 ? idx : 0, freePickIdx: 0 };
  }
  const bundlePageIdx = pages.findIndex((p) => p.kind === "free_bundle");
  const freeIdx = freeSlides.findIndex((s) => s.id === target.id);
  return {
    pageIdx: bundlePageIdx >= 0 ? bundlePageIdx : 0,
    freePickIdx: freeIdx >= 0 ? freeIdx : 0,
  };
}

export const LaunchShowcaseModal: React.FC<LaunchShowcaseModalProps> = ({
  manifest,
  initialSlideIndex = 0,
  lang,
  detectedCountry,
  installedMods,
  entitlements,
  authRole,
  appVersion,
  onClose,
  onOpenMod,
  onOpenProPlans,
  onOpenRedeem,
  onOpenWhatsNew,
  onToast,
}) => {
  const isTr = lang === "tr";
  const rawSlides = manifest.slides;

  const eaSlides = useMemo(
    () => rawSlides.filter((s) => s.tier === "early_access"),
    [rawSlides]
  );
  const freeSlides = useMemo(
    () => rawSlides.filter((s) => s.tier !== "early_access"),
    [rawSlides]
  );
  const pages = useMemo<ShowcasePage[]>(() => {
    const list: ShowcasePage[] = eaSlides.map((slide) => ({
      kind: "mod",
      id: slide.id,
      slide,
    }));
    if (freeSlides.length > 0) {
      list.push({
        kind: "free_bundle",
        id: "__free_bundle__",
        slides: freeSlides,
      });
    }
    list.push({
      kind: "plans",
      id: "__plans__",
    });
    return list;
  }, [eaSlides, freeSlides]);

  const initialTarget = useMemo(
    () =>
      computeInitialTarget(
        rawSlides,
        eaSlides,
        freeSlides,
        pages,
        initialSlideIndex
      ),
    // Computed once on mount from initial props so switching tabs never resets user navigation
    // eslint-disable-next-line react-hooks/exhaustive-deps
    []
  );

  const [pageIdx, setPageIdx] = useState(initialTarget.pageIdx);
  const [freePickIdx, setFreePickIdx] = useState(initialTarget.freePickIdx);
  const [direction, setDirection] = useState(1);
  const [photoIdx, setPhotoIdx] = useState(0);
  const [lightboxOpen, setLightboxOpen] = useState(false);

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [playingSrc, setPlayingSrc] = useState<string | null>(null);
  const [isPaused, setIsPaused] = useState(true);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);

  const safePageIdx = Math.min(Math.max(0, pageIdx), Math.max(0, pages.length - 1));
  const currentPage = pages[safePageIdx];
  const activeSlide: ShowcaseSlide | null = useMemo(() => {
    if (!currentPage) return null;
    if (currentPage.kind === "mod") return currentPage.slide;
    if (currentPage.kind === "free_bundle") {
      return currentPage.slides[freePickIdx] ?? currentPage.slides[0] ?? null;
    }
    return null;
  }, [currentPage, freePickIdx]);

  const photos = activeSlide?.photos ?? [];
  const activePhoto = photos[photoIdx] ?? photos[0];
  const audioDemos = activeSlide?.audioDemos ?? [];

  const installedIds = useMemo(
    () => new Set(installedMods.map((m) => m.id)),
    [installedMods]
  );

  const isShopier = useMemo(
    () => resolvePaymentProvider(lang, detectedCountry) === "shopier",
    [lang, detectedCountry]
  );

  const stopAudio = useCallback(() => {
    const el = audioRef.current;
    if (el) {
      el.pause();
      el.removeAttribute("src");
      el.load();
    }
    setPlayingSrc(null);
    setIsPaused(true);
    setCurrentTime(0);
    setDuration(0);
  }, []);

  useEffect(() => {
    return () => {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    stopAudio();
    setPhotoIdx(0);
    setLightboxOpen(false);
  }, [safePageIdx, freePickIdx, stopAudio]);

  const goToPage = useCallback(
    (nextIdx: number) => {
      if (!pages.length) return;
      const wrapped = (nextIdx + pages.length) % pages.length;
      if (wrapped === safePageIdx) return;
      setDirection(nextIdx > safePageIdx ? 1 : -1);
      setPageIdx(wrapped);
    },
    [safePageIdx, pages.length]
  );

  const stepPhoto = useCallback(
    (delta: number) => {
      if (photos.length <= 1) return;
      setPhotoIdx((prev) => (prev + delta + photos.length) % photos.length);
    },
    [photos.length]
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (lightboxOpen) {
          setLightboxOpen(false);
        } else {
          stopAudio();
          onClose();
        }
        return;
      }
      if (e.key === "ArrowLeft") {
        if (lightboxOpen) stepPhoto(-1);
        else goToPage(safePageIdx - 1);
      } else if (e.key === "ArrowRight") {
        if (lightboxOpen) stepPhoto(1);
        else goToPage(safePageIdx + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [goToPage, lightboxOpen, onClose, safePageIdx, stepPhoto, stopAudio]);

  const toggleDemo = useCallback(
    (src: string, fallbackSec?: number) => {
      if (!audioRef.current) {
        const el = new Audio();
        el.preload = "none";
        el.addEventListener("timeupdate", () => setCurrentTime(el.currentTime));
        el.addEventListener("loadedmetadata", () => {
          if (Number.isFinite(el.duration) && el.duration > 0) {
            setDuration(el.duration);
          }
        });
        el.addEventListener("ended", () => {
          setIsPaused(true);
          setCurrentTime(0);
        });
        el.addEventListener("error", () => {
          setIsPaused(true);
          setPlayingSrc(null);
        });
        audioRef.current = el;
      }
      const el = audioRef.current;

      if (playingSrc === src && !el.paused) {
        el.pause();
        setIsPaused(true);
        return;
      }
      if (playingSrc === src && el.paused) {
        el.play()
          .then(() => setIsPaused(false))
          .catch(() =>
            onToast(isTr ? "Ses klibi oynatılamadı." : "Could not play audio clip.")
          );
        return;
      }

      el.pause();
      el.src = src;
      setPlayingSrc(src);
      setCurrentTime(0);
      setDuration(fallbackSec ?? 0);
      el.play()
        .then(() => setIsPaused(false))
        .catch(() => {
          setIsPaused(true);
          onToast(isTr ? "Ses klibi oynatılamadı." : "Could not play audio clip.");
        });
    },
    [isTr, onToast, playingSrc]
  );

  const seekDemo = (e: React.MouseEvent<HTMLDivElement>, src: string) => {
    const el = audioRef.current;
    if (!el || playingSrc !== src || duration <= 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    el.currentTime = ratio * duration;
    setCurrentTime(el.currentTime);
  };

  if (!currentPage) return null;

  const plansPageIdx = Math.max(0, pages.length - 1);
  const isInstalled = activeSlide ? installedIds.has(activeSlide.modId) : false;
  const isEarlyAccess = activeSlide?.tier === "early_access";
  // First Sponsors (Supporter) unlock v1 of all 3 launch mods; later updates land Day-0 on Pro/VIP.
  const hasTierAccess =
    !isEarlyAccess || canAccessTier(entitlements?.planTier, "supporter", authRole);
  const slideTitle = activeSlide
    ? isTr
      ? activeSlide.titleTr || activeSlide.titleEn
      : activeSlide.titleEn || activeSlide.titleTr
    : "";
  const slideSubtitle = activeSlide
    ? isTr
      ? activeSlide.subtitleTr || activeSlide.subtitleEn
      : activeSlide.subtitleEn || activeSlide.subtitleTr
    : "";
  const slideHighlights = activeSlide
    ? isTr
      ? activeSlide.highlightsTr.length
        ? activeSlide.highlightsTr
        : activeSlide.highlightsEn
      : activeSlide.highlightsEn.length
        ? activeSlide.highlightsEn
        : activeSlide.highlightsTr
    : [];
  const accessBadge = activeSlide
    ? isTr
      ? activeSlide.accessBadgeTr ||
        (isEarlyAccess
          ? "İLK SPONSOR + PRO / VIP · 28. GÜN ÜCRETSİZ"
          : "ÜCRETSİZ · SONSUZA KADAR")
      : activeSlide.accessBadgeEn ||
        (isEarlyAccess
          ? "FIRST SPONSORS + PRO / VIP · FREE ON DAY 28"
          : "FREE FOREVER")
    : "";
  const photoCaption = activePhoto
    ? isTr
      ? activePhoto.captionTr || activePhoto.captionEn
      : activePhoto.captionEn || activePhoto.captionTr
    : "";
  const validXUrl =
    activeSlide?.xPostUrl && activeSlide.xPostUrl.trim().length > 0
      ? activeSlide.xPostUrl.trim()
      : null;

  const handlePrimaryAction = () => {
    if (!activeSlide) return;
    stopAudio();
    if (isInstalled || !isEarlyAccess || hasTierAccess) {
      onOpenMod(activeSlide.modId);
    } else {
      goToPage(plansPageIdx);
    }
  };

  const pageShortLabel = (p: ShowcasePage): string => {
    if (p.kind === "mod") return shortShowcaseLabel(p.slide.modId, lang);
    if (p.kind === "free_bundle") {
      return isTr
        ? `${p.slides.length} Ücretsiz Mod`
        : `${p.slides.length} Free Mods`;
    }
    return isTr ? "Paketler & Erişim" : "Plans & Access";
  };

  const nextPage = pages[(safePageIdx + 1) % pages.length];
  const isBeforePlans =
    currentPage.kind !== "plans" && nextPage?.kind === "plans";

  const vipUsed = entitlements?.vipSlotsUsed ?? 0;
  const vipMax = entitlements?.vipSlotsMax ?? 20;

  const renderEditorialStage = (slide: ShowcaseSlide, compact: boolean) => (
    <div className="h-full grid grid-cols-1 lg:grid-cols-12 min-h-0">
      {/* Left Media Stage */}
      <div
        className={`lg:col-span-7 ${
          compact ? "p-3 sm:p-4 gap-2" : "p-4 sm:p-5 gap-3"
        } flex flex-col justify-center bg-[#080B13]/70 border-b lg:border-b-0 lg:border-r border-white/[0.06] min-w-0 min-h-0`}
      >
        <div
          className={`relative aspect-video w-full ${
            compact ? "max-h-[42vh] mx-auto" : ""
          } rounded-2xl overflow-hidden bg-black border border-white/[0.09] group shadow-[0_20px_50px_-20px_rgba(0,0,0,0.85)]`}
        >
          <AnimatePresence mode="wait">
            {activePhoto && (
              <motion.img
                key={activePhoto.url}
                src={activePhoto.url}
                alt={photoCaption}
                initial={{ opacity: 0.2 }}
                animate={{ opacity: 1 }}
                exit={{ opacity: 0.2 }}
                transition={{ duration: 0.18, ease: "easeOut" }}
                onClick={() => setLightboxOpen(true)}
                className="w-full h-full object-cover cursor-zoom-in"
              />
            )}
          </AnimatePresence>

          {/* Top-Right Fullscreen Button */}
          <button
            type="button"
            onClick={() => setLightboxOpen(true)}
            aria-label={isTr ? "Tam ekran büyüt" : "Expand image"}
            className="absolute top-2.5 right-2.5 px-2.5 py-1 rounded-full bg-black/65 hover:bg-black/85 border border-white/15 text-white/90 text-[10px] font-bold inline-flex items-center gap-1.5 backdrop-blur-sm transition cursor-pointer"
          >
            <Maximize2 className="w-3 h-3" />
            <span className="hidden sm:inline">{isTr ? "Büyüt" : "Zoom"}</span>
          </button>

          {/* Photo Prev / Next Controls */}
          {photos.length > 1 && (
            <>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  stepPhoto(-1);
                }}
                aria-label={isTr ? "Önceki fotoğraf" : "Previous photo"}
                className="absolute left-2.5 top-1/2 -translate-y-1/2 w-8 h-8 rounded-full bg-black/60 hover:bg-[#F21B2D] border border-white/15 text-white flex items-center justify-center opacity-80 group-hover:opacity-100 backdrop-blur-sm transition cursor-pointer"
              >
                <ChevronLeft className="w-4 h-4" />
              </button>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  stepPhoto(1);
                }}
                aria-label={isTr ? "Sonraki fotoğraf" : "Next photo"}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 w-8 h-8 rounded-full bg-black/60 hover:bg-[#F21B2D] border border-white/15 text-white flex items-center justify-center opacity-80 group-hover:opacity-100 backdrop-blur-sm transition cursor-pointer"
              >
                <ChevronRight className="w-4 h-4" />
              </button>
            </>
          )}

          {/* Caption Scrim */}
          <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/90 via-black/45 to-transparent px-3.5 pt-7 pb-2.5 flex items-end justify-between gap-3">
            <span className="text-[11.5px] font-semibold text-white drop-shadow truncate">
              {photoCaption}
            </span>
            <span className="px-2 py-0.5 rounded-full bg-black/65 border border-white/15 text-[10px] font-bold text-white/90 shrink-0 tabular-nums">
              {photoIdx + 1} / {photos.length}
            </span>
          </div>
        </div>

        {/* Thumbnail Strip */}
        {photos.length > 1 && (
          <div className="flex items-center gap-2 overflow-x-auto pb-0.5 shrink-0">
            {photos.map((p, idx) => {
              const active = idx === photoIdx;
              const cap = isTr ? p.captionTr || p.captionEn : p.captionEn || p.captionTr;
              return (
                <button
                  key={p.url}
                  type="button"
                  onClick={() => setPhotoIdx(idx)}
                  title={cap}
                  className={`relative ${
                    compact ? "w-[78px] h-[44px]" : "w-[92px] h-[52px]"
                  } rounded-xl overflow-hidden shrink-0 bg-black border transition cursor-pointer ${
                    active
                      ? "border-[#F21B2D] ring-2 ring-[#F21B2D]/45 opacity-100"
                      : "border-white/10 opacity-60 hover:opacity-100 hover:border-white/30"
                  }`}
                >
                  <img src={p.url} alt={cap} className="w-full h-full object-cover" />
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* Right Editorial Dossier */}
      <div
        className={`lg:col-span-5 ${
          compact ? "p-3 sm:p-4 gap-2.5" : "p-4 sm:p-5 gap-3"
        } flex flex-col justify-between min-h-0 lg:overflow-hidden min-w-0`}
      >
        <div className="flex-1 min-h-0 overflow-y-auto pr-1 space-y-2.5">
          {/* Tier & Status Badges */}
          <div className="flex flex-wrap items-center gap-2">
            <span
              className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full font-label text-[10px] font-extrabold uppercase tracking-[0.13em] border ${
                isEarlyAccess
                  ? "bg-[var(--accent)]/15 border-[var(--accent)]/45 text-white"
                  : "bg-emerald-500/15 border-emerald-400/40 text-emerald-200"
              }`}
            >
              {isEarlyAccess ? (
                <Crown className="w-3 h-3 text-[var(--accent)] shrink-0" />
              ) : (
                <CheckCircle2 className="w-3 h-3 text-emerald-400 shrink-0" />
              )}
              <span>{accessBadge}</span>
            </span>
            {isInstalled && (
              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-white/[0.07] border border-white/15 text-[10px] font-bold uppercase tracking-wider text-emerald-300">
                <Check className="w-3 h-3" />
                {isTr ? "KURULU" : "INSTALLED"}
              </span>
            )}
          </div>

          {/* Title & Subtitle */}
          <div className="space-y-1">
            <h2
              className={`font-display font-black ${
                compact ? "text-base sm:text-lg" : "text-lg sm:text-[21px]"
              } text-white leading-[1.15]`}
            >
              {slideTitle}
            </h2>
            <p className="text-[11.5px] sm:text-xs text-[var(--text-secondary)] leading-relaxed">
              {slideSubtitle}
            </p>
          </div>

          {/* Highlights */}
          {slideHighlights.length > 0 && (
            <ul className="space-y-1.5">
              {slideHighlights.map((line, i) => (
                <li
                  key={i}
                  className="flex items-start gap-2.5 text-[11.5px] text-white/90 leading-snug pl-3 border-l-2 border-[var(--accent)]/60"
                >
                  <span>{line}</span>
                </li>
              ))}
            </ul>
          )}

          {/* Audio Demo Deck */}
          {audioDemos.length > 0 && (
            <div className="space-y-1 pt-0.5">
              <div className="flex items-center justify-between">
                <span className="font-label text-[10.5px] font-extrabold uppercase tracking-[0.15em] text-[var(--accent)] inline-flex items-center gap-1.5">
                  <Volume2 className="w-3.5 h-3.5" />
                  {isTr
                    ? `Canlı Ses Örnekleri · ${audioDemos.length} Klip`
                    : `Live Audio Samples · ${audioDemos.length} Clips`}
                </span>
              </div>

              <div className="space-y-1">
                {audioDemos.map((demo, idx) => {
                  const isCurrent = playingSrc === demo.src;
                  const isPlaying = isCurrent && !isPaused;
                  const demoTitle = isTr
                    ? demo.titleTr || demo.titleEn
                    : demo.titleEn || demo.titleTr;
                  const totalLabel = isCurrent
                    ? duration > 0
                      ? formatSeconds(duration)
                      : demo.durationSec
                        ? formatSeconds(demo.durationSec)
                        : "0:00"
                    : demo.durationSec
                      ? formatSeconds(demo.durationSec)
                      : "";
                  const pct =
                    isCurrent && duration > 0
                      ? Math.min(100, (currentTime / duration) * 100)
                      : 0;

                  return (
                    <div
                      key={demo.src}
                      className={`rounded-xl border transition overflow-hidden ${
                        isCurrent
                          ? "bg-[var(--accent)]/12 border-[var(--accent)]/45"
                          : "bg-white/[0.03] hover:bg-white/[0.06] border-white/[0.07]"
                      }`}
                    >
                      <button
                        type="button"
                        onClick={() => toggleDemo(demo.src, demo.durationSec)}
                        className="w-full px-2.5 py-1.5 flex items-center justify-between gap-2 text-left cursor-pointer"
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <span
                            className={`w-6 h-6 rounded-full flex items-center justify-center shrink-0 transition ${
                              isPlaying
                                ? "bg-[#F21B2D] text-white"
                                : "bg-white/[0.09] text-white hover:bg-[#F21B2D]"
                            }`}
                          >
                            {isPlaying ? (
                              <Pause className="w-3 h-3" />
                            ) : (
                              <Play className="w-3 h-3 fill-current ml-0.5" />
                            )}
                          </span>
                          <span className="text-[10px] font-bold text-[var(--text-muted)] w-4 shrink-0 tabular-nums">
                            0{idx + 1}
                          </span>
                          <span className="text-[11px] sm:text-[11.5px] font-semibold text-white truncate">
                            {demoTitle}
                          </span>
                        </div>

                        <div className="flex items-center gap-2 shrink-0">
                          {isPlaying && (
                            <span className="showcase-eq" aria-hidden="true">
                              <span />
                              <span />
                              <span />
                            </span>
                          )}
                          <span className="text-[10.5px] font-semibold text-[var(--text-muted)] tabular-nums">
                            {isCurrent
                              ? `${formatSeconds(currentTime)} / ${totalLabel}`
                              : totalLabel}
                          </span>
                        </div>
                      </button>

                      {isCurrent && (
                        <div
                          onClick={(e) => seekDemo(e, demo.src)}
                          className="h-1 w-full bg-black/45 cursor-pointer"
                        >
                          <div
                            className="h-full bg-[#F21B2D] transition-[width] duration-150"
                            style={{ width: `${pct}%` }}
                          />
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        {/* Action CTAs — always pinned visible */}
        <div className="pt-2.5 border-t border-white/[0.07] space-y-2 shrink-0">
          <div className="flex flex-col sm:flex-row gap-2">
            <button
              type="button"
              onClick={handlePrimaryAction}
              className="fmredux-launch-btn flex-1 py-2.5 px-4 rounded-full text-white text-xs font-display font-extrabold inline-flex items-center justify-center gap-2 cursor-pointer"
            >
              {isInstalled ? (
                <>
                  <span>{isTr ? "Kütüphanede Aç" : "Open in Library"}</span>
                  <ArrowRight className="w-3.5 h-3.5" />
                </>
              ) : !isEarlyAccess || hasTierAccess ? (
                <>
                  <span>{isTr ? "Moda Git / Kur" : "View & Install"}</span>
                  <ArrowRight className="w-3.5 h-3.5" />
                </>
              ) : (
                <>
                  <Crown className="w-3.5 h-3.5" />
                  <span>{isTr ? "Paketleri Gör / Katıl" : "See Plans / Join"}</span>
                </>
              )}
            </button>

            {!isInstalled && isEarlyAccess && !hasTierAccess && (
              <button
                type="button"
                onClick={() => {
                  stopAudio();
                  onOpenMod(slide.modId);
                }}
                className="py-2.5 px-4 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.12] text-xs font-bold text-white inline-flex items-center justify-center gap-1.5 transition cursor-pointer"
              >
                {isTr ? "Modu İncele" : "Preview Mod"}
              </button>
            )}
          </div>

          {validXUrl && (
            <button
              type="button"
              onClick={() => api.openExternal(validXUrl).catch(() => {})}
              className="w-full py-2 px-4 rounded-full bg-white/[0.05] hover:bg-white/[0.11] border border-white/[0.12] text-xs font-bold text-white inline-flex items-center justify-center gap-2 transition cursor-pointer"
            >
              <XIcon className="w-3.5 h-3.5" />
              <span>{isTr ? "X'te Videoyu İzle" : "Watch Video on X"}</span>
              <ExternalLink className="w-3 h-3 text-[var(--text-muted)]" />
            </button>
          )}
        </div>
      </div>
    </div>
  );

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget && !lightboxOpen) {
          stopAudio();
          onClose();
        }
      }}
      className="fixed inset-0 z-50 bg-[#04060D]/86 backdrop-blur-lg flex items-center justify-center p-3 sm:p-5"
    >
      <motion.div
        initial={{ opacity: 0, scale: 0.985, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={{ duration: 0.22, ease: EASE_OUT_EXPO }}
        className="relative w-full max-w-[1140px] max-h-[89vh] rounded-[24px] bg-[#0B101B] border border-white/[0.09] shadow-[0_40px_110px_-22px_rgba(0,0,0,0.92)] flex flex-col overflow-hidden"
      >
        <div className="pointer-events-none h-[2px] w-full bg-gradient-to-r from-transparent via-[#F21B2D] to-transparent shrink-0" />

        {/* Header */}
        <header className="px-5 py-2.5 border-b border-white/[0.07] bg-[#070A12] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <span className="inline-flex items-center gap-2 px-2.5 py-1 rounded-full bg-[var(--accent)]/15 border border-[var(--accent)]/40 font-label text-[11px] font-extrabold uppercase tracking-[0.16em] text-white shrink-0">
              <span className="w-1.5 h-1.5 rounded-full bg-[var(--accent)] animate-pulse" />
              {isTr ? manifest.badgeTr || "YENİ DALGA VİTRİNİ" : manifest.badgeEn || "NEW SHOWCASE"}
            </span>
            <span className="text-xs font-semibold text-[var(--text-muted)] shrink-0 tabular-nums">
              {String(safePageIdx + 1).padStart(2, "0")} / {String(pages.length).padStart(2, "0")}
            </span>
            <span className="hidden md:inline text-xs text-[var(--text-secondary)] truncate">
              {isTr ? manifest.titleTr : manifest.titleEn}
            </span>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={() => {
                stopAudio();
                onOpenWhatsNew();
              }}
              className="px-3 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.11] border border-white/[0.09] text-[11px] font-semibold text-[var(--text-secondary)] hover:text-white inline-flex items-center gap-1.5 transition cursor-pointer"
            >
              <FileText className="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>
                {isTr ? `Sürüm Notları (v${appVersion})` : `Release Notes (v${appVersion})`}
              </span>
            </button>
            <button
              type="button"
              aria-label={isTr ? "Kapat" : "Close"}
              onClick={() => {
                stopAudio();
                onClose();
              }}
              className="w-8 h-8 rounded-full bg-white/[0.05] hover:bg-white/[0.12] border border-white/[0.08] text-[var(--text-muted)] hover:text-white flex items-center justify-center transition cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </header>

        {/* Top 5-Tab Strip — Paketler & Erişim pinned right */}
        <nav
          aria-label={isTr ? "Vitrin bölümleri" : "Showcase sections"}
          className="px-4 sm:px-5 py-2 border-b border-white/[0.06] bg-[#080C15] flex items-center gap-1.5 overflow-x-auto shrink-0"
        >
          {pages.map((p, idx) => {
            const active = idx === safePageIdx;
            const isPlans = p.kind === "plans";
            const isBundle = p.kind === "free_bundle";
            const thumb = p.kind === "mod" ? p.slide.photos[0]?.url : undefined;

            return (
              <button
                key={p.id}
                type="button"
                onClick={() => goToPage(idx)}
                className={`relative px-2.5 sm:px-3 py-1.5 rounded-xl flex items-center gap-1.5 sm:gap-2 shrink-0 text-[11px] font-semibold transition cursor-pointer ${
                  isPlans ? "ml-auto" : ""
                } ${
                  active
                    ? "text-white"
                    : isPlans
                      ? "bg-[#F21B2D]/12 hover:bg-[#F21B2D]/22 border border-[#F21B2D]/35 text-white"
                      : "text-[var(--text-muted)] hover:text-white hover:bg-white/[0.04]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="showcase-active-tab"
                    transition={{ duration: 0.22, ease: EASE_OUT_EXPO }}
                    className={`absolute inset-0 rounded-xl border ${
                      isBundle
                        ? "bg-emerald-500/18 border-emerald-400/50"
                        : "bg-[var(--accent)]/20 border-[var(--accent)]/55"
                    }`}
                  />
                )}
                {thumb && (
                  <img
                    src={thumb}
                    alt=""
                    className="relative z-10 w-6 h-4 rounded object-cover border border-white/15 shrink-0"
                  />
                )}
                {isBundle && (
                  <Sparkles className="relative z-10 w-3.5 h-3.5 text-emerald-400 shrink-0" />
                )}
                {isPlans && (
                  <Crown
                    className={`relative z-10 w-3.5 h-3.5 shrink-0 ${
                      active ? "text-amber-300" : "text-[#F21B2D]"
                    }`}
                  />
                )}
                <span className="relative z-10 whitespace-nowrap">{pageShortLabel(p)}</span>
                {p.kind === "mod" && (
                  <span className="relative z-10 w-1.5 h-1.5 rounded-full bg-[#F21B2D] shrink-0" />
                )}
                {isBundle && (
                  <span className="relative z-10 w-1.5 h-1.5 rounded-full bg-emerald-400 shrink-0" />
                )}
              </button>
            );
          })}
        </nav>

        {/* Main Content Stage */}
        <div className="flex-1 min-h-0 overflow-y-auto lg:overflow-hidden flex flex-col">
          <AnimatePresence mode="wait" custom={direction}>
            {currentPage.kind === "mod" && (
              <motion.div
                key={currentPage.id}
                custom={direction}
                variants={slideVariants}
                initial="enter"
                animate="center"
                exit="exit"
                transition={{ duration: 0.2, ease: EASE_OUT_EXPO }}
                className="flex-1 min-h-0"
              >
                {renderEditorialStage(currentPage.slide, false)}
              </motion.div>
            )}

            {currentPage.kind === "free_bundle" && activeSlide && (
              <motion.div
                key={currentPage.id}
                custom={direction}
                variants={slideVariants}
                initial="enter"
                animate="center"
                exit="exit"
                transition={{ duration: 0.2, ease: EASE_OUT_EXPO }}
                className="flex-1 min-h-0 flex flex-col"
              >
                {/* Compact 5-Free-Mod Selector Strip */}
                <div className="px-3 sm:px-5 py-2.5 border-b border-white/[0.06] bg-[#090D18] shrink-0">
                  <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
                    {currentPage.slides.map((fs, idx) => {
                      const picked = idx === freePickIdx;
                      const fsInstalled = installedIds.has(fs.modId);
                      const fsLabel = shortShowcaseLabel(fs.modId, lang);
                      return (
                        <button
                          key={fs.id}
                          type="button"
                          onClick={() => setFreePickIdx(idx)}
                          className={`group relative flex items-center gap-2 p-1.5 rounded-xl border text-left transition cursor-pointer ${
                            picked
                              ? "bg-emerald-500/14 border-emerald-400/55 ring-1 ring-emerald-400/35"
                              : "bg-white/[0.03] hover:bg-white/[0.07] border-white/[0.08]"
                          }`}
                        >
                          <img
                            src={fs.photos[0]?.url}
                            alt={fsLabel}
                            className="w-12 h-8 rounded-lg object-cover border border-white/10 shrink-0"
                          />
                          <div className="min-w-0 flex-1">
                            <div className="text-[11px] font-bold text-white truncate">
                              {fsLabel}
                            </div>
                            <div className="text-[9.5px] font-extrabold uppercase tracking-wider text-emerald-300 truncate">
                              {fsInstalled
                                ? isTr
                                  ? "KURULU"
                                  : "INSTALLED"
                                : isTr
                                  ? "ÜCRETSİZ"
                                  : "FREE"}
                            </div>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Selected Free Mod Detail Stage */}
                <div className="flex-1 min-h-0">
                  {renderEditorialStage(activeSlide, true)}
                </div>
              </motion.div>
            )}

            {currentPage.kind === "plans" && (
              <motion.div
                key="__plans__"
                custom={direction}
                variants={slideVariants}
                initial="enter"
                animate="center"
                exit="exit"
                transition={{ duration: 0.2, ease: EASE_OUT_EXPO }}
                className="flex-1 min-h-0 flex flex-col overflow-hidden bg-[#080B13]/60"
              >
                <div className="flex-1 min-h-0 overflow-y-auto p-3.5 sm:p-4 space-y-3">
                  {/* First-Sponsor Launch Gift Banner */}
                  <div className="rounded-2xl bg-gradient-to-r from-[#241016] via-[#131727] to-[#0E1929] border border-[#F21B2D]/40 px-4 py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2.5">
                    <div className="space-y-1 min-w-0">
                      <div className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-amber-500/18 border border-amber-400/40 font-label text-[10px] font-extrabold uppercase tracking-[0.15em] text-amber-200">
                        <Gift className="w-3 h-3 shrink-0" />
                        <span>
                          {isTr
                            ? "LANSMAN HEDİYESİ · İLK SPONSORLARA ÖZEL"
                            : "LAUNCH GIFT · FIRST SPONSORS"}
                        </span>
                      </div>
                      <h2 className="font-display font-black text-base sm:text-lg text-white leading-tight">
                        {isTr
                          ? "Paketler & İlk Sponsor Hediyesi"
                          : "Plans & First-Sponsor Gift"}
                      </h2>
                      <p className="text-[11px] sm:text-[11.5px] text-[var(--text-secondary)] leading-snug max-w-3xl">
                        {isTr ? (
                          <>
                            <strong className="text-white">İlk sponsor (Supporter)</strong> olan herkese yeni çıkan{" "}
                            <strong className="text-white">tüm modların ilk sürümleri hemen açılır.</strong>{" "}
                            Bundan sonraki <strong className="text-white">tüm yeni güncellemeleri</strong> ise her zaman 0. gün ilk{" "}
                            <strong className="text-white">Pro &amp; VIP</strong> üyeler alır.
                          </>
                        ) : (
                          <>
                            <strong className="text-white">First Sponsors (Supporter)</strong> immediately unlock{" "}
                            <strong className="text-white">v1 of every newly released mod.</strong>{" "}
                            All <strong className="text-white">future major updates</strong> drop Day-0 first to{" "}
                            <strong className="text-white">Pro &amp; VIP</strong> members.
                          </>
                        )}
                      </p>
                    </div>
                    <span className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-white/[0.06] border border-white/12 text-[10.5px] font-bold text-white shrink-0 self-start sm:self-center whitespace-nowrap">
                      <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                      {isShopier
                        ? isTr
                          ? "Türkiye · Shopier (TL)"
                          : "Turkey · Shopier (TRY)"
                        : isTr
                          ? "Global · Patreon (USD)"
                          : "Global · Patreon (USD)"}
                    </span>
                  </div>

                  {/* 3 Clean Tier Cards */}
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5 items-stretch">
                    {/* Free */}
                    <div className="rounded-2xl bg-[#0D1322] border border-emerald-500/30 p-3.5 flex flex-col gap-2.5">
                      <div className="space-y-1">
                        <span className="inline-block px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-400/35 font-label text-[9.5px] font-extrabold uppercase tracking-[0.14em] text-emerald-200 whitespace-nowrap">
                          {isTr ? "SONSUZA KADAR ÜCRETSİZ" : "FREE FOREVER"}
                        </span>
                        <div className="flex items-baseline justify-between gap-2 pt-0.5">
                          <h3 className="font-display font-black text-[15px] text-white whitespace-nowrap">
                            {isTr ? "Ücretsiz" : "Free"}
                          </h3>
                          <span className="font-display font-black text-lg text-emerald-300 tabular-nums whitespace-nowrap shrink-0">
                            {isShopier ? "0 TL" : "$0"}
                          </span>
                        </div>
                      </div>
                      <ul className="space-y-1.5 text-[11px] text-[var(--text-secondary)] leading-snug flex-1">
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Mevcut 9 + yeni 5 mod (FM24 Tema, Çim & Hava, Skorbord, Manager Portrait, TR Spiker) hemen açık"
                              : "9 existing + 5 new mods open immediately"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Hız sınırı veya kota yok — R2 CDN üzerinden tam hız"
                              : "No speed cap or quota — full R2 CDN speed"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Tüm erken erişim sürümleri 28. günde herkese ücretsiz iner"
                              : "Every early-access release unlocks free on Day 28"}
                          </span>
                        </li>
                      </ul>
                    </div>

                    {/* Supporter (First-Sponsor Gift) */}
                    <div className="rounded-2xl bg-gradient-to-b from-[#0E1E30] to-[#0D1322] border border-sky-400/50 p-3.5 flex flex-col gap-2.5 shadow-[0_18px_40px_-24px_rgba(56,189,248,0.4)]">
                      <div className="space-y-1">
                        <span className="inline-block px-2 py-0.5 rounded-full bg-amber-500/20 border border-amber-400/45 font-label text-[9.5px] font-extrabold uppercase tracking-[0.14em] text-amber-200 whitespace-nowrap">
                          {isTr ? "İLK SÜRÜM HEDİYE" : "V1 LAUNCH GIFT"}
                        </span>
                        <div className="flex items-baseline justify-between gap-2 pt-0.5">
                          <h3 className="font-display font-black text-[15px] text-white whitespace-nowrap">
                            Supporter
                          </h3>
                          <div className="text-right whitespace-nowrap shrink-0">
                            <span className="font-display font-black text-lg text-white tabular-nums">
                              {isShopier ? "99 TL" : "$3.99"}
                            </span>
                            <span className="text-[10px] text-[var(--text-muted)] ml-1">
                              {isShopier ? (isTr ? "/ 30 gün" : "/ 30d") : isTr ? "/ ay" : "/ mo"}
                            </span>
                          </div>
                        </div>
                      </div>
                      <ul className="space-y-1.5 text-[11px] text-[var(--text-secondary)] leading-snug flex-1">
                        <li className="flex items-start gap-2">
                          <Gift className="w-3.5 h-3.5 text-amber-300 shrink-0 mt-0.5" />
                          <span className="text-white font-semibold">
                            {isTr
                              ? "İlk Sponsor Hediyesi: 3D Stadyum, Atmosfer ve İngilizce Spiker ilk sürümleri anında açık"
                              : "First Sponsor Gift: v1 of 3D Stadiums, Atmosphere & EN Commentary unlocked immediately"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-sky-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Sonraki yeni güncellemelerde 21. gün erişim (herkesten 7 gün önce)"
                              : "Day-21 access on future updates (7 days early)"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-sky-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Site + Launcher + Discord Supporter rozeti & 1x oylama ağırlığı"
                              : "Supporter badge + 1x voting weight on roadmap polls"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-sky-400 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "1 PC Ed25519 lisans — indirdiğin sürüm sende kalıcı"
                              : "1-PC Ed25519 license — keep downloaded versions"}
                          </span>
                        </li>
                      </ul>
                    </div>

                    {/* Pro & VIP */}
                    <div className="rounded-2xl bg-gradient-to-b from-[#231018] to-[#0D1322] border border-[#F21B2D]/65 p-3.5 flex flex-col gap-2.5 shadow-[0_20px_48px_-22px_rgba(242,27,45,0.48)]">
                      <div className="space-y-1">
                        <span className="inline-block px-2 py-0.5 rounded-full bg-[#F21B2D] font-label text-[9.5px] font-extrabold uppercase tracking-[0.14em] text-white whitespace-nowrap">
                          {isTr ? "0. GÜN · TÜM GÜNCELLEMELER" : "DAY 0 · ALL UPDATES"}
                        </span>
                        <div className="flex items-baseline justify-between gap-2 pt-0.5">
                          <h3 className="font-display font-black text-[15px] text-white whitespace-nowrap">
                            Pro &amp; VIP
                          </h3>
                          <div className="text-right whitespace-nowrap shrink-0">
                            <span className="font-display font-black text-lg text-white tabular-nums">
                              {isShopier ? "179 TL" : "$6.99"}
                            </span>
                            <span className="text-[10px] text-[var(--text-muted)] ml-1">
                              {isShopier ? (isTr ? "/ 30 gün" : "/ 30d") : isTr ? "/ ay" : "/ mo"}
                            </span>
                          </div>
                        </div>
                      </div>
                      <ul className="space-y-1.5 text-[11px] text-[var(--text-secondary)] leading-snug flex-1">
                        <li className="flex items-start gap-2">
                          <Crown className="w-3.5 h-3.5 text-[#F21B2D] shrink-0 mt-0.5" />
                          <span className="text-white font-semibold">
                            {isTr
                              ? "Bundan sonraki tüm yeni güncellemeleri (yeni stad, lig, ses ve atmosfer) 0. gün ilk sen alırsın"
                              : "Every future update (stadiums, leagues, audio & atmosphere) Day-0 first"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-[#F21B2D] shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "#early-access Discord kanalı + 2x / 3x yeni mod oylama ağırlığı"
                              : "#early-access Discord channel + 2x / 3x voting weight"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-[#F21B2D] shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? "Tüm Özel Sipariş paketlerinde %20 indirim"
                              : "20% discount on all Custom Order commissions"}
                          </span>
                        </li>
                        <li className="flex items-start gap-2">
                          <Check className="w-3.5 h-3.5 text-amber-300 shrink-0 mt-0.5" />
                          <span>
                            {isTr
                              ? `Stüdyo VIP (${isShopier ? "449 TL" : "$14.99"} · ${vipUsed}/${vipMax}): 1 ücretsiz özel menajer ses paketi + birebir destek`
                              : `Studio VIP ($14.99 · ${vipUsed}/${vipMax}): 1 free custom manager voice pack + 1-on-1 support`}
                          </span>
                        </li>
                      </ul>
                    </div>
                  </div>
                </div>

                {/* Pinned Bottom Trust & CTAs inside Plans Slide */}
                <div className="px-4 sm:px-5 py-2.5 border-t border-white/[0.08] bg-[#080B13] flex flex-wrap items-center justify-between gap-2.5 shrink-0">
                  <div className="text-[11px] font-semibold text-[var(--text-muted)]">
                    {isTr
                      ? "Sabit 28 gün takvimi · 1 PC Ed25519 lisans · Sıfır hız sınırı"
                      : "Fixed 28-day schedule · 1-PC Ed25519 license · Uncapped speed"}
                  </div>
                  <div className="flex items-center gap-2 flex-wrap">
                    {onOpenRedeem && (
                      <button
                        type="button"
                        onClick={() => {
                          stopAudio();
                          onOpenRedeem();
                        }}
                        className="py-2 px-4 rounded-full bg-white/[0.07] hover:bg-white/[0.13] border border-white/15 text-xs font-bold text-white inline-flex items-center gap-1.5 transition cursor-pointer"
                      >
                        <KeyRound className="w-3.5 h-3.5 text-[var(--accent)]" />
                        <span>{isTr ? "Kodum Var (Aktive Et)" : "Have a Code? Redeem"}</span>
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => {
                        stopAudio();
                        onOpenProPlans();
                      }}
                      className="fmredux-launch-btn py-2 px-5 rounded-full text-white text-xs font-display font-extrabold inline-flex items-center gap-2 cursor-pointer"
                    >
                      <Crown className="w-3.5 h-3.5" />
                      <span>{isTr ? "Mağaza & Paketlere Git" : "Open Store & Plans"}</span>
                      <ArrowRight className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* Footer Nav */}
        <footer className="px-5 py-2.5 border-t border-white/[0.07] bg-[#070A12] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => goToPage(safePageIdx - 1)}
              className="px-3 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.12] border border-white/[0.08] text-xs font-semibold text-white inline-flex items-center gap-1 transition cursor-pointer"
            >
              <ChevronLeft className="w-3.5 h-3.5" />
              <span className="hidden sm:inline">{isTr ? "Önceki" : "Prev"}</span>
            </button>

            <div className="flex items-center gap-1.5 px-2">
              {pages.map((p, idx) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => goToPage(idx)}
                  aria-label={pageShortLabel(p)}
                  className={`h-1.5 rounded-full transition-all duration-200 cursor-pointer ${
                    idx === safePageIdx
                      ? "w-6 bg-[#F21B2D]"
                      : "w-1.5 bg-white/20 hover:bg-white/45"
                  }`}
                />
              ))}
            </div>

            <button
              type="button"
              onClick={() => goToPage(safePageIdx + 1)}
              className={`px-3 py-1.5 rounded-full border text-xs font-semibold text-white inline-flex items-center gap-1.5 transition cursor-pointer ${
                isBeforePlans
                  ? "bg-[#F21B2D]/20 hover:bg-[#F21B2D]/35 border-[#F21B2D]/50"
                  : "bg-white/[0.05] hover:bg-white/[0.12] border-white/[0.08]"
              }`}
            >
              {isBeforePlans && <Crown className="w-3 h-3 text-amber-300" />}
              <span className="hidden sm:inline">
                {isBeforePlans
                  ? isTr
                    ? "Paketler & Erişim"
                    : "Plans & Access"
                  : isTr
                    ? "Sonraki"
                    : "Next"}
              </span>
              <ChevronRight className="w-3.5 h-3.5" />
            </button>

            <span className="hidden md:inline text-[11px] text-[var(--text-muted)] ml-2">
              {isTr ? "Klavye oklarıyla geçebilirsin" : "Use arrow keys to navigate"}
            </span>
          </div>

          <button
            type="button"
            onClick={() => {
              stopAudio();
              onClose();
            }}
            className="px-4 py-1.5 rounded-full bg-white/[0.07] hover:bg-white/[0.14] text-xs font-bold text-white transition cursor-pointer"
          >
            {isTr ? "Kapat" : "Close"}
          </button>
        </footer>
      </motion.div>

      {/* Fullscreen Lightbox */}
      <AnimatePresence>
        {lightboxOpen && activePhoto && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.16 }}
            onClick={(e) => {
              if (e.target === e.currentTarget) setLightboxOpen(false);
            }}
            className="fixed inset-0 z-[70] bg-black/94 backdrop-blur-md flex flex-col items-center justify-center p-6 gap-4"
          >
            <button
              type="button"
              onClick={() => setLightboxOpen(false)}
              aria-label={isTr ? "Büyütülmüş görünümü kapat" : "Close lightbox"}
              className="absolute top-5 right-5 w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition cursor-pointer"
            >
              <X className="w-5 h-5" />
            </button>

            {photos.length > 1 && (
              <>
                <button
                  type="button"
                  onClick={() => stepPhoto(-1)}
                  aria-label={isTr ? "Önceki fotoğraf" : "Previous photo"}
                  className="absolute left-5 top-1/2 -translate-y-1/2 w-11 h-11 rounded-full bg-white/10 hover:bg-[#F21B2D] text-white flex items-center justify-center transition cursor-pointer"
                >
                  <ChevronLeft className="w-5 h-5" />
                </button>
                <button
                  type="button"
                  onClick={() => stepPhoto(1)}
                  aria-label={isTr ? "Sonraki fotoğraf" : "Next photo"}
                  className="absolute right-5 top-1/2 -translate-y-1/2 w-11 h-11 rounded-full bg-white/10 hover:bg-[#F21B2D] text-white flex items-center justify-center transition cursor-pointer"
                >
                  <ChevronRight className="w-5 h-5" />
                </button>
              </>
            )}

            <img
              src={activePhoto.url}
              alt={photoCaption}
              className="max-w-[92vw] max-h-[82vh] rounded-2xl object-contain shadow-2xl border border-white/10"
            />
            <div className="flex items-center gap-3 text-xs text-white/90 font-semibold">
              <span>{photoCaption}</span>
              <span className="px-2.5 py-0.5 rounded-full bg-white/10 text-[11px] tabular-nums">
                {photoIdx + 1} / {photos.length}
              </span>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
