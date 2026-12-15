import { invoke } from "@tauri-apps/api/core";
import { APP_VERSION, isTauriEnv } from "./tauri";

export const TELEMETRY_ENDPOINT = "https://fmredux.com/api/v1/launcher/telemetry";

const DEDUPE_WINDOW_MS = 10_000;
const MAX_ACTION_LEN = 120;
const MAX_MESSAGE_LEN = 1000;
const MAX_STACK_LEN = 4000;

const recentKeys = new Map<string, number>();
let listenersInstalled = false;

export interface TelemetryErrorEvent {
  appVersion: string;
  eventType: "error";
  payload: {
    source: "frontend" | "rust";
    action: string;
    message: string;
    stack: string;
    os: string;
  };
}

function truncate(text: string, max: number): string {
  if (text.length <= max) return text;
  return `${text.slice(0, max)}...`;
}

export function sanitizeTelemetryText(raw: string): string {
  if (!raw) return "";
  let s = raw;
  // Windows user directories (supports spaces in usernames, e.g. C:\Users\John Doe\...)
  s = s.replace(/[A-Za-z]:\\Users\\[^\\/\r\n"'`)]+/gi, "<USER_DIR>");
  s = s.replace(/[A-Za-z]:\/Users\/[^\\/\r\n"'`)]+/gi, "<USER_DIR>");
  // macOS / Linux home directories
  s = s.replace(/\/Users\/[^/\s"'`)]+/g, "<USER_DIR>");
  s = s.replace(/\/home\/[^/\s"'`)]+/g, "<USER_DIR>");
  // Email addresses
  s = s.replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "<EMAIL>");
  // Auth tokens / session cookies / query secrets
  s = s.replace(/(Bearer\s+)[^\s"',;}]+/gi, "$1<REDACTED>");
  s = s.replace(/((?:fmredux_session|token|password|authorization)=)[^&\s"',;}]+/gi, "$1<REDACTED>");
  return s;
}

function detectOs(): string {
  if (typeof navigator === "undefined") return "windows";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("win")) return "windows";
  if (ua.includes("mac")) return "macos";
  if (ua.includes("linux")) return "linux";
  return "windows";
}

function shouldSend(action: string, message: string): boolean {
  const now = Date.now();
  const key = `${action}|${message.slice(0, 160)}`;
  const prev = recentKeys.get(key);
  if (prev !== undefined && now - prev < DEDUPE_WINDOW_MS) {
    return false;
  }
  if (recentKeys.size >= 64) {
    for (const [k, ts] of recentKeys.entries()) {
      if (now - ts >= DEDUPE_WINDOW_MS) recentKeys.delete(k);
    }
  }
  recentKeys.set(key, now);
  return true;
}

export function reportFrontendError(
  action: string,
  message: string,
  stack?: string
): void {
  try {
    const safeAction = truncate(action.trim() || "frontend.error", MAX_ACTION_LEN);
    const safeMessage = truncate(
      sanitizeTelemetryText(message.trim() || "Unknown frontend error"),
      MAX_MESSAGE_LEN
    );
    const safeStack = truncate(sanitizeTelemetryText((stack ?? "").trim()), MAX_STACK_LEN);

    if (!shouldSend(safeAction, safeMessage)) {
      return;
    }

    if (isTauriEnv()) {
      void invoke("report_telemetry_error_cmd", {
        action: safeAction,
        message: safeMessage,
        stack: safeStack || null,
      }).catch(() => {});
      return;
    }

    const body: TelemetryErrorEvent = {
      appVersion: APP_VERSION,
      eventType: "error",
      payload: {
        source: "frontend",
        action: safeAction,
        message: safeMessage,
        stack: safeStack,
        os: detectOs(),
      },
    };

    void fetch(TELEMETRY_ENDPOINT, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
      keepalive: true,
    }).catch(() => {});
  } catch {
    // Best-effort only: telemetry must never throw or block UI.
  }
}

function extractErrorParts(err: unknown): { message: string; stack: string } {
  if (err instanceof Error) {
    return {
      message: err.message || err.name || "Error",
      stack: err.stack || "",
    };
  }
  if (typeof err === "string") {
    return { message: err, stack: "" };
  }
  if (err && typeof err === "object") {
    const rec = err as Record<string, unknown>;
    const msg =
      typeof rec.message === "string"
        ? rec.message
        : (() => {
            try {
              return JSON.stringify(err);
            } catch {
              return String(err);
            }
          })();
    const st = typeof rec.stack === "string" ? rec.stack : "";
    return { message: msg, stack: st };
  }
  return { message: String(err ?? "Unknown rejection"), stack: "" };
}

export function installGlobalErrorTelemetry(): void {
  if (typeof window === "undefined" || listenersInstalled) return;
  listenersInstalled = true;

  window.addEventListener("error", (event: ErrorEvent) => {
    const fromErr = event.error ? extractErrorParts(event.error) : null;
    const message = fromErr?.message || event.message || "Unhandled window error";
    const location = event.filename
      ? `${event.filename}:${event.lineno || 0}:${event.colno || 0}`
      : "";
    const stack = fromErr?.stack || location;
    reportFrontendError("window.onerror", message, stack);
  });

  window.addEventListener("unhandledrejection", (event: PromiseRejectionEvent) => {
    const { message, stack } = extractErrorParts(event.reason);
    reportFrontendError("window.unhandledrejection", message, stack);
  });
}
