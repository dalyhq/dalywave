#!/bin/bash
# Нативная DalyWave.app для Mac с загрузчиком и заставкой внутри, подпись Developer ID, образ диска и — с
# UPDATE=1 — архив автообновления. Папки и имена те же, что у прежней сборки: выпускает их тот же
# apps/shell/scripts/release.ts --bundle apps/apple/dist/bundle. Сам этот скрипт ничего не публикует.
# NOTARIZE=1 — проверка у Apple (без неё скачанное приложение не открывается двойным нажатием): приложение и
# образ отправляются notarytool, билеты прикрепляются. Ключ — тот же, что у testflight.sh.
#
#   apps/apple/scripts/mac-app.sh [arm64|x86_64]     загрузчик — SIDECAR=<папка> (services/fetcher/dist/sidecar)
set -euo pipefail
cd "$(dirname "$0")/.."
arch="${1:-$(uname -m)}"
triple="${arch/arm64/aarch64}-apple-darwin"
sidecar="${SIDECAR:-../../services/fetcher/dist/sidecar}"
out="$PWD/dist/bundle"
app="$out/macos/DalyWave.app"
[ -x "$sidecar/dalywave-fetcher-$triple" ] || { echo "Нет загрузчика под $triple в $sidecar: make sidecar"; exit 1; }
id="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n1)}"
[ -n "$id" ] || { echo "Нет сертификата Developer ID Application"; exit 1; }

xcodegen -q
xcodebuild -project DalyWave.xcodeproj -scheme DalyWave-macOS -configuration Release -destination "generic/platform=macOS" \
  -derivedDataPath build -jobs "${JOBS:-6}" -quiet ARCHS="$arch" CODE_SIGNING_ALLOWED=NO build

rm -rf "$out"
mkdir -p "$out/macos" "$out/dmg"
ditto "build/Build/Products/Release/DalyWave.app" "$app"
sign() { codesign --force --options runtime --timestamp --sign "$id" "$@"; }

# Загрузчик и его программы — рядом с приложением: ядро ищет deno, ffmpeg и fpcalc возле него
for name in deno ffmpeg ffprobe fpcalc dalywave-fetcher; do
  cp "$sidecar/$name-$triple" "$app/Contents/MacOS/$name"
  sign --entitlements ../shell/entitlements.plist "$app/Contents/MacOS/$name"
done
ditto "$sidecar/resources/bgutil-server" "$app/Contents/Resources/bgutil-server"
# canvas сервера токенов — чужая сборка с временной подписью: нотаризация требует своей у каждой библиотеки
find "$app/Contents/Resources/bgutil-server" -type f \( -name '*.node' -o -name '*.dylib' \) -print0 |
  while IFS= read -r -d '' lib; do sign "$lib"; done
APPLE_SIGNING_IDENTITY="$id" bash ../shell/saver/build.sh "$app/Contents/Resources"
sign --entitlements Support/DalyWaveMac.entitlements "$app"
codesign --verify --deep --strict "$app"

notarize() { # файл для Apple, к чему прикрепить билет
  # shellcheck source=/dev/null
  . "$HOME/.appstoreconnect/dalywave.env"
  local answer
  answer="$(xcrun notarytool submit "$1" --key "$HOME/.appstoreconnect/private_keys/AuthKey_$ASC_KEY_ID.p8" \
    --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID" --wait --timeout 60m --output-format json)"
  [ "$(plutil -extract status raw - <<<"$answer")" = Accepted ] || { echo "Нотаризация не прошла: $answer"; exit 1; }
  xcrun stapler staple -q "$2"
}
if [ "${NOTARIZE:-}" = 1 ]; then
  ditto -c -k --keepParent "$app" "$out/macos/notarize.zip"
  notarize "$out/macos/notarize.zip" "$app"
  rm "$out/macos/notarize.zip"
fi

version="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Contents/Info.plist")"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/DalyWave.app"
ln -s /Applications "$stage/Applications"
dmg="$out/dmg/DalyWave_${version}_${triple%%-*}.dmg"
hdiutil create -quiet -volname DalyWave -srcfolder "$stage" -format UDZO "$dmg"
sign "$dmg"
if [ "${NOTARIZE:-}" = 1 ]; then
  notarize "$dmg" "$dmg"
  spctl --assess --type execute "$app"
  spctl --assess --type open --context context:primary-signature "$dmg"
fi

if [ "${UPDATE:-}" = 1 ]; then
  key="${UPDATER_KEY:-$HOME/.tauri/dalywave-updater.key}"
  COPYFILE_DISABLE=1 tar -czf "$app.tar.gz" -C "$out/macos" DalyWave.app
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -s dalywave-updater-key -a "$USER" -w)" \
    cargo tauri signer sign --private-key-path "$key" --app-version "$version" "$app.tar.gz" >/dev/null
fi
echo "DalyWave $version ($arch): $app"
echo "$dmg"
