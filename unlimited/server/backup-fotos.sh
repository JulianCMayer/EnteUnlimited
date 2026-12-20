#!/usr/bin/env bash
# Sichert die (verschlüsselten) Fotos aus dem Object Storage auf die Storage Box.
#
#   ./backup-fotos.sh             Abgleich ausführen
#   ./backup-fotos.sh --probe     nur anzeigen, was passieren würde (nichts ändern)
#
# So bleibt die Historie erhalten (nichts wird einfach überschrieben):
#   - Neue Dateien werden kopiert. Ente-Objekte ändern sich nie, ein Objekt
#     hat immer einen eigenen Namen.
#   - Was im Object Storage gelöscht wurde, wird NICHT sofort auf der Box
#     gelöscht, sondern nach <STORAGEBOX_DIR>/fotos-geloescht/<Datum>/
#     verschoben und nach FOTO_KEEP_DAYS Tagen (Standard 30) endgültig entfernt.
#   - Zusätzlich empfehlen wir die automatischen Snapshots der Storage Box
#     (README.md, "Sicherung der Fotos"): damit lässt sich auch der ganze Stand
#     von gestern oder letzter Woche ansehen und einzelne Dateien holen.
# Die Sicherung ist so groß wie die tatsächliche Belegung, nicht wie die Quota.
# Voraussetzung: Docker und der SSH-Schlüssel des Servers (Schritt 6 im README).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

env_value() { sed -n "s/^$1=//p" .env | tail -n 1; }
user="$(env_value STORAGEBOX_USER)"
host="$(env_value STORAGEBOX_HOST)"
dir="$(env_value STORAGEBOX_DIR)"; dir="${dir:-ente-backup}"
keep="$(env_value FOTO_KEEP_DAYS)"; keep="${keep:-30}"
if [[ -z "$user" || -z "$host" || "$user$host" == *"<"* ]]; then
    echo "STORAGEBOX_USER und STORAGEBOX_HOST in .env eintragen." >&2
    exit 1
fi
extra=()
[[ "${1:-}" == "--probe" ]] && extra+=(--dry-run)

stamp="$(date -u +%Y-%m-%d)"
rclone() {
    docker run --rm --env-file .env \
        -e RCLONE_CONFIG_S3_TYPE=s3 -e RCLONE_CONFIG_S3_PROVIDER=Other \
        -e RCLONE_CONFIG_S3_ACCESS_KEY_ID="$(env_value ENTE_S3_B2_EU_CEN_KEY)" \
        -e RCLONE_CONFIG_S3_SECRET_ACCESS_KEY="$(env_value ENTE_S3_B2_EU_CEN_SECRET)" \
        -e RCLONE_CONFIG_S3_ENDPOINT="https://$(env_value ENTE_S3_B2_EU_CEN_ENDPOINT)" \
        -e RCLONE_CONFIG_BOX_TYPE=sftp -e RCLONE_CONFIG_BOX_HOST="$host" \
        -e RCLONE_CONFIG_BOX_USER="$user" -e RCLONE_CONFIG_BOX_PORT=23 \
        -e RCLONE_CONFIG_BOX_KEY_FILE=/key -e RCLONE_CONFIG_BOX_SHELL_TYPE=unix \
        -v "$HOME/.ssh/id_ed25519:/key:ro" \
        -v "$HOME/.ssh/known_hosts:/root/.ssh/known_hosts:ro" \
        rclone/rclone:latest "$@"
}

bucket="$(env_value ENTE_S3_B2_EU_CEN_BUCKET)"
# sync + backup-dir: Gelöschtes wandert ins Archiv, statt zu verschwinden.
rclone sync "S3:$bucket" "BOX:$dir/fotos" \
    --backup-dir "BOX:$dir/fotos-geloescht/$stamp" \
    --transfers 4 --checkers 8 "${extra[@]}"
echo "Fotos abgeglichen nach $host:$dir/fotos"

# Alte Archive entfernen (nur Ordner mit Datumsnamen, die älter als $keep Tage sind)
if [[ -z "${extra[*]:-}" ]]; then
    # Beim ersten Lauf gibt es das Archiv noch nicht; delete bräche sonst ab.
    rclone mkdir "BOX:$dir/fotos-geloescht"
    rclone delete "BOX:$dir/fotos-geloescht" --min-age "${keep}d" --rmdirs
fi
