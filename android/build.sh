#!/usr/bin/env bash
# Requires JDK 17, Gradle 8.9, Android SDK 35, NDK r27d and Rust stable.
set -euo pipefail
cd "$(dirname "$0")/.."
case "$(uname -s)" in
  Linux) host=linux-x86_64 ;;
  Darwin) host=darwin-x86_64 ;;
  *) echo 'Run on Linux or macOS' >&2; exit 1 ;;
esac
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:?Set ANDROID_HOME}}"
tools="$sdk/ndk/27.3.13750724/toolchains/llvm/prebuilt/$host/bin"
test -x "$tools/clang" || { echo "Install NDK 27.3.13750724 under $sdk" >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_LTO=fat
build_native() {
  local target=$1 abi=$2 key=${1//-/_}
  local upper
  upper=$(printf '%s' "$key" | tr '[:lower:]' '[:upper:]')
  export "CC_$key=$tools/${target}26-clang"
  export "AR_$key=$tools/llvm-ar"
  export "CARGO_TARGET_${upper}_LINKER=$tools/${target}26-clang"
  export "CARGO_TARGET_${upper}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
  cargo build --locked --release --target "$target" -p velin-android-bridge
  local dest="android/src/main/jniLibs/$abi"
  mkdir -p "$dest"
  cp "$CARGO_TARGET_DIR/$target/release/libvelin_mobile.so" "$dest/"
}
build_native aarch64-linux-android arm64-v8a
build_native x86_64-linux-android x86_64

if [[ -n ${VELIN_KEYSTORE:-} ]]; then
  : "${VELIN_STORE_PASSWORD:?}" "${VELIN_KEY_ALIAS:?}" "${VELIN_KEY_PASSWORD:?}"
  mode=Release
else
  mode=Debug
fi
gradle -p android --no-daemon testDebugUnitTest "assemble$mode"
apk="android/build/outputs/apk/$(printf '%s' "$mode" | tr '[:upper:]' '[:lower:]')"
"$sdk/build-tools/35.0.0/apksigner" verify --verbose "$apk"/android-*.apk
"$sdk/build-tools/35.0.0/zipalign" -c -P 16 4 "$apk"/android-*.apk
