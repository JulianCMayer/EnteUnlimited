# EnteUnlimited: unsere Ergänzungen zu Ente

Dieses Repository ist eine Kopie von [Ente](https://github.com/ente-io/ente), aus der wir das Server-Image für eine eigene Ente-Installation bauen. **Alles, was von uns stammt, liegt in diesem Ordner.** Der Rest des Repositorys ist unverändert der Code von Ente und wird jede Nacht automatisch aktualisiert.

- [GOVERNANCE.md](GOVERNANCE.md): Wie wir unseren Code von Entes Code trennen, Upstream nachziehen und Patches handhaben. Vor jeder Änderung lesen.
- [patches/](patches/): Die wenigen Code-Änderungen an Ente, die beim Bauen angewendet werden (Photos und Locker teilen sich ein Kontingent; neue Konten starten mit 100 GB; die CLI zeigt Admins die Belegung pro Konto und setzt Einmalcodes).
- [locker-sync/](locker-sync/): Sync zwischen einem lokalen Ordner und Ente Locker für Linux, mit Fenster und Hintergrund-Abgleich (Rust).
- [scripts/](scripts/): `apply-patches.sh` (Patches anwenden oder prüfen), `build-server.sh` (museum-Image mit Patches bauen) und `build-cli.sh` (Ente-CLI mit Patches bauen).

## Bauen

```sh
git clone https://github.com/JulianCMayer/EnteUnlimited.git
cd EnteUnlimited
unlimited/scripts/build-server.sh            # Image ente-unlimited/museum:latest
unlimited/scripts/build-cli.sh               # Ente-CLI ./ente mit unseren Admin-Befehlen
```

Das Image ersetzt das offizielle `ghcr.io/ente-io/server` in einer üblichen Ente-Self-Hosting-Installation (siehe `docs/docs/self-hosting/`). Betrieb und Konfiguration unseres eigenen Servers pflegen wir getrennt in einem privaten Repository.

Die Infoseite zu unserem Angebot: <https://juliancmayer.github.io/EnteUnlimited/>
