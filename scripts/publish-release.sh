#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(node -p 'require("./package.json").version')
tag=${GITHUB_REF_NAME:?Expected a version tag}
if [[ "$tag" != "v$version" ]]; then
  echo "Tag $tag must match package.json version $version" >&2
  exit 1
fi

cd "${1:?Expected the release assets directory}"
assets=(
  "RuxHop-$version-Windows-x64-setup.exe"
  "RuxHop-$version-Windows-x64-portable.exe"
  "RuxHop-$version-macOS-arm64.dmg"
  "RuxHop-$version-macOS-x64.dmg"
  "RuxHop-$version-macOS-arm64.zip"
  "RuxHop-$version-macOS-x64.zip"
  "RuxHop-$version-Android-arm64.apk"
  "RuxHop-$version-iOS-Xcode.zip"
  "ruxhop-cli-$version-linux-x86_64.tar.gz"
  "ruxhop-cli-$version-linux-x86_64.tar.gz.sha256"
  "ruxhop-cli-$version-linux-aarch64.tar.gz"
  "ruxhop-cli-$version-linux-aarch64.tar.gz.sha256"
)
for asset in "${assets[@]}"; do
  if [[ ! -s "$asset" ]]; then
    echo "Missing or empty release asset: $asset" >&2
    exit 1
  fi
done

manifest="RuxHop-$version-SHA256SUMS.txt"
sha256sum "${assets[@]}" > "$manifest"
assets+=("$manifest")

if existing=$(gh release view "$tag" --json isDraft,assets 2>/dev/null); then
  if [[ $(jq -r '.isDraft' <<< "$existing") == true ]]; then
    gh release upload "$tag" --clobber "${assets[@]}"
    gh release edit "$tag" --draft=false
  else
    for asset in "${assets[@]}"; do
      if ! jq -e --arg name "$asset" '.assets | any(.name == $name)' <<< "$existing" >/dev/null; then
        echo "Published release $tag is missing $asset" >&2
        exit 1
      fi
    done
    echo "Release $tag already contains all expected assets."
  fi
else
  notes=$'Android ARM64 APK 沿用发布签名。macOS DMG 使用 ad hoc 签名。iPhone 请在 Mac 上解压自签工程，打开 ios/RuxHop.xcodeproj 后用自己的 Apple 账号签名。\n\nThe Android ARM64 APK uses the existing release key. macOS DMGs are ad hoc signed. For iPhone, extract the project on a Mac, open ios/RuxHop.xcodeproj and sign with your own Apple account.'
  gh release create "$tag" --verify-tag --title "RuxHop $tag" --notes "$notes" --generate-notes "${assets[@]}"
fi
