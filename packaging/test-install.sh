#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
base=$1
old=${2:-}
image=harbor-install:$(echo "$base" | tr :/ --)

docker build -q -t "$image" --build-arg "BASE=$base" - > /dev/null <<'EOF'
ARG BASE
FROM $BASE
RUN if command -v apt-get; then \
        apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
            apt-utils dbus-daemon gpg gpg-agent gpgv libglib2.0-bin python3; \
    elif command -v dnf; then \
        dnf install -y --setopt=install_weak_deps=False dbus-daemon glib2 python3 util-linux; \
    elif command -v zypper; then \
        zypper -n install --no-recommends dbus-1-daemon findutils glib2-tools python3 util-linux; \
    else \
        pacman -Syu --noconfirm glib2 python; \
    fi
RUN command -v curl || apt-get install -y --no-install-recommends curl
RUN id tester || useradd -m tester
EOF

docker run --rm -i --init -v "$root/dist:/dist:ro" ${old:+-v "$(dirname "$old"):/old:ro" -e "OLD=/old/$(basename "$old")"} \
    "$image" sh -eu <<'EOF'
quietly() {
    "$@" > /tmp/log 2>&1 || { cat /tmp/log; exit 1; }
}
if command -v apt-get > /dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    new=$(ls /dist/*"$(dpkg --print-architecture)".deb)
    install() { quietly apt-get install -y --no-install-recommends "$1"; }
    remove() { quietly apt-get purge -y harbor; }
elif command -v dnf > /dev/null; then
    new=$(ls /dist/*"$(uname -m)".rpm)
    install() { quietly dnf install -y --setopt=install_weak_deps=False --nogpgcheck "$1"; }
    remove() { quietly dnf remove -y harbor; }
elif command -v zypper > /dev/null; then
    new=$(ls /dist/*"$(uname -m)".rpm)
    install() { quietly zypper -n --no-gpg-checks install --no-recommends --allow-unsigned-rpm "$1"; }
    remove() { quietly zypper -n remove harbor; }
else
    new=$(ls /dist/*"$(uname -m)".pkg.tar.zst)
    install() { quietly pacman -U --noconfirm "$1"; }
    remove() { quietly pacman -Rn --noconfirm harbor; }
fi
files() {
    find / -xdev -iname '*harbor*' -not -path '/proc/*' -not -path '/dist*' -not -path '/old*' \
        -not -path '/tmp/*' -not -path '/var/cache/*' -not -path '/var/log/*' -not -path '/var/lib/*'
}

. /etc/os-release
if [ -n "${OLD:-}" ]; then
    install "$OLD"
    echo "$NAME: installed $(basename "$OLD")"
fi
install "$new"
[ -z "$(find / -xdev -path '*256x256@2/apps/harbor.png' 2> /dev/null)" ]
for file in /usr/bin/harbor /usr/libexec/harbor-service /etc/xdg/autostart/harbor.desktop \
    /usr/share/dbus-1/services/io.harbor.Service.service /usr/share/applications/harbor.desktop \
    /usr/share/icons/hicolor/scalable/apps/harbor.svg \
    /usr/share/gnome-shell/extensions/harbor@io.harbor.app/schemas/gschemas.compiled; do
    [ -s "$file" ] || { echo "missing $file"; exit 1; }
done
grep -q -- '^NotShowIn=GNOME' /etc/xdg/autostart/harbor.desktop
if ldd /usr/bin/harbor /usr/libexec/harbor-service | grep 'not found'; then exit 1; fi

cat > /tmp/check.sh <<'CHECK'
set -eu
call() {
    method=$1
    shift
    gdbus call --session -d io.harbor.Service -o /io/harbor/Service -m "io.harbor.Service.$method" "$@"
}
python3 -m http.server 8123 > /dev/null 2>&1 &
server=$!
until python3 -c 'import socket; socket.create_connection(("127.0.0.1", 8123))' 2> /dev/null; do kill -0 $server; sleep 0.1; done
start=$(cut -d' ' -f22 "/proc/$server/stat")
call List | grep -q "8123.*python"
call Kill "[($server, $start)]" false | grep -q stopped
CHECK
su tester -c 'dbus-run-session -- sh /tmp/check.sh'
echo "$NAME: installed, lists and stops"

remove
left=$(files)
[ -z "$left" ] || { echo "$NAME left behind: $left"; exit 1; }
echo "$NAME: removed cleanly"
EOF
