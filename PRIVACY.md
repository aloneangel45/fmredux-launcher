# Privacy Policy / Gizlilik Politikası (GDPR & KVKK)

## English

**FMRedux Launcher** is an open-source (`MIT`), local-first desktop mod manager for Football Manager.

1. **Local-First Storage**
   - Mod packages, profiles, virtual file-system junction mappings (`state.json`), and game path preferences are stored locally on your machine (`FMReduxLibrary` and `%APPDATA%`).
2. **Network Requests Initiated by the Application**
   - **Catalog & Update Checks:** On startup (and when requested), the launcher queries `https://fmredux.com` and `https://cdn.fmredux.com` over HTTPS to fetch the public mod catalog, release notes, and application/mod updates. All updates are verified against SHA-256 checksums before execution.
   - **Optional Account Sign-In:** Users may sign in to their `fmredux.com` account to access community/tester features or submit bug reports and creator applications.
   - **BepInEx Framework Setup:** Only when explicitly triggered by the user, the launcher downloads the official open-source BepInEx 6 IL2CPP runtime from `https://builds.bepinex.dev`.
3. **Telemetry & Crash Diagnostics (Opt-In & Masked)**
   - Usage telemetry and crash reporting are **opt-in** (`telemetryEnabled: false` and `crashReportsEnabled: false` by default) and can be toggled at any time in **Settings**.
   - Before any diagnostic text or support log bundle is generated, local OS usernames, user directory paths (`C:\Users\<USER>\...`, `/Users/<USER>/...`), email addresses, and session tokens are automatically masked (`<USER_DIR>`, `<EMAIL>`, `<REDACTED>`).
4. **Game Process Safety**
   - The launcher checks whether `fm.exe` is running strictly in read-only mode to prevent mid-game file corruption. It never terminates game processes and never modifies files outside declared Football Manager mod directories (`BepInEx/`, `skins/`, `graphics/`, `editor data/`, `tactics/`, `data/`).
5. **Contact**
   - For privacy inquiries or data deletion requests, visit `https://fmredux.com/gizlilik` or `https://fmredux.com/iletisim`.

---

## Türkçe (KVKK & GDPR)

1. **Yerel Öncelikli Çalışma:**
   FMRedux Launcher profil ayarlarını, mod kurulumlarını ve sanal bağlantı kayıtlarını (`state.json`) doğrudan bilgisayarında (`FMReduxLibrary`) tutar.
2. **Ağ Bağlantıları ve Güncellemeler:**
   Uygulama yalnızca HTTPS üzerinden `fmredux.com` ve `cdn.fmredux.com` adreslerinden güncel mod kataloğunu ve sürüm güncellemelerini kontrol eder (tüm paketler SHA-256 ve Ed25519 imzalarıyla doğrulanır).
3. **Telemetri ve Hata Raporları (İsteğe Bağlı & Maskeli):**
   Kullanım istatistikleri ve çökme raporları varsayılan olarak **kapalıdır** ve Ayarlar ekranından istenildiği zaman açılıp kapatılabilir. Hata ve destek kayıtlarında bilgisayar kullanıcı yolu, e-posta ve oturum belirteçleri otomatik olarak maskelenir (`<USER_DIR>`, `<EMAIL>`).
4. **Çalışan Oyun Güvenliği:**
   Launcher çalışan `fm.exe` sürecini yalnızca salt-okunur kontrol eder; hiçbir zaman oyunu kapatmaz ve izin verilen Football Manager mod klasörleri dışına dosya yazmaz.
5. **İletişim:**
   Veri silme ve KVKK/GDPR talepleri için `https://fmredux.com/gizlilik` ve `https://fmredux.com/iletisim` adreslerini kullanabilirsin.
