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
  notes=$'Android ARM64 APK 开始使用 RuxHop 的发布签名。v0.5.6 的调试包与新版的签名不同，Android 无法直接覆盖安装。macOS DMG 预览包使用 ad hoc 签名。\n\nThe Android ARM64 APK uses the RuxHop release signing key. Android cannot install this APK over the debug-signed v0.5.6 build. macOS preview DMGs use ad hoc signing.'
  gh release create "$tag" --verify-tag --title "RuxHop $tag" --notes "$notes" --generate-notes "${assets[@]}"
fi
