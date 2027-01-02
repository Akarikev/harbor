#!/bin/sh
set -eu
umask 022

root=$(cd "$(dirname "$0")/.." && pwd)
packages=$(cd "$1" && pwd)
mkdir "$2"
site=$(cd "$2" && pwd)

GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$SIGNING_KEY" | gpg --batch --quiet --import
gpg --batch --dearmor < "$root/packaging/harbor.asc" > "$GNUPGHOME/public.gpg"
sign() {
    gpg --batch --yes "$@"
}

install -m644 "$root/packaging/harbor.asc" "$root/install.sh" "$site"

install -Dm644 -t "$site/apt/pool/main" "$packages"/*.deb
cd "$site/apt"
for architecture in amd64 arm64; do
    index=dists/stable/main/binary-$architecture
    mkdir -p "$index"
    apt-ftparchive --arch "$architecture" packages pool > "$index/Packages"
    gzip -9nk "$index/Packages"
done
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=Harbor \
    -o APT::FTPArchive::Release::Label=Harbor \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Architectures='amd64 arm64' \
    release dists/stable > "$GNUPGHOME/Release"
mv "$GNUPGHOME/Release" dists/stable/Release
sign --clearsign --output dists/stable/InRelease dists/stable/Release
sign --armor --detach-sign --output dists/stable/Release.gpg dists/stable/Release
gpgv --keyring "$GNUPGHOME/public.gpg" dists/stable/InRelease > /dev/null

for machine in x86_64 aarch64; do
    set -- "$packages"/*"$machine.rpm"
    [ -e "$1" ] || continue

    install -Dm644 -t "$site/rpm/$machine" "$1"
    cd "$site/rpm/$machine"
    createrepo_c --quiet .
    sign --armor --detach-sign repodata/repomd.xml

    install -Dm644 -t "$site/arch/$machine" "$packages"/*"$machine.pkg.tar.zst"
    cd "$site/arch/$machine"
    sign --detach-sign ./*.pkg.tar.zst
    repo-add --quiet --sign harbor.db.tar.gz ./*.pkg.tar.zst
    ln -s harbor-*.pkg.tar.zst harbor.pkg.tar.zst
    ln -s harbor-*.pkg.tar.zst.sig harbor.pkg.tar.zst.sig

    install -Dm755 "$packages"/*"$machine.AppImage" "$site/appimage/harbor-$machine.AppImage"
done
cd "$site/appimage"
sha256sum -- *.AppImage > SHA256SUMS
