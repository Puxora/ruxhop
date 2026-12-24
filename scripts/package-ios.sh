#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(node -p 'require("./package.json").version')
bash ios/build.sh device
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/ruxhop-ios.XXXXXX")
project="$stage/RuxHop-$version-iOS-Xcode"
mkdir -p "$project/ios/build/iphoneos" target/release-assets
cp LICENSE LICENSE.zh-CN.md "$project/"
cp -R ios/{App,Share,Shared,Generated,RuxHop.xcodeproj,RuxHop.entitlements,README.md,README.en-US.md,project.yml} "$project/ios/"
cp ios/build/iphoneos/libruxhop_core.a "$project/ios/build/iphoneos/"
archive="target/release-assets/RuxHop-$version-iOS-Xcode.zip"
ditto -c -k --keepParent "$project" "$archive"
unzip -tq "$archive"

# Build the staged project without access to the simulator or workspace libraries.
xcodebuild -project "$project/ios/RuxHop.xcodeproj" -scheme RuxHop \
  -configuration Release -destination 'generic/platform=iOS' \
  -derivedDataPath "$stage/DerivedData" CODE_SIGNING_ALLOWED=NO build
app="$stage/DerivedData/Build/Products/Release-iphoneos/RuxHop.app"
test -x "$app/RuxHop"
test -x "$app/PlugIns/RuxHopShare.appex/RuxHopShare"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Info.plist")" = "$version"
