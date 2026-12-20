#!/usr/bin/env bash
# Baut das museum-Docker-Image (Ente-Server) mit unseren Patches.
#
#   build-server.sh [image-name]      Standard: ente-unlimited/museum:latest
#
# Der Ente-Code im Repository bleibt unverändert: server/ wird in ein
# temporäres Verzeichnis kopiert, dort gepatcht und gebaut.
set -euo pipefail

image="${1:-ente-unlimited/museum:latest}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp -a "$repo_root/server" "$work/server"
"$repo_root/unlimited/scripts/apply-patches.sh" "$work"

commit="$(git -C "$repo_root" rev-parse --short HEAD 2>/dev/null || echo unknown)"
docker build \
    --build-arg GIT_COMMIT="unlimited-$commit" \
    -t "$image" \
    "$work/server"

echo "Fertig: $image (Stand $commit)"
