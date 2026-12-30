# Code-Governance für EnteUnlimited

Dieses Repository ist unsere eigene Kopie von [Ente](https://github.com/ente-io/ente) (Upstream). Wir betreiben damit einen eigenen Ente-Server für Familie und Freunde. Dieses Dokument legt fest, wie wir Ente-Code und unsere eigenen Ergänzungen sauber trennen, damit Updates und Security-Fixes von Ente jederzeit ohne Konflikte bei uns ankommen.

Es ist zugleich die Anleitung für jede künftige Arbeit an diesem Repository, auch für Claude-Sessions. **Vor jeder Änderung lesen.**

## Die Regeln in Kürze

1. **Ente-Dateien werden nicht verändert** (auf `main`; einzige Ausnahme ist der [Zweig `locker-web`](#ausnahme-zweig-locker-web)). Alles außerhalb von `unlimited/` und den Workflows `.github/workflows/unlimited-*.yml` gehört Ente und bleibt auf dem Stand von Upstream.
2. **Hier liegt nur, was zum Bauen nötig ist, und unser Sync-Werkzeug.** `unlimited/` enthält die Patches, die Bau-Skripte und `locker-sync/`, ein eigenes Hilfswerkzeug, das nur die Ente-Crates (`rust/crates`) als Bibliothek nutzt und keine Ente-Datei ändert. Betrieb, Server-Konfiguration, Admin-Skripte, Webseiten-Inhalt und Projektnotizen liegen in einem separaten, privaten Betriebs-Repository.
3. **Konfiguration und Admin-Skripte vor Code.** Was sich über `museum.yaml`, Umgebungsvariablen oder die Ente-CLI einstellen lässt, wird so eingestellt.
4. **Code-Änderungen nur als Patch, angewendet beim Bauen.** Patches liegen in `unlimited/patches/` und werden erst beim Bau des Docker-Images auf eine Kopie des Codes angewendet. Im Repository selbst bleibt der Ente-Code unverändert.
5. **Upstream wird automatisch nachgezogen.** Ein nächtlicher Workflow merged `ente-io/ente` `main` in unseren `main`.

## Ausnahme: Zweig `locker-web`

Unsere Locker-Web-App wird laufend weiterentwickelt. Patches würden dabei ständig brechen, deshalb liegt sie auf einem eigenen Zweig (beschlossen am 29.12.2026).

- **Nur auf `locker-web`** wird `web/apps/locker` direkt geändert. Neue Logik kommt in eigene Dateien unter `web/apps/locker/src/unlimited/`, Eingriffe in Ente-Dateien bleiben klein.
- **`main` bleibt unverändert** nach den Regeln oben. `locker-web` wird nie nach `main` gemergt.
- **Ente-Updates:** `unlimited/scripts/merge-main-into-locker-web.sh` holt `main` in den Zweig. Ein Konflikt hält nur die Web-App an, Server-Bau und nächtlicher Sync sind davon unabhängig.
- **Image:** `unlimited/web/locker.Dockerfile`, gebaut vom Workflow `unlimited-locker-web.yml` nach `ghcr.io/juliancmayer/ente-locker-web`. Photos, Konten und Alben bleiben beim Image von Ente.
- Bau-Dateien und Skripte dafür liegen nur auf diesem Zweig.

## Aufbau

```
unlimited/
├── GOVERNANCE.md          dieses Dokument
├── README.md              Kurzüberblick über den Ordner
├── patches/
│   ├── server/            Patches für server/ (museum), nummeriert 0001-…, 0002-…
│   └── cli/               Patches für die Ente-CLI (rust/apps/cli und rust/crates)
├── locker-sync/           Ordner-Sync für Ente Locker (Rust, siehe unten)
└── scripts/
    ├── apply-patches.sh   wendet alle Patches auf ein Verzeichnis an (oder prüft nur)
    ├── build-server.sh    baut das museum-Docker-Image mit unseren Patches
    └── build-cli.sh       baut die Ente-CLI mit unseren CLI-Patches

.github/workflows/
├── unlimited-upstream-sync.yml  holt nachts Ente-Updates und deaktiviert Ente-Workflows
├── unlimited-patch-check.yml    prüft, dass die Patches noch passen und der Server baut
└── unlimited-dependabot-schliessen.yml  schließt Pull Requests von Dependabot
```

Daneben gibt es den Branch `gh-pages`: Er enthält nur die veröffentlichte Infoseite (<https://juliancmayer.github.io/EnteUnlimited/>) und wird aus dem Betriebs-Repository befüllt. Er hat mit dem Ente-Code nichts zu tun.

Die Workflows müssen in `.github/workflows/` liegen, weil GitHub sie nur dort findet. Das Präfix `unlimited-` macht sie als unsere kenntlich. Ente hat keine Dateien mit diesem Präfix, deshalb gibt es auch dort keine Konflikte.

## Upstream-Sync

- **Quelle:** `https://github.com/ente-io/ente`, Branch `main`.
- **Ablauf:** `unlimited-upstream-sync.yml` läuft jede Nacht und lässt sich in GitHub unter *Actions* auch von Hand starten. Er holt Upstream, merged in unseren `main`, prüft die Patches (siehe unten) und pusht.
- **Warum es konfliktfrei ist:** Wir ändern keine Ente-Datei. Ente ändert nichts in `unlimited/`. Ein Merge kann also nur dann scheitern, wenn diese Regel verletzt wurde. Dann ist die Regelverletzung der Fehler, nicht der Sync.
- **Token:** GitHub verbietet dem Standard-Token (`GITHUB_TOKEN`), Dateien unter `.github/workflows/` zu ändern. Upstream ändert dort regelmäßig etwas. Der Sync braucht deshalb ein eigenes Token als Repository-Secret `UPSTREAM_SYNC_TOKEN`: ein *Fine-grained Personal Access Token* nur für dieses Repository mit den Rechten **Contents: Read and write** und **Workflows: Read and write**. Fehlt es, versucht der Workflow es mit dem Standard-Token. Das klappt, solange Upstream keine Workflow-Dateien ändert, und schlägt sonst mit einer klaren Meldung fehl.
- **Fehler:** Schlägt der Sync fehl, schickt GitHub eine Mail an den Repository-Besitzer. Ente-Updates kommen dann erst wieder an, wenn das Problem behoben ist. Also zeitnah ansehen.

### Ente-Workflows im Fork

Das Ente-Repository bringt rund 60 eigene Workflows mit (Builds, Releases, Deployments auf Entes Infrastruktur, Übersetzungen, Linter). Bei uns sind sie nutzlos und teils schädlich, weil sie Secrets erwarten, die wir nicht haben, oder Minuten verbrauchen. Deshalb gilt:

- **Alle Workflows, deren Datei nicht mit `unlimited-` beginnt, sind auf GitHub deaktiviert.** Die Dateien bleiben unverändert im Repository (Regel 1), sie laufen nur nicht.
- Neue Workflows, die Upstream hinzufügt, sind auf GitHub zunächst **aktiv**. Der Sync-Workflow deaktiviert deshalb bei jedem Lauf zuerst alle Workflows ohne `unlimited-`-Präfix über die GitHub-API. Ein neuer Ente-Workflow ist also spätestens nach dem nächsten Sync wieder aus.
- Von Hand geht das unter *Actions → Workflow auswählen → … → Disable workflow*.
- Ente-Workflow-Dateien werden **nicht gelöscht oder geändert**, auch wenn sie stören. Sonst gäbe es bei jedem Sync Konflikte.

### Dependabot

Entes `.github/dependabot.yml` lässt Dependabot auch bei uns Pull Requests für Abhängigkeits-Updates öffnen. Diese ändern Ente-Dateien und werden **nie gemerged, sondern geschlossen**. Abhängigkeits-Updates bekommen wir über den Upstream-Sync, sobald Ente sie übernommen hat. Das Schließen übernimmt `unlimited-dependabot-schliessen.yml` von selbst, ohne `dependabot.yml` zu ändern. Von Hand wieder geöffnete Dependabot-PRs schließt er erneut.

## Konfiguration statt Code

Bevor eine Code-Änderung erwogen wird, prüfen, ob es einen dieser Wege gibt:

1. **`museum.yaml` / Umgebungsvariablen** des Servers (siehe Entes Self-Hosting-Doku unter `docs/docs/self-hosting/`).
2. **Ente-CLI als Admin**, zum Beispiel `ente admin user update-subscription` für Speicherkontingente.
3. **Eigene Admin-Skripte**, die die CLI oder die Admin-API aufrufen.

Server-Konfiguration (Docker-Compose, `museum.yaml`) und Admin-Skripte liegen im Betriebs-Repository, nicht hier. **Geheimnisse wie Passwörter, Schlüssel und Tokens kommen nie in ein Repository.**

## Speicherkontingent: 100 GB pro Euro

Das ist, zusammen mit dem Startkontingent (siehe unten), die einzige fachliche Abweichung von Ente.

- **Pro Euro Speicherbeitrag gibt es 100 GB** (10 € pro TB): 1 € = 100 GB, 2 € = 200 GB, 10 € = 1000 GB.
- Das Kontingent gilt **gemeinsam für Photos und Locker**. Es gibt keine getrennten, künstlichen Grenzen pro App.
- Gesetzt wird es pro Konto per Ente-CLI (`ente admin user update-subscription <email> --storage <n>GB`); im Betrieb übernimmt das ein kleines Skript.

### Warum dafür ein Patch nötig ist

Ente zählt Locker getrennt: Der Server erlaubt in Locker nur 1 GB und 100 Dateien (Gratis-Konto) beziehungsweise 10 GB und 1000 Dateien (zahlendes Konto), und zwar zusätzlich zum Kontingent. Was in Locker liegt, wird bei der Photos-Grenze nicht mitgezählt. Per Admin gesetzte Kontingente gelten bei Ente als Gratis-Plan, unsere Mitglieder hätten in Locker also nur 1 GB. Das lässt sich nicht konfigurieren.

Der Patch `unlimited/patches/server/0001-locker-teilt-kontingent.patch` ändert deshalb zwei Stellen in `server/`:

- `pkg/controller/usage.go`: Locker bekommt keine eigene Grenze mehr. Uploads aus Photos und Locker werden gegen dasselbe Kontingent geprüft, und Locker-Dateien zählen dabei mit.
- `pkg/controller/user/locker_usage.go`: Die Locker-App bekommt als Grenze das gemeinsame Kontingent und die gemeinsame Belegung gemeldet.

Grenze der Lösung: Die offiziellen Ente-Apps prüfen auch selbst, übernehmen aber die Werte des Servers. Die Locker-Web-App sperrt nach `fileLimit` und Kontingent vom Server (im Code geprüft, 20.12.2026); ihre Konstanten 1000 Dateien / 10 GB wählen nur den Fehlertext. Die **Locker-Handy-App** dagegen hat die Grenze fest eingebaut: 1000 Dateien pro Konto (`mobile/packages/accounts/lib/models/user_details.dart`, `_lockerFileLimitPaid`; bei eigenen Servern hebt sie die 100 für Gratis-Konten auf 1000). Sie zeigt „x von 1000“ und blockiert Uploads ab 1000, egal was der Server meldet. Ändern ginge nur mit einer selbst gebauten App. Ausweg: größere Mengen über die Locker-Web-App im Browser hochladen, dort gilt die Server-Grenze. Speicher prüft auch die Handy-App über das Kontingent. Fest bleibt überall 10 GB pro Einzeldatei.

### Startkontingent für neue Konten

Neue Konten starten mit **100 GB** statt der 10 GB von Ente, damit Mitglieder sofort hochladen können, bevor ihr Kontingent gesetzt wird. Der Wert ist im Server fest eingebaut (`server/ente/billing.go`, `FreePlanStorage`) und nicht konfigurierbar, deshalb der Patch `unlimited/patches/server/0002-startkontingent-100-gb.patch`. Bestehende Konten ändert er nicht.

## Patches

- **Ort:** `unlimited/patches/<ordner>/NNNN-kurzer-name.patch`, wobei `<ordner>` der Teil von Ente ist, auf den der Patch wirkt (`server`, `cli`). Patches werden nach Ordner und Nummer angewendet. Patches für Ordner, die im Ziel fehlen, überspringt `apply-patches.sh` (so baut `build-server.sh` nur mit `server/`, `build-cli.sh` nur mit `rust/`).
- **Format:** normales `git diff` relativ zur Wurzel des Repositorys (Pfade `a/server/...`, `b/server/...`).
- **Anwenden:** Nur beim Bauen. `unlimited/scripts/build-server.sh` kopiert `server/` in ein temporäres Verzeichnis, wendet die Patches dort an und baut daraus das Docker-Image. Im Repository bleibt der Ente-Code unverändert.
- **Wenn ein Patch nach einem Ente-Update nicht mehr passt:** Der Sync und `unlimited-patch-check.yml` schlagen fehl, und der Server-Build bricht ab, statt still etwas Falsches zu bauen. Der laufende Server bleibt dabei auf dem alten Image.
- **So wird ein Patch erstellt oder erneuert:**

  ```sh
  git switch -c patch-arbeit
  unlimited/scripts/apply-patches.sh .          # bestehende Patches anwenden (falls vorhanden)
  # ... Änderungen in server/ machen, bauen und testen ...
  git diff -- server/pkg/controller/usage.go > unlimited/patches/server/0001-locker-teilt-kontingent.patch
  git checkout -- server                         # Ente-Dateien wieder auf Upstream-Stand
  git switch main && git branch -D patch-arbeit
  ```

  Danach nur die Patch-Datei committen, nie die geänderte Ente-Datei.
- **Patches klein halten.** Ein Patch soll eine Sache tun und kurz kommentieren, warum (Kommentar mit `unlimited:` im Code). Je kleiner, desto seltener bricht er bei Ente-Updates.
- **Vor jedem neuen Patch fragen:** Geht es auch über Konfiguration oder die CLI? Gibt es das bei Ente vielleicht schon oder bald? Lohnt ein Issue oder Pull Request bei Ente, damit der Patch überflüssig wird?

## Locker-Sync (`unlimited/locker-sync/`)

Ein kleines Kommandozeilenwerkzeug in Rust, das einen lokalen Ordner mit Ente Locker abgleicht (Linux hat dafür keine App). Die erste Ordnerebene wird zur Locker-Sammlung, der Rest des Pfads zum Dateititel.

- **Eigenes Cargo-Projekt**, kein Teil von Entes Rust-Workspace. Es bindet `ente-core`, `ente-collections`, `ente-locker` und `ente-accounts` per Pfad (`../../rust/crates/...`) ein. Verschlüsselung und Protokoll kommen damit aus Entes Code. Der Upload folgt `web/apps/locker/src/services/uploads.ts`.
- **Kein eigenes Login:** Es liest (nur lesend) das Login der Ente-CLI (`ente account login --app locker`). Es speichert und ändert nichts daran.
- **Befehle:** `status` (nur lokal / nur Server / beide) und `push` (lädt nur hoch, was auf dem Server fehlt; löscht und überschreibt nichts; `--dry-run` zeigt vorher den Plan).
- **Bauen:** `cd unlimited/locker-sync && cargo build --release`.
- **Bei Ente-Updates:** Ente hält die Crate-Schnittstellen nicht stabil. Bricht der Bau des Werkzeugs nach einem Upstream-Sync, wird das Werkzeug angepasst. Der Server-Bau ist davon unabhängig.
- **Stand:** Prototyp. Noch ohne `pull`, ohne Erkennung geänderter Dateien. Der mehrteilige Upload (ab 20 MB) ist ungetestet.

## CLI-Patch: Belegung und Einmalcodes

Der Server liefert Admins die Belegung pro Konto (`GET /admin/user`: `storageConsumed`, `photosFileCount`, `lockerFileCount`) und kann Einmalcodes setzen (`POST /admin/user/add-ott`). Die Ente-CLI zeigt die Belegung aber nicht an und hat für Codes keinen Befehl. `unlimited/patches/cli/0001-admin-belegung-und-einmalcode.patch` ergänzt das; der neue Code steht fast ganz in einer eigenen Datei `rust/apps/cli/src/unlimited.rs`, damit der Patch selten bricht:

- `ente admin user view` zeigt zusätzlich belegt, Fotos- und Locker-Dateien (JSON: `usedBytes`, `photosFileCount`, `lockerFileCount`).
- `ente admin user usage [--all]`: alle Konten mit belegt, Kontingent, Prozent und Dateien, dazu die Summe.
- `ente admin user set-code <email> [--code N] [--minutes 30] [--for-app photos]`: setzt einen Code für Registrierung oder Anmeldung, ohne Angabe einen zufälligen 6-stelligen.

Der nächtliche Sync prüft nur die Server-Patches. Passt ein CLI-Patch nach einem Ente-Update nicht mehr, schlägt nur der Patch-Check fehl (Mail an den Besitzer); Ente-Updates für den Server kommen trotzdem an.

Codes gelten nur für die angegebene App (Standard `photos`); wer sich in Locker registriert, braucht `--for-app locker`.

Der Server begrenzt Admin-Aufrufe: `/admin/users` (Liste, also auch `usage`) und `add-ott` je 10 pro Stunde, `/admin/user` 60 pro Stunde. `usage` fragt jedes Konto einzeln ab; bei 25 Konten geht es also etwa zweimal pro Stunde.

```sh
unlimited/scripts/build-cli.sh [ziel]        # baut ./ente (braucht Rust, unter Linux libdbus-1-dev und pkg-config)
```

## CLI-Patch: Aufnahmegerät in der Dateiliste

`unlimited/patches/cli/0002-aufnahmegeraet-in-dateiliste.patch`: `ente photos file list --json` gibt zusätzlich `cameraMake` und `cameraModel` aus (verschlüsselte öffentliche Metadaten, ohne Download; `null`, wenn die hochladende App nichts gespeichert hat). Gebraucht vom Duplikat-Abgleich in EnteOps.

## CLI-Patch: Aufnahmedatum setzen

`unlimited/patches/cli/0003-aufnahmedatum-setzen.patch`: `ente photos set-date --list LISTE [--apply]` setzt das Aufnahmedatum eigener Dateien wie „Datum ändern“ in der App (`dateTime` und `editedTime` in den verschlüsselten öffentlichen Metadaten). LISTE hat je Zeile `ID,JJJJ-MM-TT[THH:MM]` (ohne Uhrzeit 12:00, Zeitzone des Rechners). Ohne `--apply` nur Probelauf. Vor dem Ändern entsteht eine Sicherung der alten Werte; `--restore SICHERUNG --apply` stellt sie wieder her. Test gegen einen lokalen Server in `rust/apps/cli/tests/cli/set_date_museum.rs` (`cargo test -p ente-cli --features museum --test cli set_date`).

## Server bauen und betreiben

```sh
unlimited/scripts/build-server.sh            # baut das Image ente-unlimited/museum:latest
```

Das Image ersetzt in der Docker-Compose-Datei des Servers das offizielle `ghcr.io/ente-io/server`. Nach einem Ente-Update wird neu gebaut und der Container neu gestartet.

## Checkliste für jede Änderung

- [ ] Liegt alles Geänderte in `unlimited/` oder in `.github/workflows/unlimited-*.yml`?
- [ ] `git diff --stat upstream/main -- . ':!unlimited' ':!.github/workflows/unlimited-*'` ist leer (Ente-Dateien unverändert).
- [ ] Code-Änderung an Ente nötig? Dann als Patch in `unlimited/patches/` und `unlimited/scripts/apply-patches.sh --check .` läuft durch.
- [ ] Keine Geheimnisse im Repository.
- [ ] Gehört die Änderung überhaupt hierher (zum Bauen)? Betrieb, Konfiguration und Doku zum Server gehören ins Betriebs-Repository.
- [ ] Doku in `unlimited/` angepasst, wenn sich am Bauverfahren etwas ändert.
