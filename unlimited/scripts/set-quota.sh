#!/usr/bin/env bash
# Setzt das Speicherkontingent eines Kontos nach seinem Monatsbeitrag.
# Regel: 50 GB pro Euro, also 100 GB pro 2 €. Das Kontingent gilt gemeinsam
# für Photos und Locker. Siehe unlimited/KOSTENTEILUNG.md.
#
#   set-quota.sh <email> <euro-pro-monat> [weitere ente-cli-optionen]
#
# Beispiele:
#   set-quota.sh alice@example.com 2                       # 100 GB
#   set-quota.sh bob@example.com 6 --expires 2027-12-31    # 300 GB
#
# Das Ente-CLI-Konto des Admins kommt aus ENTE_ACCOUNT (Standard: home-server).
# Braucht das Ente-CLI ab Version 0.4 (rust/apps/cli), nicht das alte Go-CLI
# aus cli/. Mit --yes am Ende ohne Rückfrage.
set -euo pipefail

GB_PER_EURO=50

email="${1:?Aufruf: set-quota.sh <email> <euro-pro-monat> [optionen]}"
euro="${2:?Aufruf: set-quota.sh <email> <euro-pro-monat> [optionen]}"
shift 2

if ! [[ "$euro" =~ ^[0-9]+$ ]] || (( euro < 2 || euro % 2 != 0 )); then
    echo "Der Beitrag muss in 2-Euro-Stufen angegeben werden (2, 4, 6, ...), nicht '$euro'." >&2
    exit 1
fi

storage_gb=$(( euro * GB_PER_EURO ))
account="${ENTE_ACCOUNT:-home-server}"

echo "$email: $euro € im Monat = $storage_gb GB (Photos und Locker gemeinsam)"
exec ente admin user update-subscription "$email" \
    --storage "${storage_gb}GB" \
    --account "$account" \
    "$@"
