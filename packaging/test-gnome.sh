#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
base=$1
image=harbor-test:$(echo "$base" | tr : -)
shots=${HARBOR_SHOTS:-}

docker build -q -t "$image" --build-arg "BASE=$base" - > /dev/null <<'EOF'
ARG BASE
FROM $BASE
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    adwaita-icon-theme dbus dbus-daemon fonts-dejavu-core gir1.2-glib-2.0 gnome-shell \
    libglib2.0-bin libglib2.0-dev-bin librsvg2-common python3-gi
RUN useradd -m tester
EOF

docker run --rm -i --init -v "$root:/repo:ro" ${shots:+-v "$shots:/shots" -e HARBOR_SHOTS=/shots} \
    -e HARBOR_ISOLATED=1 -e HARBOR_INSTALLED=1 -e DEBIAN_FRONTEND=noninteractive "$image" sh -eu <<'EOF'
gnome-shell --version
package=$(ls /repo/dist/*"$(dpkg --print-architecture)".deb)
apt-get update > /tmp/log 2>&1
apt-get install -y --no-install-recommends "$package" > /tmp/log 2>&1 || { cat /tmp/log; exit 1; }
rm -rf /run/systemd/seats
mkdir -p /run/dbus /home/tester/harbor/service
dbus-daemon --system --fork
cp -r /repo/extension /repo/packaging /repo/tests /home/tester/harbor
cp /repo/service/*.service /home/tester/harbor/service
chown -R tester: /home/tester
su tester -c 'cd ~/harbor && python3 tests/test_menu.py && python3 tests/test_app.py'
EOF
