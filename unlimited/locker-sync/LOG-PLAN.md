# Plan Meilenstein 8: Anwendungs-Log, Bestätigungen und Fortschritt

Gehört zu [ZIEL.md](ZIEL.md) und [SYNC-PLAN.md](SYNC-PLAN.md) (Abschnitt „Meilenstein 8“).
Stand: 2026-12-21, Code-Stand `e19a708f6f` plus die laufenden Änderungen auf `claude/locker-sync`.

- **Teil 1: Anwendungs-Log und Fehlerbericht** — von „Ziel“ bis Checkliste A–F.
- **Teil 2: Bestätigungen, Fortschritt, Konflikt-Anzeige, Kommandozeile** — ab
  [„Teil 2“](#teil-2-bestätigungen-fortschritt-konflikt-anzeige-kommandozeile), Checkliste G, H, J, K.

Die Umsetzung beginnt erst nach Meilenstein 6+7 (Konten, Roots, Tag-Auswahl), weil beide
dieselben Dateien ändern (`settings.rs`, `worker.rs`, `bin/gui.rs`, `main.rs`, `engine.rs`).
Teil 2 setzt auf das Mehrkonto-Modell aus M6+7 auf; die Annahmen dazu stehen am Anfang von
Teil 2 und werden vor dem Start gegen den dann fertigen Code geprüft.

---

# Teil 1: Anwendungs-Log und Fehlerbericht

## Ziel

Wenn bei Mutter oder Schwester etwas schiefgeht, drücken sie im Fenster auf **„Fehlerbericht
speichern“** und schicken die ZIP-Datei, die dann auf dem Schreibtisch liegt. Daraus muss sich
ohne Rückfragen ablesen lassen:

1. **Welche Version** lief, auf welchem System, mit welchen Einstellungen.
2. **Was die Person getan hat** (welcher Knopf, welcher Ordner, welche Anmeldestufe).
3. **Was das Programm getan hat**: jede Netzwerkanfrage mit Ergebnis und Dauer, jede
   Dateiaktion, jede Entscheidung des Abgleichs.
4. **Was schiefging**: der Fehler mit seiner vollständigen Ursachenkette, bei einem Absturz mit
   Stack-Trace, und ob der vorige Lauf unerwartet geendet hat.

Und es darf **nie ein Geheimnis** darin stehen (Passwort, Codes, Token, Schlüssel, signierte
Adressen, Wiederherstellungsschlüssel), auch nicht aus Versehen in einer Fehlermeldung.

Abgrenzung: Die **Statusdatei** (`<root-id>-status.csv`, Stand pro Datei) bleibt, wie sie ist.
Das Log ist die **Geschichte** (was wann passiert ist), die Statusdatei der **Stand**. Das bisher
flüchtige Protokoll im Fenster wird künftig aus derselben Quelle gespeist wie das Log.

## Bestandsaufnahme: Was heute verloren geht

Heute gibt es kein Log. Die Kommandozeile schreibt mit `println!`, das Fenster zeigt
`Event::Log` (höchstens 200 Zeilen, nur im Speicher) und `Event::Error` (nur die letzte Meldung).
Beim Schließen ist alles weg. Die folgenden Stellen verschlucken Fehler oder zeigen sie nur kurz
an (Zeilennummern zum Stand oben):

### Fehler, die ganz verschwinden

| Stelle | Was passiert | Folge für die Fehlersuche |
|---|---|---|
| `bin/gui.rs:105, 130, 156, 226` `let _ = self.settings.save()` | Einstellungen nicht speicherbar (Platte voll, Rechte) | Ordner/Server „vergisst“ sich beim nächsten Start, ohne Spur |
| `settings.rs:36–42` `Settings::load` mit `.ok()` | Kaputte oder unlesbare `settings.json` → still Standardwerte | Nutzerin sieht plötzlich den falschen Ordner, kein Hinweis warum |
| `bin/gui.rs:51, 76` `let _ = cmd.send(...)` | Arbeiter-Thread ist tot (Panic) → Knöpfe tun nichts mehr | Fenster wirkt eingefroren, „Bitte warten …“ für immer |
| `worker.rs:82–86` Schleife ohne `catch_unwind` | Panic im Arbeiter beendet den Thread; `Busy(false)` kommt nie | wie oben; Panic-Text landet nur auf stderr (unsichtbar im Fenster) |
| `worker.rs:105, 227` `let _ = events.send(...)` | Fenster schon zu | harmlos, aber Meldung fehlt im Log |
| `worker.rs:195` `let _ = client.logout().await` | Abmelden am Server schlägt fehl | Sitzung bleibt am Server offen, keine Spur |
| `account.rs:107`, `vault.rs:169` `if let Ok(Some(..)) = request_pq_key(..)` | Abruf des PQ-Schlüssels scheitert still | spätere Fehler beim Teilen/Entschlüsseln ohne Ursache |
| `download.rs:72` `eprintln!` bei Download-Wiederholung | Im Fenster unsichtbar, in der CLI ohne Zeitstempel | Wackelige Leitung ist nicht erkennbar |
| `download.rs:42, 68, 75` `let _ = fs::remove_file(partial)` | `.partial` bleibt liegen | Reste im Ordner ohne Erklärung |
| `download.rs:82` `let _ = ... set_modified(time)` | Änderungszeit nicht gesetzt | Datei gilt beim nächsten Lauf als „lokal geändert“ → wird neu gehasht/hochgeladen, rätselhaft |
| `engine.rs:373` `let _ = fs::remove_file(&target)` | Halbe Sicherung bleibt im Versionsordner | Verwirrende Dateien in `versionen/` |
| **`engine.rs:520`** `let _ = fs::rename(&saved, &local.path)` | **Zurücklegen der gesicherten Fassung scheitert** nach misslungenem Ersetzen | **Die Datei fehlt im Sync-Ordner und liegt nur noch im Versionsordner.** Muss als ERROR mit beiden Pfaden ins Log und ins Fenster. |
| `upload.rs:124–145` drei Versuche, nur der letzte Fehler bleibt | Ursachen der ersten zwei Versuche gehen verloren | Man sieht nicht, ob es dreimal derselbe Fehler war |
| `upload.rs:234–243` Teil-Upload, drei Versuche | wie oben | wie oben |
| `state.rs:65` `canonicalize(..).unwrap_or_else(..)` | Ordner kurz nicht erreichbar (USB, Netzlaufwerk) → **andere Root-ID** | Neue, leere Zustandsdatei; alles gilt als „ohne gemeinsamen Stand“, Konflikte. Muss als WARN mit beiden Pfaden ins Log. |
| `state.rs:71–73`, `78–81` Ablageort fällt auf `.` zurück | Zustand landet im aktuellen Arbeitsordner | Zustand „weg“ beim nächsten Start aus anderem Ordner |
| `state.rs:151–153` `mtime_ms` → 0 bei Fehler | Zeit nicht lesbar | Datei wird jedes Mal neu gehasht |
| `status_file.rs:139` Zeit der Statusdatei → leer | harmlos | – |

### Fehler, die nur im Fenster stehen (und dann weg sind)

| Stelle | Was |
|---|---|
| `worker.rs:83` `Event::Error(format!("{error:#}"))` | Jeder Fehler eines Befehls. Wird durch die nächste Meldung überschrieben. |
| `worker.rs:160–166, 184–186` `friendly(..)` | Falsches Passwort, falscher/abgelaufener Code: der eigentliche Fehler wird durch einen Satz ersetzt; **welcher** Fehler es war, ist nirgends festgehalten. |
| `worker.rs:110–118` `send_status` | „nicht lesbar: …“ (Scan-Probleme) und Zahl der übersprungenen Einträge |
| `engine.rs:406, 423, 429, 433, 436, 460, 467, 475, 483, 506, 514, 526, 534, 540, 555` `log(..)` | Alle Aktionen und Fehler pro Datei des Abgleichs. Gehen über `Event::Log` ins Fenster bzw. per `println!` auf die Konsole. |
| `main.rs:68–121` `println!` | CLI-Ausgabe; der Abschlussfehler geht über `anyhow` nach stderr. Nichts davon bleibt. |

### Was gar nicht protokolliert wird

- **Start**: Version, Commit, System, Einstellungen.
- **Bedienung**: Welche Knöpfe gedrückt wurden (`Cmd` hat kein Protokoll).
- **Netzwerk**: Keine einzige Anfrage wird mit Status und Dauer festgehalten — weder an die API
  (`session.api.*` in `download.rs`, `upload.rs`; intern in den Ente-Crates
  `collections_diff`, `file_pages`, `LoginFlow`) noch an den Objektspeicher
  (`transfer::client()`).
- **Entscheidungen** des Abgleichs: Warum `classify` (`engine.rs:198`) eine Datei als
  „Konflikt“ oder „lokal geändert“ eingeordnet hat (Größe, mtime, Hashes, Basis-Eintrag).
- **Panics** (nur stderr), **Abbrüche** (Fenster zu, Strg+C, Abmelden, Strom weg).
- **Meldungen der Ente-Crates**: `ente-core` und `ente-accounts` schreiben über das `log`-Crate
  (z. B. `http.rs:527` „retrying in …“, `login.rs:359, 368` SRP-Warnungen); heute hört niemand zu.
- **Server-Fehlertext**: `ente_core::http::Error::Api { code, message }` zeigt in `Display` nur
  Status und Code, **`message` fällt weg** (`rust/crates/core/src/http.rs:42`).

## Was geloggt wird

Grundregel: **Jede Stelle, an der etwas schiefgehen kann, hinterlässt eine Zeile** — auch wenn
der Fehler danach abgefangen, wiederholt oder bewusst ignoriert wird. `let _ =` auf einem
`Result` ist nur noch erlaubt, wenn direkt daneben ein `warn!`/`debug!` steht.

### 1. Kopf jedes Laufs (INFO)

Bei jedem Programmstart (Fenster, CLI, später Hintergrunddienst) als erste Zeilen:

```
=== Locker-Sync startet ===  lauf=7f3a91c2  programm=gui
version=0.1.0 commit=e19a708f6f (geändert: ja) gebaut=2026-12-21T07:40Z rustc=1.92.0 profil=release
system="Linux Mint 22.1" kernel=6.8.0-51 desktop=X-Cinnamon sitzung=x11 sprache=de_DE.UTF-8 zeitzone=Europe/Berlin (+01:00)
cpu=4 speicher=7.6 GiB frei_home=112 GiB frei_state=112 GiB
schlüsselbund=secret-service erreichbar
pfade: config=~/.config/ente-locker-sync state=~/.local/state/ente-locker-sync daten=~/.local/share/ente-locker-sync log=~/.local/state/ente-locker-sync/logs
einstellungen: server=https://api.enten.download ordner=~/Documents/EnteLocker (existiert, lesbar, schreibbar)
vorheriger lauf=1c22e0aa endete unerwartet (kein Abschlusseintrag, letzte Zeile 2026-12-20T21:14:03Z)
```

- **Commit** über ein `build.rs`: `git rev-parse --short=10 HEAD`, `git status --porcelain`
  (geändert ja/nein), Bauzeit, `rustc --version`. Fehlt Git beim Bauen: `commit=unbekannt`.
  Das ist der Schlüssel zum Nachstellen: genau diesen Stand auschecken.
- **System** aus `/etc/os-release` (`PRETTY_NAME`), `/proc/sys/kernel/osrelease`,
  `XDG_CURRENT_DESKTOP`, `XDG_SESSION_TYPE`, `LANG`, Zeitzone; freier Platz über `statvfs`.
- **Einstellungen** einzeln ausgeschrieben (kein `Debug` der ganzen Struktur, siehe
  „Geheimnisse“). Pfade unter dem Home-Ordner immer als `~/…`.
- **Absturz-Erkennung**: beim Start wird eine Marke `logs/laeuft-<lauf>.marke` angelegt und beim
  sauberen Ende gelöscht. Liegt beim nächsten Start noch eine fremde Marke (Prozess nicht mehr
  da), steht im Kopf „vorheriger Lauf endete unerwartet“. Das deckt Dinge ab, die selbst nicht
  loggen können: `kill -9`, Speichermangel (OOM), Strom weg, Abmelden ohne Herunterfahren.

### 2. Ende jedes Laufs (INFO)

`=== Locker-Sync endet === lauf=… grund=<Fenster geschlossen | Befehl fertig | Strg+C | SIGTERM | Fehler> dauer=…`
— im Fenster über `eframe::App::on_exit`, in der CLI am Ende von `main` und über
`tokio::signal` (SIGINT, SIGTERM), später im Dienst über SIGTERM von `systemd`.

### 3. Bedienung (INFO)

Jeder `Cmd`, den der Arbeiter bekommt, mit Nummer (fortlaufend je Lauf), Dauer und Ergebnis:

```
befehl#12 Sync ordner=~/Documents/EnteLocker  … befehl#12 fertig in 4 min 12 s: 3 hochgeladen, 1 Fehler
befehl#13 SubmitPassword passwort=[geheim]   … befehl#13 Fehler: Das Passwort ist falsch. (IncorrectPassword)
```

Dazu Bildschirmwechsel der Anmeldung (`NeedCode`, `NeedPassword`, `NeedTotp`, `LoggedIn`,
`LoggedOut`) und Ordnerwahl. Jede `Event::Error`-Meldung, die das Fenster zeigt, steht
zusätzlich im Log — **zusammen mit dem technischen Fehler dahinter** (bei `friendly(..)` der
Variantenname, z. B. `EmailVerificationCodeExpired`).

### 4. Anmeldung (INFO)

Jeder Schritt mit Ergebnis, nie mit Inhalt der Eingaben:

- Server-Ping: Adresse, Status, Dauer, Server-Version falls geliefert.
- `LoginFlow::start`: E-Mail **maskiert** (siehe unten), nächster Schritt.
- Code/Passwort/TOTP abgeschickt: nur „abgeschickt (Länge 6)“ und Ergebnis.
- Erfolgreich: `user_id`, Server; ob PQ-Schlüssel vorhanden/geholt/fehlgeschlagen.
- Schlüsselbund: speichern/laden/löschen mit Ergebnis und Fehlertyp (`NoEntry`,
  `PlatformFailure`, `NoStorageAccess` …). Unter Mint ist „Schlüsselbund gesperrt oder fehlt“
  ein wahrscheinlicher Fehler.
- Beim Start: „gespeichertes Konto gefunden: user_id=…, Server=…“ bzw. „kein Konto“.

### 5. Netzwerk (INFO für Fehler und Datenübertragungen, DEBUG für jede API-Anfrage)

Jede Anfrage bekommt eine Zeile, wenn sie fertig ist:

```
http PUT  speicher  host=s3.eu-central-003.example status=200 dauer=2m18s bytes=15.7MB versuch=1/3
http GET  api /files/download/v3/{id} id=4711 status=200 dauer=184ms request_id=4c8f…
http POST api /files/upload-url status=502 dauer=30.0s versuch=2/3 fehler="HTTP 502 at /files/upload-url"
```

- **Methode, Ziel** (API-Pfad mit Platzhaltern, IDs als eigenes Feld; beim Speicher nur der
  Host), **Status, Dauer, Bytes, Versuchsnummer**, und vom Server die **`X-Request-ID`**
  (Museum setzt sie über `gin-contrib/requestid`; damit findet man die Anfrage im Server-Log).
- **Nie**: Abfrageparameter, Header, Anfrage- oder Antwortkörper.
- **Umsetzung**: Die Ente-Crates bieten keinen Haken für alle Anfragen, und wir ändern sie nicht.
  Deshalb:
  - eigene Aufrufe (`download.rs`, `upload.rs`, `worker.rs` Ping) gehen über eine kleine
    Hilfsfunktion `net::api(name, request)` bzw. `net::storage(name, request)`, die Zeit misst,
    Status und Request-ID liest und die Zeile schreibt;
  - Aufrufe in den Ente-Crates (`collections_diff`, `file_pages`, `LoginFlow`,
    `request_pq_key`, `logout`) werden an der Aufrufstelle in einen Span gelegt
    (`remote.list: seite 3, 812 änderungen, 1.2s`), das reicht;
  - die `log`-Meldungen der Ente-Crates werden über `tracing-log` eingesammelt.
- **Wiederholungen**: jeder fehlgeschlagene Versuch als WARN mit seinem Fehler, nicht nur der
  letzte (`upload.rs:124–145, 234–243`, `download.rs:65–79`).
- **Server-Fehlertext**: Hilfsfunktion `describe(error)` holt aus `ente_core::http::Error::Api`
  auch `code` und `message` (fehlt in `Display`).
- Netzwerkfehler mit ihrer Art: Zeitüberschreitung, Verbindung abgelehnt, DNS, TLS
  (`is_connect`, `is_timeout`, Quelle von `reqwest::Error`).

### 6. Abgleich (INFO für Aktionen, DEBUG für jede Entscheidung)

- **Plan-Zusammenfassung** (INFO): Dauer von Scan, Serverliste, Zustand laden; Zahlen
  (lokal 1.234 Dateien / 2,1 GB, Server 1.240, Zustand 1.230 Einträge, Root-ID, Pfad der
  Zustandsdatei); Zählung je Zustand; übersprungene Info-Einträge; fremde Sammlungen;
  Scan-Probleme einzeln.
- **Jede Dateiaktion** (INFO) mit Ergebnis: hochgeladen (neue ID), ersetzt, heruntergeladen,
  lokal aktualisiert (mit Pfad der Sicherung), Konflikt-Kopie angelegt (Name), Tag angelegt,
  `.partial` verworfen, Sicherung im Versionsordner. Felder: `tag`, `datei`, `groesse`,
  `server_id`, `sha256` (gekürzt auf 12 Zeichen), `dauer`.
- **Jede Einordnung** (DEBUG): die Eingaben von `classify` — lokal (Größe, mtime, Hash),
  Server (ID, `updationTime`, Hash ja/nein), Basis (ID, Hash, Größe, mtime) — und das Ergebnis.
  Damit lässt sich jede Entscheidung als Unit-Test nachbauen.
- **Jeder Fehler pro Datei** (ERROR) mit voller Ursachenkette (siehe 8).
- **Zustandsdatei**: geladen (Version, Zahl der Einträge), gespeichert (Dauer), beschädigt
  (ERROR mit Pfad und Parserfehler inkl. Zeile/Spalte), neue Root-ID weil `canonicalize`
  scheiterte (WARN).
- **Statusdatei**: geschrieben (Pfad, Zeilen, Dauer) oder Fehler.

### 7. Dateisystem (WARN/ERROR)

Alle Operationen, die heute mit `let _ =` laufen (Tabelle oben), plus: Ordner anlegen,
umbenennen, kopieren über Dateisystemgrenzen, Rechte fehlen, Platte voll (`ENOSPC` erkennbar
im `io::ErrorKind`). Immer mit Pfad und `io::ErrorKind` und OS-Fehlernummer.

### 8. Fehler (ERROR)

- **Vollständige Ursachenkette**: `{error:#}` (eine Zeile) plus jede Ursache als eigene
  Zeile (`error.chain()`), damit nichts abgeschnitten wird.
- **Backtrace** für `anyhow`-Fehler: beim Start `RUST_LIB_BACKTRACE=1` setzen (vor dem Start
  weiterer Threads), damit `anyhow` Backtraces aufnimmt; im Log nur bei ERROR ausgeben.
  Kostet etwas Zeit pro Fehler, Fehler sind aber selten.
- **Fehlernummer**: Jede ERROR-Zeile bekommt eine kurze Nummer (`F-7f3a-0012` = Lauf + Zähler).
  Das Fenster zeigt sie hinter der Meldung („… (Fehler F-7f3a-0012)“). Wer anruft, kann sie
  vorlesen; im Log findet man die Stelle sofort.

### 9. Panics und Abbrüche

- **Panic-Hook** (`std::panic::set_hook`): schreibt Thread, Ort, Nachricht und
  `Backtrace::force_capture()` als ERROR ins Log, **schreibt die Datei sofort weg** und ruft
  dann den Standard-Hook.
- **Arbeiter-Thread** (`worker.rs:80–86`): `handle(cmd)` in `catch_unwind` legen. Ein Panic
  wird zu `Event::Error("Interner Fehler … (Fehler F-…)")`, `Busy(false)` kommt trotzdem,
  das Fenster bleibt bedienbar.
- **Release-Build mit Zeilentabellen** (`[profile.release] debug = "line-tables-only"`), damit
  Backtraces Dateinamen und Zeilen zeigen. Kostet einige MB Dateigröße.
- Abbrüche siehe Abschnitt 2 (Signale, Fenster zu) und Absturz-Marke (Abschnitt 1).

### 10. Fortschritt bei langen Läufen (INFO, gedrosselt)

Bei 200.000 Dateien höchstens alle 30 s eine Zeile „Fortschritt: 12.400 / 200.000 geprüft,
3 hochgeladen, 0 Fehler, Speicher 412 MB“. So sieht man, wo ein Lauf stehen geblieben ist.

## Was nie ins Log darf

| Geheimnis | Wo es heute vorkommt |
|---|---|
| Passwort | `Cmd::SubmitPassword(String)`, `App::password` |
| E-Mail-Code, TOTP-Code | `Cmd::SubmitCode(String)`, `App::code` |
| Auth-Token | `Stored::token`, `Auth::User(..)`, `client.set_auth_token(..)` |
| Master-, Secret-, Recovery-Key, PQ-Schlüssel | `Stored`, `Session`, `vault::Identity` |
| Wiederherstellungsschlüssel (24 Wörter) | `AuthenticatedAccount::recovery_key` in `account.rs:46` |
| Datei-, Sammlungs-, Thumbnail-Schlüssel, Header | `RemoteFile::key`, `header`, Sammlungsschlüssel |
| Signierte Speicher-Adressen (`X-Amz-Signature`, `X-Amz-Credential` …) | `UploadUrl::url`, `MultipartUrls`, `UrlResponse::url` |
| CLI-Vault-Schlüssel | `ENTE_CLI_VAULT_KEY`, Schlüsselbund `io.ente.cli` |
| Dateiinhalte, entschlüsselte Metadaten als Ganzes | `RemoteFile::metadata`, `pub_magic` |

### Wie das technisch sichergestellt wird (vier Schichten)

1. **Typen**: Ein Wrapper `Geheim<T>` (eigener, ~20 Zeilen, oder `secrecy::SecretBox`), dessen
   `Debug` und `Display` immer `[geheim]` ausgeben. Passwort und Codes in `Cmd` werden
   `Geheim<String>`. `Stored`, `Login`, `RemoteFile` bekommen **kein** `#[derive(Debug)]`,
   sondern ein handgeschriebenes `Debug`, das Schlüsselfelder als `[geheim]` zeigt. `Cmd` und
   `Event` bekommen ein eigenes `Debug` für das Bedienungslog.
2. **Regeln im Code**: Geloggt werden nur einzelne, benannte Felder — nie `?struct` einer
   ganzen Struktur, die Geheimnisse enthält. Signierte Adressen werden nie formatiert; Fehler
   von `transfer::client()` laufen weiter über `without_url()` (wie heute). Lint in `lib.rs`:
   `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::let_underscore_must_use)]`
   (außer in `main.rs` für die gewollte CLI-Ausgabe), damit nichts am Log vorbeigeht.
3. **Filter im Schreiber (letzte Verteidigung)**: Jede Zeile läuft vor dem Schreiben durch
   `redact(line)`:
   - jede URL verliert ihren Abfrageteil (`https://host/pfad?…` → `https://host/pfad?[entfernt]`);
   - Muster `X-Amz-[A-Za-z]+=…`, `Signature=…`, `token=…`, `X-Auth-Token: …`, `Authorization: …`
     → `[entfernt]`;
   - Base64- oder Hex-Folgen ab 40 Zeichen, die **nicht** in einem bekannten Feld
     `sha256=`/`request_id=` stehen → `[entfernt:b64]`;
   - zwölf oder mehr aufeinanderfolgende BIP39-artige Wörter (Kleinbuchstaben, durch Leerzeichen)
     → `[entfernt:wörter]`.
   Treffer zählen wir mit (`redaktionen=3` in der Endzeile): Ein Treffer ist ein Fehler im Code,
   den wir beheben, nicht der Normalfall.
4. **Tests mit Kanarienvögeln** (siehe Checkliste): Login, Upload, Download, Fehlerpfade und
   Fehlerbericht laufen mit erkennbaren Testwerten (`KANARIE-PASSWORT-…`, Token
   `KANARIE-TOKEN-…`, URL mit `X-Amz-Signature=KANARIE…`); danach darf keiner dieser Werte in
   Logdatei oder ZIP stehen.

### Dateinamen und E-Mail: Abwägung

**Dateinamen und Ordnernamen**
- *Für* „drin lassen“: Ohne Namen ist „FEHLER bei ???“ wertlos. Viele Fehler hängen am Namen
  (Sonderzeichen, Länge, `/` im Titel, Unicode-Normalisierung, Dubletten). Der Empfänger ist
  ein Familienmitglied, dem die Person ohnehin vertraut; die Statusdatei enthält die Namen
  ebenso.
- *Dagegen*: Namen wie `Kündigung Arbeitgeber.pdf` oder `Befund Dr. X.pdf` sind privat, und
  der Bericht wandert über E-Mail/Messenger.
- **Empfehlung**: Namen stehen im Log **im Klartext**, aber immer als **eigene Felder**
  (`tag="…" datei="…"`), nie im Freitext. Im Dialog „Fehlerbericht speichern“ gibt es ein
  Häkchen **„Datei- und Ordnernamen unkenntlich machen“** (Standard: aus). Ist es an, ersetzt
  der Export jeden Namen durch ein stabiles Pseudonym (`datei-3f9a2c.pdf`, `ordner-81be/…`;
  HMAC mit Zufallssalz je Bericht, Endung und Länge bleiben sichtbar, weil sie für Fehler
  wichtig sind), in Log **und** Statusdatei gleich, damit sie zusammenpassen. Das klappt nur,
  weil Namen nur in Feldern stehen.

**Home-Pfad**: Immer `~/…` statt `/home/<name>/…` (ohne Abwägung, kostet nichts).

**E-Mail-Adresse**
- Für Fehler braucht man fast nie die ganze Adresse; `user_id` und Server reichen, um das Konto
  im Server-Log zu finden. Bei Anmeldefehlern hilft der Domainteil (Tippfehler, falscher
  Anbieter).
- **Empfehlung**: im Log **immer maskiert**: erster Buchstabe + Länge + Domain
  (`m…(9)@example.org`). Kein Schalter nötig.

**Server-Adresse**: im Klartext (eigener Server, nötig für die Fehlersuche).

## Format, Ort, Größe

- **Bibliothek**: `tracing` + `tracing-subscriber` (Filter, Formatierung, Layer) +
  `tracing-log` (Meldungen der Ente-Crates über `log`). Den Datei-Schreiber bauen wir selbst
  (~100 Zeilen), weil wir Größenbegrenzung, Redaktion und sofortiges Wegschreiben beim Panic
  brauchen; `tracing-appender` rotiert nur nach Zeit und schreibt bei `non_blocking` nicht
  sicher vor einem Absturz.
- **Ort**: `~/.local/state/ente-locker-sync/logs/` (neben Zustands- und Statusdatei;
  `$XDG_STATE_HOME` wird beachtet). Fällt das weg, Ausweichen auf `~/.cache/…` und **dies
  im Log und auf stderr melden** (nicht still auf `.` wie `state.rs:71–73`).
- **Dateien**: eine Datei je Tag, `locker-sync-2026-12-21.log`. Fenster, CLI und später der
  Dienst schreiben in dieselbe Datei (Anhängen, eine Zeile = ein `write`). Jede Zeile trägt
  Programm und Lauf-ID, damit man parallele Prozesse trennen kann. Wird eine Tagesdatei größer
  als 20 MB, geht es in `…-2026-12-21.2.log` weiter.
- **Aufbewahrung**: Beim Start werden Dateien älter als **30 Tage** gelöscht und, falls alle
  zusammen größer als **200 MB** sind, die ältesten, bis es passt. Die Datei des Tages wird nie
  gelöscht. (Zahlen sind Vorschläge, siehe Entscheidungen.)
- **Zeilenformat**: Text, eine Zeile pro Ereignis, ohne Farben, UTF-8:
  ```
  2026-12-21T07:31:05.123Z INFO  gui 7f3a91c2 [befehl#12 sync] engine: hochgeladen tag="Familie/Archiv" datei="rechnung.pdf" groesse=182344 server_id=4711 dauer=3.2s
  2026-12-21T07:31:09.871Z ERROR gui 7f3a91c2 [befehl#12 sync] engine: Datei fehlgeschlagen F-7f3a-0003 tag="Familie" datei="scan.pdf"
      ursache 1: Upload zum Speicher fehlgeschlagen
      ursache 2: Speicher antwortete mit Status 403 Forbidden
  ```
  Zeitstempel in **UTC mit Millisekunden** (eindeutig, passt zum Server-Log); der Kopf nennt
  die lokale Zeitzone, damit „gegen halb neun“ übersetzbar ist. Mehrzeiliges (Ursachen,
  Backtrace) ist eingerückt, damit `grep` auf den Anfang reicht.
  Text statt JSON, weil wir das Log selbst lesen und in Claude geben; die Felder `key=value`
  lassen sich trotzdem maschinell auswerten.
- **Stufen**:
  - `ERROR`: etwas ist nicht passiert, was passieren sollte.
  - `WARN`: abgefangen oder wiederholt, aber auffällig.
  - `INFO` (**Standard**): Kopf, Bedienung, Anmeldeschritte, Datenübertragungen, jede
    Dateiaktion, Zusammenfassungen. Bei 200.000 synchronen Dateien bleibt das klein, weil
    „synchron“ nur gezählt wird.
  - `DEBUG`: jede API-Anfrage, jede Einordnung von `classify`, Hash-Cache-Treffer.
  - `TRACE`: nicht verwendet.
- **Ausführlich schalten**: Umgebungsvariable `LOCKER_SYNC_LOG=debug`, CLI `--ausfuehrlich`,
  im Fenster ein Häkchen „Ausführlich protokollieren (für die Fehlersuche)“, das nach 24 h
  von selbst wieder ausgeht (sonst bleibt es ewig an).
- **Flugschreiber**: Zusätzlich hält ein Layer die letzten **2.000 DEBUG-Zeilen im Speicher**.
  Kommt ein ERROR, werden sie davor ins Log geschrieben (markiert als „Vorgeschichte“). So
  steht die Vorgeschichte im Log, ohne dass jemand vorher „ausführlich“ einschalten musste —
  genau der Fall „Mama hat es nur einmal gemacht“.
- **Lauf-ID**: 8 Hex-Zeichen zufällig je Prozessstart; dazu Befehlsnummer (`befehl#12`) als
  Span, im Abgleich zusätzlich der Durchgang (`durchgang=1/2`).
- **Fenster**: Das Protokoll im Fenster wird aus demselben Strom gespeist (ein Layer schickt
  Ereignisse mit Ziel `nutzer` und alle `WARN`/`ERROR` als `Event::Log` ans Fenster). Der
  bisherige `log`-Rückruf von `engine::run` entfällt; Engine-Code ruft nur noch `info!`/`warn!`.
  Unter dem Protokoll ein Knopf „Protokoll-Ordner öffnen“ (`xdg-open`).
- **CLI**: Ausgabe auf der Konsole bleibt wie heute (gleiche Sätze, ohne Zeitstempel); alles
  landet zusätzlich in der Logdatei. Am Ende bei Fehlern: „Einzelheiten: ~/.local/state/…/logs/…“.

## Fehlerbericht: wie die Familie das Log verschickt

### Im Fenster

- Knopf **„Fehlerbericht speichern …“** an drei Stellen: im Hauptfenster (unten neben
  „Protokoll“), **auf allen Anmeldeseiten** (Anmeldefehler sind wahrscheinlich, und dann gibt
  es noch kein Hauptfenster) und direkt neben jeder roten Fehlermeldung.
- Ein kleiner Dialog:
  > **Fehlerbericht speichern**
  > Der Bericht enthält das Protokoll der letzten 14 Tage, den Sync-Stand und Angaben zu
  > Programmversion und Rechner. **Er enthält keine Passwörter, keine Codes und keine
  > Dateiinhalte.**
  > ☐ Datei- und Ordnernamen unkenntlich machen
  > Was ist passiert? (optional) [ Textfeld ]
  > [Speichern] [Abbrechen]
- Ergebnis: `~/Schreibtisch/Locker-Sync-Fehlerbericht-2026-12-21-0731.zip` (Ordner über
  `dirs::desktop_dir()`, sonst Home). Danach:
  > Der Bericht liegt auf dem Schreibtisch: **Locker-Sync-Fehlerbericht-2026-12-21-0731.zip**.
  > Bitte schicken Sie diese Datei an die Person, die Locker-Sync für Sie eingerichtet hat
  > (per E-Mail oder Messenger). [Ordner öffnen]
  Der Empfänger-Text ist eine Konstante, damit man dort einen Namen eintragen kann.

### Kommandozeile

`ente-locker-sync bericht [--namen-verbergen] [--ziel DATEI]` erzeugt dieselbe ZIP-Datei.
Funktioniert auch, wenn das Fenster nicht mehr startet (z. B. Grafikfehler in egui).

### Inhalt der ZIP-Datei

| Datei | Inhalt |
|---|---|
| `LIESMICH.txt` | Was im Bericht ist, wann und mit welcher Version erzeugt, die Notiz aus dem Textfeld |
| `logs/*.log` | Logdateien der letzten 14 Tage (bei mehr als 20 MB nur die neuesten, mit Hinweis) |
| `systeminfo.txt` | Kopf wie im Log (aktuell erhoben), dazu: Liste der Dateien in `state/` (Name, Größe, Datum), Größe des Versionsordners, Schlüsselbund erreichbar ja/nein, laufende Locker-Sync-Prozesse |
| `einstellungen.json` | `settings.json`, Pfade mit `~`, E-Mail maskiert |
| `status/<root-id>-status.csv` | Statusdateien (ggf. pseudonymisiert) |
| `zustand/<root-id>.txt` | **Zusammenfassung** der Zustandsdatei: Version, Einträge, Pfad; nicht die ganze Datei. Die ganze Datei (Namen + Hashes) nur mit `--mit-zustand` in der CLI, für schwere Fälle |
| `pruefung.txt` | Ergebnis der Kanarien-/Redaktionsprüfung des Exports (siehe unten) |

Vor dem Packen läuft der Redaktionsfilter über **alle** Textdateien noch einmal; jeder Treffer
wird ersetzt und in `pruefung.txt` gezählt. Bei Pseudonymisierung prüft der Export zusätzlich,
dass kein Name aus der Zustandsdatei mehr im Klartext vorkommt.

## Wie wir damit einen Fehler nachstellen

1. **Bericht lesen**: `LIESMICH.txt` und das Ende des Logs. Nach `ERROR` bzw. der Fehlernummer
   aus dem Anruf suchen; die Ursachenkette und die „Vorgeschichte“ des Flugschreibers lesen.
   Kopf: Version, Commit, System.
2. **Gleichen Stand bauen**: `git checkout <commit>` (bei „geändert: ja“ wissen wir, dass es ein
   lokaler Bau war — darum Releases nur aus sauberem Stand bauen, siehe Checkliste).
3. **Ablauf nachvollziehen**: Die Befehlszeilen (`befehl#…`) zeigen, was die Person gedrückt
   hat; die Netzwerkzeilen zeigen, welche Anfrage mit welchem Status endete.
4. **Server-Seite**: Mit Zeitstempel (UTC), `user_id`, Pfad und `request_id` die Anfrage im
   Museum-Log finden (`docker logs` bzw. Log-Datei des Servers). Dort steht die serverseitige
   Ursache (z. B. Speicherquote, Objekt fehlt).
5. **Entscheidung nachbauen**: Bei falscher Einordnung (Konflikt statt synchron usw.) stehen die
   Eingaben von `classify` in der DEBUG-/Vorgeschichte-Zeile. Daraus wird ein Unit-Test in
   `engine.rs` (Vorlage in der Checkliste), der erst rot, nach dem Fix grün ist.
6. **Datei-Fehler nachbauen**: Mit Name (oder Endung + Länge bei Pseudonymen), Größe und
   Fehlerart einen Test-Root unter `/tmp` anlegen und gegen den eigenen Server laufen lassen
   (wie die Testnachweise in `SYNC-PLAN.md`).
7. **Gegenprobe**: Nach dem Fix denselben Ablauf laufen lassen; im neuen Log muss an derselben
   Stelle die erwartete Zeile stehen. Den Fall in „Gelernt beim Testen“ in `SYNC-PLAN.md`
   festhalten.

## Umsetzung: Checkliste

Jeder Schritt ist einzeln baubar und testbar. Haken erst, wenn gebaut **und** getestet.

### A. Grundgerüst

- [x] **A1** Abhängigkeiten: `tracing`, `tracing-subscriber` (`fmt`, `env-filter`, `registry`),
      `tracing-log`, `zip` (nur `deflate`), `regex`. Kein `tracing-appender`.
- [ ] **A2** `build.rs`: Commit, „geändert“, Bauzeit, `rustc`-Version als `env!`-Konstanten.
      Test: `cargo build` außerhalb eines Git-Baums (z. B. Kopie in `/tmp`) → `commit=unbekannt`,
      kein Abbruch.
      *Stand 2026-12-21:* Gebaut; der Test außerhalb eines Git-Baums fehlt noch.
- [x] **A3** Modul `logging.rs`: `init(programm) -> Guard` mit Filter (Standard `info`,
      `LOCKER_SYNC_LOG`), Lauf-ID, eigenem Datei-Schreiber (Tagesdatei, 20-MB-Grenze,
      Anhängen, sofortiges `flush`), Konsolen-Layer für die CLI, `tracing-log`-Brücke.
      Tests: Zeile landet in Datei unter `XDG_STATE_HOME=<tempdir>`; zweite Datei ab Grenze;
      zwei Prozesse/Threads schreiben gleichzeitig, keine zerrissenen Zeilen.
      *Stand 2026-12-21:* Kein eigener Konsolen-Layer: die CLI schreibt ihre Ausgabe selbst, das Log geht in die Datei.
- [x] **A4** Aufräumen beim Start (30 Tage / 200 MB, heutige Datei bleibt).
      Test mit künstlich alten Dateien (`set_modified`).
- [x] **A5** `redact(line)` mit den Mustern aus „Geheimnisse“, Zähler.
      Tests: signierte S3-URL, `X-Auth-Token`, langes Base64, 24 Wörter → entfernt;
      `sha256=<64 hex>`, normale Pfade, Dateinamen mit Zahlen → unverändert.
- [x] **A6** Kopf (Abschnitt 1) und Endzeile (Abschnitt 2), Absturz-Marke.
      Test: Marke liegen lassen, neu starten → „vorheriger Lauf endete unerwartet“.
      *Stand 2026-12-21:* Getestet: Marke mit toter PID → WARN „vorheriger Lauf … endete unerwartet“.
- [ ] **A7** Panic-Hook mit Backtrace und Wegschreiben; `profile.release` mit
      `debug = "line-tables-only"`. Test: `#[test]` mit absichtlichem Panic in einem Thread,
      Log enthält Ort und `backtrace`.
      *Stand 2026-12-21:* Panic-Hook und `line-tables-only` sind gebaut; der Test mit absichtlichem Panic fehlt noch.
- [ ] **A8** In `main.rs` und `bin/gui.rs` `logging::init` als Erstes aufrufen;
      CLI-Signale (SIGINT/SIGTERM) und `on_exit` im Fenster.
      *Stand 2026-12-21:* `init` steht als Erstes in beiden `main`s; SIGINT in der CLI ja, SIGTERM nein.

### B. Geheimnisse absichern

- [x] **B1** `Geheim<T>` mit `Debug`/`Display` = `[geheim]`; `Cmd::SubmitPassword`,
      `Cmd::SubmitCode` darauf umstellen. Test: `format!("{:?}", cmd)` enthält den Wert nicht.
- [x] **B2** Handgeschriebenes `Debug` für `Stored`, `Login`, `RemoteFile`, `Cmd`, `Event`.
      *Stand 2026-12-21:* `Stored`, `Login`, `RemoteFile`, `Event` haben gar kein `Debug` (können nicht versehentlich geloggt werden); `Cmd` von Hand.
- [x] **B3** `mask_email`, `home_tilde(path)`. Tests mit Randfällen (kurze Adresse, ohne `@`).
- [ ] **B4** Lints in `lib.rs` (`print_stdout`, `print_stderr`, `let_underscore_must_use`);
      alle Treffer beheben oder mit Kommentar und Log-Zeile begründet erlauben.
      *Stand 2026-12-21:* Lints stehen in `lib.rs`. `cargo clippy` fehlt auf dieser Maschine (nicht nachinstalliert), darum Treffer per Suche behoben bzw. begründet.
- [x] **B5** Kanarien-Test (Unit): Logger in Tempdir, Ereignisse mit Kanarien-Passwort, -Token,
      -URL, -Wiederherstellungswörtern auslösen (über die echten Formatierungswege: `Cmd`-Debug,
      Fehler aus `transfer` mit URL, `describe(error)`); Datei darf keinen Kanarienwert enthalten.
      *Stand 2026-12-21:* Tests: `redact_removes_secrets`, `secrets_never_print`, Kanarien im Bericht (`report_contains_everything_but_no_secrets`).

### C. Bestehende Lücken schließen (Tabelle „Bestandsaufnahme“)

- [ ] **C1** `settings.rs`: `load` meldet unlesbare/kaputte Datei als WARN (und sichert die
      kaputte Datei als `settings.json.kaputt-<zeit>`), `save`-Fehler in `gui.rs` als ERROR
      und im Fenster.
      *Stand 2026-12-21:* Offen: kaputte `settings.json` sichern; Fehler beim Speichern gehen über den Arbeiter ins Fenster und ins Log.
- [ ] **C2** `worker.rs`: `catch_unwind` um `handle`, Befehlsnummer-Span, Befehl + Ergebnis +
      Dauer loggen; `friendly(..)` loggt den Originalfehler; `logout`-Fehler als WARN.
      Test: Befehl, der panikt (Testhaken), → `Event::Error` und `Busy(false)` kommen an.
      *Stand 2026-12-21:* `catch_unwind`, Befehlsnummer, Befehl, Ergebnis und Dauer sind gebaut; der Test mit Testhaken fehlt noch.
- [ ] **C3** `account.rs`/`vault.rs`: PQ-Abruf-Fehler als WARN; Schlüsselbund-Fehler mit Typ.
      *Stand 2026-12-21:* Offen.
- [x] **C4** `download.rs`: `eprintln!` → `warn!` mit Versuch; `remove_file`/`set_modified`
      Fehler als WARN mit Pfad.
- [ ] **C5** `engine.rs:520`: Scheitert das Zurücklegen, ERROR mit beiden Pfaden und klarer
      Meldung im Fenster („Ihre Datei liegt jetzt unter …“). Test: Zielordner schreibgeschützt
      machen (Tempdir, `set_permissions`), Ablauf provozieren, Meldung prüfen.
      `engine.rs:373` als WARN.
      *Stand 2026-12-21:* ERROR mit beiden Pfaden ist gebaut; der Test mit schreibgeschütztem Ordner fehlt noch.
- [x] **C6** `upload.rs`: jeder fehlgeschlagene Versuch als WARN (nicht nur der letzte).
- [x] **C7** `state.rs`: `canonicalize`-Fehler und Ausweich-Ablageort als WARN; Laden/Speichern
      mit Zahl und Dauer (DEBUG), Beschädigung als ERROR mit Zeile/Spalte.
- [x] **C8** `describe(error)` für `ente_core::http::Error::Api` (Code + Message),
      `reqwest`-Fehlerart, `io::ErrorKind` + OS-Fehlernummer; überall im ERROR-Pfad benutzen.
      *Stand 2026-12-21:* Test `error_chain_is_described`.

### D. Netzwerk und Abgleich

- [ ] **D1** `net.rs`: `api(..)`/`storage(..)` messen Dauer, lesen Status und `X-Request-ID`,
      schreiben die Zeile (Abschnitt 5). Alle Aufrufe in `download.rs`, `upload.rs`, Ping
      umstellen. Test gegen einen lokalen Mini-Server (`tokio`-TCP oder `wiremock`) mit 200,
      403, 502 und Abbruch mitten im Körper: Zeilen, Status, Versuche stimmen; keine Abfrage im Log.
      *Stand 2026-12-21:* Alle Aufrufe gehen über `net.rs`; der Test mit Mini-Server fehlt noch.
- [ ] **D2** Spans um `collections_diff`, `file_pages`, `LoginFlow`-Schritte, `request_pq_key`.
      *Stand 2026-12-21:* Spans für Befehl und Durchgang; Spans für `collections_diff`, `file_pages` und PQ fehlen noch.
- [x] **D3** Engine: `log`-Rückruf durch `tracing` ersetzen (Ziel `nutzer` für Sätze ans
      Fenster); Plan-Zusammenfassung, Fortschritt alle 30 s, jede Aktion als INFO, `classify`
      als DEBUG mit allen Eingaben. Bestehende Tests in `engine.rs` bleiben grün.
- [ ] **D4** Fenster-Layer: `nutzer` + WARN/ERROR als `Event::Log`; Fehlernummer in
      `Event::Error`. Knopf „Protokoll-Ordner öffnen“.
      *Stand 2026-12-21:* Fehlernummer in `Event::Error` und Knopf „Protokoll-Ordner öffnen“ sind gebaut; ein eigener WARN/ERROR-Layer ans Fenster fehlt noch (Sätze kommen über `log`).
- [x] **D5** Flugschreiber-Layer (Ringpuffer 2.000 DEBUG-Zeilen, bei ERROR ausschreiben).
      Test: 3.000 DEBUG-Zeilen, dann ERROR → genau die letzten 2.000 stehen vor dem ERROR.
      *Stand 2026-12-21:* Test `ring_is_written_before_error`.

### E. Fehlerbericht

- [x] **E1** `report.rs`: ZIP nach Tabelle oben, Redaktion über alle Textdateien,
      `pruefung.txt`. Test: Bericht aus Tempdir-Zustand bauen, entpacken, Inhalt prüfen;
      Kanarienwerte (aus B5) dürfen nicht vorkommen.
      *Stand 2026-12-21:* Test `report_contains_everything_but_no_secrets`; echter Bericht geprüft (E-Mail und Teil vor dem @ maskiert).
- [x] **E2** Pseudonymisierung (HMAC mit Zufallssalz, Endung und Länge bleiben), gleich in
      Log und CSV. Test: Name taucht nicht mehr auf, gleicher Name → gleiches Pseudonym in
      beiden Dateien, verschiedene Berichte → verschiedene Pseudonyme.
      *Stand 2026-12-21:* Abweichung: Pseudonyme durch Ersetzen der bekannten Namen (aus Status- und Zustandsdateien, längste zuerst, ab 4 Zeichen), nicht „Namen nur als Felder“. Namen, die nie in einer Status- oder Zustandsdatei standen, bleiben lesbar. Test `hidden_names_are_consistent_and_differ_between_reports`.
- [x] **E3** CLI `bericht`. Test: läuft ohne Anmeldung und ohne Fenster.
      *Stand 2026-12-21:* Getestet mit leerer Konfiguration und ohne Anmeldung.
- [ ] **E4** Fenster: Knopf auf Haupt- und Anmeldeseiten und neben Fehlermeldungen, Dialog,
      Ergebnismeldung mit „Ordner öffnen“.
      *Stand 2026-12-21:* Gebaut; im Fenster noch nicht geprüft.
- [ ] **E5** Probe mit Mint (VM oder Rechner der Familie): Programm starten, absichtlich
      falsches Passwort, Ordner auf einen nicht vorhandenen Pfad, Netzwerk trennen während
      eines Uploads, Bericht speichern. **Nur mit diesem Bericht** (ohne Zugriff auf den Rechner)
      alle drei Fehler erklären. Ergebnis als Testnachweis in `SYNC-PLAN.md`.
      *Stand 2026-12-21:* Offen.

### F. Pflege

- [x] **F1** Abschnitt „Logging-Regeln“ in `SYNC-PLAN.md` unter „Leitlinien für den Code“:
      kein `let _ =` ohne Log, Namen nur als Felder, nie ganze Strukturen loggen, jede neue
      Netzwerkanfrage über `net.rs`.
- [ ] **F2** Releases nur aus sauberem Git-Stand bauen (Kopf zeigt sonst „geändert: ja“);
      im Bauskript prüfen.
      *Stand 2026-12-21:* Offen.

---

# Teil 2: Bestätigungen, Fortschritt, Konflikt-Anzeige, Kommandozeile

Aus ZIEL.md, Meilenstein 8 und „Was die App kann“ 4 und 6: Zusammenfassung vor dem ersten
Herunterladen, Fortschritt während des Abgleichs, Konflikt-Anzeige, Kommandozeile für mehrere
Konten.

## Annahmen über Meilenstein 6+7

Teil 2 baut auf dem Modell aus M6+7 auf (SYNC-PLAN.md, Abschnitt „Meilenstein 6 und 7“). Vor dem
Start prüfen und diesen Abschnitt anpassen, falls es anders gebaut wurde:

- `settings.json` v2 enthält **Konten** (Konto-ID, E-Mail, Server, Anzeigename, Tag-Auswahl) mit
  je **einem Root** (Pfad, `herunterladen: bool`, `pausiert: bool`). Herunterladen ist für neue
  Roots **aus**.
- Der Arbeiter hält mehrere Sitzungen; Befehle und Ereignisse tragen eine Konto-ID (bzw.
  Root-ID). Das Fenster zeigt links den Baum Konto → Root, rechts Tag-Auswahl und Dateiliste.
- `engine::Options` bekommt die Tag-Auswahl statt nur `tag_filter`.
- Die Kommandozeile bildet `--account` schon auf die neuen Konten ab (Haken in M6+7). Was davon
  in M6+7 schon erledigt ist, entfällt hier unter K.

## Was schon da ist

| Thema | Stand im Code | Lücke |
|---|---|---|
| Fehler pro Datei | `engine::Summary::failures` → `status_saved` → Zustand `Fehler` mit Text in der Statusdatei; Fenster filtert danach | Fehlernummer und Weg zum Fehlerbericht fehlen (kommt aus Teil 1) |
| Konflikt-Zustand | `State::Conflict`, Filterknopf „⚡ Konflikt n“, rote Farbe; `engine::run_pass` legt eine Konflikt-Kopie `Name (Konflikt JJJJ-MM-TT).ext` an und lädt beide hoch | **Nach dem Lauf ist der Konflikt aufgelöst und beide Dateien gelten als „synchron“. Dass es einen Konflikt gab, steht nur im flüchtigen Protokoll.** Siehe J. |
| Konflikt ohne Herunterladen | `run_pass`: Konflikt braucht Hoch- **und** Herunterladen, sonst „ausgelassen“ | Weil Herunterladen standardmäßig aus ist, bleiben Konflikte dann für immer offen, ohne Erklärung in der Zeile |
| Herunterladen | Fenster: `Cmd::Sync` mit `download: true` fest (`worker.rs:229`), entgegen ZIEL („zunächst aus“); CLI: `sync` und `pull` laden immer | Schalter je Root kommt in M6+7, die Bestätigung hier |
| Fortschritt | Nur Spinner „Bitte warten …“ und Protokollzeilen pro Datei | Keine Zahl, keine Bytes, keine Restzeit, kein Abbrechen |
| Kommandozeile | `--root` (Standard `~/Documents/EnteLocker`) und `--account` aus dem Login der **Ente-CLI** (`vault.rs`) | Kennt die Konten der App nicht; keine Liste, kein „alle Konten“, keine Bestätigung, keine Exit-Codes |

## G. Zusammenfassung vor dem Herunterladen

**Wann:** Wenn für einen Root „Herunterladen“ von aus auf an gestellt wird (Fenster oder
Kommandozeile). Erst nach Bestätigung wird der Schalter gespeichert und der Abgleich gestartet.
Gleiches gilt für ein wieder angeschlossenes Konto (ZIEL, „Was die App kann“ 8), weil dort
Herunterladen wieder aus ist.

**Berechnung:** Neue Funktion `engine::preview(session, root, options) -> Vorschau`. Sie nutzt
denselben `plan` wie der Abgleich (Trockenlauf, keine Änderung) und zählt nur:

| Feld | Woraus |
|---|---|
| `neu_laden`: Dateien, Bytes | Zustand `neu auf dem Server` (`OnlyServer`) |
| `aktualisieren`: Dateien, Bytes | `auf dem Server geändert` (`ServerChanged`) |
| `zum_vergleich`: Dateien, Bytes | `wird geprüft` (`Unverified`): Serverdateien ohne Hash, die einmal geladen werden, um sie zu vergleichen |
| `konflikte` | `Konflikt`: bekommen eine Konflikt-Kopie (wird geladen) |
| `groesste` | die fünf größten Dateien (Tag/Titel, Größe) |
| `frei` | freier Platz auf dem Dateisystem des Roots (`statvfs`) |
| `ausgelassen` | Zahl der Dateien in abgewählten Tags (aus der Tag-Auswahl von M7) |

Die Server-Größe ist die **verschlüsselte** Größe (`RemoteFile::size`); der Klartext ist
etwas kleiner (17 Bytes je 4-MiB-Block plus Kopf). Angezeigt wird darum „etwa 1,2 GB“; für die
Platzprüfung reicht die verschlüsselte Größe als obere Grenze.

**Fenster:** Dialog im Root-Bereich:

> **Herunterladen einschalten für „Dokumente“?**
> Es werden **37 Dateien (etwa 1,2 GB)** in den Ordner `~/Dokumente/Locker` geladen.
> Davon 30 neu, 4 auf dem Server geändert (die alte Fassung wird gesichert),
> 3 zum Vergleich. Größte Datei: `Familie/Video.mp4` (800 MB).
> Freier Platz: 112 GB.
> [Einschalten und laden] [Abbrechen]

- Die Berechnung braucht die Serverliste (Sekunden bis Minuten): Dialog zeigt so lange
  „Wird berechnet …“ mit Abbrechen-Knopf.
- Reicht der Platz nicht (Bytes > 90 % des freien Platzes), ist „Einschalten“ gesperrt und
  ein roter Hinweis erklärt es.
- Ist nichts zu laden: „Auf dem Server liegt nichts, was hier fehlt.“ und der Schalter geht
  direkt an.
- Ins Log (Teil 1): Vorschau mit allen Zahlen und die Antwort der Person.

**Spätere große Downloads:** Vorschlag: Auch wenn Herunterladen schon an ist, fragt die App
nach, wenn ein einzelner Abgleich mehr als **1 GB oder 500 Dateien** laden würde (z. B. weil
jemand in der Web-App einen großen Ordner hochgeladen hat). Ohne Antwort (später im
Hintergrunddienst) wird dann nur hochgeladen und im Fenster/Symbol „wartet auf Bestätigung“
angezeigt. Siehe Entscheidungen.

**Hochladen eines neuen Roots:** Vorschlag: dieselbe Vorschau in die andere Richtung, wenn ein
Root zum ersten Mal abgeglichen wird („1.234 Dateien, 3,1 GB werden hochgeladen“). Verhindert,
dass jemand aus Versehen das ganze Home-Verzeichnis wählt. Siehe Entscheidungen.

**Kommandozeile:** siehe K.

## H. Fortschritt während des Abgleichs

**Eine Quelle für Fenster, Kommandozeile und Log.** Die Engine meldet Fortschritt über einen
Beobachter (`&dyn Fn(&Fortschritt)`, später auch im Dienst nutzbar), nicht über Textzeilen:

```rust
pub struct Fortschritt {
    pub konto: KontoId, pub root: RootId,   // aus M6+7
    pub phase: Phase,                       // OrdnerLesen, ServerListe, Vergleichen, Uebertragen, StatusSpeichern
    pub dateien_fertig: usize, pub dateien_gesamt: usize,
    pub bytes_fertig: u64, pub bytes_gesamt: u64,
    pub aktuell: Option<(Key, Richtung, u64 /*fertig*/, u64 /*gesamt*/)>,
    pub fehler: usize, pub konflikte: usize,
    pub rate_bytes_s: Option<f64>,          // gleitender Mittelwert über 30 s
}
```

- **Phasen mit Zählern:** Ordner lesen (Dateien gezählt, Gesamtzahl unbekannt), Serverliste
  (Seiten/Einträge), Vergleichen (Hashen: Gesamtzahl = Dateien, deren Größe/mtime sich
  geändert hat oder ohne Zustand; Bytes bekannt), Übertragen (Gesamtzahl und Bytes aus dem Plan),
  Status speichern.
- **Bytes innerhalb einer Datei:** Download zählt im Strom (`download.rs`, Schleife über
  `bytes_stream`). Upload zählt beim Verschlüsseln je 4-MiB-Block und bei mehrteiligen Uploads
  je fertigem Teil (20 MiB); ein einteiliger Upload springt am Ende. Für feinere Anzeige
  später den Body als Strom mit Zähler senden.
- **Restzeit** nur in der Phase Übertragen und erst nach 10 s Messung; sonst keine Zahl
  (lieber nichts als Unsinn).
- **Drosselung:** höchstens 4 Meldungen pro Sekunde ans Fenster; ins Log alle 30 s
  (Teil 1, Abschnitt 10) sowie bei jedem Phasenwechsel.
- **Zeilen live aktualisieren:** Nach jeder fertigen Datei schickt der Arbeiter die neue Zeile
  (`Event::Zeile { root, key, state, detail }`, gesammelt alle 250 ms). Das Fenster ersetzt sie
  in `rows`, setzt `view_dirty`; Zähler auf den Filterknöpfen laufen mit. Am Ende bleibt wie
  heute `status_saved` mit der vollständigen Liste.

**Fenster:**

- Unter den Knöpfen statt nur Spinner ein Fortschrittsbalken (Bytes in der Phase Übertragen,
  sonst Dateien) und eine Zeile, z. B.
  „Lade hoch: `Familie/rechnung.pdf` — 12 von 37 Dateien, 340 MB von 1,2 GB, noch etwa 8 Minuten“
  bzw. „Vergleiche Dateien: 12.400 von 200.000“.
- Im Baum links je Root ein Kurzstand: „↑ 12/37“, „✓ synchron“, „⚡ 2“, „✗ 1 Fehler“,
  „pausiert“.
- Knopf **„Anhalten“**: setzt ein Abbruch-Signal (`CancellationToken`/`AtomicBool`), das die
  Engine zwischen Dateien und in den Block-Schleifen von Up- und Download prüft. Die laufende
  Datei wird sauber verworfen (`.partial` weg); der Zustand ist ohnehin nach jeder Datei
  gespeichert (`engine.rs:560`). Danach wird die Statusdatei geschrieben, Ende „angehalten“
  im Log und im Fenster.
- **Fenster schließen während eines Abgleichs:** Rückfrage „Der Abgleich läuft noch
  (12 von 37 Dateien). Anhalten und schließen?“. Mit Hintergrunddienst (M9) entfällt sie, dann
  läuft er weiter.

**Kommandozeile:** siehe K.

## J. Konflikt-Anzeige

Ziel: Wer einen Konflikt hatte, **merkt es** und findet beide Fassungen — auch Tage später und
nach einem Neustart.

1. **Konflikt-Kopien merken.** Beim Anlegen einer Konflikt-Kopie (`engine.rs:529–537`) wird
   im Zustand vermerkt: `konflikt: { original: Key, datum, server_id_alt }` am Eintrag der
   Kopie. (`state.rs`: Formatversion erhöhen, alte Dateien weiter lesbar.)
2. **Eigener Zustand für die Anzeige.** Die Statuszeile einer gemerkten Kopie bekommt den
   neuen Zustand **„Konflikt-Kopie“** (Rang direkt nach „Konflikt“, rot/orange), auch wenn sie
   synchron ist; das Original zeigt den Hinweis „Konflikt-Kopie: `Name (Konflikt …).ext`“ im
   Feld `detail`. In der Statusdatei: neuer Zustand, keine neue Spalte nötig.
3. **Hinweis nach dem Lauf.** Gab es in einem Lauf Konflikte, erscheint oben ein gelber Kasten:
   „2 Dateien wurden auf beiden Seiten geändert. Beide Fassungen sind erhalten: Ihre Fassung
   unter dem alten Namen, die andere als ‚… (Konflikt 21.12.2026)‘. [Anzeigen]“ — „Anzeigen“
   setzt den Filter auf Konflikt und Konflikt-Kopie.
4. **Aktionen je Zeile** (Kontextmenü oder Knöpfe bei Auswahl): „Ordner öffnen“ und „Datei
   öffnen“ (`xdg-open`), für Konflikt-Kopien zusätzlich **„Erledigt“**: entfernt nur den
   Vermerk, die Datei bleibt. Löscht die Person die Kopie lokal, erscheint sie als „lokal
   gelöscht“; die Serverkopie bleibt (offener Punkt „Löschen“ in ZIEL.md).
5. **Offene Konflikte erklären.** Bleibt ein Konflikt stehen, weil Herunterladen für den Root
   aus ist (`run_pass`, „ausgelassen“), steht in der Zeile: „Wird gelöst, sobald Herunterladen
   eingeschaltet ist (die Serverfassung muss dafür geladen werden).“ Gleiches für
   „wird geprüft“ und „doppelt auf dem Server“ (jeweils ein Satz, was passiert und was die
   Person tun kann).
6. **Konflikte, die nicht automatisch gelöst werden** (Dublette, Prüfsumme passt nicht):
   Zustand bleibt „Konflikt“/„Fehler“ mit Erklärung und Fehlernummer (Teil 1).

## K. Kommandozeile für mehrere Konten

Nach M6+7 kennt die Kommandozeile die Konten der App (gleiche `settings.json`, gleicher
Schlüsselbund), nicht mehr das Login der Ente-CLI.

```
ente-locker-sync konten                         # Liste: Name, E-Mail, Server, Root, Herunterladen, pausiert, letzter Stand
ente-locker-sync status   [--konto NAME | --alle] [--tag TAG]
ente-locker-sync sync     [--konto NAME | --alle] [--tag TAG] [--dry-run] [--ja]
ente-locker-sync push     [--konto NAME | --alle] ...
ente-locker-sync pull     [--konto NAME | --alle] ... [--ja]
ente-locker-sync herunterladen an|aus [--konto NAME] [--ja]   # mit derselben Vorschau wie im Fenster
ente-locker-sync bericht  [--namen-verbergen]                 # aus Teil 1, E3
```

- **Konto wählen:** `--konto` nimmt Anzeigename, Konto-ID oder E-Mail. Ohne Angabe: das
  einzige Konto; bei mehreren Abbruch mit Liste der Namen. `--alle` arbeitet die Konten
  nacheinander ab (Grundlage für den Hintergrunddienst in M9), mit Kopfzeile je Konto.
- **Root** kommt aus den Einstellungen. `--root` entfällt (der Standard
  `~/Documents/EnteLocker` war gefährlich). Für Tests mit mehreren Roots (siehe
  Testnachweise in SYNC-PLAN.md) getrennte `XDG_CONFIG_HOME`/`XDG_STATE_HOME` oder zwei
  Test-Konten nutzen.
- **Herunterladen-Schalter gilt auch hier:** `sync` lädt nur herunter, wenn der Root es
  erlaubt; `pull` bei ausgeschaltetem Herunterladen bricht mit Hinweis auf
  `herunterladen an` ab.
- **Bestätigung:** Würde ein Lauf die Schwelle aus G überschreiten (oder ist es das erste
  Herunterladen), zeigt die CLI die Vorschau und fragt `Fortfahren? [j/N]`. Ohne Terminal
  (Skript, Dienst) und ohne `--ja` wird nicht geladen, Exit-Code 4.
- **Fortschritt:** Im Terminal eine Zeile, die sich überschreibt
  (`[12/37] 340 MB / 1,2 GB  Familie/rechnung.pdf  noch ~8 min`); ohne Terminal alle 30 s
  eine Zeile. `--leise` schaltet beides ab. Strg+C hält sauber an wie „Anhalten“ (zweites
  Strg+C bricht hart ab).
- **Exit-Codes** (für Skripte und M9): `0` alles synchron, `1` Fehler bei einzelnen Dateien,
  `2` Konto/Einstellungen/Anmeldung, `3` angehalten, `4` Bestätigung nötig, `5` Konflikte
  angelegt (nur mit `--konflikt-ist-fehler`, sonst `0`).
- **`vault.rs`** (Login der Ente-CLI) wird nicht mehr gebraucht: entfernen oder als
  `--ente-cli-konto` für Entwicklertests behalten (siehe Entscheidungen).

## Umsetzung Teil 2: Checkliste

Reihenfolge: nach M6+7 und nach Teil 1 A+B (Log-Grundgerüst), weil Fortschritt und
Bestätigungen ins Log schreiben. G, H, J, K sind danach weitgehend unabhängig; H zuerst, weil
G und K den Beobachter nutzen.

### G. Zusammenfassung vor dem Herunterladen

- [x] **G1** `engine::preview` mit `Vorschau` (Zahlen, Bytes, größte Dateien, freier Platz).
      Unit-Test mit künstlichem Plan: Zählung je Zustand, Bytes, Tag-Auswahl berücksichtigt.
      *Stand 2026-12-21:* Test `preview_counts_and_limit`.
- [ ] **G2** Fenster: Dialog beim Einschalten, „Wird berechnet …“, Platzprüfung, Speichern
      des Schalters erst nach Bestätigung. Test: Schalter bleibt aus bei Abbrechen.
      *Stand 2026-12-21:* Gebaut (Dialog, Platzwarnung, Schalter erst nach Bestätigung); im Fenster noch nicht geprüft.
- [ ] **G3** Schwelle für spätere große Downloads (falls entschieden) in Engine-Optionen;
      Lauf lädt dann nur hoch und meldet „wartet auf Bestätigung“.
      *Stand 2026-12-21:* Gebaut (`DOWNLOAD_LIMIT`, `Summary::held_back`); die Schwelle wurde gegen den Server nicht erreicht, nur per Unit-Test geprüft.
- [x] **G4** Vorschau beim ersten Hochladen eines Roots (falls entschieden).
      *Stand 2026-12-21:* CLI-Test: erster Abgleich ohne `--ja` und ohne Terminal → Vorschau, Exit-Code 4.
- [ ] **G5** Rundtest gegen den Server: Test-Root mit 37 Dateien auf dem Server, Herunterladen
      einschalten, angezeigte Zahl und Größe mit `du` nach dem Laden vergleichen.
      *Stand 2026-12-21:* Offen.

### H. Fortschritt

- [ ] **H1** `Fortschritt`, `Phase`, Beobachter in `engine::run`/`plan`; Zähler in
      `download.rs` (Strom) und `upload.rs` (Block/Teil). Unit-Test: Beobachter sieht
      monoton steigende Zahlen und am Ende `fertig == gesamt`.
      *Stand 2026-12-21:* Gebaut; ein Test für monoton steigende Zahlen fehlt noch.
- [x] **H2** Drosselung (4/s ans Fenster, 30 s ins Log), Restzeit erst nach 10 s.
      *Stand 2026-12-21:* Ans Fenster höchstens alle 150 ms (etwa 6/s), ins Log alle 30 s, Restzeit erst nach 10 s (Test `eta_only_after_measuring`).
- [x] **H3** Anhalten: Abbruch-Signal zwischen Dateien und in den Block-Schleifen; Test: Abbruch
      mitten in einem 25-MB-Download hinterlässt keine `.partial`, Zustand und Statusdatei
      sind konsistent, nächster Lauf macht weiter.
      *Stand 2026-12-21:* Server-Test: Strg+C mitten im Download einer 22-MB-Datei → nach 0,4 s angehalten, keine halbe Datei; beim Upload (80 MB, während des Verschlüsselns) nach 80 ms.
- [ ] **H4** Fenster: Balken, Textzeile, Kurzstand im Baum, `Event::Zeile` mit Live-Update der
      Liste, Rückfrage beim Schließen. Probe mit 200.000-Datei-Root (M5): Fenster bleibt flüssig.
      *Stand 2026-12-21:* Gebaut (Phase, Datei- und Gesamtbalken mit Restzeit, Anhalten, Rückfrage beim Schließen); im Fenster noch nicht geprüft.
- [x] **H5** CLI-Fortschritt (Terminal/ohne Terminal/`--leise`), Strg+C einmal/zweimal.
      *Stand 2026-12-21:* Getestet: ohne Terminal, `--leise`, Strg+C einmal (Exit-Code 3). Zweimal Strg+C ist nicht getestet und lässt die Lauf-Marke liegen.

### J. Konflikt-Anzeige

- [x] **J1** Vermerk `konflikt` im Zustand (Formatversion +1, alte Datei lesbar). Test:
      Lesen einer Zustandsdatei im alten Format.
      *Stand 2026-12-21:* Abweichung: keine neue Formatversion, das Feld `conflicts` ist optional; alte Dateien bleiben lesbar und alte Programme lesen neue (Test `conflict_notes_roundtrip_and_old_files_still_load`).
- [x] **J2** Zustand „Konflikt-Kopie“ in `State`, `ORDER`, Statusdatei (Lesen/Schreiben),
      Hinweis am Original. Test: Rundweg CSV.
- [x] **J3** Erklärungssätze für ausgelassene Konflikte, „wird geprüft“, Dubletten.
      *Stand 2026-12-21:* Test `explain_fills_only_empty_details`.
- [ ] **J4** Fenster: Hinweiskasten nach dem Lauf, Filter, „Ordner öffnen“/„Datei öffnen“/
      „Erledigt“.
      *Stand 2026-12-21:* Gebaut (Hinweiskasten, Filter, Rechtsklick „Datei öffnen“/„Ordner öffnen“/„Erledigt“); im Fenster noch nicht geprüft.
- [ ] **J5** Rundtest wie M3 (zwei Roots, beide ändern): Kopie wird angezeigt, bleibt nach
      Neustart sichtbar, „Erledigt“ entfernt nur den Vermerk.
      *Stand 2026-12-21:* CLI-Server-Test: zwei Roots, beide ändern → Konflikt-Kopie, Exit-Code 5 mit `--konflikt-ist-fehler`, `status` zeigt die Kopie und den Hinweis am Original. „Erledigt“ ist nur im Fenster da und noch nicht geprüft.

### K. Kommandozeile

- [x] **K1** Konto-Auswahl `--konto`/`--alle`, Befehl `konten` (soweit nicht in M6+7 erledigt).
      Test: ein Konto, zwei Konten ohne Angabe (Fehler mit Liste), unbekannter Name.
      *Stand 2026-12-21:* `--account` (aus M6+7) statt `--konto`, `konten` als Alias von `accounts`, `--alle`.
- [ ] **K2** `--root` entfernen, Root aus den Einstellungen; Testskripte auf getrennte
      XDG-Ordner umstellen.
      *Stand 2026-12-21:* Entfällt vorläufig (Entscheidung 12): `--root` bleibt als Testschalter.
- [x] **K3** Herunterladen-Schalter in `sync`/`pull`, Befehl `herunterladen an|aus` mit
      Vorschau, `--ja`, Exit-Code 4 ohne Terminal.
      *Stand 2026-12-21:* `herunterladen an|aus` mit Vorschau und `--ja`; `push`/`pull` ignorieren den Schalter wie in M6+7 festgelegt.
- [ ] **K4** Exit-Codes; Test je Code (Integrationstest mit `assert_cmd` oder Shell-Skript
      gegen einen Test-Server-Root).
      *Stand 2026-12-21:* Codes 0, 2, 3, 4, 5 getestet; Code 1 noch nicht.
- [ ] **K5** `vault.rs` entfernen oder hinter `--ente-cli-konto` (je nach Entscheidung).
      *Stand 2026-12-21:* Entfällt vorläufig (Entscheidung 12): `--ente-cli` bleibt als Entwicklerschalter.
- [ ] **K6** Hilfetexte (`--help`) und Beispiele in Deutsch prüfen.
      *Stand 2026-12-21:* Teilweise: eigene Texte sind deutsch; die clap-Überschriften („Usage“, „Options“) sind englisch.

---

# Entscheidungen für den Nutzer

Stand 2026-12-21: Der Nutzer hat gesagt „lass sie abarbeiten“. Alle zwölf gelten **vorläufig nach
Vorschlag (2026-12-21), Nutzer bestätigt noch**; Ausnahmen sind markiert.

## Teil 1: Log

1. **Dateinamen im Bericht**: Klartext, Häkchen „unkenntlich machen“, Standard aus.
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
2. **E-Mail im Log**: immer maskiert. *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
3. **Aufbewahrung**: 30 Tage / 200 MB gesamt / 20 MB je Datei, im Bericht 14 Tage.
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
4. **Flugschreiber** (DEBUG-Vorgeschichte bei Fehlern): gleich mit bauen.
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
5. **Zustandsdatei im Bericht**: nur Zusammenfassung; ganze Datei nur per CLI (`--mit-zustand`).
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
6. **Empfänger-Text** im Bericht-Dialog: neutral („die Person, die Locker-Sync für Sie
   eingerichtet hat“), keine Namen oder Adressen. **Vom Nutzer so festgelegt (2026-12-21).**
7. **Release-Build mit Zeilentabellen**: ja. *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*

## Teil 2: Bestätigungen, Fortschritt, Konflikte, Kommandozeile

8. **Nachfrage bei späteren großen Downloads**: ja, über 1 GB oder 500 Dateien in einem Lauf.
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
9. **Vorschau vor dem ersten Hochladen** eines neuen Roots: ja.
   *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
10. **„Anhalten“-Knopf** schon in M8: ja. *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
11. **Konflikt-Kopie „Erledigt“** entfernt nur den Vermerk; die Kopie bleibt lokal und auf dem
    Server. *Vorläufig nach Vorschlag (2026-12-21), Nutzer bestätigt noch.*
12. **Kommandozeile `--root` / Ente-CLI-Login**: *vorläufig abweichend vom Vorschlag
    (2026-12-21), Nutzer bestätigt noch*: `--root` und `--ente-cli` **bleiben** als Test- und
    Entwicklerschalter. Grund: M6+7 hat sie genau dafür gebaut (`--root` überschreibt nur, die
    Regeln greifen dann nicht, eigener Zustand), und alle Servertests laufen darüber. Der
    gefährliche Standardwert `~/Documents/EnteLocker` ist mit M6+7 bereits weg.
