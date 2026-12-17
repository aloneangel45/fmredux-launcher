export function isMacOS(): boolean {
  if (typeof navigator === "undefined") return false;
  const ua = (navigator.userAgent ?? "").toLowerCase();
  const plat = (navigator.platform ?? "").toLowerCase();
  return ua.includes("macintosh") || ua.includes("mac os") || plat.includes("mac");
}

export interface MacOsGuideCopy {
  launchOptionsCmd: string;
  title: string;
  desc: string;
  copyBtn: string;
  copiedToast: string;
  gatekeeperHint: string;
  gameNotFoundMac: string;
  onboardingStepHint: string;
}

export function getMacOsGuide(lang: string): MacOsGuideCopy {
  const isTr = (lang ?? "tr").toLowerCase().startsWith("tr");
  if (isTr) {
    return {
      launchOptionsCmd: "./run_bepinex.sh %command%",
      title: "macOS Steam Başlatma Seçenekleri (Zorunlu)",
      desc: "Steam'de Football Manager 27 → Sağ Tık → Özellikler → Genel → Başlatma Seçenekleri kutusuna aşağıdaki komutu yapıştır. BepInEx modları Mac'te bu komut olmadan yüklenmez.",
      copyBtn: "Komutu Kopyala",
      copiedToast: "Steam komutu panoya kopyalandı: ./run_bepinex.sh %command%",
      gatekeeperHint:
        "İlk açılışta Apple Gatekeeper uyarısı çıkarsa uygulamaya Sağ Tık → Aç yap.",
      gameNotFoundMac:
        "FM27 klasörü otomatik bulunamadı — 'Klasör Seç' ile fm.app dizinini gösterebilir veya sonra Ayarlar'dan seçebilirsin.",
      onboardingStepHint:
        "Mac'te BepInEx'in devreye girmesi için Steam → FM27 Özellikler → Başlatma Seçenekleri'ne ekle:",
    };
  }
  return {
    launchOptionsCmd: "./run_bepinex.sh %command%",
    title: "macOS Steam Launch Options (Required)",
    desc: "In Steam, right-click Football Manager 27 → Properties → General → Launch Options and paste the command below. BepInEx plugins will not load on macOS without it.",
    copyBtn: "Copy Command",
    copiedToast: "Steam command copied: ./run_bepinex.sh %command%",
    gatekeeperHint:
      "If Apple Gatekeeper warns on first launch, right-click the app and choose Open.",
    gameNotFoundMac:
      "FM27 folder was not detected automatically — click 'Select Folder' to locate fm.app or configure it later in Settings.",
    onboardingStepHint:
      "On macOS, paste this into Steam → FM27 Properties → Launch Options so BepInEx loads:",
  };
}
