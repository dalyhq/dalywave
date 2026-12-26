#!/bin/bash
# Фаза Xcode «Ядро»: собирает crates/client/ffi под нужную платформу и кладёт libdalywave.a туда, где его
# ждёт линковщик (Build/…/<цель>). Ядро всегда release: отладочное не успевает за звуком.
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

crates="$(cd "$SRCROOT/../../crates/client" && pwd)"
case "$PLATFORM_NAME" in
  iphoneos) targets=(aarch64-apple-ios) ;;
  iphonesimulator) targets=(aarch64-apple-ios-sim) ;;
  macosx) targets=(); for a in $ARCHS; do targets+=("${a/arm64/aarch64}-apple-darwin"); done ;;
  *) echo "error: нет ядра под $PLATFORM_NAME"; exit 1 ;;
esac

# SDKROOT Xcode указывает на SDK устройства — программам сборки для Mac он мешает; компилятору C нужен только -isysroot
sdk="$SDKROOT"
unset SDKROOT
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-18.0}" MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-15.0}"
libs=()
for target in "${targets[@]}"; do
  env_name="$(echo "$target" | tr - _)"
  export "CFLAGS_$env_name=-isysroot $sdk" "CXXFLAGS_$env_name=-isysroot $sdk"
  (cd "$crates" && cargo build --release -p dalywave-ffi --lib --target "$target" --target-dir target/apple)
  libs+=("$crates/target/apple/$target/release/libdalywave.a")
done
out="$BUILT_PRODUCTS_DIR/libdalywave.a"
if [ ${#libs[@]} -gt 1 ]; then lipo -create "${libs[@]}" -output "$out"; else cmp -s "${libs[0]}" "$out" || cp "${libs[0]}" "$out"; fi
