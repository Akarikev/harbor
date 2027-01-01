#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
image=harbor-build
version=${1:-}
output=${2:-$root/dist}

docker build -q -t "$image" "$root/packaging" > /dev/null
mkdir -p "$output"
container=$(docker create -v harbor-build-cache:/build -v harbor-cargo:/home/builder/.cargo/registry \
    -v "$root:/repo:ro" "$image" sh -euc '
    git config --global --add safe.directory /repo/.git
    git clone -q /repo /src
    ln -s /build /src/target
    packaging/build.sh $1' sh "$version")
trap 'docker rm -f "$container" > /dev/null' EXIT
docker start -a "$container"
docker cp -q "$container:/src/dist/." "$output"
