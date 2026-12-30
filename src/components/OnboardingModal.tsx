import React, { useState } from "react";
import { AlertTriangle, CheckCircle2, FolderPlus, FolderSearch, Rocket, ShieldCheck } from "lucide-react";
import { getMacOsGuide, isMacOS } from "../lib/platform";
import { normalizeLanguage } from "../i18n";
import type { BootstrapResponse, CatalogItem } from "../types";
import type { Translation } from "../i18n/tr";

interface OnboardingModalProps {
  t: Translation;
  boot: BootstrapResponse;
  catalog: CatalogItem[];
  onPickGameDir: () => Promise<void>;
  onInstallBepInEx: () => Promise<void>;
  onInstallSpiker: () => Promise<void>;
  onInstallLocalZip: () => Promise<void>;
  onFinish: () => Promise<void>;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  t,
  boot,
  catalog,
  onPickGameDir,
  onInstallBepInEx,
  onInstallSpiker,
  onInstallLocalZip,
  onFinish,
}) => {
  const [step, setStep] = useState(1);
  const [busy, setBusy] = useState(false);

  const spikerInstalled = boot.state.installedMods.some((m) => m.id === "fmredux.turkce-spiker");
  const spikerCat = catalog.find((c) => c.id === "fmredux.turkce-spiker");
  const canOneClickSpiker = !!(spikerCat?.downloadUrl || spikerCat?.localSourceDir);
  const gameDirValid = boot.state.gameDir.trim().length > 0;
  const detectedOtherFms = (boot.state.fmTargets ?? []).filter(
    (ft) => ft.id !== "fm27" && ft.detected
  );
  const otherFmLabelList = detectedOtherFms.map((ft) => ft.label).join("/");
  const isTr = normalizeLanguage(boot.state.settings.language) === "tr";
  const macMode = isMacOS();
  const macGuide = getMacOsGuide(boot.state.settings.language);
  const [macCopied, setMacCopied] = useState(false);

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-6">
      <div className="surface-card rounded-[26px] w-full max-w-xl p-7 space-y-6 border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between">
          <img src="/brand/wordmark-dark.svg" alt="FMRedux" className="h-6 w-auto" />
          <span className="font-label text-xs font-extrabold uppercase tracking-widest text-[var(--accent)]">
            {t.onboarding.stepLabel(step, 2)}
          </span>
        </div>

        {step === 1 && (
          <div className="space-y-4">
            <h2 className="font-display font-black text-2xl">{t.onboarding.step1Title}</h2>
            <p className="text-sm text-[var(--text-secondary)]">{t.onboarding.step1Desc}</p>
            <div className="surface-elevated rounded-2xl p-4 space-y-2 text-xs">
              <div className="flex items-center justify-between">
                <span className="text-[var(--text-muted)]">{t.onboarding.gameDirLabel}</span>
                <button
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onPickGameDir();
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="text-[var(--accent)] font-bold hover:underline flex items-center gap-1 cursor-pointer"
                >
                  <FolderSearch className="w-3.5 h-3.5" />{" "}
                  {gameDirValid ? t.onboarding.changeBtn : t.onboarding.pickBtn}
                </button>
              </div>
              {gameDirValid ? (
                <div className="font-semibold break-all text-white">{boot.state.gameDir}</div>
              ) : (
                <div className="flex items-center gap-2 text-amber-300 font-semibold">
                  <AlertTriangle className="w-4 h-4 shrink-0" />
                  <span>{macMode ? macGuide.gameNotFoundMac : t.onboarding.gameNotFound}</span>
                </div>
              )}
              <div className="flex items-center justify-between gap-3 pt-1">
                <div className="flex items-center gap-2">
                  <CheckCircle2
                    className={`w-4 h-4 shrink-0 ${boot.bepinex.installed ? "text-emerald-400" : "text-amber-400"}`}
                  />
                  <span>
                    {boot.bepinex.installed ? t.onboarding.bepReady : t.onboarding.bepMissing}
                  </span>
                </div>
                {!boot.bepinex.installed && gameDirValid && (
                  <button
                    disabled={busy}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        await onInstallBepInEx();
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="px-3 py-1 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-[11px] font-bold shrink-0 cursor-pointer disabled:opacity-50"
                  >
                    {busy ? t.settings.bepInstalling : t.onboarding.installBepNow}
                  </button>
                )}
              </div>
              {macMode && boot.bepinex.installed && (
                <div className="mt-2 p-3 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 space-y-2">
                  <div className="text-[11px] text-[var(--text-secondary)]">
                    {macGuide.onboardingStepHint}
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="px-2.5 py-1 rounded-lg bg-black/40 border border-white/10 text-[11px] font-bold text-white select-all">
                      {macGuide.launchOptionsCmd}
                    </span>
                    <button
                      onClick={() => {
                        navigator.clipboard?.writeText(macGuide.launchOptionsCmd).catch(() => {});
                        setMacCopied(true);
                      }}
                      className="px-3 py-1 rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-[11px] font-bold shrink-0 cursor-pointer"
                    >
                      {macCopied ? "✓" : macGuide.copyBtn}
                    </button>
                  </div>
                </div>
              )}
            </div>
            {!gameDirValid && (
              <div className="rounded-2xl p-4 bg-sky-500/10 border border-sky-400/25 space-y-3 text-xs">
                <div className="text-sky-200 font-semibold leading-relaxed">
                  {detectedOtherFms.length > 0
                    ? isTr
                      ? `FM27 bulunamadı ancak ${otherFmLabelList} algılandı! Yüz, Logo, 2D Forma ve Kupa paketlerini FM27 olmadan doğrudan kurabilirsiniz.`
                      : `FM27 not found, but ${otherFmLabelList} was detected! You can install Face, Logo, 2D Kit, and Trophy packs directly without FM27.`
                    : isTr
                      ? "Sadece FM26/24/23/22 için grafik paketi (Yüz, Logo, 2D Forma, Kupa) kuracaksanız FM27 seçmeden devam edebilirsiniz."
                      : "If you only want graphics packs (Faces, Logos, 2D Kits, Trophies) for FM26/24/23/22, you can continue without selecting FM27."}
                </div>
                <button
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onFinish();
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="w-full py-2.5 px-4 rounded-full bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-sky-100 font-display font-bold text-xs transition cursor-pointer disabled:opacity-50"
                >
                  {isTr
                    ? `Sadece ${otherFmLabelList || "FM24/23/22"} Grafik Paketi Kuracağım (Devam Et)`
                    : `Continue for ${otherFmLabelList || "FM24/23/22"} Graphics Packs Only`}
                </button>
              </div>
            )}
            <button
              onClick={() => setStep(2)}
              className="fmredux-launch-btn w-full py-3 rounded-full text-white font-display font-bold cursor-pointer"
            >
              {t.onboarding.continueBtn}
            </button>
          </div>
        )}

        {step === 2 && (
          <div className="space-y-4">
            <h2 className="font-display font-black text-2xl">{t.onboarding.step2Title}</h2>
            <p className="text-sm text-[var(--text-secondary)]">
              {canOneClickSpiker ? t.onboarding.step2DescAvailable : t.onboarding.step2DescLocal}
            </p>
            <div className="surface-elevated rounded-2xl p-4 flex items-center justify-between gap-4">
              <div>
                <div className="font-bold text-sm">
                  {spikerInstalled ? t.onboarding.spikerInstalledTitle : t.onboarding.spikerReadyTitle}
                </div>
                <div className="text-xs text-[var(--text-muted)]">
                  {t.onboarding.spikerSub}
                  {!gameDirValid && (
                    <span className="ml-2 text-amber-300 font-semibold">
                      · {isTr ? "Yalnızca FM27 gerektirir" : "Requires FM27 only"}
                    </span>
                  )}
                </div>
              </div>
              {spikerInstalled ? (
                <span className="px-3.5 py-1.5 rounded-full bg-emerald-500/15 text-emerald-400 text-xs font-bold flex items-center gap-1">
                  <ShieldCheck className="w-4 h-4" /> {t.onboarding.installedBadge}
                </span>
              ) : canOneClickSpiker ? (
                <button
                  disabled={busy || !gameDirValid}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onInstallSpiker();
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="fmredux-launch-btn px-4 py-2 rounded-full text-white text-xs font-display font-bold cursor-pointer disabled:opacity-45"
                >
                  {busy ? t.library.installing : t.onboarding.oneClickInstall}
                </button>
              ) : (
                <button
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onInstallLocalZip();
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="px-4 py-2 rounded-full bg-white/[0.08] hover:bg-[var(--accent)] text-white text-xs font-display font-bold flex items-center gap-1.5 transition cursor-pointer"
                >
                  <FolderPlus className="w-3.5 h-3.5" /> {t.onboarding.pickZipInstall}
                </button>
              )}
            </div>
            <button
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await onFinish();
                } finally {
                  setBusy(false);
                }
              }}
              className="fmredux-launch-btn w-full py-3 rounded-full text-white font-display font-bold flex items-center justify-center gap-2 cursor-pointer"
            >
              <Rocket className="w-4 h-4" /> {t.onboarding.finishBtn}
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
