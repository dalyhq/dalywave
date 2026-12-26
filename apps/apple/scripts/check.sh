#!/bin/bash
# Проверка типов без сборки проекта — секунды вместо минут: scripts/check.sh [ios|mac]
cd "$(dirname "$0")/.."
if [ "${1:-ios}" = mac ]; then sdk=macosx target=arm64-apple-macos15.0 dir=macOS; else sdk=iphonesimulator target=arm64-apple-ios18.0-simulator dir=iOS; fi
xcrun -sdk $sdk swiftc -typecheck -swift-version 6 -target $target -parse-as-library -module-name DalyWave \
  -import-objc-header Shared/Core/Bridge.h -Xcc -I../../crates/client/ffi/include $(find Shared $dir $([ $dir = iOS ] && echo ../shell/gen/apple/WidgetsShared) -name '*.swift') 2>&1 | grep -E "error:|warning:" | grep -v '^ ' | sort -u
