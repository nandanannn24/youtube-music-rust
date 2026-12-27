#!/usr/bin/env bash
# Build script for YouTube Music Rust iOS (.ipa) on macOS (local Mac or GitHub Actions macos-15).
# Usage: ./ios/build-ios.sh [release|debug]
set -euo pipefail

MODE="${1:-release}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
IOS_DIR="$ROOT/ios"
TARGET="aarch64-apple-ios"
VER="$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)"

echo "==> Checking Xcode iPhoneOS SDK..."
SDK_PATH="$(xcrun --sdk iphoneos --show-sdk-path)"
export IPHONEOS_DEPLOYMENT_TARGET="16.0"
export SDKROOT="$SDK_PATH"
export CC_aarch64_apple_ios="$(xcrun --sdk iphoneos -f clang)"
export CXX_aarch64_apple_ios="$(xcrun --sdk iphoneos -f clang++)"
export AR_aarch64_apple_ios="$(xcrun --sdk iphoneos -f ar)"
export CFLAGS_aarch64_apple_ios="-isysroot $SDK_PATH -miphoneos-version-min=16.0"
export CXXFLAGS_aarch64_apple_ios="-isysroot $SDK_PATH -miphoneos-version-min=16.0"
export BINDGEN_EXTRA_CLANG_ARGS="--target=arm64-apple-ios16.0 -isysroot $SDK_PATH"

XCODE_DEV="$(xcode-select -p)"
if [ -d "$XCODE_DEV/Toolchains/XcodeDefault.xctoolchain/usr/lib" ]; then
    export LIBCLANG_PATH="$XCODE_DEV/Toolchains/XcodeDefault.xctoolchain/usr/lib"
fi

echo "==> Building Rust static library (libytm_rs.a) for $TARGET [$MODE]..."
cd "$ROOT"
if [ "$MODE" = "release" ]; then
    cargo rustc --release --locked --lib --target "$TARGET" --crate-type staticlib
    LIB_SRC="$ROOT/target/$TARGET/release/libytm_rs.a"
    XC_CONFIG="Release"
else
    cargo rustc --locked --lib --target "$TARGET" --crate-type staticlib
    LIB_SRC="$ROOT/target/$TARGET/debug/libytm_rs.a"
    XC_CONFIG="Debug"
fi

mkdir -p "$IOS_DIR/Libs"
cp -f "$LIB_SRC" "$IOS_DIR/Libs/libytm_rs.a"
echo "==> Copied libytm_rs.a ($(du -h "$IOS_DIR/Libs/libytm_rs.a" | awk '{print $1}'))"

echo "==> Generating Xcode project via XcodeGen..."
cd "$IOS_DIR"
xcodegen generate --spec project.yml

echo "==> Building iOS app bundle ($XC_CONFIG / iphoneos / arm64)..."
DERIVED="$IOS_DIR/build/DerivedData"
rm -rf "$DERIVED" "$IOS_DIR/build/Payload"
xcodebuild \
    -project YouTubeMusicRust.xcodeproj \
    -scheme YouTubeMusicRust \
    -configuration "$XC_CONFIG" \
    -destination 'generic/platform=iOS' \
    -sdk iphoneos \
    -derivedDataPath "$DERIVED" \
    CODE_SIGNING_ALLOWED=NO \
    CODE_SIGNING_REQUIRED=NO \
    CODE_SIGN_IDENTITY="" \
    clean build

APP_PATH="$(find "$DERIVED/Build/Products/${XC_CONFIG}-iphoneos" -maxdepth 1 -name '*.app' | head -n 1)"
if [ -z "$APP_PATH" ] || [ ! -d "$APP_PATH" ]; then
    echo "ERROR: Built .app bundle not found!" >&2
    exit 1
fi

echo "==> Packaging unsigned IPA for SideStore / AltStore / Sideloadly..."
mkdir -p "$IOS_DIR/build/Payload"
cp -R "$APP_PATH" "$IOS_DIR/build/Payload/"
IPA_OUT="$ROOT/youtube-music-rust-${VER}-ios.ipa"
rm -f "$IPA_OUT"
(cd "$IOS_DIR/build" && zip -qry "$IPA_OUT" Payload)

echo "==> IPA ready: $IPA_OUT ($(du -h "$IPA_OUT" | awk '{print $1}'))"
shasum -a 256 "$IPA_OUT"
