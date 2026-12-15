import React, { useCallback, useEffect, useRef, useState } from "react";
import { Bug, CheckCircle2, ImagePlus, Loader2, Send, Trash2, X } from "lucide-react";
import { api } from "../lib/tauri";
import type { AuthUser, BugReportInput } from "../types";
import type { Translation } from "../i18n/tr";

const MAX_INPUT_IMAGE_BYTES = 5 * 1024 * 1024;
const ALLOWED_MIME = new Set(["image/png", "image/jpeg", "image/webp"]);

async function encodeScreenshotFile(file: File): Promise<{ dataUrl: string; filename: string; bytes: number }> {
  const rawDataUrl = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ""));
    reader.onerror = () => reject(new Error("Görsel okunamadı."));
    reader.readAsDataURL(file);
  });

  // Keep small clean images as-is; downscale large screenshots cleanly via canvas
  if (file.size <= 1_200_000 && rawDataUrl.length <= 1_800_000) {
    return { dataUrl: rawDataUrl, filename: file.name || "screenshot.png", bytes: file.size };
  }

  const img = await new Promise<HTMLImageElement>((resolve, reject) => {
    const el = new Image();
    el.onload = () => resolve(el);
    el.onerror = () => reject(new Error("Görsel çözümlenemedi."));
    el.src = rawDataUrl;
  });

  const maxDim = 1600;
  const scale = Math.min(1, maxDim / Math.max(img.width || 1, img.height || 1));
  const targetW = Math.max(1, Math.round(img.width * scale));
  const targetH = Math.max(1, Math.round(img.height * scale));
  const canvas = document.createElement("canvas");
  canvas.width = targetW;
  canvas.height = targetH;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return { dataUrl: rawDataUrl, filename: file.name || "screenshot.png", bytes: file.size };
  }
  ctx.drawImage(img, 0, 0, targetW, targetH);
  const compressed = canvas.toDataURL("image/jpeg", 0.84);
  const approxBytes = Math.round((compressed.length * 3) / 4);
  const baseName = (file.name || "screenshot").replace(/\.[^.]+$/, "");
  return { dataUrl: compressed, filename: `${baseName}.jpg`, bytes: approxBytes };
}

interface BugReportModalProps {
  t: Translation;
  user?: AuthUser | null;
  diagnosticsSummary: string;
  onClose: () => void;
  onToast: (msg: string) => void;
}

export const BugReportModal: React.FC<BugReportModalProps> = ({
  t,
  user,
  diagnosticsSummary,
  onClose,
  onToast,
}) => {
  const b = t.bugReport;
  const [reportType, setReportType] = useState<BugReportInput["reportType"]>("bug");
  const [title, setTitle] = useState("");
  const [message, setMessage] = useState("");
  const [senderName, setSenderName] = useState(user?.displayName ?? "");
  const [discordHandle, setDiscordHandle] = useState(user?.discordUsername ?? "");
  const [contactEmail, setContactEmail] = useState(user?.email ?? "");
  const [includeDiag, setIncludeDiag] = useState(true);
  const [screenshot, setScreenshot] = useState<{ dataUrl: string; filename: string; bytes: number } | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sentId, setSentId] = useState<number | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const attachFile = useCallback(
    async (file: File | null | undefined) => {
      if (!file) return;
      if (!ALLOWED_MIME.has(file.type)) {
        setError(b.screenshotInvalidType);
        return;
      }
      if (file.size > MAX_INPUT_IMAGE_BYTES) {
        setError(b.screenshotTooLarge);
        return;
      }
      setError(null);
      try {
        const prepared = await encodeScreenshotFile(file);
        setScreenshot(prepared);
      } catch (err) {
        setError(String(err));
      }
    },
    [b.screenshotInvalidType, b.screenshotTooLarge]
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const onPaste = (e: ClipboardEvent) => {
      const items = e.clipboardData?.items;
      if (!items) return;
      for (let i = 0; i < items.length; i++) {
        const item = items[i];
        if (item.type.startsWith("image/")) {
          const f = item.getAsFile();
          if (f) {
            e.preventDefault();
            void attachFile(f);
            break;
          }
        }
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("paste", onPaste);
    };
  }, [onClose, attachFile]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (title.trim().length < 3) {
      setError(b.validationTitle);
      return;
    }
    if (message.trim().length < 5) {
      setError(b.validationMessage);
      return;
    }
    setSubmitting(true);
    try {
      const res = await api.submitBugReport({
        reportType,
        title: title.trim(),
        message: message.trim(),
        senderName: senderName.trim(),
        discordHandle: discordHandle.trim(),
        contactEmail: contactEmail.trim(),
        diagnosticsSummary: includeDiag ? diagnosticsSummary : "",
        screenshotDataUrl: screenshot?.dataUrl ?? null,
        screenshotFilename: screenshot?.filename ?? null,
      });
      setSentId(res.id || 1);
      setTitle("");
      setMessage("");
      setScreenshot(null);
      onToast(t.toasts.bugReportSent);
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
    >
      <div className="surface-card rounded-[26px] w-full max-w-xl max-h-[88vh] flex flex-col overflow-hidden border border-white/10 shadow-[0_32px_80px_-20px_rgba(0,0,0,0.85)]">
        <div className="flex items-center justify-between px-6 py-4 border-b border-white/[0.06] bg-[#070A12]">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-xl bg-[var(--accent-soft)] flex items-center justify-center">
              <Bug className="w-4 h-4 text-[var(--accent)]" />
            </div>
            <div>
              <h2 className="font-display font-black text-base text-white">{b.modalTitle}</h2>
              <p className="text-[11px] text-[var(--text-muted)]">{b.modalSubtitle}</p>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label={b.cancelBtn}
            className="p-2 rounded-full bg-white/[0.04] hover:bg-white/[0.10] text-[var(--text-muted)] hover:text-white transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="overflow-y-auto p-6">
          {sentId !== null ? (
            <div className="rounded-2xl bg-emerald-500/10 border border-emerald-500/25 p-5 space-y-3">
              <div className="flex items-center gap-2 text-emerald-300 font-display font-bold text-sm">
                <CheckCircle2 className="w-5 h-5 shrink-0" />
                <span>{b.successTitle}</span>
              </div>
              <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                {b.successBody}
              </p>
              <div className="flex items-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => setSentId(null)}
                  className="px-4 py-2 rounded-full bg-white/[0.07] hover:bg-white/[0.12] text-xs font-bold text-white transition cursor-pointer"
                >
                  {b.sendAnother}
                </button>
                <button
                  type="button"
                  onClick={onClose}
                  className="px-4 py-2 rounded-full bg-[var(--accent)] text-white text-xs font-bold transition cursor-pointer"
                >
                  {b.cancelBtn}
                </button>
              </div>
            </div>
          ) : (
            <form onSubmit={handleSubmit} className="space-y-4">
              <div className="grid grid-cols-3 gap-1.5 p-1 rounded-full bg-white/[0.04] border border-white/[0.07]">
                {(
                  [
                    { id: "bug", label: b.typeBug },
                    { id: "player_request", label: b.typePlayer },
                    { id: "suggestion", label: b.typeSuggestion },
                  ] as const
                ).map((tabItem) => (
                  <button
                    key={tabItem.id}
                    type="button"
                    onClick={() => setReportType(tabItem.id)}
                    className={`py-2 px-2 rounded-full text-[11px] font-bold transition cursor-pointer ${
                      reportType === tabItem.id
                        ? "bg-[var(--accent)] text-white shadow"
                        : "text-[var(--text-muted)] hover:text-white"
                    }`}
                  >
                    {tabItem.label}
                  </button>
                ))}
              </div>

              <label className="block space-y-1">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {b.titleLabel} *
                </span>
                <input
                  type="text"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder={b.titlePlaceholder}
                  maxLength={140}
                  required
                  className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                />
              </label>

              <label className="block space-y-1">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {b.descLabel} *
                </span>
                <textarea
                  value={message}
                  onChange={(e) => setMessage(e.target.value)}
                  placeholder={b.descPlaceholder}
                  rows={4}
                  maxLength={3000}
                  required
                  className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)] resize-none"
                />
              </label>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {b.senderNameLabel}
                  </span>
                  <input
                    type="text"
                    value={senderName}
                    onChange={(e) => setSenderName(e.target.value)}
                    placeholder={b.senderNamePlaceholder}
                    maxLength={80}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                  />
                </label>

                <label className="block space-y-1">
                  <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                    {b.discordLabel}
                  </span>
                  <input
                    type="text"
                    value={discordHandle}
                    onChange={(e) => setDiscordHandle(e.target.value)}
                    placeholder={b.discordPlaceholder}
                    maxLength={64}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                  />
                </label>
              </div>

              <label className="block space-y-1">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {b.emailLabel}
                </span>
                <input
                  type="email"
                  value={contactEmail}
                  onChange={(e) => setContactEmail(e.target.value)}
                  placeholder={b.emailPlaceholder}
                  maxLength={160}
                  className="w-full px-3.5 py-2.5 rounded-xl bg-white/[0.04] border border-white/[0.09] focus:border-[var(--accent)] focus:outline-none text-xs text-white placeholder:text-[var(--text-muted)]"
                />
              </label>

              <div className="space-y-1.5">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)] block">
                  {b.screenshotLabel}
                </span>
                <input
                  ref={fileInputRef}
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  className="hidden"
                  onChange={(e) => {
                    void attachFile(e.target.files?.[0]);
                    e.target.value = "";
                  }}
                />
                {screenshot ? (
                  <div className="rounded-xl border border-white/10 bg-white/[0.03] p-2.5 flex items-center gap-3">
                    <img
                      src={screenshot.dataUrl}
                      alt={screenshot.filename}
                      className="w-16 h-12 rounded-lg object-cover border border-white/10 shrink-0"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-semibold text-white truncate">
                        {screenshot.filename}
                      </div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {Math.max(1, Math.round(screenshot.bytes / 1024))} KB
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => setScreenshot(null)}
                      aria-label={b.screenshotRemove}
                      className="p-2 rounded-lg bg-white/[0.05] hover:bg-red-500/20 text-[var(--text-muted)] hover:text-red-300 transition cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ) : (
                  <button
                    type="button"
                    onClick={() => fileInputRef.current?.click()}
                    onDragOver={(e) => {
                      e.preventDefault();
                      setDragOver(true);
                    }}
                    onDragLeave={() => setDragOver(false)}
                    onDrop={(e) => {
                      e.preventDefault();
                      setDragOver(false);
                      void attachFile(e.dataTransfer.files?.[0]);
                    }}
                    className={`w-full px-4 py-3.5 rounded-xl border border-dashed text-xs flex items-center justify-center gap-2 transition cursor-pointer ${
                      dragOver
                        ? "border-[var(--accent)] bg-[var(--accent-soft)] text-white"
                        : "border-white/15 bg-white/[0.02] hover:border-white/30 text-[var(--text-muted)] hover:text-white"
                    }`}
                  >
                    <ImagePlus className="w-4 h-4 text-[var(--accent)] shrink-0" />
                    <span>{b.screenshotDropHint}</span>
                  </button>
                )}
              </div>

              <label className="flex items-start gap-2.5 text-xs text-[var(--text-secondary)] cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={includeDiag}
                  onChange={(e) => setIncludeDiag(e.target.checked)}
                  className="mt-0.5 accent-[#F21B2D]"
                />
                <span>{b.includeDiagLabel}</span>
              </label>

              {error && (
                <div className="px-3.5 py-2 rounded-xl bg-red-500/12 border border-red-500/30 text-red-300 text-xs">
                  {error}
                </div>
              )}

              <div className="flex items-center justify-end gap-2 pt-1">
                <button
                  type="button"
                  onClick={onClose}
                  className="px-4 py-2 rounded-full bg-white/[0.06] hover:bg-white/[0.1] text-xs font-semibold text-[var(--text-secondary)] cursor-pointer"
                >
                  {b.cancelBtn}
                </button>
                <button
                  type="submit"
                  disabled={submitting}
                  className="fmredux-launch-btn px-5 py-2 rounded-full text-white text-xs font-bold flex items-center gap-1.5 disabled:opacity-60 cursor-pointer"
                >
                  {submitting ? (
                    <>
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      {b.submittingBtn}
                    </>
                  ) : (
                    <>
                      <Send className="w-3.5 h-3.5" />
                      {b.submitBtn}
                    </>
                  )}
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </div>
  );
};
