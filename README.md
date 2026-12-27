<div align="center">

<img src="https://mistly.cc/assets/icone.png" alt="Mistly" width="110" />

# Mistly Installer

**Installs Mistly Launcher, light as the mist.**

The installer of [Mistly Launcher](https://github.com/Mistly-MC/Mistly-Launcher) for Windows (`Mistly-Setup.exe`, also as `.msi`), macOS (`Mistly Setup.app`) and Linux (`Mistly-Setup`), written in Rust with a [Slint](https://slint.dev) window.

[![Website](https://img.shields.io/badge/website-mistly.cc-8ab4f8?style=flat-square)](https://mistly.cc/)
[![Version](https://img.shields.io/github/v/release/Mistly-MC/Mistly-Installer?label=version&style=flat-square)](https://github.com/Mistly-MC/Mistly-Installer/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mistly-MC/Mistly-Installer/total?style=flat-square)](https://github.com/Mistly-MC/Mistly-Installer/releases)
[![Rust](https://img.shields.io/badge/written%20in-Rust-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Slint](https://img.shields.io/badge/UI-Slint-2379F4?style=flat-square)](https://slint.dev)
[![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square&logo=windows)](https://mistly.cc/#download)
[![macOS](https://img.shields.io/badge/macOS-11%2B-000000?style=flat-square&logo=apple)](https://mistly.cc/#download)
[![Linux](https://img.shields.io/badge/Linux-x86__64-FCC624?style=flat-square&logo=linux&logoColor=black)](https://mistly.cc/#download)
[![Discord](https://img.shields.io/badge/Discord-join-5865F2?style=flat-square&logo=discord&logoColor=white)](https://discord.mistly.cc)
[![License](https://img.shields.io/badge/license-Misty%20(no%20resale)-blue?style=flat-square)](LICENSE.txt)

[**Download**](https://mistly.cc/#download) · [**Docs**](https://mistly.cc/docs) · [**Releases**](https://github.com/Mistly-MC/Mistly-Installer/releases) · [**Discord**](https://discord.mistly.cc) · [**Contact**](mailto:hi@mistly.cc) · [**Launcher**](https://github.com/Mistly-MC/Mistly-Launcher)

**Live status**

[![Status](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FMistly-MC%2FMistly-Status%2Fmain%2Fbadges/status.json&style=flat-square)](https://mistly-mc.github.io/Mistly-Status)
[![Website](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FMistly-MC%2FMistly-Status%2Fmain%2Fbadges/website.json&style=flat-square)](https://mistly-mc.github.io/Mistly-Status/history/website)
[![Launcher updates](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FMistly-MC%2FMistly-Status%2Fmain%2Fbadges/launcher-updates.json&style=flat-square)](https://mistly-mc.github.io/Mistly-Status/history/launcher-updates)

</div>

It does not contain the launcher. It asks for the language, the channel (Release, Beta or Dev build, read from `https://mistly.cc/api/launcher/channels`), the folder and the shortcuts, shows a recap of these choices, then downloads the archive of that channel (Windows zip, macOS or Linux tar.gz), checks its `.sha256` and `.minisig`, and installs it. It also updates, repairs and uninstalls (keeping the data or not). One installer therefore installs every launcher version, past or future.

```bash
cargo run            # open the installer
cargo test           # offline tests
cargo build --release   # target/release/Mistly-Setup.exe
```

Releases: push a tag `x.y.z` equal to `version` in `Cargo.toml`, or use "Run workflow" on the Release workflow. Each release has `Mistly-Setup-x.y.z.exe` and `Mistly-Setup.exe`, the same as `.msi` packages (built with WiX 5 from `msi/Mistly-Setup.wxs`: it puts `Mistly-Setup.exe` in `%LOCALAPPDATA%\Programs\Mistly-Setup` and opens it), plus `Mistly-Setup-x.y.z-linux-x86_64.tar.gz` and `Mistly-Setup-linux-x86_64.tar.gz`, and `Mistly-Setup-x.y.z-macos-universal.dmg` and `Mistly-Setup-macos-universal.dmg` (built on a Mac by `scripts/build-macos.sh`, with a `.tar.gz` of each for the installer's own updates).

On macOS 11 or later (Apple silicon and Intel), open `Mistly-Setup-macos-universal.dmg`, then Mistly Setup: it puts `Mistly Launcher.app` in Applications, and the data stays in `~/Library/Application Support/Mistly`. Open the installer again to repair or uninstall. The app has no Apple certificate yet, so the first time macOS blocks it: allow it in System Settings → Privacy & Security → Open Anyway. The launcher it installs opens without this step.

On Linux the launcher goes to `~/.local/share/Mistly-Launcher`, with an entry in the applications menu (and on the desktop if chosen):

```bash
curl -L https://github.com/Mistly-MC/Mistly-Installer/releases/latest/download/Mistly-Setup-linux-x86_64.tar.gz | tar xz && ./Mistly-Setup
```

License: Misty License 1.0 (`LICENSE.txt`): free to use, modify and share, not to sell.
