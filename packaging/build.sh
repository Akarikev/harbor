#!/bin/sh
set -eu
umask 022

NFPM=2.49.2
RUNTIME=20251108

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
VERSION=${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)}
downloads=target/downloads
machine=$(uname -m)
case $machine in
    x86_64)
        ARCH=amd64 nfpm_machine=x86_64
        nfpm_sum=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
        runtime_sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
        ;;
    aarch64)
        ARCH=arm64 nfpm_machine=arm64
        nfpm_sum=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
        runtime_sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
        ;;
    *)
        echo "Harbor is not built for $machine" >&2
        exit 1
        ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
STAGE=$work/stage

fetch() {
    echo "$3  $2" | sha256sum --check --status 2> /dev/null && return
    curl -fsSL --retry 3 -o "$2" "https://github.com/$1"
    echo "$3  $2" | sha256sum --check --quiet
}
mkdir -p "$downloads"
fetch "goreleaser/nfpm/releases/download/v$NFPM/nfpm_${NFPM}_Linux_$nfpm_machine.tar.gz" \
    "$downloads/nfpm-$NFPM.tar.gz" "$nfpm_sum"
fetch "AppImage/type2-runtime/releases/download/$RUNTIME/runtime-$machine" \
    "$downloads/runtime-$RUNTIME" "$runtime_sum"
tar -xzf "$downloads/nfpm-$NFPM.tar.gz" -C "$work" nfpm

cargo build --release --locked
packaging/stage.sh "$STAGE"
cp LICENSE "$STAGE"
GLIBC=$(objdump -T target/release/harbor target/release/harbor-service |
    sed -n 's/.*(\{0,1\}GLIBC_\([0-9.]*\).*/\1/p' | sort -Vu | tail -n 1)
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
export VERSION ARCH GLIBC SOURCE_DATE_EPOCH

rm -rf dist
mkdir dist
for format in deb rpm archlinux; do
    (cd "$STAGE" && "$work/nfpm" package --config "$root/packaging/nfpm.yaml" \
        --packager "$format" --target "$root/dist")
done

bundle=$work/bundle
mkdir "$bundle"
cp -r "$STAGE/usr" "$bundle"
rm -r "$bundle/usr/share/gnome-shell" "$bundle/usr/share/dbus-1"
ln -s usr/bin/harbor "$bundle/AppRun"
ln -s usr/share/icons/hicolor/scalable/apps/harbor.svg "$bundle/harbor.svg"
ln -s harbor.svg "$bundle/.DirIcon"
cp packaging/harbor.desktop "$bundle"
mksquashfs "$bundle" "$work/bundle.squashfs" -root-owned -noappend -comp zstd -quiet -no-progress
image=dist/harbor-$VERSION-$machine.AppImage
cat "$downloads/runtime-$RUNTIME" "$work/bundle.squashfs" > "$image"
chmod 755 "$image"

(cd dist && sha256sum -- * > "SHA256SUMS-$machine")
echo "Needs glibc $GLIBC or newer"
