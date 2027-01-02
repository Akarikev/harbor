#!/bin/sh
set -eu
umask 022

root=$(cd "$(dirname "$0")/.." && pwd)
stage=$1
share=$stage/usr/share
extension=$share/gnome-shell/extensions/harbor@io.harbor.app

install -Dm755 "$root/target/release/harbor" "$stage/usr/bin/harbor"
install -Dm755 "$root/target/release/harbor-service" "$stage/usr/libexec/harbor-service"
install -Dm644 -t "$share/dbus-1/services" "$root/service/io.harbor.Service.service"
install -Dm644 -t "$share/applications" "$root/packaging/harbor.desktop"
install -Dm644 -t "$share/icons/hicolor/scalable/apps" "$root/packaging/harbor.svg"
install -Dm644 -t "$share/icons/hicolor/symbolic/apps" "$root/extension/icons/harbor-symbolic.svg"
install -Dm644 "$root/packaging/autostart.desktop" "$stage/etc/xdg/autostart/harbor.desktop"

install -Dm644 -t "$extension" "$root"/extension/*.js "$root"/extension/*.css \
    "$root/extension/metadata.json"
install -Dm644 -t "$extension/ui" "$root"/extension/ui/*.js
install -Dm644 -t "$extension/icons" "$root"/extension/icons/*.svg
install -Dm644 -t "$extension/schemas" "$root"/extension/schemas/*.xml
glib-compile-schemas --strict "$extension/schemas"
chmod 644 "$extension/schemas/gschemas.compiled"
