#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-device}" in
  device) target=aarch64-apple-ios; sdk=iphoneos ;;
  simulator) target=aarch64-apple-ios-sim; sdk=iphonesimulator ;;
  *) echo "Use bash ios/build.sh [device|simulator]"; exit 2 ;;
esac
rustup target add "$target"
export IPHONEOS_DEPLOYMENT_TARGET=16.0
cargo build --locked --release -p relayleaf-core --target "$target"
mkdir -p "ios/build/$sdk"
cp "target/$target/release/librelayleaf_core.a" "ios/build/$sdk/"
cd ios
xcodegen generate
if [[ "$sdk" == iphonesimulator ]]; then
  xcodebuild -project Relayleaf.xcodeproj -scheme Relayleaf -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build
fi
