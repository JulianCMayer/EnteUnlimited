#!/usr/bin/env bash
# Baut die Ente-CLI (rust/apps/cli) mit unseren CLI-Patches.
#
#   build-cli.sh [ziel]      Standard: ./ente im aktuellen Verzeichnis
#
# Der Ente-Code im Repository bleibt unverändert: rust/ wird in ein
# temporäres Verzeichnis kopiert, dort gepatcht und gebaut.
# Unter Linux braucht der Bau libdbus-1-dev und pkg-config.
# Mit CARGO_TARGET_DIR lässt sich ein Bau-Cache wiederverwenden.
set -euo pipefail

ziel="${1:-$PWD/ente}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$(dirname "$ziel")"
ziel="$(cd "$(dirname "$ziel")" && pwd)/$(basename "$ziel")"

cp -a "$repo_root/rust" "$work/rust"
rm -rf "$work/rust/target"
"$repo_root/unlimited/scripts/apply-patches.sh" "$work"

# Neuere Cargo-Versionen lehnen `default-features = false` bei
# Workspace-Abhängigkeiten ab, wenn der Workspace es nicht selbst setzt.
# Nur in der Kopie; ändert am Ergebnis nichts.
find "$work/rust" -name Cargo.toml \
    -exec sed -i -E 's/(workspace = true), default-features = false/\1/' {} +

target_dir="${CARGO_TARGET_DIR:-$work/rust/target}"
(cd "$work/rust" && CARGO_TARGET_DIR="$target_dir" cargo build --release --locked -p ente-cli)

cp "$target_dir/release/ente" "$ziel"
commit="$(git -C "$repo_root" rev-parse --short HEAD 2>/dev/null || echo unknown)"
echo "Fertig: $ziel ($("$ziel" --version), Stand $commit)"
