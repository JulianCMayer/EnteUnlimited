#!/usr/bin/env bash
# Baut das Image unserer Locker-Web-App. Nur auf dem Zweig locker-web.
#
#   build-locker-web.sh [image-name]      Standard: ente-unlimited/locker-web:latest
#
# Der Bau braucht Rust und Node im Container und viel Arbeitsspeicher. Im Betrieb
# baut ihn der Workflow unlimited-locker-web.yml, nicht der Server.
set -euo pipefail

image="${1:-ente-unlimited/locker-web:latest}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

DOCKER_BUILDKIT=1 docker build -f "$repo_root/unlimited/web/locker.Dockerfile" -t "$image" "$repo_root"
echo "Fertig: $image"
