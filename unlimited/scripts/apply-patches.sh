#!/usr/bin/env bash
# Wendet alle Patches aus unlimited/patches/ auf eine Kopie des Ente-Codes an.
#
#   apply-patches.sh <ziel>           Patches anwenden
#   apply-patches.sh --check <ziel>   nur prüfen, ob alle Patches passen
#
# <ziel> ist ein Verzeichnis mit derselben Struktur wie die Repository-Wurzel
# (also mit server/ und/oder rust/ darin). Patches für Ordner, die dort
# fehlen, werden übersprungen. Siehe unlimited/GOVERNANCE.md.
set -euo pipefail

check=""
if [[ "${1:-}" == "--check" ]]; then
    check="--check"
    shift
fi
target="${1:?Aufruf: apply-patches.sh [--check] <ziel>}"

patch_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../patches" && pwd)"
target="$(cd "$target" && pwd)"

shopt -s nullglob
patches=("$patch_dir"/*/*.patch)
if [[ ${#patches[@]} -eq 0 ]]; then
    echo "Keine Patches gefunden."
    exit 0
fi

# Sortiert nach Ordner und Nummer anwenden.
IFS=$'\n' patches=($(printf '%s\n' "${patches[@]}" | sort))
unset IFS

for p in "${patches[@]}"; do
    name="${p#"$patch_dir"/}"
    # Patches für Ordner, die im Ziel fehlen, überspringen (z. B. CLI-Patches,
    # wenn nur server/ kopiert wurde). Geprüft wird der erste Ordner jeder
    # Datei im Patch.
    missing=""
    while read -r top; do
        [[ -d "$target/$top" ]] || missing="$top"
    done < <(sed -n 's|^diff --git a/\([^/]*\)/.*|\1|p' "$p" | sort -u)
    if [[ -n "$missing" ]]; then
        echo "übersprungen: $name ($missing/ fehlt im Ziel)"
        continue
    fi
    # git apply funktioniert auch außerhalb eines Git-Repositorys.
    if git -C "$target" apply $check --whitespace=nowarn "$p"; then
        echo "ok: $name"
    else
        echo "FEHLER: $name passt nicht mehr auf den aktuellen Ente-Code." >&2
        echo "Siehe unlimited/GOVERNANCE.md, Abschnitt Patches." >&2
        exit 1
    fi
done
