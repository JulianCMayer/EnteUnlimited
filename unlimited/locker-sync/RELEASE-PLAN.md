# Release-Plan: Bauen, Veröffentlichen, Ausliefern

Arbeitsplan dazu, wie `ente-locker-sync` (Kommandozeile) und `ente-locker-sync-gui` (Fenster)
gebaut, im Repo veröffentlicht und an Familienmitglieder ohne Technikkenntnisse ausgeliefert
werden. Ziel und Sync-Stand: [ZIEL.md](ZIEL.md), [SYNC-PLAN.md](SYNC-PLAN.md). Regeln:
[../GOVERNANCE.md](../GOVERNANCE.md). Das Anwendungs-Log plant [LOG-PLAN.md](LOG-PLAN.md);
hier nur, wo es das Ausliefern berührt.

Haken setzen, wenn ein Schritt gebaut **und** auf einem Mint-Rechner getestet ist.

## Ergebnis in einem Satz

Ein Tag `locker-sync-v0.1.0` startet einen GitHub-Workflow, der in einem Ubuntu-22.04-Container
ein `.deb` für x86_64 baut und mit Prüfsummen als GitHub-Release veröffentlicht. Die Familie lädt
es über einen festen Link herunter, installiert per Doppelklick, und das Fenster meldet später
von selbst, wenn es eine neue Version gibt.

## Was geprüft wurde (Stand 2026-12-21)

- **Repo ist öffentlich.** `JulianCMayer/EnteUnlimited` hat laut GitHub-API
  `"visibility": "public"`. Release-Downloads gehen also ohne Login. Ein eigenes Release-Repo
  oder ein Locker-Link ist nicht nötig.
- **Fester Download-Link möglich.** GitHub leitet
  `https://github.com/JulianCMayer/EnteUnlimited/releases/latest/download/<Datei>` immer auf die
  neueste Fassung um, solange der Dateiname gleich bleibt.
- **Achtung „latest“:** Das Repo ist ein Ente-Fork. Ein Release gilt nur dann als „latest“, wenn
  es das neueste nicht als Vorabversion markierte Release im Repo ist. Wir veröffentlichen hier
  sonst keine Releases; sollte später z. B. ein Server-Release dazukommen, Link anpassen (siehe
  Entscheidung 4).
- **glibc:** Ein Bau auf diesem Rechner (Mint 22.3, glibc 2.39) verlangt `GLIBC_2.39` und
  läuft deshalb **nicht auf Mint 21** (Ubuntu 22.04, glibc 2.35). Mint 22 hat 2.39. Gebaut wird
  deshalb auf Ubuntu 22.04: läuft dann auf Mint 21.x und 22.x.
- **GitHub-Runner `ubuntu-22.04`** wird ab September 2026 abgekündigt und im April 2027
  abgeschaltet. Deshalb nicht `runs-on: ubuntu-22.04`, sondern `runs-on: ubuntu-latest` mit
  `container: ubuntu:22.04`. Das Docker-Image bleibt verfügbar, unabhängig von den Runnern.
- **Gelinkte Bibliotheken:** Das Binary hängt fest nur an `libc`, `libm`, `libgcc_s`. Alles
  Grafische lädt eframe/winit/wgpu zur Laufzeit nach (`dlopen`): `libxkbcommon`,
  `libwayland-client` bzw. X11-Bibliotheken (`libX11`, `libXcursor`, `libXrandr`, `libXi`,
  `libxcb`), `libEGL`/`libGL` oder `libvulkan`. Auf einem Mint mit Cinnamon ist das alles da.
  Im `.deb` trotzdem als Abhängigkeit eintragen, damit eine Minimal-Installation es nachzieht.
- **Renderer:** eframe 0.38 nutzt mit den Standard-Features **wgpu** (Vulkan, Rückfall auf GL).
  Auf alter Hardware oder in VMs ohne 3D kann das scheitern. Notausgang: `WGPU_BACKEND=gl`;
  besser im Code auf `glow` (OpenGL) umstellen oder beides einbauen (siehe Entscheidung 5).
- **Schlüsselbund:** `keyring` mit `async-secret-service` spricht reinen Rust-D-Bus (zbus), es
  braucht keine `libdbus`. Zur Laufzeit muss ein Secret-Service laufen: auf Mint Cinnamon ist
  das `gnome-keyring`, standardmäßig dabei. Abhängigkeit `gnome-keyring | kwalletmanager`
  nicht hart setzen, nur empfehlen (`Recommends`).
- **Dateiauswahl:** `rfd` mit `xdg-portal` braucht `xdg-desktop-portal` und ein Backend
  (`xdg-desktop-portal-xapp` bzw. `-gtk`). Auf Mint 21/22 vorhanden, als `Recommends` eintragen.
- **Bauen braucht nur zwei Ordner.** Die Ente-Crates erben Einstellungen aus
  `rust/Cargo.toml` (`workspace = true`) und haben keine Pfade außerhalb von `rust/`. Ein
  Sparse-Checkout von `rust/` und `unlimited/locker-sync/` reicht und spart Zeit.
- **Locker-Freigabelinks gibt es**, für einzelne Dateien (`POST /files/share-url`,
  `web/apps/locker/src/services/file-links.ts`). Sie brauchen aber eine selbst betriebene
  Share-Web-App (`apps.public-locker` in `museum.yaml`), und jede neue Version hätte einen neuen
  Link. Für Releases deshalb nicht nötig, solange das Repo öffentlich ist.
- ~~Noch nicht im Code: `--version`, Versionsanzeige, App-ID, Icon, `[profile.release]`.~~
  **Erledigt 2026-12-21**, siehe R1 und Testnachweise.

## Umsetzungsstand (2026-12-21)

Lokal gebaut und geprüft, noch nicht installiert, kein Tag, kein Release:

- `ente-locker-sync --version` → `ente-locker-sync 0.1.0 (Commit e19a708f6f, geändert: ja)`;
  `ente-locker-sync-gui --version` gibt dasselbe ohne Fenster aus. Das Fenster zeigt unten rechts
  „Version 0.1.0 (Commit …)“ (`logging::version_line()`, Commit aus `build.rs`).
- Grafik: eframe mit `glow` zusätzlich zu wgpu. Standard ist glow (OpenGL);
  `LOCKER_SYNC_RENDERER=wgpu` wählt wgpu. Scheitert das Öffnen des Fensters mit einem
  Grafikfehler, versucht das Programm einmal die andere Schnittstelle (eframe nutzt die
  Ereignisschleife erneut, `run_and_return`). **Ungetestet**, weil das Fenster in dieser Session
  nicht gestartet wurde.
- App-ID bleibt **`ente-locker-sync`** (war im Fenster schon gesetzt): gleich dem Paket- und
  Programmnamen, deshalb heißen `.desktop`-Datei und Icon ebenso und `StartupWMClass` passt. Die
  im Plan vorgeschlagene umgekehrte Domain bringt für ein privates Paket nichts.
- `packaging/ente-locker-sync.desktop` (geprüft mit `desktop-file-validate`), Icons aus
  `assets/` nach `hicolor` (16 bis 512 px und SVG), `CHANGELOG.md`.
- `[package.metadata.deb]` in `Cargo.toml`, `packaging/build-deb.sh` für lokal und Workflow.
- `.github/workflows/unlimited-locker-sync-release.yml` angelegt, YAML geprüft, **nie gelaufen**.
- **Größe:** `debug = "line-tables-only"` (LOG-PLAN.md, A7) macht das Fenster-Binary 230 MB und
  die Kommandozeile 85 MB groß; die Zeilentabellen sind rund 180 MB davon. `build-deb.sh` trennt
  sie deshalb ab: Im Paket bleiben die Binaries mit Funktionsnamen (Backtraces im Log zeigen die
  Funktion, aber keine Zeile), zusammen 65 MB, das `.deb` hat 15 MB. Die Zeilentabellen liegen
  als `ente-locker-sync-<version>-debug.tar.gz` (56 MB) im Release; bei Bedarf nach
  `/usr/lib/debug/usr/bin/` legen, dann findet Rust sie über den GNU-Debuglink. LTO und
  `codegen-units = 1` sind nicht eingeschaltet (Bauzeit), Größe reicht so.
- Ein Bau für Mint 21 (Ubuntu 22.04) ging lokal nicht: kein Docker, kein Podman. Das lokale
  Paket hat deshalb korrekt `Depends: libc6 (>= 2.39)` (nur Mint 22). Der Mint-21-Bau entsteht
  erst im Workflow.

## Paketform

| | `.deb` | AppImage | tar.gz + Skript | Flatpak |
|---|---|---|---|---|
| Installation auf Mint | Doppelklick, Passwort, fertig | Datei ausführbar machen, starten | Terminal nötig | eigener Remote oder Flathub |
| Menüeintrag, Icon | ja, systemweit | nur mit Zusatzwerkzeug | per Skript | ja |
| Mehrere Nutzer am Rechner | einmal für alle | jeder selbst | jeder selbst | ja |
| Hintergrunddienst (systemd --user) | Unit systemweit mitliefern | schwierig (Pfad ändert sich) | per Skript | Sandbox steht im Weg |
| Schlüsselbund, beliebiger Ordner | direkt | direkt | direkt | nur mit Ausnahmen in der Sandbox |
| Entfernen | Anwendungsverwaltung | Datei löschen | Skript | Anwendungsverwaltung |
| Stolpersteine | braucht Admin-Passwort | FUSE 2 fehlt auf neueren Ubuntus | kein Doppelklick | viel Aufwand, Sandbox |

**Empfehlung: `.deb` als einziges Paket für die Familie**, gebaut mit `cargo-deb` aus
`Cargo.toml`. Begründung: Auf Mint öffnet ein Doppelklick die Paketinstallation; danach gibt es
einen Menüeintrag „Locker-Sync“ mit Icon, die Kommandozeile liegt im `PATH`, und mehrere
Personen auf einem Rechner nutzen dieselbe Installation. Der spätere Hintergrunddienst
(Meilenstein 9) passt dazu: Er ist Teil von `/usr/bin/ente-locker-sync` (`ente-locker-sync dienst`)
und startet über XDG-Autostart. Die Datei `~/.config/autostart/ente-locker-sync-dienst.desktop`
legt das Fenster pro Person an, wenn „Im Hintergrund abgleichen“ eingeschaltet wird (Entscheidung
SYNC-PLAN M9/1, vorläufig nach Vorschlag 2026-12-21). Kein Paket schaltet für alle Nutzer etwas
ein, und das Paket liefert keine systemd-Unit.

Zusätzlich ein **tar.gz mit beiden Binaries** für Tests und für Rechner ohne Admin-Rechte (kein
Installationsskript, nur eine LIES-MICH-Datei).

AppImage und Flatpak nicht: AppImage scheitert auf neueren Systemen ohne `libfuse2`, braucht
Extra-Schritte für Menüeintrag und Dienst; Flatpak kostet viel und die Sandbox kollidiert mit
beliebigen Sync-Ordnern und dem Hintergrunddienst.

### Inhalt des `.deb`

Stand wie gebaut (2026-12-21):

- `/usr/bin/ente-locker-sync`, `/usr/bin/ente-locker-sync-gui` (ohne Zeilentabellen, mit
  Funktionsnamen)
- `/usr/share/applications/ente-locker-sync.desktop` (Name „Locker-Sync“, Kategorie
  `Network;FileTransfer;`, `StartupWMClass=ente-locker-sync` passend zur App-ID)
- `/usr/share/icons/hicolor/{16x16,…,512x512}/apps/ente-locker-sync.png` und
  `scalable/apps/ente-locker-sync.svg`
- keine systemd-Unit: Der Hintergrunddienst (Meilenstein 9) steckt in `ente-locker-sync`
  (`dienst`), die Autostart-Datei legt die App pro Person an
- `/usr/share/doc/ente-locker-sync/` mit `copyright` (AGPL-3.0-Text) und `CHANGELOG.md`
- `Depends`: `$auto` (von `dpkg-shlibdeps` aus dem Bau ermittelt: auf Ubuntu 22.04
  `libc6 (>= 2.35)`, auf diesem Rechner `>= 2.39`), `libxkbcommon0`, `libegl1 | libgl1`;
  `Recommends`: `gnome-keyring | kwalletmanager`, `xdg-desktop-portal`,
  `xdg-desktop-portal-xapp | xdg-desktop-portal-gtk`. Vulkan nicht mehr, weil glow Standard ist.
- Paketversion `0.1.0-1` (cargo-deb hängt die Revision `-1` an), Dateiname ohne Revision.
- Keine Maintainer-Skripte, die Dienste starten oder Nutzerdaten anlegen. Deinstallieren lässt
  `~/.config`, `~/.local/state`, `~/.local/share` und den Schlüsselbund unberührt.

## Bauen in GitHub Actions

Workflow `.github/workflows/unlimited-locker-sync-release.yml` (Präfix nach GOVERNANCE):

- **Auslöser:** Push eines Tags `locker-sync-v*` und von Hand (`workflow_dispatch`, dann nur
  bauen, kein Release). Zusätzlich ein kleiner Prüf-Job bei Änderungen unter
  `unlimited/locker-sync/**` oder `rust/crates/**` (bauen + `cargo test`), damit ein
  Upstream-Sync, der die Crates bricht, auffällt, bevor man ein Release machen will.
- **Umgebung:** `runs-on: ubuntu-latest`, `container: ubuntu:22.04`. Darin `build-essential`,
  `pkg-config`, `curl`, `git` installieren, Rust per rustup in der Version, die lokal getestet
  wurde (fest eingetragen, z. B. `1.100.1`; `edition = "2024"` braucht mindestens 1.85).
- **Checkout:** `actions/checkout` per Commit-Hash gepinnt wie in den anderen Workflows,
  `persist-credentials: false`, Sparse-Checkout `rust/` und `unlimited/locker-sync/`.
- **Bauen:** `cargo build --release --locked` im Ordner `unlimited/locker-sync`, dann
  `cargo deb --no-build`. Cache für `~/.cargo/registry` und `target/` (`actions/cache`).
- **Prüfen im selben Job:** `cargo test --locked`; `ente-locker-sync --version` muss die
  Tag-Version ausgeben (Tag ≠ `Cargo.toml`-Version → Abbruch); `objdump -T` darf kein
  `GLIBC_2.3[6-9]` zeigen; `dpkg-deb --info` und `--contents` ins Log.
- **Veröffentlichen:** Release mit Name „Locker-Sync 0.1.0“, Text aus dem Changelog-Abschnitt
  der Version, Dateien:
  - `ente-locker-sync_0.1.0_amd64.deb` (versioniert)
  - `ente-locker-sync_amd64.deb` (gleicher Inhalt, fester Name für den „latest“-Link)
  - `ente-locker-sync-0.1.0-x86_64-linux.tar.gz`
  - `ente-locker-sync-0.1.0-debug.tar.gz` (Zeilentabellen, nur für die Fehlersuche)
  - `SHA256SUMS`
  - `version.txt` (nur die Versionsnummer, für den Update-Hinweis)
- **Rechte:** `permissions: contents: write` nur im Release-Job, sonst `read`. Hochladen mit
  `gh release create` über `GITHUB_TOKEN` (kein eigenes Token nötig) oder einer gepinnten
  Release-Action.
- **ARM64:** vorerst nicht. Linux Mint gibt es nur für x86_64; ein Raspberry Pi o. Ä. ist nicht
  Teil des Ziels. Später leicht ergänzbar: zweiter Job auf `ubuntu-24.04-arm` mit demselben
  Container (für öffentliche Repos kostenlos).

## Download für die Familie

- **Ein fester Link**, der immer auf die neueste Version zeigt:
  `https://github.com/JulianCMayer/EnteUnlimited/releases/latest/download/ente-locker-sync_amd64.deb`
- Den Link auf der Infoseite (<https://juliancmayer.github.io/EnteUnlimited/>, wird aus dem
  Betriebs-Repo befüllt) mit einer bebilderten Kurzanleitung verlinken: „Herunterladen →
  Doppelklick → Paket installieren → Passwort → im Menü ‚Locker-Sync‘ öffnen“. Die Anleitung
  gehört ins Betriebs-Repo, nicht hierher.
- Optional eine kurze Weiterleitung unter der eigenen Domain (z. B.
  `https://enten.download/linux`), damit man den Link am Telefon diktieren kann (Entscheidung 4).

## Updates

**Stufe 1 (mit dem ersten Release): Hinweis im Fenster.**
- Das Fenster lädt höchstens einmal am Tag
  `…/releases/latest/download/version.txt` (fester Link, kein GitHub-API-Limit, keine
  Anmeldung, keine Nutzerdaten in der Anfrage außer dem üblichen User-Agent) und vergleicht mit
  der eigenen Version.
- Ist sie neuer: ein ruhiger Hinweis oben „Version 0.2.0 ist verfügbar – Herunterladen“. Der
  Knopf öffnet den festen `.deb`-Link im Browser; installiert wird wie beim ersten Mal.
- Abschaltbar in den Einstellungen; Fehler beim Abruf werden still ignoriert (nur ins Log).
- Der Hintergrunddienst prüft nicht, nur das Fenster.

**Stufe 2 (später, nur wenn Stufe 1 lästig wird): eigenes apt-Repository**, z. B. auf
`gh-pages` oder unter der eigenen Domain, signiert mit einem eigenen GPG-Schlüssel. Dann kommen
Updates über die Mint-Aktualisierungsverwaltung, die die Familie ohnehin kennt. Kosten: ein
Schlüssel, der als Repository-Secret im Workflow signiert, und ein einmaliger
Einrichtungsschritt pro Rechner (am besten ein kleines `.deb`, das die Quelle einträgt).

**Nicht:** Selbstaktualisierung durch die App. Das bräuchte Root-Rechte (`pkexec`) aus einem
laufenden Programm und eine eigene Signaturprüfung – viel Angriffsfläche für wenig Nutzen.

## Vertrauen und Sicherheit

- **Prüfsummen:** `SHA256SUMS` im Release; der Workflow schreibt sie nach dem Bau.
- **Herkunftsnachweis:** `actions/attest-build-provenance` erzeugt für jede Datei eine von
  GitHub signierte Bescheinigung, dass sie aus diesem Workflow und diesem Commit stammt
  (kostenlos für öffentliche Repos, ohne eigenen Schlüssel). Prüfen mit
  `gh attestation verify` – für Julian, nicht für die Familie.
- **Eigene GPG-Signatur** erst mit Stufe 2 (apt-Repository); vorher bringt sie der Familie nichts.
- **Keine Geheimnisse im Bau:** Der Workflow braucht nur `GITHUB_TOKEN`. Im Paket stehen keine
  Zugangsdaten, kein Konto, kein Token. Die Server-Adresse `https://api.enten.download` ist nur
  Vorbelegung (`settings.rs`, `DEFAULT_SERVER`) und im Fenster änderbar.
- **Lieferkette:** Actions per Commit-Hash pinnen (wie bisher), `--locked` bauen, Rust-Version
  fest. Tags `locker-sync-v*` in den Repository-Einstellungen schützen (nur der Besitzer darf sie
  setzen).
- **Upstream-Sync und Releases:** Der nächtliche Sync verändert `rust/crates`. Ein Release baut
  immer genau den getaggten Commit; was zwischen zwei Releases von Ente kommt, landet erst beim
  nächsten Tag beim Nutzer, nachdem es getestet ist.
- **Lizenz:** Die Ente-Crates stehen unter AGPL-3.0. Das Paket enthält deshalb einen
  Lizenzhinweis und einen Verweis auf den Quellcode (Commit-Link). Vor dem ersten Release prüfen,
  welche Lizenz `locker-sync` selbst bekommt (Entscheidung 6).

## Versionierung

- **Eine Versionsnummer:** `version` in `unlimited/locker-sync/Cargo.toml`, nach SemVer. Bis
  zum ersten Familien-Release `0.x`; `1.0.0`, wenn Meilenstein 9 fertig ist.
- **Tag:** `locker-sync-v<version>`. Das Präfix trennt unsere Tags sicher von Entes
  (`photos-v…`, `auth-v…` usw.), falls die einmal ins Repo kommen.
- **Sichtbar:** `ente-locker-sync --version` und im Fenster unten oder im „Über“-Dialog:
  `Locker-Sync 0.1.0 (a1b2c3d, Ente rust/ vom 2026-12-21)`. Commit und Datum kommen über
  Umgebungsvariablen aus dem Bau (`option_env!`), lokal ohne sie „lokaler Bau“.
- **Ente-Crates:** Sie tragen alle die Version `0.0.0`; ihr Stand ist der Commit. Deshalb steht
  der Commit in der Versionsanzeige und im Release-Text („gebaut aus Commit … von `main`“).
- **Changelog:** `unlimited/locker-sync/CHANGELOG.md`, je Version ein Abschnitt in einfacher
  Sprache („Neu“, „Behoben“), oben `## Unveröffentlicht`. Der Workflow übernimmt den Abschnitt
  der Version in den Release-Text und bricht ab, wenn er fehlt.
- **Log:** Die Version gehört in die erste Zeile jedes Logs (siehe LOG-PLAN.md), damit eine
  zugeschickte Logdatei sagt, welche Fassung lief.

## Lokaler Bau auf diesem Rechner

Für Tests vor dem ersten echten Release (Mint 22.3, Rust in `~/.cargo`):

```bash
cd unlimited/locker-sync
cargo install cargo-deb --locked   # einmalig, getestet mit 3.8.0
packaging/build-deb.sh             # baut release, trennt Debug-Infos, baut das .deb
```

Das Paket liegt dann unter `target/dist/`. Es läuft **nur auf Mint 22** (glibc 2.39). Für
einen Mint-21-tauglichen Bau lokal denselben Container wie in Actions nutzen
(`docker run --rm -v "$PWD/../..":/src -w /src/unlimited/locker-sync ubuntu:22.04 …`) oder einen
`workflow_dispatch`-Lauf starten und das Artefakt herunterladen.

Testinstallation:

```bash
sudo apt install ./target/dist/ente-locker-sync_0.1.0_amd64.deb
```

Danach im Menü „Locker-Sync“ öffnen. Entfernen: `sudo apt remove ente-locker-sync`
(Einstellungen und Schlüsselbund bleiben).

## Meilensteine

### R1: Vorbereitung im Code

- [x] `--version` für die Kommandozeile (`#[command(version, long_version)]`) und das Fenster
      (`ente-locker-sync-gui --version`), Version und Commit unten im Fenster.
- [x] App-ID: bleibt `ente-locker-sync` (im Fenster schon gesetzt), `.desktop` und Icon heißen
      ebenso; Fenster-Icon `assets/icon-256.png` war schon eingebaut.
- [x] Icon (SVG und 16–512 px) liegt unter `assets/`, `.desktop` unter `packaging/`.
- [x] `[profile.release]`: bleibt `debug = "line-tables-only"` (LOG-PLAN.md); die Größe löst
      `packaging/build-deb.sh` durch Abtrennen der Zeilentabellen (siehe Umsetzungsstand).
- [ ] Renderer: glow als Standard mit Rückfall auf wgpu ist gebaut; **Test fehlt** (Fenster auf
      diesem Rechner, dann in einer VM ohne 3D-Beschleunigung, einmal mit
      `LOCKER_SYNC_RENDERER=wgpu`).
- [x] `CHANGELOG.md` angelegt.
- [x] `[package.metadata.deb]` für `cargo-deb`: Pfade, Abhängigkeiten, Beschreibung, Lizenz.

### R2: Lokales Paket

- [x] `packaging/build-deb.sh` lokal, Paket mit `dpkg-deb --info/--contents` geprüft.
- [ ] Installieren auf diesem Rechner (`sudo apt install ./target/dist/…deb`, **Nutzer**),
      Menüeintrag, Icon, Start, Anmelden, ein Sync.
- [ ] Deinstallieren: Einstellungen, Zustand und Schlüsselbund bleiben; Neuinstallation findet
      alles wieder.

### R3: Workflow

- [x] `unlimited-locker-sync-release.yml` angelegt: Container `ubuntu:22.04`, Git vor dem
      Checkout (sonst fehlt der Commit), Sparse-Checkout, Cache, Tests, Bau, glibc-Prüfung
      (Abbruch über `GLIBC_2.35`), Versionsprüfung (Tag = `Cargo.toml`, Changelog-Abschnitt
      vorhanden), `build-deb.sh`, Artefakt. Release-Job außerhalb des Containers mit
      `gh release create`; Vorabversionen (`-rc.1`) werden nie „latest“.
- [x] Prüf-Job bei Änderungen an `unlimited/locker-sync/**`, `rust/crates/**`, `rust/Cargo.toml`
      (derselbe Job ohne Release).
- [ ] Herkunftsnachweis: Schritt steht auskommentiert im Workflow, weil der Commit-Hash von
      `actions/attest-build-provenance` hier nicht geprüft werden konnte. Pinnen und einschalten.
- [ ] Workflow committen und pushen (**Nutzer**), dann Probelauf per `workflow_dispatch`,
      Artefakt auf Mint 21 und 22 testen.
- [ ] GOVERNANCE.md und `unlimited/README.md`: neuen Workflow und Release-Ablauf eintragen.
- [ ] Erstes Release als Vorabversion: Version in `Cargo.toml` und Changelog auf
      `0.1.0-rc.1`, Tag `locker-sync-v0.1.0-rc.1` (**Nutzer**), Download über den versionierten
      Link testen.

### R4: Erstes Familien-Release

- [ ] Testplan unten vollständig grün.
- [ ] Tag `locker-sync-v0.1.0`, Release prüfen, fester Link funktioniert.
- [ ] Kurzanleitung mit Bildern auf der Infoseite (Betriebs-Repo).
- [ ] Installation bei Mutter und Schwester begleiten (vor Ort oder per Fernwartung), Version
      im Fenster ablesen lassen.

### R5: Updates

- [ ] Update-Hinweis im Fenster über `version.txt` (Stufe 1), abschaltbar.
- [ ] Test: altes Paket installiert, neues Release, Hinweis erscheint, Update per Doppelklick,
      Einstellungen und Konten bleiben.
- [ ] Erst wenn nötig: apt-Repository (Stufe 2).

### R6: Hintergrunddienst im Paket (mit Meilenstein 9 aus ZIEL.md)

Geändert mit Meilenstein 9 (vorläufig nach Vorschlag 2026-12-21, Nutzer bestätigt noch): keine
systemd-Unit. Dienst und Symbol sind ein Prozess `ente-locker-sync dienst`, gestartet über
XDG-Autostart (Begründung: SYNC-PLAN.md, Meilenstein 9, Entscheidung 1).

- [x] ~~systemd-User-Unit im Paket~~ entfällt; Einschalten pro Person im Fenster („Im
      Hintergrund abgleichen“) oder mit `ente-locker-sync hintergrund an`.
- [x] Symbol und Dienst starten über XDG-Autostart (`~/.config/autostart/`, von der App
      angelegt, nicht vom Paket). `Exec` zeigt auf das Programm neben dem Fenster, im Paket also
      `/usr/bin/ente-locker-sync`.
- [ ] Nach einem Update läuft der alte Dienst bis zur nächsten Anmeldung weiter. Vorschlag: Das
      Fenster vergleicht die Version in `dienst.json` mit seiner eigenen und bietet „Hintergrund
      neu starten“ an. Noch nicht gebaut.
- [ ] Test im Paket: installieren, Schalter an, ab- und anmelden, Symbol erscheint.

## Testplan

Vor jedem Release, mindestens vor dem ersten:

1. **Frische Mint-VM** (VirtualBox oder GNOME Boxes), je eine mit **Mint 21.3** und **Mint
   22.x** Cinnamon, ohne Entwicklerpakete. In einer VM fehlt oft 3D-Beschleunigung: guter Test
   für den Renderer.
2. **Zweiter Nutzer auf diesem Rechner** (eigenes Linux-Konto): prüft, dass die Installation
   für alle gilt, Einstellungen, Schlüsselbund und Zustand aber getrennt sind.
3. Prüfschritte je Umgebung:
   - [ ] Download über den festen Link im Browser, Doppelklick, Installation mit Passwort.
   - [ ] Menüeintrag mit Icon, Fenster öffnet, zeigt Version.
   - [ ] Anmelden mit Testkonto auf `https://api.enten.download`, Schlüsselbund fragt ggf. nach
         Entsperren, nach Neustart des Rechners bleibt man angemeldet.
   - [ ] Ordner wählen (Portal-Dialog), Abgleich in beide Richtungen mit Testdateien.
   - [ ] `ente-locker-sync --version` und `status` im Terminal.
   - [ ] Deinstallieren und neu installieren: Daten bleiben.
   - [ ] Update von der Vorversion (ab dem zweiten Release).
   - [ ] Unter Wayland (Mint 22 bietet eine experimentelle Wayland-Sitzung) und unter X11.
4. Prüfsumme des heruntergeladenen Pakets gegen `SHA256SUMS` vergleichen.

## Offene Entscheidungen

Alle acht sind **vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch**. Gebaut ist
jeweils die vorläufige Festlegung.

1. **Paketform: `.deb`** (plus tar.gz für Tests). *Vorläufig nach Vorschlag (2026-12-21), Nutzer
   bestätigt noch.* Haben Mutter und Schwester das Admin-Passwort ihres Rechners?
   **Ohne Admin-Passwort** lässt sich das `.deb` nicht installieren: Die Paketinstallation fragt
   nach dem Passwort eines Kontos mit Verwaltungsrechten und bricht sonst ab; jedes Update ebenso.
   Dann bleiben drei Wege: (a) jemand mit Admin-Passwort installiert einmal und bei jedem Update
   (vor Ort oder per Fernwartung); (b) das tar.gz in den eigenen Ordner entpacken
   (`~/.local/bin`), was ein kleines Einrichtungsskript für Menüeintrag und Icon unter
   `~/.local/share/` bräuchte, das es noch nicht gibt; (c) ihr Konto bekommt Verwaltungsrechte.
   Empfehlung bei fehlendem Passwort: (a) für den Anfang, (b) nur bauen, wenn Updates häufig
   werden.
2. **Mint-Versionen: Mint 21.x und 22.x** (Bau auf Ubuntu 22.04). *Vorläufig nach Vorschlag
   (2026-12-21), Nutzer bestätigt noch.* Nur Mint 22 würde den Bau auf `ubuntu-24.04`
   vereinfachen.
3. **Updates: Stufe 1**, Hinweis im Fenster, Klick lädt das neue Paket. *Vorläufig nach Vorschlag
   (2026-12-21), Nutzer bestätigt noch.* Der Hinweis ist noch nicht gebaut (R5); `version.txt`
   liefert der Workflow schon mit.
4. **Download-Link: GitHub-„latest“-Link direkt.** *Vorläufig nach Vorschlag (2026-12-21), Nutzer
   bestätigt noch.* Eine Weiterleitung unter der eigenen Domain (z. B. `enten.download/linux`)
   kann später dazukommen (Betriebs-Repo).
5. **Renderer: glow (OpenGL) als Standard**, wgpu als automatischer Rückfall und per
   `LOCKER_SYNC_RENDERER=wgpu`. *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
   Beide sind eingebaut; wgpu ganz zu entfernen spart Größe, nimmt aber den Rückfall.
6. **Lizenz: AGPL-3.0-only** (`license` in `Cargo.toml`, Text aus `../../LICENSE` im Paket).
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
7. **App-ID und Paketname: `ente-locker-sync`** für beides. *Vorläufig nach Vorschlag
   (2026-12-21), Nutzer bestätigt noch.* Geändert gegenüber dem ersten Vorschlag
   (`download.enten.LockerSync`): Das Fenster nutzte schon `ente-locker-sync`, und ein Name für
   alles ist einfacher. Der Name „Ente“ ist eine Marke von Ente; für den privaten Gebrauch
   unkritisch, Alternative wäre `enten-locker-sync`.
8. **Erstes Release: als begleitete Vorabversion (`0.1.0-rc.1`)**, sobald R2 auf diesem Rechner
   grün ist; das Familien-Release `0.1.0` nach dem Testplan. *Vorläufig nach Vorschlag
   (2026-12-21), Nutzer bestätigt noch.*

## Testnachweise

| Datum | Was | Ergebnis |
|---|---|---|
| 2026-12-21 | `cargo build`, `cargo test --lib` | ok, 35 Tests grün |
| 2026-12-21 | `cargo build --release --locked` auf Mint 22.3, Rust 1.100.1 | ok, 3 min 21 s |
| 2026-12-21 | `--version` beider Programme (Release und aus dem Paket entpackt) | `0.1.0 (Commit e19a708f6f, geändert…)` |
| 2026-12-21 | glibc-Bedarf des lokalen Baus (`objdump -T`) | Kommandozeile `GLIBC_2.34`, Fenster `GLIBC_2.39` (`pidfd_spawnp`, schwach gebunden) → nur Mint 22 |
| 2026-12-21 | `ldd` Fenster | nur `libc`, `libm`, `libgcc_s`; Grafik wird zur Laufzeit geladen |
| 2026-12-21 | `packaging/build-deb.sh` mit cargo-deb 3.8.0 | `.deb` 15 MB (installiert 64 MB), Debug-Archiv 56 MB |
| 2026-12-21 | `dpkg-deb --info/--contents` | Binaries, `.desktop`, Icons 16–512 und SVG, `copyright`, Changelog; `Depends: libc6 (>= 2.39), libegl1 \| libgl1, libxkbcommon0` |
| 2026-12-21 | Binaries im Paket: Symboltabelle und Debuglink | 101.704 Symbole, `.gnu_debuglink` gesetzt |
| 2026-12-21 | `desktop-file-validate` | ok |
| 2026-12-21 | Workflow-YAML (`yaml.safe_load`) | ok; nicht gelaufen |
