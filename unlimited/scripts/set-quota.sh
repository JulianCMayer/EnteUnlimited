#!/usr/bin/env bash
# Setzt das Speicherkontingent eines Kontos nach seinem Speicherbeitrag.
# Regel: 100 GB pro Euro Speicherbeitrag. Der Grundbeitrag von 1 € pro Mitglied
# zählt nicht mit. Das Kontingent gilt gemeinsam für Photos und Locker.
# Siehe unlimited/KOSTENTEILUNG.md.
#
#   set-quota.sh <email> <speicher-euro-pro-monat> [weitere ente-cli-optionen]
#
# Beispiele:
#   set-quota.sh alice@example.com 2                       # 200 GB (3 € gesamt)
#   set-quota.sh bob@example.com 10 --expires 2027-12-31   # 1000 GB (11 € gesamt)
#
# Das Ente-CLI-Konto des Admins kommt aus ENTE_ACCOUNT (Standard: home-server).
# Braucht das Ente-CLI ab Version 0.4 (rust/apps/cli), nicht das alte Go-CLI
# aus cli/. Mit --yes am Ende ohne Rückfrage.
set -euo pipefail

GB_PER_EURO=100

email="${1:?Aufruf: set-quota.sh <email> <speicher-euro> [optionen]}"
euro="${2:?Aufruf: set-quota.sh <email> <speicher-euro> [optionen]}"
shift 2

if ! [[ "$euro" =~ ^[0-9]+$ ]] || (( euro < 1 )); then
    echo "Der Speicherbeitrag muss eine ganze Zahl in Euro sein (1, 2, 5, 10, ...), nicht '$euro'." >&2
    exit 1
fi

storage_gb=$(( euro * GB_PER_EURO ))
account="${ENTE_ACCOUNT:-home-server}"

echo "$email: $euro € Speicherbeitrag (plus 1 € Grundbeitrag) = $storage_gb GB (Photos und Locker gemeinsam)"
exec ente admin user update-subscription "$email" \
    --storage "${storage_gb}GB" \
    --account "$account" \
    "$@"
