# Mistly Installer

The Windows installer of [Mistly Launcher](https://github.com/Mistly-MC/Mistly-Launcher): `Mistly-Setup.exe`, written in Rust with a Slint window.

It does not contain the launcher. It asks for the language, the channel (Release, Beta or Dev build, read from `https://mistly.cc/api/launcher/channels`), the folder and the shortcuts, then downloads the Windows zip of that channel, checks its `.sha256` and `.minisig`, and installs it. It also updates, repairs and uninstalls (keeping the data or not). One installer therefore installs every launcher version, past or future.

```bash
cargo run            # open the installer
cargo test           # offline tests
cargo build --release   # target/release/Mistly-Setup.exe
```

Releases: push a tag `x.y.z` equal to `version` in `Cargo.toml`, or use "Run workflow" on the Release workflow. Each release has `Mistly-Setup-x.y.z.exe` and `Mistly-Setup.exe`.

License: Misty License 1.0 (`LICENSE.txt`): free to use, modify and share, not to sell.
