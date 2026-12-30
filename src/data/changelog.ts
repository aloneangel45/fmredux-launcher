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
    version: "0.1.14",
    date: "2026-12-30",
    headlineTr: "Anlık Mod Geçişleri, VFS Yarış Koruması, Güvenlik Sıkılaştırması & Hız Optimizasyonu",
    headlineEn: "Instant Mod Toggles, VFS Race Protection, Security Hardening & Speed Optimization",
    items: [
      {
        titleTr: "Gecikmesiz (0 ms) Mod Tikleri & Seri VFS Kilidi",
        titleEn: "Zero-Lag (0 ms) Mod Toggles & Serialized VFS Lock",
        descTr:
          "Her mod aç/kapa işleminde tüm diskleri ve harici grafik klasörlerini baştan tarayan darboğaz önbelleğe alındı; arayüz switchleri anında tepki verirken hızlı art arda tıklamalarda durum kaybını önleyen seri VFS kilidi eklendi.",
        descEn:
          "Cached heavy environment/external-mod rescans so toggles return in milliseconds, added instant optimistic switch feedback, and serialized VFS state mutations to eliminate rapid-click race conditions.",
      },
      {
        titleTr: "Güvenlik, Lisans & Çakışma Korumaları",
        titleEn: "Security, Licensing & Conflict Guards",
        descTr:
          "Özel sipariş .pak dosyaları için .fmredux.lic VFS eşleştirmesi eklendi, Türkçe ve İngilizce Spiker modları otomatik tekli seçim (mutual exclusion) korumasına alındı, SSRF özel IP engeli ve güncelleme kaynağı doğrulaması sıkılaştırıldı, telemetride FMRX kod / Ed25519 imza maskelemesi eklendi.",
        descEn:
          "Added automatic .fmredux.lic VFS deployment beside custom order .pak overlays, mutual exclusion between Turkish & English commentary, SSRF private-IP blocking, strict self-update origin validation, and telemetry redaction for FMRX codes and Ed25519 signatures.",
      },
      {
        titleTr: "Daha Hızlı Açılış & Mağaza Bağlantı Düzeltmeleri",
        titleEn: "Faster Startup & Store Link Fixes",
        descTr:
          "İkincil sekmeler ve modallar tembel yüklemeye (code-splitting) alındı; yönlendirme yapan eski bağlantılar doğrudan aktif Shopier / Patreon mağaza sayfalarına bağlandı ve süresi biten Shopier hatırlatıcısına doğrudan 'Kod Gir' butonu eklendi.",
        descEn:
          "Code-split secondary tabs and modals for faster startup, pointed redirecting store links directly to live Shopier / Patreon pages, and added a direct Redeem Code button to the expired Shopier reminder banner.",
      },
    ],
  },
  {
    version: "0.1.13",
    date: "2026-12-30",
    headlineTr: "BepInEx %100 İndirme Çubuğu Donma Düzeltmesi",
    headlineEn: "BepInEx 100% Progress Bar Freeze Fix",
    items: [
      {
        titleTr: "BepInEx Kurulumu Sonrası İndirme Barı Otomatik Temizleme",
        titleEn: "Automatic Progress Cleanup After BepInEx Installation",
        descTr:
          "Ayarlar veya Sağlık Doktoru üzerinden BepInEx 6 kurulduğunda kurulum bitse bile İndirmeler ekranında %100'de asılı kalan bepinex.core barı düzeltildi. Artık ZIP çıkarılırken 'Kuruluyor' aşaması görünür ve işlem bitince (veya hata alsa bile) bar anında temizlenir.",
        descEn:
          "Fixed the bepinex.core progress bar staying stuck at 100% in Downloads when installing BepInEx 6 from Settings or Health Doctor. Extraction now shows the Installing stage and automatically clears on completion or error.",
      },
      {
        titleTr: "İndirme Kartı İyileştirmesi",
        titleEn: "Download Card Polish",
        descTr:
          "İndirmeler ekranında ham bepinex.core etiketi yerine 'BepInEx 6 IL2CPP Altyapısı' gösterilir ve BepInEx / Launcher indirmelerinde işlevsiz Duraklat / İptal butonları gizlenir.",
        descEn:
          "Displays 'BepInEx 6 IL2CPP Framework' instead of raw bepinex.core and hides non-applicable Pause / Cancel buttons for BepInEx and Launcher transfers.",
      },
    ],
  },
  {
    version: "0.1.12",
    date: "2026-12-29",
    headlineTr: "Tüm Yeni Modlar İçin Hızlı Kontroller, Atmosfer CFG Düzeltmesi & Club HUD Desteği",
    headlineEn: "Quick Controls for All New Mods, Atmosphere CFG Path Fix & Club HUD Support",
    items: [
      {
        titleTr: "3D Stadyum, Atmosfer, Spiker v7, Pitch & Club HUD Hızlı Kontrol Kartları",
        titleEn: "Quick Control Cards for 3D Stadiums, Atmosphere, Commentary v7, Pitch & Club HUD",
        descTr:
          "3D Stadyumlar (LOD kalite, yarışma teması, 60–144 FPS kilidi, koreografi/LED), Süper Lig Atmosfer (ana ses profili, İstiklal Marşı, giriş 30s tam maç, F3 mikser), Spiker v7 (yayın temposu, TR/EN dil, altyazı gizleme), Real Pitch & Weather (Ctrl+F4 dahil kısayollar) ve Club HUD için tek tık hızlı kontroller eklendi.",
        descEn:
          "Added one-click quick controls for 3D Stadiums (LOD quality, competition theme, 60–144 FPS cap, choreo/LED), Süper Lig Atmosphere (master volume profile, National Anthem, 30s full-match intro, F3 mixer), Commentary v7 (tempo, language, subtitle hider), Real Pitch & Weather (including Ctrl+F4), and Club HUD.",
      },
      {
        titleTr: "Süper Lig Atmosfer & Spiker .cfg Yol Düzeltmesi + Club HUD Katalog Desteği",
        titleEn: "Süper Lig Atmosphere & Commentary .cfg Path Fix + Club HUD Catalog Support",
        descTr:
          "Süper Lig Atmosfer ön-kurulu .cfg yolu gerçek tr.fm27.superligatmosfer.cfg dosyasına bağlandı, Real Pitch & Weather JSON ayarları için sahte .cfg oluşturma kaldırıldı, Club HUD yerleşik katalog ve slug eşleşmesine eklendi.",
        descEn:
          "Fixed Süper Lig Atmosphere's preinstalled config path to tr.fm27.superligatmosfer.cfg, removed unused .cfg scaffolding for Real Pitch & Weather's JSON config, and registered Club HUD across the built-in catalog and slug resolver.",
      },
    ],
  },
  {
    version: "0.1.11",
    date: "2026-12-29",
    headlineTr: "Modüler Süper Lig Skorbord Desteği, Hızlı Yayın Kontrolleri & Bağımlılık Koruması",
    headlineEn: "Modular Süper Lig Scoreboard Support, Quick Broadcast Controls & Dependency Guard",
    items: [
      {
        titleTr: "Modüler Süper Lig Skorbord (V0–V10) & TV Yayın Hızlı Kontrolleri",
        titleEn: "Modular Süper Lig Scoreboard (V0–V10) & Broadcast Quick Controls",
        descTr:
          "Yeni fmredux.modular-scoreboard eklentisi için katalog, slug eşleşmesi, ön-kurulu mod algılama, V0–V10 yerleşim seçici, ölçek ayarları ve 5 canlı modül anahtarı eklendi. TV Yayın Paketi sayfasına 8 turnuva teması, sağ üst kanal logosu ve diğer sahalardan canlı gol haberleri kontrolleri getirildi.",
        descEn:
          "Added catalog entry, slug mapping, preinstalled detection, V0–V10 layout preset selector, scale presets, and 5 live module toggles for fmredux.modular-scoreboard. Upgraded Broadcast UI overview with 8-tournament theme selector, top-right channel bug picker, and live other-match goal alert toggles.",
      },
      {
        titleTr: "Zorunlu Mod Bağımlılığı & Sağlık Doktoru Kontrolü",
        titleEn: "Hard Mod Dependency Handling & Health Doctor Check",
        descTr:
          "Bir eklenti aktif edildiğinde kurulu bağımlı modlar otomatik açılır; bağımlı olunan mod kapatıldığında bağlı eklentiler güvenle devre dışı bırakılır. Sağlık Doktoru ve mod sayfası eksik veya eski sürüm köprülerini (ör. TV Yayın Paketi >= 5.4.0-beta.6) uyarıp tek tık yönlendirme sunar.",
        descEn:
          "Enabling an add-on auto-enables installed required dependencies, and disabling a required mod safely disables its dependents. Health Doctor and mod detail pages warn on missing or outdated bridge versions with one-click navigation.",
      },
      {
        titleTr: "Güncel F1–F10 Oyun İçi Kısayol Rehberi & CFG Varsayılanları",
        titleEn: "Updated F1–F10 In-Game Hotkeys Guide & CFG Defaults",
        descTr:
          "Oyun içi kısayollar penceresi tüm aktif modlarla (3D Stadyum F1, Çim & Hava F2/Shift+F2/F4, Atmosfer F3, TV Yayın F6–F8/Ctrl+F7/F8, Modüler Skorbord Ctrl+F9/Ctrl+Shift+F9, Spiker F9/0, Club HUD F10) güncellendi. Tüm yeni .cfg anahtarları için TR/EN etiketler ve kesin varsayılanlar eklendi.",
        descEn:
          "Updated the in-game hotkeys modal with all active mod shortcuts (F1–F10, Shift+F2, F4, Ctrl+F7/F8, Ctrl+F9, Ctrl+Shift+F9, 0) plus polished TR/EN .cfg labels and exact Plugin.cs defaults.",
      },
    ],
  },
  {
    version: "0.1.10",
    date: "2026-12-27",
    headlineTr: "Cihaz Lisansı (.fmredux.lic) Ed25519 Doğrulama Düzeltmesi & Arka Plan Otomatik Yenileme",
    headlineEn: "Device License (.fmredux.lic) Ed25519 Verification Fix & Automatic Background Refresh",
    items: [
      {
        titleTr: "Alfabetik Kanonik Ed25519 Doğrulama & Otomatik Arka Plan Yenileme",
        titleEn: "Alphabetical Canonical Ed25519 Verification & Automatic Background Refresh",
        descTr:
          "Sunucu imzalı .fmredux.lic dosyaları için alfabetik kanonik JSON Ed25519 imza doğrulaması eklendi. Steam'den direkt oyuna giren kullanıcılar için Launcher açılışında, oturum/abonelik yenilemesinde ve mod aktifleştirmede lisanslar 3 gün önceden arka planda otomatik yenilenir.",
        descEn:
          "Added alphabetical canonical JSON Ed25519 verification for server-signed .fmredux.lic files. Licenses now refresh automatically in the background (3 days before expiry) on launch, login, subscription refresh, and mod enable so direct Steam launches stay licensed.",
      },
      {
        titleTr: "Özel Stadyum Eşleştirme Hızlı Seçim & Paket Koruması",
        titleEn: "Stadium Mapping Quick-Fill & Package Identity Guard",
        descTr:
          "Stadyum Eşleştirme ekranına son maçtan okunan Ev Sahibi ClubID ve StadiumID için tek tık hızlı seçim çubuğu eklendi. Ayrıca güncelleme sırasında yanlış paket kimliği eşleşmeleri engellenir.",
        descEn:
          "Added one-click quick-fill buttons for the last match's Home ClubID and StadiumID inside Stadium Mapping, plus strict package manifest ID validation during updates.",
      },
    ],
  },
  {
    version: "0.1.9",
    date: "2026-12-27",
    headlineTr: "Özel Stadyum Eşleştirme (Hot-Reload) & Harici Mod Öncelik Seçici",
    headlineEn: "Custom Stadium Mapping (Hot-Reload) & External Mod Priority Selector",
    items: [
      {
        titleTr: "Özel Stadyum Eşleştirme (custom_mappings.json)",
        titleEn: "Custom Stadium Mapping (custom_mappings.json)",
        descTr:
          "FMRedux Süper Lig 3D Stadyum detayında ClubID/StadiumID eşleştirme, devre dışı kulüpler ve 4 stadyum (kadikoy, rams_park, tupras, papara_park) anahtarları oyunu kapatmadan atomik (UTF-8, BOMsuz) kaydedilir.",
        descEn:
          "Added ClubID/StadiumID mapping, disabled clubs, and per-venue toggles (kadikoy, rams_park, tupras, papara_park) inside the 3D Stadiums page with atomic UTF-8 hot-reload writes.",
      },
      {
        titleTr: "Tigrotto / BassyBoy Harici Mod Öncelik Anahtarı",
        titleEn: "Tigrotto / BassyBoy External Mod Priority Toggle",
        descTr:
          "tr.fmredux.stadiums.cfg içindeki [Compatibility] ExternalStadiumPriority ayarı (Önce FMRedux / Önce Harici Mod) doğrudan arayüzden tek tıkla değiştirilebilir.",
        descEn:
          "Switch [Compatibility] ExternalStadiumPriority in tr.fmredux.stadiums.cfg between FMReduxFirst and ExternalFirst in one click.",
      },
    ],
  },
  {
    version: "0.1.8",
    date: "2026-12-27",
    headlineTr: "V2 Korumalı İndirme Düzeltmesi, Sınırsız Tam Hız, Tam Ekran Mağaza & Güncelleyici Zırhı",
    headlineEn: "V2 Protected Download Fix, Uncapped Full Speed, Full-Page Store & Updater Armor",
    items: [
      {
        titleTr: "V2 Korumalı Bilet İndirme (HTTP 401 Düzeltmesi) & Sınırsız Tam Hız",
        titleEn: "V2 Protected Ticket Download (HTTP 401 Fix) & Uncapped Full Speed",
        descTr:
          "2 MB/s hız sınırı kaldırıldı; tüm modlar tam hızda iner. Beta ve erken erişim modlarının yeni fmredux.com bilet bağlantıları oturumla otomatik çözülür, R2 bağlantı süresi dolsa bile indirme kaldığı yerden devam eder.",
        descEn:
          "Removed the 2 MB/s speed cap so every mod downloads at full speed. Authenticated beta and early-access ticket links now resolve automatically and refresh expired R2 links without losing progress.",
      },
      {
        titleTr: "Mod Silinmesini Engelleyen Kayıt Defteri Korumalı Güncelleyici",
        titleEn: "Registry-Protected Updater Preserving Your Mod Library",
        descTr:
          "Eski sürümlerden güncellerken kayıt defteri kilitlenerek eski kaldırıcının FMReduxLibrary klasörünü silmesi tamamen engellendi; kurulum sonrası /P /UPDATE /R ile otomatik yeniden açılır.",
        descEn:
          "Upgrades from older versions now shield the uninstall entry so legacy uninstallers can never wipe FMReduxLibrary, relaunching automatically via /P /UPDATE /R.",
      },
      {
        titleTr: "Tam Ekran Mağaza & 1 PC Cihaz Lisansı (.fmredux.lic)",
        titleEn: "Full-Page Store & 1-PC Device License (.fmredux.lic)",
        descTr:
          "Ülke ve dile göre Shopier (TL) veya Patreon (USD) açan tam ekran Mağaza, 28 günlük erken erişim takvimi, otomatik .fmredux.lic kurulumu/yenileme ve Sağlık Doktoru lisans kontrolü eklendi.",
        descEn:
          "Added the full-page Store switching automatically between Shopier (TRY) and Patreon (USD), the 28-day early-access schedule, automatic .fmredux.lic sync/refresh, and Health Doctor license checks.",
      },
      {
        titleTr: "Katalog & Başlangıç İyileştirmeleri",
        titleEn: "Catalog & Startup Improvements",
        descTr:
          "FM24 Klasik Tema paketi tek kart altında birleştirildi (fm24-skin-pack) ve açılışta siyah komut penceresi çıkaran reg.exe çağrıları yerel kayıt defteri okumasıyla değiştirildi.",
        descEn:
          "Merged FM24 Classic Skin into a single catalog card (fm24-skin-pack) and replaced startup reg.exe subprocesses with native registry reads for zero flashing console windows.",
      },
    ],
  },
  {
    version: "0.1.7",
    date: "2026-12-19",
    headlineTr: "İndirme Duraklat/İptal, Sessiz Güncelleme, OneDrive Zırhı ve UI Cilası",
    headlineEn: "Pause/Cancel Downloads, Silent In-Place Updates, OneDrive Resilience & UI Polish",
    items: [
      {
        titleTr: "İndirmeleri Duraklatma (Kaldığı Yerden Devam) ve İptal Etme",
        titleEn: "Resumable Download Pause & Instant Cancel",
        descTr:
          "Kütüphane ve İndirmeler ekranından büyük mod indirmelerini tek tıkla duraklatıp kaldığı bayttan devam ettirebilir veya tamamen iptal edebilirsiniz.",
        descEn:
          "Pause large mod downloads anytime and resume from the exact byte offset, or cancel cleanly from Library and Downloads.",
      },
      {
        titleTr: "Tek Tık Pasif Yerinde Güncelleme (/P /UPDATE)",
        titleEn: "Seamless Passive In-Place Updates (/P /UPDATE)",
        descTr:
          "Otomatik Launcher güncellemeleri artık kurulum sihirbazı sormadan doğrudan üzerine yükselterek tüm mod kütüphanesini korur.",
        descEn:
          "Automatic launcher updates now upgrade passively in-place without prompting to uninstall, preserving your entire mod library.",
      },
      {
        titleTr: "OneDrive Dosya Kilidi Koruması ve 1ms Grafik Bağlama",
        titleEn: "OneDrive File-Lock Retry & 1ms Graphics Junctions",
        descTr:
          "Belgeler klasöründeki OneDrive/antivirüs kilitlerine karşı 5 denemeli otomatik yeniden deneme ve çok dosyalı grafik paketleri için 1ms klasör bağlantısı eklendi.",
        descEn:
          "Added 5x retry with friendly guidance for OneDrive/antivirus file locks and instant 1ms directory junctions for multi-file graphics packs.",
      },
      {
        titleTr: "Resmi Mod Doğrulaması, Menajer Profili ve Arayüz Düzeltmeleri",
        titleEn: "Official Mod Verification, Manager Portrait & UI Fixes",
        descTr:
          "Resmi FMRedux modları doğrulanmış rozetle işaretlendi, Menajer Fotoğrafı sekmesi FMRedux Manager Portrait içine taşındı ve Başlat butonu hizası düzeltildi.",
        descEn:
          "Official FMRedux mods now display verified trust badges, Manager Photo moved to FMRedux Manager Portrait, and split Play button alignment was fixed.",
      },
      {
        titleTr: "Sadeleştirilmiş Ayarlar, Kısayol Rehberi ve Akıcı Arayüz",
        titleEn: "Streamlined Settings, Hotkeys Guide & Non-Blocking UX",
        descTr:
          "Ayarlar 3 net sekmeye sadeleştirildi; Spiker, TV Yayın ve Real Name Fix kontrolleri doğrudan kendi mod sayfalarına alındı, Oyun İçi Kısayollar rehberi eklendi ve yerel dosya inceleme işlemleri arka plana taşındı.",
        descEn:
          "Simplified Settings into 3 crisp tabs, placed Spiker/Broadcast/Real Name Fix controls right inside their mod pages, added the In-Game Hotkeys guide, and moved heavy local inspection off the UI thread.",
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
