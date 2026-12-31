#!/bin/bash
# Выпуск в Sentry: make release-sentry [VERSION=0.2.0] — после make release, когда «Образы» в Actions
# позеленеют. Карты кода сайта собрал CI (images.yml, стадия maps), таблица имён Android и
# символы Apple лежат на этом Mac. Чего нет, пропускается с предупреждением: ошибки тех сборок придут без имён.
# Ключ — вход программы sentry на этом Mac (sentry auth login): в репозитории и на GitHub его нет.
set -euo pipefail
cd "$(dirname "$0")/../../.."

org=dalynkaa
project=dalywave
version="${VERSION:-$(sed -n '/^\[package\]/,/^\[/s/^version = "\(.*\)"/\1/p' apps/shell/Cargo.toml | head -n1)}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] || { echo "Нужна версия: VERSION=0.2.0"; exit 1; }
name="dalywave@$version"
commit="$(git rev-list -n1 "v$version" 2>/dev/null)" || { echo "Нет тега v$version"; exit 1; }

# Последняя удачная сборка коммита этого выпуска
run_of() { gh run list --workflow "$1" --commit "$commit" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty'; }

run="$(gh run list --workflow images.yml --branch "v$version" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty')"
[ -n "$run" ] || { echo "«Образы» для v$version ещё не собраны"; exit 1; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
gh run download "$run" --pattern 'maps-*' --dir "$work/maps"

sentry release view "$org/$name" >/dev/null 2>&1 || sentry release create "$org/$name" --project "$project"
# Сайт собран отдельно для каждой архитектуры, имена файлов могут различаться
for arch in "$work"/maps/maps-*; do
  sentry sourcemap upload "$org/$project" "$arch" --release "$name" --url-prefix 'app:///' --no-rewrite --wait
done

# Таблица нужна от той сборки, что в выпуске: APK обычно собирает этот Mac, иначе — CI
built=apps/android/app/build/outputs
if [ "$(plutil -extract elements.0.versionName raw "$built/apk/release/output-metadata.json" 2>/dev/null)" = "$version" ] && [ -f "$built/mapping/release/mapping.txt" ]; then
  mkdir -p "$work/android" && cp "$built/mapping/release/mapping.txt" "$work/android/"
else
  run="$(run_of desktop.yml)"
  [ -z "$run" ] || gh run download "$run" --name android-mapping --dir "$work/android" 2>/dev/null || true
fi
if [ -f "$work/android/mapping.txt" ]; then
  # Тот же номер считает сервер (crates/server/src/problems.rs, mapping)
  id="$(python3 -c 'import sys, uuid; print(uuid.uuid5(uuid.NAMESPACE_DNS, sys.argv[1]))' "dalywave-android-$version")"
  sentry debug-files proguard upload "$org/$project" "$work/android/mapping.txt" --uuid "$id"
else
  echo "Нет таблицы имён Android для $version"
fi

short() { plutil -extract "$2" raw "$1" 2>/dev/null || true; }
mac=apps/apple/build/Build/Products/Release
if [ -d "$mac/DalyWave.app.dSYM" ] && [ "$(short "$mac/DalyWave.app/Contents/Info.plist" CFBundleShortVersionString)" = "$version" ]; then
  sentry debug-files upload "$org/$project" "$mac/DalyWave.app.dSYM"
else
  echo "Нет символов приложения для Mac $version"
fi
found=
for archive in apps/apple/build-store/*/DalyWave.xcarchive; do
  [ "$(short "$archive/Info.plist" ApplicationProperties.CFBundleShortVersionString)" = "$version" ] || continue
  found=1
  sentry debug-files upload "$org/$project" "$archive/dSYMs"
done
[ -n "$found" ] || echo "Нет архивов App Store для $version"

sentry release finalize "$org/$name"
echo "Sentry: $name"
