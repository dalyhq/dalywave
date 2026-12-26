#!/bin/bash
# Сборка для App Store и TestFlight: архив, подпись и, если попросить, загрузка в App Store Connect.
#   testflight.sh        — iPhone и iPad (вместе с часами, виджетами и Siri)
#   testflight.sh tv     — Apple TV: та же запись DalyWave, платформа tvOS
#   UPLOAD=1 testflight.sh — ещё и загрузить; без этого подписанный файл остаётся в build-store/<сборка>
# Ключ API (роль Admin: сборка сама выпускает сертификат и профили) — ~/.appstoreconnect, его Key ID
# и Issuer ID — в ~/.appstoreconnect/dalywave.env. В репозиторий ничего из этого не идёт.
# Номер сборки — дата и время: растёт с каждой загрузкой, файлы проекта не меняются.
set -euo pipefail
cd "$(dirname "$0")/.."
source "$HOME/.appstoreconnect/dalywave.env"
KEY="$HOME/.appstoreconnect/private_keys/AuthKey_${ASC_KEY_ID:?}.p8"
AUTH=(-allowProvisioningUpdates -authenticationKeyPath "$KEY" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "${ASC_ISSUER_ID:?}")

case "${1:-ios}" in
  ios) SCHEME=DalyWave-iOS; PLATFORM=iOS; SIGN=() ;;
  # Apple TV в команде нет — профиль разработки не выпустить. Архив собирается без подписи, права ставит
  # временная подпись, а подписывает экспорт: профиль App Store устройств не требует
  tv) SCHEME=DalyWave-TV; PLATFORM=tvOS; SIGN=(CODE_SIGNING_ALLOWED=NO) ;;
  *) echo "платформа: ios или tv"; exit 1 ;;
esac
DESTINATION=$([ -n "${UPLOAD:-}" ] && echo upload || echo export)
BUILD="${BUILD_NUMBER:-$(date +%Y%m%d%H%M)}"
OUT="build-store/$BUILD-$PLATFORM"
mkdir -p "$OUT"

xcodegen -q
echo "$PLATFORM, сборка $BUILD: архив"
xcodebuild -project DalyWave.xcodeproj -scheme "$SCHEME" -configuration Release -destination "generic/platform=$PLATFORM" \
  -archivePath "$OUT/DalyWave.xcarchive" -derivedDataPath build-device -jobs "${JOBS:-6}" \
  CURRENT_PROJECT_VERSION="$BUILD" ${SIGN[@]+"${SIGN[@]}"} "${AUTH[@]}" archive > "$OUT/archive.log" 2>&1 \
  || { grep -E "error:" "$OUT/archive.log" | sort -u | head -20; exit 1; }
if [ "$PLATFORM" = tvOS ]; then
  APP=$(ls -d "$OUT"/DalyWave.xcarchive/Products/Applications/*.app)
  codesign -f -s - --entitlements Support/Group.entitlements "$APP"/PlugIns/*.appex
  codesign -f -s - --entitlements Support/DalyWaveTV.entitlements "$APP"
fi

cat > "$OUT/ExportOptions.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>$DESTINATION</string>
  <key>teamID</key><string>Y5KR5JPCRG</string>
  <key>signingStyle</key><string>automatic</string>
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>uploadSymbols</key><true/>
</dict>
</plist>
EOF
echo "$PLATFORM, сборка $BUILD: подпись"
xcodebuild -exportArchive -archivePath "$OUT/DalyWave.xcarchive" -exportPath "$OUT" -exportOptionsPlist "$OUT/ExportOptions.plist" "${AUTH[@]}" \
  > "$OUT/export.log" 2>&1 || { grep -E "error:" "$OUT/export.log" | sort -u | head -20; exit 1; }
if [ "$DESTINATION" = upload ]; then echo "Загружено: сборка $BUILD ($PLATFORM) появится в App Store Connect через 10–30 минут"; else echo "Готово: apps/apple/$OUT (не загружено)"; fi
