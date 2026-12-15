# FMRedux Launcher

Open-source (`MIT`) desktop mod manager, `.fmrpack` graphics unpacker, and virtual file-system (NTFS Junction / Hardlink) launcher for **Football Manager 27, 2024, 2023, and 2022**, built with **Tauri v2 (Rust)** and **React + TypeScript**.

- **Website & Official Downloads:** [https://fmredux.com/indir](https://fmredux.com/indir)
- **X (Updates & Support):** [@aloneangel20_1](https://x.com/aloneangel20_1)
- **License:** [MIT](LICENSE) · [Privacy Policy](PRIVACY.md) · [Code Signing Policy](CODE_SIGNING.md) · [Disclaimer](DISCLAIMER.md)

---

## Key Features

- **Zero-Copy Virtual File System (1ms Toggle & Multi-FM Sharing):** Installs graphics packs once into `FMReduxLibrary` and mounts them across FM27, FM24, FM23, and FM22 via NTFS directory junctions with zero extra disk usage.
- **High-Speed `.fmrpack` Engine & Delta Updates:** Parallel `rayon` WebP-to-PNG8 extraction, atomic `config.xml` merging, and incremental delta patching (`1–25 MB` updates instead of full multi-gigabyte re-downloads).
- **Cryptographic Verification:** Ed25519 manifest signature verification (`fmredux.json`) and strict SHA-256 checksum validation on all downloads and updates, backed by resumable HTTP `Range` (`206 Partial Content`) transfers.
- **BepInEx 6 IL2CPP Management & Diagnostics:** One-click BepInEx runtime setup, `.cfg` schema editor, Graphics & Cache Doctor, and PII-masked diagnostic log export.
- **Running-Game Protection:** Read-only `fm.exe` detection queues file operations safely while Football Manager is open.

---

## Building from Source

### Prerequisites

- **Rust** (stable toolchain, `x86_64-pc-windows-msvc` on Windows)
- **Node.js 22+** and **pnpm 10+**
- Windows WebView2 Runtime (pre-installed on Windows 10/11)

### Commands

```bash
# Install frontend dependencies
pnpm install --frozen-lockfile

# Run Rust unit & integration test suite
cd src-tauri && cargo test && cd ..

# Build production application & NSIS installer
pnpm tauri build
```

---

## Code Signing

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

Official Windows installers are built automatically from this public repository via [GitHub Actions](.github/workflows/release-launcher.yml). See [`CODE_SIGNING.md`](CODE_SIGNING.md) for build provenance, signed artifact scope, and verification details.

---

## Legal Disclaimer

FMRedux Launcher is an independent, community-built open-source tool and is not affiliated with or endorsed by Sports Interactive or SEGA. See [`DISCLAIMER.md`](DISCLAIMER.md) and [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
