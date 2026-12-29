#!/usr/bin/env bash
#  Mistly Launcher · https://mistly.cc
#  Code : https://github.com/Mistly-MC/Mistly-Installer
#  Discord : https://discord.mistly.cc
#  Contact : hi@mistly.cc
#  Misty License 1.0 : free to use, modify and share, not to sell (LICENSE.txt)
#
# Prépare l'installateur macOS, pour les puces Apple et Intel (un seul exe « universel ») :
#   publish/Mistly-Setup-<version>-macos-universal.dmg      à télécharger
#   publish/Mistly-Setup-<version>-macos-universal.tar.gz   mise à jour de l'installateur
#   les mêmes sans la version dans le nom (pour un lien qui ne change jamais), et leurs .sha256
#
# Les deux contiennent « Mistly Setup.app ». La version est lue dans Cargo.toml.
#
# À lancer sur un Mac (macOS 11 ou plus) avec les outils de Xcode (xcode-select --install) et :
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin
#
# Signature : « ad hoc » par défaut (les puces Apple refusent un exe sans aucune signature). Avec un
# certificat « Developer ID Application » dans le trousseau, mettre son nom dans CODESIGN_IDENTITY.
set -euo pipefail

racine="$(cd "$(dirname "$0")/.." && pwd)"
cd "$racine"
version="$(grep -m1 -E '^version = "' Cargo.toml | sed -E 's/^version = "([^"]+)".*/\1/')"
[ -n "$version" ] || { echo "Version introuvable dans Cargo.toml" >&2; exit 1; }
echo "Mistly Setup $version (macOS)"

# macOS 11 : la première version des puces Apple, comme le launcher
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

cible="${CARGO_TARGET_DIR:-target}"
publish="$racine/publish"
nom="Mistly-Setup-$version-macos-universal"
# un dossier de travail neuf à chaque fois : rien à effacer dans publish/
travail="$(mktemp -d)"
trap 'rm -rf "${travail:?}"' EXIT
image="$travail/image"
app="$image/Mistly Setup.app"
mkdir -p "$publish" "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/Mistly-Setup" \
  "$cible/aarch64-apple-darwin/release/Mistly-Setup" \
  "$cible/x86_64-apple-darwin/release/Mistly-Setup"
chmod 755 "$app/Contents/MacOS/Mistly-Setup"
install -m 644 LICENSE.txt "$app/Contents/Resources/LICENSE.txt"

# icône : les tailles attendues par macOS, tirées de icone.png (256 px)
icones="$travail/icone.iconset"
mkdir -p "$icones"
for t in 16 32 128 256; do
  sips -z "$t" "$t" assets/icone.png --out "$icones/icon_${t}x${t}.png" >/dev/null
done
for t in 16 32 128; do
  sips -z "$((t * 2))" "$((t * 2))" assets/icone.png --out "$icones/icon_${t}x${t}@2x.png" >/dev/null
done
iconutil -c icns "$icones" -o "$app/Contents/Resources/Mistly.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Mistly Setup</string>
  <key>CFBundleDisplayName</key><string>Mistly Setup</string>
  <key>CFBundleIdentifier</key><string>cc.mistly.setup</string>
  <key>CFBundleExecutable</key><string>Mistly-Setup</string>
  <key>CFBundleIconFile</key><string>Mistly</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

codesign --force --sign "${CODESIGN_IDENTITY:--}" "$app"
codesign --verify --strict "$app"

# sans les fichiers « ._… » que tar ajoute sur un Mac
COPYFILE_DISABLE=1 tar -C "$image" -czf "$publish/$nom.tar.gz" "Mistly Setup.app"

# Taille donnée, avec de la marge : hdiutil estime parfois trop juste et manque de place (l'image est
# compressée, la marge ne pèse rien). Sans -quiet, qui cacherait aussi la raison d'un échec. macOS
# tient parfois encore le volume provisoire (« Resource busy ») : on réessaie.
taille="$(($(du -sm "$image" | cut -f1) + 100))"
essai=1
until hdiutil create -volname "Mistly Setup" -srcfolder "$image" -size "${taille}m" -fs HFS+ -ov \
  -format UDZO "$publish/$nom.dmg"; do
  [ "$essai" -lt 4 ] || { echo "Image disque impossible après $essai essais" >&2; exit 1; }
  echo "Image disque : essai $essai raté, on recommence dans $((essai * 5)) s" >&2
  sleep "$((essai * 5))"
  essai=$((essai + 1))
done

for ext in dmg tar.gz; do
  cp "$publish/$nom.$ext" "$publish/Mistly-Setup-macos-universal.$ext"
  for f in "$nom" Mistly-Setup-macos-universal; do
    shasum -a 256 "$publish/$f.$ext" | cut -d' ' -f1 > "$publish/$f.$ext.sha256"
  done
done
ls -l "$publish"
