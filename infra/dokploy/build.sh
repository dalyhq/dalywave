#!/usr/bin/env bash
# import.base64 — весь шаблон одной строкой для Dokploy (Advanced → Import): JSON с docker-compose.yml и
# template.toml. С --check только сверяет файл с исходниками (CI).
set -euo pipefail
cd "$(dirname "$0")"
made="$(jq -cn --rawfile compose docker-compose.yml --rawfile config template.toml '{compose: $compose, config: $config}' | base64 | tr -d '\n')"
if [ "${1:-}" = --check ]; then
  [ "$made" = "$(cat import.base64)" ] || { echo "infra/dokploy/import.base64 устарел: bash infra/dokploy/build.sh"; exit 1; }
else
  printf '%s\n' "$made" > import.base64
fi
