#!/usr/bin/env bash
# Legt .env aus .env.example an und füllt Datenbank-Passwort und die
# Schlüssel von museum mit frischen Zufallswerten.
#
#   ./einrichten.sh
#
# Bricht ab, wenn .env schon existiert: Die Schlüssel dürfen sich nach dem
# ersten Start nie mehr ändern.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

if [[ -e .env ]]; then
    echo ".env existiert schon, nichts geändert." >&2
    exit 1
fi

rand_b64()    { openssl rand -base64 "$1" | tr -d '\n'; }
rand_b64url() { rand_b64 "$1" | tr '+/' '-_'; }
rand_pw()     { openssl rand -hex 24; }

umask 077
sed \
    -e "s|^ENTE_DB_PASSWORD=.*|ENTE_DB_PASSWORD=$(rand_pw)|" \
    -e "s|^ENTE_KEY_ENCRYPTION=.*|ENTE_KEY_ENCRYPTION=$(rand_b64 32)|" \
    -e "s|^ENTE_KEY_HASH=.*|ENTE_KEY_HASH=$(rand_b64 64)|" \
    -e "s|^ENTE_JWT_SECRET=.*|ENTE_JWT_SECRET=$(rand_b64url 32)|" \
    .env.example > .env

echo ".env angelegt (nur für root lesbar). Jetzt die <...>-Werte eintragen:"
grep -n '<' .env | grep -v '^[0-9]*:#' || true
