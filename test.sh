#!/bin/sh
set -u

cd "$(dirname "$0")"
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT

cargo test --workspace --locked --quiet || exit 1
cargo build --release --locked --quiet || exit 1
gjs -m tests/test_format.js && gjs -m tests/test_state.js || exit 1

for file in tests/test_menu.py tests/test_app.py; do
    awk -v file="$file" '/^class /{sub(/\(.*/, "", $2); suite = $2}
        /^    def test_/{sub(/\(.*/, "", $2); print file, suite "." $2}' "$file"
done | logs=$logs xargs -P "$((($(nproc) + 1) / 2))" -L 1 sh -c '
    log=$logs/$(basename "$1" .py).$2
    timeout 120 python3 "$1" "$2" > "$log" 2>&1 && : > "$log.passed"
    exit 0' sh

failed=0
for log in "$logs"/*; do
    case $log in *.passed) continue ;; esac
    [ -e "$log.passed" ] && echo "pass $(basename "$log")" && continue
    failed=1
    echo "FAIL $(basename "$log")"
    cat "$log"
done
exit $failed
