# Mistly Installer

The installer of [Mistly Launcher](https://github.com/Mistly-MC/Mistly-Launcher) for Windows (`Mistly-Setup.exe`) and Linux (`Mistly-Setup`), written in Rust with a Slint window.

It does not contain the launcher. It asks for the language, the channel (Release, Beta or Dev build, read from `https://mistly.cc/api/launcher/channels`), the folder and the shortcuts, then downloads the archive of that channel (Windows zip or Linux tar.gz), checks its `.sha256` and `.minisig`, and installs it. It also updates, repairs and uninstalls (keeping the data or not). One installer therefore installs every launcher version, past or future.

```bash
cargo run            # open the installer
cargo test           # offline tests
cargo build --release   # target/release/Mistly-Setup.exe
```

Releases: push a tag `x.y.z` equal to `version` in `Cargo.toml`, or use "Run workflow" on the Release workflow. Each release has `Mistly-Setup-x.y.z.exe` and `Mistly-Setup.exe`, the same as `.msi` packages (built with WiX 5 from `msi/Mistly-Setup.wxs`: it puts `Mistly-Setup.exe` in `%LOCALAPPDATA%\Programs\Mistly-Setup` and opens it), plus `Mistly-Setup-x.y.z-linux-x86_64.tar.gz` and `Mistly-Setup-linux-x86_64.tar.gz`.

On Linux the launcher goes to `~/.local/share/Mistly-Launcher`, with an entry in the applications menu (and on the desktop if chosen):

```bash
curl -L https://github.com/Mistly-MC/Mistly-Installer/releases/latest/download/Mistly-Setup-linux-x86_64.tar.gz | tar xz && ./Mistly-Setup
```

License: Misty License 1.0 (`LICENSE.txt`): free to use, modify and share, not to sell.
