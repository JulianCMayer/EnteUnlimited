#!/usr/bin/env bash
# Lokaler Testlauf des Server-Setups, ohne Hetzner.
#
#   unlimited/server/test/testlauf.sh          Testlauf, danach aufräumen
#   unlimited/server/test/testlauf.sh --behalten   Server danach laufen lassen
#
# Voraussetzungen: Docker mit Compose, openssl, curl, python3 und das
# Ente-CLI ab Version 0.4 als "ente" im PATH (docs/docs/cli/install.md).
#
# Ablauf:
#   1. museum-Image mit unseren Patches bauen (build-server.sh)
#   2. Setup in ein Temp-Verzeichnis kopieren, .env mit einrichten.sh anlegen
#   3. Starten mit SeaweedFS als S3-Ersatz für den Hetzner Object Storage
#      und Caddy mit selbst signiertem Zertifikat auf https://localhost
#   4. Admin- und Mitgliedskonto mit dem CLI anlegen, Admin eintragen
#   5. Kontingent mit set-quota.sh setzen und prüfen
#   6. Upload-URL holen und 1 MB in den S3-Speicher hochladen
#   7. Prüfen, dass Locker das gemeinsame Kontingent sieht (Patch 0001)
#   8. Datenbank sichern und zurückspielen
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
server_dir="$(dirname "$here")"
repo_root="$(cd "$server_dir/../.." && pwd)"
keep=false
[[ "${1:-}" == "--behalten" ]] && keep=true

ok()   { echo "  OK    $*"; }
fail() { echo "  FEHLER $*" >&2; exit 1; }
step() { echo; echo "== $*"; }

command -v ente >/dev/null || fail "Ente-CLI 'ente' nicht im PATH"
ente --version | grep -qE 'ente 0\.([4-9]|[1-9][0-9])' || fail "Ente-CLI ab 0.4 nötig ($(ente --version))"

work="$(mktemp -d)"
export ENTE_CLI_HOME="$work/cli-home"
mkdir -p "$ENTE_CLI_HOME"
ENTE_CLI_VAULT_KEY="$(ente vault key generate)"
export ENTE_CLI_VAULT_KEY
export COMPOSE_FILE=compose.yaml:test/compose.test.yaml
export COMPOSE_PROJECT_NAME=ente-testlauf
dc() { (cd "$work/server" && docker compose "$@"); }

cleanup() {
    if $keep; then
        echo; echo "Server läuft weiter in $work/server (aufräumen: docker compose down -v)"
    else
        dc down -v >/dev/null 2>&1 || true
        rm -rf "$work"
    fi
}
trap cleanup EXIT

step "1. museum-Image bauen"
"$repo_root/unlimited/scripts/build-server.sh" ente-unlimited/museum:testlauf >/dev/null 2>&1 ||
    fail "Bauen fehlgeschlagen: unlimited/scripts/build-server.sh einzeln starten"
ok "ente-unlimited/museum:testlauf gebaut"

step "2. Setup kopieren und .env anlegen"
cp -a "$server_dir" "$work/server"
rm -f "$work/server/.env"
(cd "$work/server" && ./einrichten.sh >/dev/null)
sed -i \
    -e 's|^API_DOMAIN=.*|API_DOMAIN=localhost|' \
    -e 's|^MUSEUM_IMAGE=.*|MUSEUM_IMAGE=ente-unlimited/museum:testlauf|' \
    -e 's|^ENTE_S3_B2_EU_CEN_KEY=.*|ENTE_S3_B2_EU_CEN_KEY=testkey|' \
    -e 's|^ENTE_S3_B2_EU_CEN_SECRET=.*|ENTE_S3_B2_EU_CEN_SECRET=testsecret|' \
    -e 's|^ENTE_S3_B2_EU_CEN_BUCKET=.*|ENTE_S3_B2_EU_CEN_BUCKET=b2-eu-cen|' \
    "$work/server/.env"
ok ".env mit Zufalls-Schlüsseln angelegt"

step "3. Server starten"
dc up -d --quiet-pull >/dev/null 2>&1
for _ in $(seq 60); do
    curl -skf https://localhost/ping >/dev/null 2>&1 && break
    sleep 1
done
curl -skf https://localhost/ping | grep -q unlimited- || fail "museum antwortet nicht über https://localhost"
ok "museum (gepatchter Build) antwortet über Caddy mit TLS: $(curl -sk https://localhost/ping)"
dc exec -T s3 sh -c 'echo "s3.bucket.create -name b2-eu-cen" | weed shell -master=localhost:9333' >/dev/null
ok "Bucket im S3-Ersatz angelegt"

step "4. Testkonten anlegen"
create_account() { # name email passwort
    ente account request-otp --email "$2" --app photos --host http://localhost:8080 >/dev/null 2>&1 || true
    printf '{"email": "%s", "password": "%s", "otp": "123456"}' "$2" "$3" |
        ente account create --account "$1" --app photos --host http://localhost:8080 \
            --accept-terms --input - --no-input >/dev/null
}
create_account home-server admin@example.org 'Admin-Test-123!'
create_account mitglied mitglied@example.org 'Mitglied-Test-456!'
ok "admin@example.org und mitglied@example.org angelegt"
admin_id="$(dc exec -T postgres psql -U ente -d ente_db -Atc 'select min(user_id) from users')"
sed -i "s|^ENTE_INTERNAL_ADMIN=.*|ENTE_INTERNAL_ADMIN=$admin_id|" "$work/server/.env"
dc up -d museum >/dev/null 2>&1
sleep 5
ok "Admin eingetragen (ID $admin_id), museum neu gestartet"

step "5. Kontingent setzen"
(cd "$work" && ENTE_ACCOUNT=home-server "$repo_root/unlimited/scripts/set-quota.sh" mitglied@example.org 2 --yes >/dev/null 2>&1)
bytes="$(ente admin user view mitglied@example.org --account home-server --json |
    python3 -c 'import sys, json; print(json.load(sys.stdin)["subscription"]["storageBytes"])')"
[[ "$bytes" == "107374182400" ]] || fail "Kontingent ist $bytes statt 100 GB"
ok "set-quota.sh mitglied@example.org 2  ->  100 GB"
if "$repo_root/unlimited/scripts/set-quota.sh" mitglied@example.org 3 >/dev/null 2>&1; then
    fail "set-quota.sh hat 3 € angenommen"
fi
ok "set-quota.sh lehnt 3 € ab (nur 2-Euro-Stufen)"

step "6. Upload"
token() { ente account token --account mitglied --app "$1" --json |
    python3 -c 'import sys, json; print(json.load(sys.stdin)["token"])'; }
blob="$work/blob"
head -c 1048576 /dev/urandom > "$blob"
md5="$(openssl md5 -binary "$blob" | base64)"
upload_url() { # app bytes
    curl -sk -H "X-Auth-Token: $(token "$1")" -H "X-Client-Package: io.ente.$1" \
        -H 'Content-Type: application/json' \
        -d "{\"contentLength\": $2, \"contentMD5\": \"$md5\"}" \
        -w '\n%{http_code}' https://localhost/files/upload-url
}
answer="$(upload_url photos 1048576)"
[[ "$(tail -n 1 <<<"$answer")" == 200 ]] || fail "POST /files/upload-url: $answer"
url="$(head -n 1 <<<"$answer" | python3 -c 'import sys, json; print(json.load(sys.stdin)["url"])')"
ok "POST /files/upload-url liefert eine signierte S3-Adresse"
code="$(curl -s -o /dev/null -w '%{http_code}' -X PUT -H "Content-MD5: $md5" --upload-file "$blob" "$url")"
[[ "$code" == 200 ]] || fail "Upload in den S3-Speicher: HTTP $code"
ok "1 MB in den S3-Speicher hochgeladen"

step "7. Gemeinsames Kontingent für Locker (Patch 0001)"
printf '{"email": "mitglied@example.org", "password": "Mitglied-Test-456!"}' |
    ente account login --account mitglied --app locker --input - --no-input >/dev/null
ente locker usage --account mitglied | grep -q '/ 100 GB' || fail "Locker meldet nicht 100 GB: $(ente locker usage --account mitglied)"
ok "Locker meldet das gemeinsame Kontingent von 100 GB (ohne Patch: 1 GB)"
ente admin user update-subscription mitglied@example.org --storage 2MB --account home-server --yes >/dev/null 2>&1
# Ab 100 MB prüft museum das Kontingent ohne Zwischenspeicher (kleinere
# Dateien prüft es mit kurzer Verzögerung) und gewährt 50 MB Spielraum.
for app in photos locker; do
    code="$(upload_url "$app" 150000000 | tail -n 1)"
    [[ "$code" == 426 ]] || fail "$app: 150 MB trotz 2 MB Kontingent erlaubt (HTTP $code)"
done
ok "Mit 2 MB Kontingent werden 150 MB in Photos und Locker abgelehnt (HTTP 426)"

step "8. Sicherung und Wiederherstellung"
(cd "$work/server" && ./backup-db.sh --lokal >/dev/null)
archive="$(ls "$work"/server/backups/ente-*.tar.gz | head -n 1)"
ok "backup-db.sh --lokal: $(basename "$archive")"
(cd "$work/server" && echo ja | ./restore-db.sh "$archive" >/dev/null 2>&1)
sleep 3
bytes="$(ente admin user view mitglied@example.org --account home-server --json |
    python3 -c 'import sys, json; print(json.load(sys.stdin)["subscription"]["storageBytes"])')"
[[ "$bytes" == "2097152" ]] || fail "Nach dem Zurückspielen: Kontingent $bytes"
ok "restore-db.sh: Datenbank zurückgespielt, Konten und Kontingent wieder da"

echo; echo "Testlauf erfolgreich."
