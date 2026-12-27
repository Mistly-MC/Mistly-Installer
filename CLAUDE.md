# Mistly Installer

L'installateur de Mistly Launcher pour Windows (`Mistly-Setup.exe`), macOS (`Mistly Setup.app`) et Linux (`Mistly-Setup`), en Rust avec une fenêtre Slint (rendu logiciel). Repo : Mistly-MC/Mistly-Installer. Le launcher est dans Mistly-MC/Mistly-Launcher (il a son propre `CLAUDE.md`).

Il ne contient pas le launcher : langue, puis canal (Release / Bêta / Dev build, versions lues sur `https://mistly.cc/api/launcher/channels` de Mistly-Web), puis dossier et raccourcis, puis un récapitulatif avec les conditions et le bouton Installer ; il télécharge l'archive du canal (zip Windows, tar.gz Linux ou macOS), vérifie `.sha256` et `.minisig`, écrit la langue et le canal dans `reglages.json` du launcher. Il installe, met à jour, répare et désinstalle (en gardant ou non les données). Il se met aussi à jour lui-même (`src/auto_maj.rs`) : au démarrage, il demande à GitHub la dernière release de Mistly-Installer ; si elle est plus récente, un bouton de la barre du haut la télécharge (vérifiée par son `.sha256`), remplace l’exe et le relance. En développement, seulement avec `MISTLY_SETUP_FAUSSE_VERSION=<version>`.

## Compiler

```bash
cargo run              # ouvrir l'installateur
cargo test             # tests hors ligne (doivent passer avant chaque commit)
cargo build --release  # target/release/Mistly-Setup.exe (Mistly-Setup sous Linux)
HOME=$(mktemp -d) cargo test -- --ignored --nocapture   # Linux : vraie installation, avec Internet
```

- CI (`.github/workflows/ci.yml`) à chaque push et PR, sous Windows, Linux et macOS : `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Release : pousser un tag `x.y.z` (sans `v`, égal à `version` de `Cargo.toml`), ou le bouton « Run workflow » du workflow Release sur `main`. Elle publie `Mistly-Setup-x.y.z.exe` et `Mistly-Setup.exe` (nom fixe), les mêmes en `.msi` (`Mistly-Setup-x.y.z.msi`, `Mistly-Setup.msi` : WiX 5 depuis `msi/Mistly-Setup.wxs` ; le paquet pose `Mistly-Setup.exe` dans `%LOCALAPPDATA%\Programs\Mistly-Setup` puis l'ouvre, hors `/qn`), puis, compilés sous Ubuntu 22.04, `Mistly-Setup-x.y.z-linux-x86_64.tar.gz` et `Mistly-Setup-linux-x86_64.tar.gz`, et, compilés sur un Mac par `scripts/build-macos.sh`, `Mistly-Setup-x.y.z-macos-universal.dmg` et `Mistly-Setup-macos-universal.dmg` (avec un `.tar.gz` de chacun, que prend la mise à jour de l'installateur). Toujours demander avant de publier : le site propose l'installateur aux joueurs.

## Ce qui ne doit pas changer

- `CLE` dans `src/installation.rs` : l'AppId de l'ancien installateur Inno Setup. L'entrée d'« Applications installées » garde cette clé, c'est ainsi que les anciennes installations sont reconnues.
- `UpgradeCode` dans `msi/Mistly-Setup.wxs` : c'est lui qui fait remplacer l'ancien `.msi` par le nouveau.
- `CLE_PUBLIQUE` dans `src/telechargement.rs` : la même que `app_info::CLE_PUBLIQUE_MAJ` du launcher. Si le launcher change de clé, la changer ici aussi.
- La structure installée (`<dossier>\Misty-<version>\Misty.exe`, le lanceur fixe `<dossier>\Misty.exe`, `%LOCALAPPDATA%\Misty` ; Linux : `~/.local/share/Mistly-Launcher/Misty-<version>/Misty`, `~/.local/share/Mistly-Launcher/Misty`, `~/.local/share/Misty`, et `mistly.desktop` dans `~/.local/share/applications`) : c'est celle que la mise à jour automatique du launcher attend. Les noms « Misty » restent (exe, dossiers, AppId, licence) ; le nom affiché est « Mistly Launcher ».

- macOS : `Mistly Launcher.app` (exe `Contents/MacOS/Misty`, identifiant `cc.mistly.launcher`) dans `/Applications`, ou `~/Applications` sans droit d'écriture ; données dans `~/Library/Application Support/Mistly` (`src/application.rs`). Le contenu de l'application n'est jamais modifié : sa signature porte dessus. Pas de certificat Apple : signature « ad hoc ».

## Conventions

- **Identifiants et commentaires en français**, comme le launcher.
- Chaque fichier source (`.rs`, `.slint`) commence par l'en-tête ASCII Mistly : le garder, et le copier dans un nouveau fichier.
- Textes : jamais en dur. Les clés `Setup_*` (et `_nom`) sont dans `lang/*.json`, 15 langues (en, fr, es, it, pt, ru, de, nl, pl, tr, uk, ko, id, zh, ja) : ajouter chaque nouvelle clé dans **les 15 fichiers**.
- Polices (Geist, Silkscreen) et icônes dans `assets/` : copies de celles du launcher.

## Commits et branches

- Pour un changement : une branche temporaire, une PR vers `main`, puis supprimer la branche après le merge. Toujours demander avant de pousser sur `main`.
- Message : sujet en anglais à l'impératif, sans point final, corps optionnel qui explique pourquoi. Terminer par `Co-Authored-By: Claude <noreply@anthropic.com>` quand Claude a écrit le changement.
- Licence : Misty License 1.0 (`LICENSE.txt`, la même que le launcher : vente interdite).
