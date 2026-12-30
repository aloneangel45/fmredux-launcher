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
5. **Device Licensing (`X-FMRedux-Device-Hash`) & Payment Security**
   - To enforce the 1-PC license limit (`maxDevices = 1`) for early-access mods and verify Ed25519-signed `.fmredux.lic` files, the launcher sends only a one-way truncated SHA-256 hash (`pc_<32 hex>`) computed locally from the OS machine identifier and hostname. Raw hardware serials are never transmitted or stored.
   - Payment card and billing details are processed solely by **Shopier** and **Patreon** over HTTPS; FMRedux Launcher never receives, processes, or stores card data.
6. **Contact**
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
5. **Cihaz Lisans Doğrulaması (`X-FMRedux-Device-Hash`) ve Ödeme Güvenliği:**
   Erken erişim modlarında 1 PC cihaz sınırını (`maxDevices = 1`) uygulamak ve Ed25519 imzalı `.fmredux.lic` dosyasını doğrulamak için Launcher yalnızca işletim sistemi kimliği ve bilgisayar adından tek yönlü SHA-256 ile üretilen kısaltılmış bir özet (`pc_<32 hex>`) gönderir. Ham donanım seri numaraları hiçbir zaman iletilmez veya saklanmaz.
   Kredi/banka kartı bilgileri hiçbir zaman Launcher veya FMRedux sunucularında işlenmez ve saklanmaz; ödemeler yalnızca **Shopier** ve **Patreon** güvenli altyapısı üzerinden gerçekleşir.
6. **İletişim:**
   Veri silme ve KVKK/GDPR talepleri için `https://fmredux.com/gizlilik` ve `https://fmredux.com/iletisim` adreslerini kullanabilirsin.
