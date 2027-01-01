#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
image=harbor-install:$(echo "$1" | tr :/ --)
volume=$(docker volume create)
trap 'docker volume rm "$volume" > /dev/null' EXIT

docker build -q -t harbor-repo - > /dev/null <<'EOF'
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    apt-utils createrepo-c gpg gpg-agent gpgv libarchive-tools makepkg pacman-package-manager rpm-common zstd
EOF

docker run --rm -i -v "$root:/repo:ro" -v "$volume:/srv" harbor-repo sh -eu <<'EOF'
mkdir /work
cp -r /repo/packaging /repo/install.sh /work
rm -f /work/packaging/harbor.asc
sed -i 's#^site=.*#site=http://localhost:8000/live#' /work/install.sh
/work/packaging/make-key.sh > /dev/null
if /work/packaging/make-key.sh > /dev/null 2>&1; then echo "replaced the key"; exit 1; fi
SIGNING_KEY=$(cat /root/harbor-signing-key.asc)
export SIGNING_KEY
/work/packaging/repo.sh /repo/dist /srv/old
find /srv/old -exec touch -h -d '1 day ago' {} +
/work/packaging/repo.sh /repo/dist/next /srv/new
cp -r /srv/new /srv/changed
cd /srv/changed
sed -i 's/^Origin: Harbor/Origin: Other/' apt/dists/stable/InRelease
for file in rpm/*/repodata/repomd.xml; do sed -i 's/<revision>/<revision>1/' "$file"; done
for file in arch/*/harbor.db.tar.gz arch/*/harbor-*.pkg.tar.zst appimage/*.AppImage; do echo >> "$file"; done
EOF

docker run --rm -i --init -v "$volume:/srv" -e DEBIAN_FRONTEND=noninteractive "$image" sh -eu <<'EOF'
quietly() {
    "$@" > /tmp/log 2>&1 || { cat /tmp/log; exit 1; }
}
refused() {
    if "$@" > /tmp/log 2>&1; then cat /tmp/log; echo "accepted: $*"; exit 1; fi
}
publish() {
    ln -sfn "$1" /srv/live
}
installer() {
    curl -fsSL http://localhost:8000/live/install.sh | sh
}
. /etc/os-release

publish old
python3 -m http.server 8000 -d /srv > /dev/null 2>&1 &
until curl -fs http://localhost:8000/ > /dev/null; do kill -0 $!; sleep 0.1; done

if command -v apt-get > /dev/null; then
    version() { dpkg-query -W -f '${Version}' harbor; }
    update() { apt-get -o APT::Update::Error-Mode=any update && apt-get install -y --only-upgrade harbor; }
    remove() { apt-get purge -y harbor && rm /etc/apt/sources.list.d/harbor.sources /etc/apt/keyrings/harbor.asc; }
elif command -v dnf > /dev/null; then
    version() { rpm -q --qf '%{VERSION}' harbor; }
    update() { dnf upgrade -y --refresh harbor; }
    remove() { dnf remove -y harbor && rm /etc/yum.repos.d/harbor.repo; }
elif command -v zypper > /dev/null; then
    version() { rpm -q --qf '%{VERSION}' harbor; }
    update() { zypper -n refresh --force harbor && zypper -n update harbor; }
    remove() { zypper -n remove harbor && zypper -n removerepo harbor; }
else
    pacman-key --init > /dev/null 2>&1
    version() { pacman -Q harbor | cut -d' ' -f2; }
    update() { pacman -Sy --noconfirm harbor; }
    remove() { pacman -Rn --noconfirm harbor; }
fi

quietly installer
first=$(version)
echo "$NAME: installed $first with one command"
quietly installer
[ "$(version)" = "$first" ]
echo "$NAME: running it again is harmless"

publish changed
update > /tmp/log 2>&1 || true
[ "$(version)" = "$first" ] && grep -qi signature /tmp/log || { cat /tmp/log; exit 1; }
echo "$NAME: refused a changed repository"

publish new
quietly update
[ "$(version)" != "$first" ] || { cat /tmp/log; echo "not updated"; exit 1; }
echo "$NAME: updated to $(version)"
quietly remove
[ -z "$(find /etc -iname '*harbor*' 2> /dev/null)" ]

sed -i 's/^ID=.*/ID=other/; s/^ID_LIKE=.*//' /etc/os-release
quietly installer
[ -x "$HOME/.local/bin/harbor" ]
rm "$HOME/.local/bin/harbor"
XDG_CURRENT_DESKTOP=GNOME refused installer
publish changed
refused installer
[ ! -e "$HOME/.local/bin/harbor" ]
echo "other systems: AppImage installed, a damaged one and GNOME refused"

mkdir /tmp/fake
printf '#!/bin/sh\n[ "$1" = -m ] && echo riscv64 || echo Linux\n' > /tmp/fake/uname
chmod +x /tmp/fake/uname
PATH=/tmp/fake:$PATH refused installer
grep -q 'not built for riscv64' /tmp/log
rm /tmp/fake/uname
printf '#!/bin/sh\necho glibc 2.36\n' > /tmp/fake/getconf
chmod +x /tmp/fake/getconf
PATH=/tmp/fake:$PATH refused installer
grep -q 'needs glibc 2.39' /tmp/log
echo "unsupported systems: clear error"
EOF
