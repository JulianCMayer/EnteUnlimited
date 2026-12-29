#!/usr/bin/env bash
# Holt den Stand von main (mit den nächtlichen Ente-Updates) in den Zweig
# locker-web und pusht ihn. Bei einem Konflikt bricht es ab und ändert nichts.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
[ "$(git branch --show-current)" = locker-web ] || { echo "Erst: git switch locker-web" >&2; exit 1; }

git fetch origin main locker-web
git merge --ff-only origin/locker-web
if ! git merge --no-edit origin/main; then
    git merge --abort
    echo "Konflikt zwischen main und locker-web: bitte von Hand lösen." >&2
    exit 1
fi
git push origin locker-web
