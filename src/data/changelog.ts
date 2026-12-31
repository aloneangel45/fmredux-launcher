export interface ReleaseChangeItem {
  titleTr: string;
  titleEn: string;
  descTr: string;
  descEn: string;
}

export interface ReleaseEntry {
  version: string;
  date: string;
  headlineTr: string;
  headlineEn: string;
  items: ReleaseChangeItem[];
}

export const LAUNCHER_CHANGELOG: ReleaseEntry[] = [
  {
    version: "0.2.1",
    date: "2026-12-30",
    headlineTr: "Shopier / Patreon Anlık Üyelik Senkronu & İlk Sponsor (Supporter) Kilit Etiketi Düzeltmesi",
    headlineEn: "Instant Shopier / Patreon Membership Sync & First-Sponsor Unlock Label Fix",
    items: [
      {
        titleTr: "Ödeme Sonrası Kapat-Aç Yapmadan Otomatik Üyelik & Katalog Yenileme",
        titleEn: "Automatic Membership & Catalog Refresh on Window Focus",
        descTr:
          "Shopier veya Patreon ödemesinden sonra tarayıcıdan Launcher'a geri dönüldüğünde üyelik durumu ve erken erişim modları otomatik yenilenir; Mağaza ödeme şeridine Shopier için de doğrudan 'Üyeliği Yenile' butonu eklendi.",
        descEn:
          "Returning to the Launcher window after Shopier or Patreon checkout now automatically refreshes membership entitlements and unlocks early-access mods without restarting; added a direct Refresh Plan button to the Shopier banner.",
      },
      {
        titleTr: "İlk Sponsor (Supporter) Lansman Jesti Kilit Şeridi Düzeltmesi",
        titleEn: "Accurate First-Sponsor Early-Access Schedule Label",
        descTr:
          "İlk Sponsor jestiyle Supporter kademesine 0. gün açılan erken erişim modlarında kilit bilgilendirmesi artık 'Supporter: +21. gün' yerine dinamik olarak 'İlk Sponsor (Supporter) / Pro / VIP: Bugün' şeklinde gösterilir.",
        descEn:
          "Early-access mods unlocked Day 0 for Supporters now dynamically display 'First Sponsors (Supporter) / Pro / VIP: Today' instead of the static Day-21 text.",
      },
    ],
  },
  {
    version: "0.2.0",
    date: "2026-12-30",
    headlineTr: "Büyük V2 Lansmanı: Tam Ekran Mağaza, 10 Yeni/Güncel Mod Desteği, Sınırsız Hız & 0 ms Arayüz",
    headlineEn: "Big V2 Launch: Full-Page Store, 10 New/Updated Mods, Uncapped Speed & 0 ms UI",
    items: [
      {
        titleTr: "Tam Ekran Mağaza, Lansman Vitrini & 28 Günlük Şeffaf Erken Erişim",
        titleEn: "Full-Page Store, Launch Showcase & Transparent 28-Day Early Access",
        descTr:
          "Türkiye (Shopier / TL) ve Global (Patreon / USD) uyumlu Tam Ekran Mağaza, sesli ve görselli Yeni Dalga Vitrini, 7 kalemlik Özel Sipariş Atölyesi ve 28 günde herkese ücretsiz açılan erken erişim kanalı eklendi. Lansman jesti olarak v1 erken erişim paketleri Supporter (İlk Sponsor) dahil tüm destekçilere 0. gün açılır.",
        descEn:
          "Added the full-page Store (Shopier TRY & Patreon USD), interactive New Release Showcase with live audio previews, 7-item Custom Order Workshop, and the transparent 28-day early-access schedule. As a launch gift, all 3 v1 early-access drops unlock Day 0 for Supporters as well.",
      },
      {
        titleTr: "Sınırsız Tam Hız, Duraklat/Devam Et & 1 PC Ed25519 Lisans Motoru (.fmredux.lic)",
        titleEn: "Uncapped Full Speed, Pause/Resume & 1-PC Ed25519 License Engine (.fmredux.lic)",
        descTr:
          "2 MB/s hız sınırı tamamen kaldırıldı; tüm modlar R2 CDN üzerinden tam hızda ve duraklatılıp kaldığı bayttan devam ederek iner. Erken erişim ve özel siparişler için 1 PC Ed25519 (.fmredux.lic) otomatik kurulum ve 3 gün önceden arka plan yenilemesi eklendi.",
        descEn:
          "Removed the 2 MB/s cap so every mod downloads at full R2 CDN speed with byte-accurate Pause/Resume. Added automatic 1-PC Ed25519 (.fmredux.lic) provisioning and proactive 3-day background refresh for early-access mods and custom orders.",
      },
      {
        titleTr: "Tüm Yeni Modlar İçin Hızlı Kontroller, Özel Stadyum Eşleştirme & Zorunlu Bağımlılıklar",
        titleEn: "Quick Controls for All New Mods, Custom Stadium Mapping & Dependency Guard",
        descTr:
          "3D Stadyumlar (LOD kalite, UEFA/ZTK tema, FPS kilidi, ClubID/StadiumID hot-reload eşleştirme ve harici mod önceliği), Süper Lig Atmosfer (F3 mikser, İstiklal Marşı), Modüler Skorbord (V0–V10 + 5 canlı modül), TV Yayın Paketi (8 tema + kanal logosu), Spiker v7 (TR↔EN otomatik tekli seçim + 0 susturma), Real Pitch & Weather ve Club HUD için tek tık kontroller eklendi.",
        descEn:
          "Added one-click controls for 3D Stadiums (LOD, competition themes, FPS cap, hot-reload ClubID/StadiumID mapping, external mod priority), Atmosphere, Modular Scoreboard (V0–V10 + 5 live modules), Broadcast UI, Commentary v7 (automatic TR/EN mutual exclusion + 0 mute), Real Pitch & Weather, and Club HUD.",
      },
      {
        titleTr: "0 ms Mod Tikleri, Kayıt Defteri Korumalı Sessiz Güncelleyici & BepInEx Düzeltmeleri",
        titleEn: "Zero-Lag Mod Toggles, Library-Safe Passive Updater & BepInEx Polish",
        descTr:
          "Disk taraması önbelleğe alınarak mod aç/kapa tepkisi milisaniyelere indirildi ve seri VFS kilidi eklendi. Yerinde pasif güncelleyici (/P /UPDATE /R) mod kütüphanesini korur; BepInEx %100 bar takılması, OneDrive kilitleri ve oyun içi F1–F10 kısayol rehberi tamamen yenilendi.",
        descEn:
          "Cached heavy environment rescans for instant toggles with a serialized VFS lock. Passive in-place updates (/P /UPDATE /R) preserve FMReduxLibrary; fixed BepInEx 100% progress bar freeze, added OneDrive lock retries, and updated the F1–F10 in-game hotkeys guide.",
      },
    ],
  },
  {
    version: "0.1.6",
    date: "2026-12-19",
    headlineTr: "Güncelleme Sırasında Mod Kütüphanesi Koruması (Acil Düzeltme)",
    headlineEn: "Mod Library Protection During Updates (Hotfix)",
    items: [
      {
        titleTr: "Güvenli Yerinde Güncelleme (/UPDATE) ve Kaldırma Onayı",
        titleEn: "Safe In-Place Update (/UPDATE) & Explicit Uninstall Confirmation",
        descTr:
          "Otomatik ve manuel kurulum güncellemelerinde kurulu modların ve FMReduxLibrary klasörünün korunması garanti altına alındı; kaldırma işlemine açık onay adımı eklendi.",
        descEn:
          "Ensured installed mods and FMReduxLibrary are always preserved during automatic and manual updates, with explicit confirmation before any cleanup.",
      },
    ],
  },
  {
    version: "0.1.5",
    date: "2026-12-19",
    headlineTr: "11 Dil Desteği, Kariyer Save Koruyucu, FM26 & FM24 Grafik Modu ve Stabilite",
    headlineEn: "11 Languages, Career Save Guardian, FM26 & FM24 Graphics Mode & Stability",
    items: [
      {
        titleTr: "11 Dil Desteği ve Arapça Sağdan Sola (RTL) Arayüz",
        titleEn: "11-Language Localization & Arabic RTL Support",
        descTr:
          "Türkçe, İngilizce, Arapça (RTL), Portekizce, İspanyolca, Fransızca, Almanca, Endonezce, İtalyanca, Lehçe ve Japonca arayüz desteği eklendi.",
        descEn:
          "Added full UI support for Turkish, English, Arabic (RTL), Portuguese, Spanish, French, German, Indonesian, Italian, Polish, and Japanese.",
      },
      {
        titleTr: "Otomatik Kariyer Save Koruyucu",
        titleEn: "Automatic Career Save Guardian",
        descTr:
          "Oyun kapandıktan sonra son kariyer kaydınızı salt okunur olarak otomatik yedekler (son 5 yedek rotasyonu) ve güvenli tek tık geri yükleme sunar.",
        descEn:
          "Automatically backs up your latest .fm career save in read-only mode after closing FM (5-slot rotation) with safe atomic restore.",
      },
      {
        titleTr: "Tam FM26 Desteği & FM27 Olmadan Grafik Paketi Kurulumu",
        titleEn: "Full FM26 Detection & FM24/23/22 Graphics Mode Without FM27",
        descTr:
          "Football Manager 26 ayrı hedef olarak algılanır; bilgisayarında FM27 bulunmayan FM26/24/23/22 oyuncuları da Yüz, Logo, 2D Forma ve Kupa paketlerini doğrudan kurabilir.",
        descEn:
          "Football Manager 26 is now detected natively, and FM26/24/23/22 players without FM27 can install Face, Logo, 2D Kit, and Trophy packs directly.",
      },
      {
        titleTr: "Performans, Real Name Fix Rehberi ve Kritik Hata Düzeltmeleri",
        titleEn: "Performance, Real Name Fix Guide & Critical Bug Fixes",
        descTr:
          "Çoklu FM paylaşımındaki arayüz donmaları kaldırıldı, Türkçe karakterli harici mod klasörlerindeki açılış hatası giderildi ve Real Name Fix bilgi kartı eklendi.",
        descEn:
          "Eliminated UI freezes during Multi-FM linking, fixed startup crashes on non-ASCII external mod folders, and added a Real Name Fix smart guide.",
      },
    ],
  },
  {
    version: "0.1.4",
    date: "2026-12-16",
    headlineTr: "Ağ & Bağlantı Kararlılığı, Epic Games Başlatma ve Hızlı BepInEx Kurulumu",
    headlineEn: "Network & Connection Stability, Epic Games Launch & Fast BepInEx Setup",
    items: [
      {
        titleTr: "Gelişmiş Ağ & Sertifika Uyumluluğu (HTTP/1.1 + IPv4 + Yerel Kökler)",
        titleEn: "Enhanced Network & TLS Compatibility (HTTP/1.1 + IPv4 + Native Roots)",
        descTr:
          "GoodbyeDPI, VPN ve antivirüs HTTPS taraması kullanan sistemlerde yaşanan bağlantı kopmaları giderildi; tüm indirmeler ve API çağrıları daha kararlı hale getirildi.",
        descEn:
          "Resolved connection drops under DPI tools, VPNs, and antivirus HTTPS scanning with HTTP/1.1, IPv4 preference, and Windows native root certificates.",
      },
      {
        titleTr: "Hızlı CDN Destekli & Kesintisiz BepInEx Kurulumu",
        titleEn: "Fast CDN-Backed & Resumable BepInEx Setup",
        descTr:
          "BepInEx kurulumu yüksek hızlı yedek CDN ve kaldığı yerden devam eden indirme motoruyla güncellendi; aktif mod indirmeleriyle çakışma koruması eklendi.",
        descEn:
          "Upgraded BepInEx installation with a fast CDN mirror, resumable byte-range downloads, and concurrency protection during active mod downloads.",
      },
      {
        titleTr: "Epic Games Doğrudan Başlatma & Temiz Kaldırma",
        titleEn: "Native Epic Games Launch Protocol & Clean Uninstall",
        descTr:
          "Epic Games sürümünde oturum hatasına yol açan doğrudan başlatma düzeltildi; uygulama kaldırılırken yönetilen mod bağlantılarının temizlenmesi eklendi.",
        descEn:
          "Fixed Epic Games launch authentication via native launcher URI and added clean VFS link removal on full uninstall.",
      },
    ],
  },
  {
    version: "0.1.3",
    date: "2026-12-15",
    headlineTr: "Çoklu FM Desteği (FM27/24/23/22), Cut-Out Yüz Paketi & Otomatik Güncelleme",
    headlineEn: "Multi-FM Support (FM27/24/23/22), Cut-Out Facepack & Auto-Updates",
    items: [
      {
        titleTr: "Çoklu FM Grafik Paylaşımı (0 MB Ekstra Alan) & Dinamik Başlatıcı",
        titleEn: "Multi-FM Graphics Sharing (Zero Extra Disk Space) & Dynamic Launcher",
        descTr:
          "Bir kez indirdiğin grafik paketlerini tek tıkla FM27, FM24, FM23 ve FM22 arasında 0 MB ekstra alanla paylaş; üst başlatma butonundan kurulu herhangi bir FM sürümünü doğrudan aç.",
        descEn:
          "Share downloaded graphics packs across FM27, FM24, FM23 and FM22 with zero extra disk usage, and launch any installed FM title directly from the Play button.",
      },
      {
        titleTr: "Cut-Out Yüz Paketi (566K+) & Otomatik Çakışma Koruması",
        titleEn: "Cut-Out Facepack (566K+) & Automatic Conflict Protection",
        descTr:
          "566.668 omuzsuz klasik kesim portre içeren Cut-Out Yüz Paketi eklendi. Studio Yüz Paketi ile aynı anda çakışmaması için otomatik geçiş koruması devreye alındı.",
        descEn:
          "Added the 566,668-portrait Cut-Out Facepack with automatic mutual exclusion against the Studio Facepack.",
      },
      {
        titleTr: "Otomatik Güncelleme & Kararlılık İyileştirmeleri",
        titleEn: "Automatic Updates & Stability Improvements",
        descTr:
          "Oyun kapalıyken yeni launcher sürümleri otomatik olarak kurulur; güncel paket bağlantıları ve genel kararlılık iyileştirildi.",
        descEn:
          "New launcher releases now apply automatically while the game is closed, alongside updated package links and stability fixes.",
      },
    ],
  },
  {
    version: "0.1.2",
    date: "2026-12-15",
    headlineTr: "Kaldığı Yerden Devam Eden İndirme Motoru & Zorunlu Güncelleme Altyapısı",
    headlineEn: "Resumable Download Engine & Mandatory Update Support",
    items: [
      {
        titleTr: "Kesintisiz & Kaldığı Yerden Devam Eden Büyük Paket İndirme",
        titleEn: "Resumable Large-Pack Downloads (HTTP Range)",
        descTr:
          "1.3–1.8 GB'lık yüz ve logo paketlerinde bağlantı dalgalanması veya uzun indirmelerde artık %60'ta kesilme yaşanmaz; indirme otomatik olarak kaldığı bayttan devam eder.",
        descEn:
          "Large 1.3–1.8 GB face and logo packs no longer time out mid-download; interrupted transfers now resume automatically from the exact byte offset.",
      },
      {
        titleTr: "Zorunlu Güncelleme & Kararlılık İyileştirmeleri",
        titleEn: "Mandatory Update Prompt & Stability Improvements",
        descTr:
          "Kritik güncellemeler için zorunlu güncelleme desteği eklendi ve kendi kendini güncelleme indirme kararlılığı artırıldı.",
        descEn:
          "Added mandatory update gating for critical releases and improved self-updater download reliability.",
      },
    ],
  },
  {
    version: "0.1.1",
    date: "2026-12-14",
    headlineTr: "Büyük Manuel Mod Arşivleri, Kitaplık Sıralaması & Mağaza İyileştirmeleri",
    headlineEn: "Large Manual Archive Support, Library Ordering & Store Improvements",
    items: [
      {
        titleTr: "Büyük Yüz/Logo Arşivleri & 3. Parti Mod Kurulum İyileştirmesi",
        titleEn: "Large Graphics Archive & 3rd-Party Mod Install Fixes",
        descTr:
          "50.000+ dosyalı büyük yüz/logo arşivlerinin manuel kurulumu ve 3. parti eklenti paketlerindeki örnek yapılandırma dosyaları sorunsuz desteklenir.",
        descEn:
          "Large 50,000+ file face/logo archives and third-party plugin bundles containing reference config files now install smoothly.",
      },
      {
        titleTr: "Yenilenen Kitaplık Sıralaması & Mağaza Sekmesi",
        titleEn: "Refined Library Sidebar Order & Store Hub",
        descTr:
          "Sol liste Kurulu Modlar → Kurulmaya Hazır → Yakında → Oyundaki Diğer Modlar düzenine alındı; Mağaza sekmesi Yapımcı Başvuru Merkezi ile yenilendi.",
        descEn:
          "Reorganized the sidebar into Installed → Ready to Install → Coming Soon → External Mods, and refreshed the Store tab as the Creator Hub.",
      },
    ],
  },
  {
    version: "0.0.9",
    date: "2026-12-14",
    headlineTr: "İndirme Kuyruğu, Artımlı Grafik Güncellemeleri, FM27 Doktoru & Yenilenen İndirmeler",
    headlineEn: "Download Queue, Incremental Graphics Updates, FM27 Doctor & Redesigned Downloads",
    items: [
      {
        titleTr: "Yeni İndirmeler & Güncellemeler Ekranı + İndirme Kuyruğu",
        titleEn: "Redesigned Downloads Manager & One-Click Queue",
        descTr:
          "Canlı hız grafiği, sıraya ekleme, öncelik sırası değiştirme ve tek tıkla tüm modları güncelleme desteğiyle İndirmeler ekranı tamamen yenilendi.",
        descEn:
          "Completely redesigned Downloads view with a live transfer speed graph, one-click download queue, queue reordering, and Update All support.",
      },
      {
        titleTr: "Hızlı Artımlı Grafik Güncellemeleri (Delta Patch)",
        titleEn: "Fast Incremental Graphics Pack Updates",
        descTr:
          "Yüz, logo ve forma paketlerine güncelleme geldiğinde tüm paketi sıfırdan indirmek yerine yalnızca değişen dosyalar saniyeler içinde uygulanır.",
        descEn:
          "Updates for face, logo, and kit packs now download and apply only the changed files in seconds instead of re-downloading the entire pack.",
      },
      {
        titleTr: "FM27 Grafik & Önbellek Doktoru + Tek Tık Destek Log Paketi",
        titleEn: "FM27 Graphics & Cache Doctor + One-Click Support Bundle",
        descTr:
          "Oyunda görünmeyen yüz/logo/forma sorunları için tek tıkla FM27 önbellek temizleme ve sorun bildirimi için otomatik destek log paketi oluşturma eklendi.",
        descEn:
          "Added one-click FM27 graphics cache reset for invisible faces/logos/kits and one-click support log bundle export for faster troubleshooting.",
      },
      {
        titleTr: "Skorbord Menajer Profili & Genel Hata Düzeltmeleri",
        titleEn: "Scoreboard Manager Profile & General Fixes",
        descTr:
          "Menajer fotoğrafı ayarları doğrudan TV Yayın Paketi sayfasına taşındı; grafik paketi boyut gösterimleri ve arşiv hata mesajları iyileştirildi.",
        descEn:
          "Manager photo settings are now directly accessible inside the Broadcast UI mod page, alongside pack size display and archive validation improvements.",
      },
    ],
  },
  {
    version: "0.0.8",
    date: "2026-12-12",
    headlineTr: "Doğrudan Mod Güncelleme, Akıllı FM27 Algılama & Güncelleyici İyileştirmeleri",
    headlineEn: "Direct Mod Update Button, Accurate FM27 Detection & Updater Fixes",
    items: [
      {
        titleTr: "Kitaplıkta Tek Tıkla Doğrudan Mod Güncelleme",
        titleEn: "One-Click Direct Mod Update in Library",
        descTr:
          "Güncellemesi çıkan modlar sol listede işaretlenir ve doğrudan oyun başlatma çubuğunun yanında tek tıkla Güncelle butonu görünür.",
        descEn:
          "Mods with available updates are highlighted in the sidebar and show a direct Update button right beside the Play button.",
      },
      {
        titleTr: "FM24 / FM27 Kurulum Ayrımı & Otomatik Düzeltme",
        titleEn: "Accurate FM24 vs FM27 Game Detection",
        descTr:
          "Bilgisayarında birden fazla Football Manager sürümü kurulu olan kullanıcılar için oyun algılama motoru yenilendi; FM27 klasörü otomatik ve kesin olarak ayırt edilir.",
        descEn:
          "Improved game detection for players with multiple Football Manager versions installed so FM27 is accurately detected every time.",
      },
      {
        titleTr: "Güncelleyici, İlk Açılış Bildirimi ve Kararlılık Düzeltmeleri",
        titleEn: "Updater Reliability, First-Launch Notice & Stability Fixes",
        descTr:
          "Otomatik güncelleme dosya kilidi sorunları giderildi, ilk kurulum açılış bilgi çubuğu eklendi ve çeşitli sistem hataları düzeltildi.",
        descEn:
          "Resolved self-updater file-locking issues, added a helpful first-launch setup indicator, and fixed general stability bugs.",
      },
    ],
  },
  {
    version: "0.0.7",
    date: "2026-12-11",
    headlineTr: "Discord Rich Presence & Beta Kanalı Desteği",
    headlineEn: "Discord Rich Presence & Beta Channel Support",
    items: [
      {
        titleTr: "Discord Rich Presence (Canlı Oynuyor Durumu)",
        titleEn: "Discord Rich Presence",
        descTr:
          "FM27 oynarken Discord profilinde FMRedux logosuyla birlikte kariyer adın ve aktif modların otomatik olarak görüntülenir; Ayarlar'dan tek tıkla açıp kapatabilirsin.",
        descEn:
          "Automatically displays your FM27 career and active FMRedux mods on your Discord profile with the FMRedux logo; toggleable anytime in Settings.",
      },
      {
        titleTr: "Tester / Beta Kanalı ve Sistem İyileştirmeleri",
        titleEn: "Tester / Beta Channel & System Improvements",
        descTr:
          "Yetkili hesaplar için ön izleme sürüm kanalı eklendi, sürüm karşılaştırma motoru geliştirildi ve genel sistem kararlılığı artırıldı.",
        descEn:
          "Added preview channel support for eligible accounts, upgraded version handling, and improved overall stability.",
      },
    ],
  },
  {
    version: "0.0.6",
    date: "2026-12-11",
    headlineTr: "Gelişmiş Manuel Mod Kurulumu, Görselli Geri Bildirim ve Sistem İyileştirmeleri",
    headlineEn: "Expanded Manual Mod Support, Screenshot Feedback & Stability Fixes",
    items: [
      {
        titleTr: "Manuel Mod Kurulumu & Sürükle-Bırak Desteği",
        titleEn: "Expanded Manual Mod Install & Drag-and-Drop",
        descTr:
          "Artık .zip yanında doğrudan .fmf, .tac, .bundle ve klasör paketleri sürükle-bırak veya dosya seçiciyle eklenebilir; hedef klasörler otomatik algılanır.",
        descEn:
          "Install .zip, .fmf, .tac, .bundle, or folder mods via drag-and-drop or file picker with automatic target folder detection.",
      },
      {
        titleTr: "Görselli Hata & Öneri Bildirimi",
        titleEn: "Screenshot Support in Feedback Reports",
        descTr:
          "Hata ve öneri bildirimlerine dosya seçerek, sürükleyerek veya Ctrl+V ile doğrudan ekran görüntüsü eklenebilir.",
        descEn:
          "Attach screenshots to bug reports and suggestions by selecting a file, dragging and dropping, or pasting with Ctrl+V.",
      },
      {
        titleTr: "Sistem Güncellemesi & Kararlılık Düzeltmeleri",
        titleEn: "System Update & Stability Fixes",
        descTr:
          "Altyapı ve grafik paketi kurulumları güçlendirildi, çeşitli arayüz hataları giderildi ve genel sistem kararlılığı artırıldı.",
        descEn:
          "Improved framework and graphics pack installation reliability, squashed minor UI bugs, and enhanced overall stability.",
      },
    ],
  },
  {
    version: "0.0.5",
    date: "2026-12-11",
    headlineTr: "Otomatik Kurulu Mod Tanıma & Anlık Mod Güncellemeleri",
    headlineEn: "Auto-Detected Installed Mods & Live Mod Updates",
    items: [
      {
        titleTr: "Mevcut FMRedux Modlarını Otomatik Tanıma",
        titleEn: "Auto-Detect Pre-Installed FMRedux Mods",
        descTr:
          "Launcher yeniden kurulsa bile diskte bulunan FMRedux modları otomatik algılanır ve Kurulu Modlar listesine eksiksiz eklenir.",
        descEn:
          "Existing FMRedux mods on your disk are automatically detected after a reinstall and added to Installed Mods with toggle and settings support.",
      },
      {
        titleTr: "Anlık Mod Güncelleme Desteği",
        titleEn: "Instant Mod Update Support",
        descTr:
          "Kurulu modlar için yeni sürümler otomatik denetlenir ve yayınlandığında tek tıkla güncellenebilir.",
        descEn:
          "Installed mods check for new releases automatically and can be updated in one click as soon as a patch ships.",
      },
    ],
  },
  {
    version: "0.0.4",
    date: "2026-12-11",
    headlineTr: "Spiker v5.5.0 & TV Yayın Paketi v5.1.0 Güncellemesi",
    headlineEn: "Live Commentary v5.5.0 & Broadcast UI v5.1.0 Update",
    items: [
      {
        titleTr: "Türkçe Canlı Spiker v5.5.0 & TV Yayın Paketi v5.1.0",
        titleEn: "Turkish Commentary v5.5.0 & Broadcast UI v5.1.0",
        descTr:
          "Oyun içi F9 ses ayar penceresi, 38 yeni transfer ve hazırlık maçı repliği, Premier League hazırlık paketi ve varsayılan kalkan logo desteği eklendi.",
        descEn:
          "Added the in-game F9 audio mixer, 38 new transfer and friendly clips, Premier League pre-season package, and default shield logo fallback.",
      },
    ],
  },
  {
    version: "0.0.3",
    date: "2026-12-11",
    headlineTr: "Anlık Güncelleme Bildirimi ve Sürüm Özeti",
    headlineEn: "Instant Update Alerts & Release Summary",
    items: [
      {
        titleTr: "Otomatik Güncelleme Bildirimi",
        titleEn: "Automatic Update Detection",
        descTr:
          "Yeni Launcher sürümü yayınlandığında üst bildirim çubuğunda tek tıkla güncelleme seçeneği sunulur.",
        descEn:
          "Surfaces a one-click update prompt in the top bar as soon as a new Launcher release is available.",
      },
      {
        titleTr: "Güncelleme Sonrası Sürüm Özeti",
        titleEn: "Post-Update Release Summary",
        descTr:
          "Yeni sürüme geçildiğinde değişen özellikleri gösteren özet ekranı ve sürüm öncesi değişiklik önizlemesi eklendi.",
        descEn:
          "Added a What's New summary after upgrading alongside a preview of changes before installing an update.",
      },
    ],
  },
  {
    version: "0.0.2",
    date: "2026-12-11",
    headlineTr: "Konsol Gizleme, Hesap Senkronizasyonu ve Kararlılık İyileştirmeleri",
    headlineEn: "Hidden Console, Account Sync & Stability Fixes",
    items: [
      {
        titleTr: "BepInEx Siyah Konsol Penceresi Gizlendi",
        titleEn: "BepInEx Black Console Hidden by Default",
        descTr:
          "Oyun başlatılırken arkada açılan siyah konsol penceresi varsayılan olarak gizlendi; Ayarlar üzerinden istenirse tekrar açılabilir.",
        descEn:
          "Hides the background BepInEx console window on game launch (toggleable anytime under Settings).",
      },
      {
        titleTr: "Hesap Doğrulama ve Kütüphane İyileştirmeleri",
        titleEn: "Account Verification & Library Improvements",
        descTr:
          "E-posta doğrulama durumu otomatik eşitlenir, harici FM27 modları taranır ve çeşitli ayar ekranı hataları giderildi.",
        descEn:
          "Syncs email verification status automatically, scans existing external FM27 mods, and fixes minor UI and settings issues.",
      },
    ],
  },
  {
    version: "0.0.1",
    date: "2026-12-11",
    headlineTr: "İlk Resmi Masaüstü Sürümü",
    headlineEn: "Initial Official Desktop Release",
    items: [
      {
        titleTr: "4 FM27 Mod Paketi & Tek Tıkla Kurulum",
        titleEn: "4 FM27 Launch Mods & One-Click Install",
        descTr:
          "Türkçe Canlı Spiker v5.4.0, TV Yayın Paketi v5.0.0, Real Name Fix v1.0.0 ve World Trophy Pack v1.0.0 güvenli paket doğrulamasıyla eklendi.",
        descEn:
          "Launched Live Commentary v5.4.0, Broadcast UI v5.0.0, Real Name Fix v1.0.0, and World Trophy Pack v1.0.0 with verified package integrity.",
      },
      {
        titleTr: "Altyapı, Profiller ve Yedekleme Araçları",
        titleEn: "Framework Setup, Profiles & Backup Tools",
        descTr:
          "Otomatik BepInEx 6 IL2CPP kurulumu, mod profilleri, save yedekleme ve oyun içi hata bildirim sistemi kullanıma sunuldu.",
        descEn:
          "Introduced automatic BepInEx 6 IL2CPP setup, mod profiles, save backups, and the in-app feedback system.",
      },
    ],
  },
];
