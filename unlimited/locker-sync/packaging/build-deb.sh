#!/usr/bin/env bash
# Baut das Installationspaket von Locker-Sync, lokal und im Workflow gleich
# (RELEASE-PLAN.md, „Lokaler Bau“). Ergebnis in target/dist/:
#   ente-locker-sync_<version>_amd64.deb       Paket für die Familie
#   ente-locker-sync-<version>-debug.tar.gz    Zeilentabellen zu genau diesem Bau (nur für Fehlersuche)
#
# Der Release-Bau enthält Zeilentabellen (LOG-PLAN.md, A7). Im Paket bleiben davon nur die
# Funktionsnamen (Backtraces im Log zeigen, wo es war); die Zeilentabellen kosten rund 180 MB und
# liegen deshalb getrennt. Wer Zeilennummern braucht: die .debug-Dateien nach
# /usr/lib/debug/usr/bin/ legen, dann findet Rust sie über den GNU-Debuglink.
#
# Aufruf: packaging/build-deb.sh [--no-build]
# Braucht: cargo, cargo-deb (cargo install cargo-deb --locked), objcopy (binutils).
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" != "--no-build" ]]; then
    cargo build --release --locked
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
paket=target/paket
dist=target/dist
rm -rf "$paket" "$dist"
mkdir -p "$paket/debug" "$dist"

for bin in ente-locker-sync ente-locker-sync-gui; do
    objcopy --only-keep-debug --compress-debug-sections=zlib "target/release/$bin" "$paket/debug/$bin.debug"
    # --strip-debug behält die Symboltabelle (Funktionsnamen in Backtraces).
    objcopy --strip-debug --add-gnu-debuglink="$paket/debug/$bin.debug" "target/release/$bin" "$paket/$bin"
    chmod 755 "$paket/$bin"
done

cargo deb --no-build --no-strip --output "$dist/ente-locker-sync_${version}_amd64.deb"
tar -C "$paket" -czf "$dist/ente-locker-sync-${version}-debug.tar.gz" debug
ls -la "$dist"
