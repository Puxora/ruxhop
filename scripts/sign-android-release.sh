#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

unsigned=${1:?Expected the unsigned release APK}
version=$(node -p 'require("./package.json").version')
[[ ${GITHUB_REF_NAME:?Expected a version tag} == "v$version" ]]
test -s "$unsigned"
: "${ANDROID_RELEASE_KEYSTORE:?Configure the Android release keystore secret}"
: "${ANDROID_RELEASE_KEYSTORE_PASSWORD:?Configure the Android release keystore password}"
if [[ ! ${ANDROID_RELEASE_CERT_SHA256:-} =~ ^[0-9a-f]{64}$ ]]; then
  echo 'Configure the expected Android release signing certificate fingerprint' >&2
  exit 1
fi

build_tools="${ANDROID_HOME:?}/build-tools/${ANDROID_BUILD_TOOLS:?}"
umask 077
workspace=$(mktemp -d "${RUNNER_TEMP:?}/ruxhop-android-sign.XXXXXX")
keystore="$workspace/release.p12"
aligned="$workspace/aligned.apk"
trap 'rm -f -- "$keystore" "$aligned"; rmdir -- "$workspace"' EXIT
printf '%s' "$ANDROID_RELEASE_KEYSTORE" | base64 --decode > "$keystore"
unset ANDROID_RELEASE_KEYSTORE

mkdir -p target/release-assets
output="target/release-assets/RuxHop-$version-Android-arm64.apk"
"$build_tools/zipalign" -P 16 -f 4 "$unsigned" "$aligned"
"$build_tools/apksigner" sign --ks "$keystore" --ks-type PKCS12 --ks-key-alias ruxhop-android \
  --ks-pass env:ANDROID_RELEASE_KEYSTORE_PASSWORD --key-pass env:ANDROID_RELEASE_KEYSTORE_PASSWORD \
  --v4-signing-enabled false --out "$output" "$aligned"
unset ANDROID_RELEASE_KEYSTORE_PASSWORD

"$build_tools/zipalign" -c -P 16 4 "$output"
signature=$("$build_tools/apksigner" verify --print-certs "$output")
grep -Fxq "Signer #1 certificate SHA-256 digest: $ANDROID_RELEASE_CERT_SHA256" <<< "$signature"
badging=$("$build_tools/aapt" dump badging "$output")
grep -Fq "package: name='app.ruxhop.android' " <<< "$badging"
grep -Fq "versionName='$version'" <<< "$badging"
grep -Eq "^native-code: 'arm64-v8a'[[:space:]]*$" <<< "$badging"
if grep -Fq 'application-debuggable' <<< "$badging"; then
  echo 'The signed release APK is debuggable' >&2
  exit 1
fi
echo "Verified $output with certificate $ANDROID_RELEASE_CERT_SHA256"
