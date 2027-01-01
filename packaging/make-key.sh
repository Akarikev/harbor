#!/bin/sh
set -eu
umask 077

root=$(cd "$(dirname "$0")/.." && pwd)
public=$root/packaging/harbor.asc
private=$HOME/harbor-signing-key.asc

for file in "$public" "$private"; do
    if [ -e "$file" ]; then
        echo "$file already exists. Replacing the key would break updates for everyone who has Harbor." >&2
        exit 1
    fi
done

GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT

gpg --batch --quiet --passphrase '' --quick-generate-key 'Harbor apt repository' ed25519 sign never
gpg --batch --armor --export-secret-keys > "$private"
gpg --batch --armor --export > "$public"
chmod 644 "$public"

cat <<EOF
Made the signing key.

Secret key: $private
Public key: $public (commit this one)

1. Copy the secret key to a USB stick or password manager.
2. Give it to GitHub: gh secret set SIGNING_KEY < $private
3. Delete it from this computer: rm $private
EOF
