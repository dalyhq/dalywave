#!/usr/bin/env bash
# Выпуск приложений (make release): новая версия → коммит, тег → Windows собирает CI, Mac, Android и Stream Deck — этот
# Mac → всё в черновике на GitHub. Дальше его публикуют руками: серверы Wave сами заберут приложения и раздадут людям.
# Рабочее дерево должно быть чистым. Порядок и проверки — docs/releasing.md.
set -euo pipefail
cd "$(dirname "$0")/../../.."
[ -z "$(git status --porcelain)" ] || { echo "Есть незакоммиченные изменения — сначала закоммить их"; exit 1; }

make --no-print-directory bump-version VERSION="${VERSION:-}"
version="$(sed -n '/^\[package\]/,/^\[/s/^version = "\(.*\)"/\1/p' apps/shell/Cargo.toml | head -n1)"
tag="v$version"
git add -A
git commit -q -m "DalyWave $version"
git tag -a "$tag" -m "DalyWave $version"
git push -q origin HEAD "refs/tags/$tag"

# Черновик создаёт тот, кто успеет первым. По тегу отдельно собираются образы сервера (images.yml)
gh workflow run "Приложения" --ref "$tag" -f publish=true
make --no-print-directory release-apps
echo "Дождись «Приложений» и «Образов» в Actions, впиши «What's new» и опубликуй: https://github.com/dalyhq/dalywave/releases"
echo "После публикации: make release-sentry"
