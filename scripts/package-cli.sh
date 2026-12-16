#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
arch=${1:-$(uname -m)}
case "$arch" in
  x86_64|aarch64) ;;
  *) echo 'Expected x86_64 or aarch64' >&2; exit 2 ;;
esac
target=$arch-unknown-linux-musl
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
if [[ "$arch" == "$(uname -m)" ]]; then
  export CC_${arch}_unknown_linux_musl=musl-gcc
elif [[ "$arch" == aarch64 && "$(uname -m)" == x86_64 ]]; then
  export CC_aarch64_unknown_linux_musl=aarch64-linux-gnu-gcc
  export AR_aarch64_unknown_linux_musl=aarch64-linux-gnu-ar
else
  echo 'Build x86_64 packages on an x86_64 Linux host' >&2
  exit 2
fi
cargo build --release --locked -p ruxhop-cli --target "$target"
root=${CARGO_TARGET_DIR:-target}
version=$(cargo metadata --locked --no-deps --format-version=1 | python3 -c 'import sys,json; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="ruxhop-cli"))')
name=ruxhop-cli-$version-linux-$arch
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
mkdir -p "$dir/$name" "$root/packages"
install -m755 "$root/$target/release/ruxhop-cli" "$dir/$name/ruxhop"
install -m755 scripts/install-cli.sh "$dir/$name/install.sh"
install -Dm644 skills/ruxhop/SKILL.md "$dir/$name/skills/ruxhop/SKILL.md"
install -m644 crates/cli/README.md "$dir/$name/README.md"
printf '%s\n' "$arch" > "$dir/$name/ARCH"
(cd "$dir/$name" && sha256sum ruxhop ARCH README.md skills/ruxhop/SKILL.md > SHA256SUMS)
tar -C "$dir" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -czf "$root/packages/$name.tar.gz" "$name"
(cd "$root/packages" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$root/packages/$name.tar.gz"
