import { Component, StrictMode, type ErrorInfo, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App";
import { installGlobalErrorTelemetry, reportFrontendError } from "./lib/telemetry";

installGlobalErrorTelemetry();

class TelemetryErrorBoundary extends Component<
  { children: ReactNode },
  { hasError: boolean }
> {
  state = { hasError: false };

  static getDerivedStateFromError(): { hasError: boolean } {
    return { hasError: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    const stack = [error.stack, info.componentStack].filter(Boolean).join("\n");
    reportFrontendError("react.error_boundary", error.message || error.name, stack);
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="min-h-screen bg-[#080B10] text-[#ECEEF2] flex flex-col items-center justify-center p-6 text-center gap-4">
          <h1 className="text-xl font-bold">Beklenmeyen bir arayüz hatası oluştu</h1>
          <p className="text-sm text-white/70 max-w-md">
            Hata otomatik olarak FMRedux ekibine iletildi. Uygulamayı yenileyerek devam edebilirsiniz.
          </p>
          <button
            type="button"
            onClick={() => window.location.reload()}
            className="px-4 py-2 rounded-lg bg-[#F21B2D] text-white font-semibold text-sm hover:opacity-90 cursor-pointer"
          >
            Yeniden Yükle
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <TelemetryErrorBoundary>
      <App />
    </TelemetryErrorBoundary>
  </StrictMode>
);
