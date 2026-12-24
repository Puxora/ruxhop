#!/bin/sh
set -eu

version=0.5.10
release_url="https://github.com/Puxora/ruxhop/releases/download/v$version"

if [ "$#" -gt 1 ]; then
  printf '%s\n' '用法 / Usage  sh ruxhop-install.sh [absolute-install-directory]' >&2
  exit 2
fi

install_dir=${1:-"$HOME/.local/bin"}
case "$install_dir" in
  /*) ;;
  *) printf '%s\n' '请使用绝对安装目录 / Use an absolute installation directory' >&2; exit 2 ;;
esac

if [ "$(uname -s)" != Linux ]; then
  printf '%s\n' '仅支持 Linux / This installer requires Linux' >&2
  exit 1
fi

case "$(uname -m)" in
  x86_64|amd64) arch=x86_64 ;;
  aarch64|arm64) arch=aarch64 ;;
  *) printf '%s\n' '仅支持 x86_64 和 ARM64 / Only x86_64 and ARM64 are supported' >&2; exit 1 ;;
esac

for command in curl sha256sum tar mktemp; do
  if ! command -v "$command" >/dev/null 2>&1; then
    printf '缺少依赖 / Missing command  %s\n' "$command" >&2
    exit 1
  fi
done

package_dir="ruxhop-cli-$version-linux-$arch"
archive="$package_dir.tar.gz"
work_dir=$(mktemp -d)
trap 'rm -rf -- "$work_dir"' 0
trap 'exit 1' HUP INT TERM

download() {
  curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
    --connect-timeout 15 --max-time 600 --retry 2 --output "$1" "$release_url/$1"
}

(
  cd "$work_dir"
  printf '下载 / Downloading  %s\n' "$archive"
  download "$archive.sha256"
  download "$archive"

  if ! read -r checksum checksum_file < "$archive.sha256" || [ "$checksum_file" != "$archive" ]; then
    printf '%s\n' '校验文件无效 / Invalid checksum file' >&2
    exit 1
  fi
  case "$checksum" in
    ''|*[!0123456789abcdefABCDEF]*) printf '%s\n' '校验文件无效 / Invalid checksum file' >&2; exit 1 ;;
  esac
  if [ "${#checksum}" -ne 64 ]; then
    printf '%s\n' '校验文件无效 / Invalid checksum file' >&2
    exit 1
  fi

  printf '%s  %s\n' "$checksum" "$archive" | sha256sum -c -
  tar -xzf "$archive"
  sh "$package_dir/install.sh" "$install_dir"
)
