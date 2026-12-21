#!/usr/bin/env bash
# Sichert die Datenbank und die Konfiguration auf die Hetzner Storage Box.
#
#   ./backup-db.sh            Sicherung anlegen und hochladen
#   ./backup-db.sh --lokal    nur lokal sichern (backups/), nichts hochladen
#
# Was gesichert wird:
#   - pg_dump der Datenbank (komprimiert)
#   - .env und museum.yaml: .env enthält key.encryption, ohne den sich die
#     Datenbank nicht mehr nutzen lässt.
# Die Fotos selbst liegen verschlüsselt im Object Storage und werden hier
# nicht gesichert.
#
# Lokal bleiben die Sicherungen BACKUP_KEEP_DAYS Tage (Standard 30), auf der
# Storage Box ebenso. Für den täglichen Lauf siehe README.md (Cronjob).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

# Wert aus .env lesen (ohne .env als Shell-Skript auszuführen)
env_value() { sed -n "s/^$1=//p" .env | tail -n 1; }
keep_days="$(env_value BACKUP_KEEP_DAYS)"; keep_days="${keep_days:-30}"
stamp="$(date -u +%Y-%m-%dT%H%M%SZ)"
mkdir -p backups
chmod 700 backups
target="backups/ente-$stamp"
mkdir "$target"

docker compose exec -T postgres pg_dump -U ente -d ente_db --format=custom \
    > "$target/ente_db.dump"
cp .env museum.yaml "$target/"
tar -czf "$target.tar.gz" -C backups "ente-$stamp"
rm -rf "$target"
chmod 600 "$target.tar.gz"
echo "Lokal gesichert: $target.tar.gz ($(du -h "$target.tar.gz" | cut -f1))"

find backups -name 'ente-*.tar.gz' -mtime +"$keep_days" -delete

if [[ "${1:-}" == "--lokal" ]]; then
    exit 0
fi

user="$(env_value STORAGEBOX_USER)"
host="$(env_value STORAGEBOX_HOST)"
dir="$(env_value STORAGEBOX_DIR)"; dir="${dir:-ente-backup}"
if [[ -z "$user" || -z "$host" || "$user$host" == *"<"* ]]; then
    echo "STORAGEBOX_USER und STORAGEBOX_HOST in .env eintragen." >&2
    exit 1
fi

# Storage Box: SSH/rsync auf Port 23, Anmeldung per SSH-Schlüssel (README).
# Die Foto-Sicherung (backup-fotos.sh) liegt im selben Ordner: ausnehmen,
# sonst löscht --delete sie bei jedem Lauf (Fehler bis 21.12.2026).
rsync -a --delete -e "ssh -p 23 -o BatchMode=yes" \
    --exclude=/fotos/ --exclude=/fotos-geloescht/ \
    backups/ "$user@$host:$dir/"
echo "Hochgeladen nach $host:$dir/"
