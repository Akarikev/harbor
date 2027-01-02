#!/bin/sh
set -eu

site=https://akarikev.github.io/harbor

main() {
    [ "$(uname -s)" = Linux ] || fail "Harbor only runs on Linux."
    machine=$(uname -m)
    case $machine in
        x86_64 | aarch64) ;;
        *) fail "Harbor is not built for $machine, only for x86_64 and aarch64." ;;
    esac
    . /etc/os-release
    system=${PRETTY_NAME:-$ID}
    glibc=$(getconf GNU_LIBC_VERSION 2> /dev/null | cut -d' ' -f2)
    [ "$(printf '2.39\n%s\n' "$glibc" | sort -V | head -n 1)" = 2.39 ] ||
        fail "$system is too old or has no glibc. Harbor needs glibc 2.39: Ubuntu 24.04, Debian 13, Fedora 43 or newer."
    if [ "$ID" = nixos ] || [ -e /run/ostree-booted ]; then
        fail "Harbor has no package for $system yet."
    fi

    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    curl -fsSL -o "$dir/harbor.asc" "$site/harbor.asc"
    echo "Installing Harbor on $system. sudo may ask for your password."
    case " $ID ${ID_LIKE:-} " in
        *" debian "* | *" ubuntu "*) with_apt ;;
        *" fedora "*) with_dnf ;;
        *" suse "* | *" opensuse "*) with_zypper ;;
        *" arch "*) with_pacman ;;
        *) as_appimage ;;
    esac
}

fail() {
    echo "$1 Nothing was installed." >&2
    exit 1
}

as_root() {
    if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi
}

with_apt() {
    cat > "$dir/harbor.sources" <<EOF
Types: deb
URIs: $site/apt
Suites: stable
Components: main
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/harbor.asc
EOF
    as_root install -Dm644 "$dir/harbor.asc" /etc/apt/keyrings/harbor.asc
    as_root install -Dm644 "$dir/harbor.sources" /etc/apt/sources.list.d/harbor.sources
    as_root apt-get update
    as_root apt-get install -y harbor
    finish
}

rpm_repo() {
    cat > "$dir/harbor.repo" <<EOF
[harbor]
name=Harbor
baseurl=$site/rpm/\$basearch
enabled=1
autorefresh=1
repo_gpgcheck=1
gpgcheck=0
gpgkey=$site/harbor.asc
EOF
    as_root install -Dm644 "$dir/harbor.repo" "$1/harbor.repo"
}

with_dnf() {
    rpm_repo /etc/yum.repos.d
    as_root dnf install -y harbor
    finish
}

with_zypper() {
    rpm_repo /etc/zypp/repos.d
    as_root zypper --gpg-auto-import-keys refresh harbor
    as_root zypper --non-interactive install harbor
    finish
}

with_pacman() {
    fingerprint=$(gpg --show-keys --with-colons "$dir/harbor.asc" | awk -F: '/^fpr/ { print $10; exit }')
    as_root pacman-key --add "$dir/harbor.asc"
    as_root pacman-key --lsign-key "$fingerprint"
    as_root pacman -U --noconfirm "$site/arch/$machine/harbor.pkg.tar.zst"
    grep -q '^\[harbor\]' /etc/pacman.conf ||
        printf '\n[harbor]\nSigLevel = Required\nServer = %s/arch/$arch\n' "$site" |
        as_root tee -a /etc/pacman.conf > /dev/null
    finish
}

as_appimage() {
    case ${XDG_CURRENT_DESKTOP:-} in
        *GNOME*) fail "Harbor has no GNOME package for $system yet." ;;
    esac
    image=harbor-$machine.AppImage
    curl -fsSL -o "$dir/$image" "$site/appimage/$image"
    curl -fsSL -o "$dir/SHA256SUMS" "$site/appimage/SHA256SUMS"
    (cd "$dir" && grep " $image\$" SHA256SUMS | sha256sum --check --quiet) ||
        fail "The download is damaged."
    install -Dm755 "$dir/$image" "$HOME/.local/bin/harbor"
    echo "Harbor is installed. Open $HOME/.local/bin/harbor. Run this command again to update it."
}

finish() {
    if command -v gnome-shell > /dev/null; then
        echo "Harbor is installed. Log out and back in, then open Harbor from the applications menu."
    else
        echo "Harbor is installed. Open it from the applications menu."
    fi
    echo "Updates arrive with your other system updates."
}

main
