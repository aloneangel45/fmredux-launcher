# Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Purpose & Build Provenance

All official Windows releases of **FMRedux Launcher** are compiled exclusively from this public, MIT-licensed source repository on GitHub-hosted `windows-latest` runners via [`.github/workflows/release-launcher.yml`](.github/workflows/release-launcher.yml). Local developer builds are never submitted for production signing.

When installed on Windows, signed binaries display **SignPath Foundation** as the verified certificate publisher.

## Scope of Signed Artifacts

Only binaries built directly from source in the official GitHub Actions pipeline are signed:

- `FMReduxLauncher.exe` (Tauri v2 / Rust desktop application binary)
- `FMRedux_Launcher_<version>_x64-setup.exe` (NSIS Windows installer)

Third-party mods, community packages, and external runtime downloads are **not** signed with this certificate.

## Team Roles & Security Controls

- **Committers & Reviewers:** [`@aloneangel45`](https://github.com/aloneangel45)
- **Approvers (Release Signing):** [`@aloneangel45`](https://github.com/aloneangel45)
- Multi-Factor Authentication (MFA / 2FA) is strictly enforced on all GitHub and SignPath accounts with commit or approval permissions.

## Privacy & Program Integrity

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it, as documented in [`PRIVACY.md`](PRIVACY.md).

---

## Kod İmzalama Politikası (Türkçe Özet)

Ücretsiz açık kaynak kod imzalama altyapısı [SignPath.io](https://signpath.io) tarafından sağlanmakta olup sertifika [SignPath Foundation](https://signpath.org) tarafından verilmektedir. Tüm resmi Windows sürümleri yalnızca bu açık kaynak (`MIT`) depodaki koddan GitHub Actions sunucularında otomatik olarak derlenir ve imzalanır.
