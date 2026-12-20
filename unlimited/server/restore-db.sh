#!/usr/bin/env bash
# Spielt eine Sicherung von backup-db.sh zurück.
#
#   ./restore-db.sh backups/ente-2027-01-01T030000Z.tar.gz
#
# ACHTUNG: Überschreibt die laufende Datenbank. museum wird dafür gestoppt.
# Die .env aus der Sicherung muss zur Datenbank passen (key.encryption):
# Bei einem neuen Server zuerst die .env aus der Sicherung übernehmen.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

archive="${1:?Aufruf: restore-db.sh <sicherung.tar.gz>}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
tar -xzf "$archive" -C "$work"
dump="$(find "$work" -name ente_db.dump)"

if ! cmp -s "$(dirname "$dump")/.env" .env; then
    echo "Hinweis: .env in der Sicherung weicht von der aktuellen .env ab." >&2
    echo "Passen die Schlüssel nicht, sind die Daten unbrauchbar." >&2
fi
read -r -p "Datenbank wirklich überschreiben? [ja/NEIN] " answer
[[ "$answer" == "ja" ]] || { echo "Abgebrochen."; exit 1; }

docker compose stop museum
docker compose up -d postgres
docker compose exec -T postgres pg_restore -U ente -d ente_db --clean --if-exists \
    < "$dump"
docker compose start museum
echo "Zurückgespielt aus $archive"
