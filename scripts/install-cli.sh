#!/bin/sh
set -eu
cd "$(dirname "$0")"
bindir=${1:-"$HOME/.local/bin"}
case "$bindir" in
  /*) ;;
  *) echo '请使用绝对安装目录 / Use an absolute installation directory' >&2; exit 2 ;;
esac
machine=$(uname -m)
case "$machine" in
  arm64) machine=aarch64 ;;
  amd64) machine=x86_64 ;;
esac
if [ "$(uname -s)" != Linux ] || [ "$(cat ARCH)" != "$machine" ]; then
  echo '安装包与当前系统架构不匹配 / Wrong platform or CPU architecture' >&2
  exit 1
fi
sha256sum -c SHA256SUMS
mkdir -p "$bindir"
if [ -d "$bindir/ruxhop" ]; then
  echo "Target is a directory: $bindir/ruxhop" >&2
  exit 1
fi
tmp=$(mktemp "$bindir/.ruxhop-XXXXXXXX")
trap 'rm -f -- "$tmp"' EXIT
install -m 755 ./ruxhop "$tmp"
mv -fT -- "$tmp" "$bindir/ruxhop"
trap - EXIT
"$bindir/ruxhop" -v
printf '已安装 / Installed  %s\n' "$bindir/ruxhop"
case ":$PATH:" in
  *":$bindir:"*) ;;
  *) printf 'Add to PATH  export PATH="%s:$PATH"\n' "$bindir" ;;
esac
printf '%s\n' 'ruxhop login  ·  ruxhop start  ·  ruxhop status  ·  ruxhop skill'
