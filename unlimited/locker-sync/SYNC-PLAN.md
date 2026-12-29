# Umsetzungsplan Sync

Arbeitsplan zu [ZIEL.md](ZIEL.md). Hier stehen Schritte, Entscheidungen und Testnachweise.
Haken setzen, wenn ein Schritt gebaut **und** gegen den Server getestet ist.

## Abbildung (Stand ZIEL.md, Grundsatz 2)

Tag = ganzer Ordnerpfad unter dem Root (`Familie/Archiv/2024`), Titel = nur Dateiname. Auf dem
Server heißt die Sammlung wie in der Web-App `Familie / Archiv / 2024`; hochgeladen wird in den
Ordner und alle darüber, heruntergeladen nur in den tiefsten (`folders.rs`). Dateien direkt im
Root: Tag `Uncategorized` (erkannt über den Sammlungstyp, nicht den Namen). Beim Herunterladen
wird der Tag an `/` in Ordner zerlegt; ein `/` im Titel wird zu `_`. Umgesetzt in `local.rs`
(`scan`, `local_path`) mit Tests.

## Leitlinien für den Code

- **Hash von Anfang an mitdenken.** Jeder Weg, der eine Datei liest oder schreibt (Scan,
  Upload, Download), liefert ihren SHA-256 gleich mit. Der spätere Abgleich vergleicht Hashes,
  nicht Größe oder Zeit allein.
- **Planen und Ausführen trennen.** `engine::plan` berechnet nur, was passieren würde
  (Trockenlauf, Statusanzeige). `engine::run` führt einen Plan aus. Beide nutzen dieselben
  Daten.
- **Schreiben immer atomar.** Download in `.<name>.partial` im Zielordner, dann `rename`. Die
  Zustandsdatei genauso. Ein Abbruch hinterlässt nie eine halbe Datei unter dem echten Namen.
- **Nie löschen oder überschreiben, ohne dass es im Protokoll steht.**
- **Ente-Dateien bleiben unverändert** (GOVERNANCE). Fehlende Funktionen bauen wir in diesem
  Ordner nach, mit Verweis auf die Vorlage im Ente-Code.

### Logging-Regeln (LOG-PLAN.md, F1)

- **Kein `let _ =` ohne Log.** Ein ignorierter Fehler wird mindestens als WARN mit Pfad bzw.
  Ursache geloggt, oder ein Kommentar sagt, warum er egal ist.
- **Nie ganze Strukturen loggen.** Keine `{:?}` von Sitzung, Konto, Schlüsseln oder Antworten.
  Geheime Werte stecken in `Geheim<T>`, E-Mails gehen durch `mask_email`, Pfade durch `tilde`.
- **Namen als Felder.** Datei- und Tag-Namen stehen als eigene Angabe (`tag/titel`) in der
  Zeile, nicht in langen Freitexten; der Fehlerbericht kann sie dann unkenntlich machen.
- **Jede Netzwerkanfrage über `net.rs`.** API-Aufrufe mit `.logged("…")`, Speicher mit
  `net::storage`. Signierte Adressen kommen nie ins Log (nur der Host).
- **Fehler über `logging::report`.** Das gibt die Fehlernummer `F-xxxx-nnnn` für Fenster und
  CLI-Ausgabe; die Ursachenkette steht dann im Log.
- **Sätze für die Person** gehen mit `target: logging::USER_TARGET` ins Log und ins Fenster.
- **Keine `println!`/`eprintln!` in der Bibliothek** (Lints in `lib.rs`); nur die CLI gibt aus.

## Meilenstein 1: Lesen reparieren

- [x] `remote.rs`: Info-Einträge (Notizen, Zugangsdaten, physische Dokumente, Notfallkontakte)
      erkennen und ausschließen, nur zählen. Erkennung: `pubMagicMetadata.info` vorhanden,
      `fileType == 4` oder `!has_object`.
- [x] Titel: `pubMagicMetadata.editedName` hat Vorrang vor `metadata.title`.
- [x] Nur eigene Sammlungen (`owner_id == user_id`).
- [x] Doppelte Titel nicht verschlucken: die Server-Liste hält pro Schlüssel alle Dateien;
      `status` zeigt Dubletten als eigenen Zustand.
- [x] Hash aus `pubMagicMetadata` lesen, falls vorhanden (Feldname siehe unten).
- [x] Remote-Datei behält, was der Download braucht: ID, Sammlung, Schlüssel, Header, Größe,
      Änderungszeit.
- [x] `local::scan`: Fehler pro Eintrag sammeln statt abzubrechen; `.partial` und versteckte
      Dateien überspringen.
- [x] Test: `status` gegen den Server; Zählung der übersprungenen Einträge stimmt.

## Meilenstein 2: Download und Hash

- [x] `download.rs`: `GET /files/download/v3/{id}` liefert die Speicher-Adresse (Server-Route, geprüft in
      `server/cmd/museum/main.go`; der alte Weg leitet nur um), Antwort in 4-MiB-Blöcken entschlüsseln
      (`stream::Decryptor`, `DECRYPTION_CHUNK_SIZE`), Abschluss prüfen (finaler Tag), über
      `.partial` und `rename` ablegen, SHA-256 dabei mitrechnen. Ziel existiert schon:
      nichts überschreiben, Fehler.
      Vorlage: `web/apps/locker/src/services/download.ts`. Die Web-App versucht zuerst
      `/files/download/v3/{id}` (liefert eine Adresse) und fällt auf den alten Weg zurück; das
      bauen wir genauso, sobald der alte Weg läuft.
- [x] Pfadsicherheit: Tag und Titel bereinigen (kein `..`, keine leeren Teile, keine
      Steuerzeichen); Ziel muss innerhalb des Roots liegen.
- [x] Upload schreibt den Hash mit: SHA-256 des Klartexts in `pubMagicMetadata` als
      `lockerSyncSha256` (eigener Name, damit es keinen Konflikt mit Ente-Feldern gibt).
- [x] CLI `pull --dry-run` und `pull`, nur Dateien, die lokal fehlen.
- [x] Rundtest (eigene Uploads, bis 25 MB inkl. Teil-Upload): Datei hochladen, nach `/tmp`-Testordner herunterladen, Hash und Bytes
      vergleichen.
- [x] Zweiter Test mit einer harmlosen Datei, die über die Web- oder Handy-App hochgeladen wurde
      (Scan aus der Locker-App, 714 KB PDF, lesbar heruntergeladen).
- [x] Test `PUT /files/update` an einer Testdatei (Meilenstein-3-Test). Geprüft im Server-Code: ersetzt Objekt und
      Metadaten an derselben ID und löscht die alte Fassung. Siehe offene Entscheidung 1.

## Meilenstein 3: Zustand und Abgleich

- [x] `state.rs`: Zustandsdatei pro Root und Konto unter
      `~/.local/state/ente-locker-sync/<root-id>.json`, atomar geschrieben, mit Versionsfeld.
      Pro Datei: Tag, Titel, SHA-256, Größe, mtime, Server-ID, Server-`updationTime`.
      Eine beschädigte Datei führt zu einem Fehler statt zu einem stillen Neuanfang.
- [x] Hash-Cache: Hash nur neu rechnen, wenn Größe oder mtime sich geändert haben.
- [x] `engine::plan`/`classify`: Tabelle aus ZIEL.md inklusive "gelöscht auf Seite X".
      Ohne Zustand gilt nur gleicher Hash als gleich; Serverdateien ohne Hash werden zum
      Vergleich einmal geladen ("wird geprüft"), statt zu raten.
- [x] `engine::run`: Upload, Download, Ersetzen (`PUT /files/update` + Hash nachtragen über
      `PUT /files/public-magic-metadata`), lokale Aktualisierung mit Sicherung im
      Versionsordner, Konflikt-Kopie, je mit Protokoll. Zustand wird nach jeder Datei gespeichert.
- [x] GUI und CLI zeigen die neuen Zustände; CLI: `status`, `sync`, `push`, `pull`.
- [ ] Hash-Feld beim Umbenennen in der Handy-App erhalten? (Web-App: geprüft, bleibt erhalten.)
- [ ] Ersetzen einer Datei mit mehr als 20 MB (Teil-Upload + `PUT /files/update`).

## Meilenstein 4: Statusdatei

Ziel und Format: ZIEL.md, Abschnitt „Statusdatei“. Das Konsolen-Protokoll wird nicht gespeichert.

- [x] `status_file.rs`: CSV schreiben (atomar über temporäre Datei) und lesen, korrektes
      Quoting (`;`, `"`, Zeilenumbrüche in Dateinamen).
- [x] `Row` um Größe, Änderungszeit, Server-ID und Fehlertext erweitern; Zustand `Fehler`.
- [x] Fehler aus `engine::run` pro Datei in den Status übernehmen.
- [x] Nach jedem Abgleich und jedem „Aktualisieren“ schreiben (Fenster und Kommandozeile).
- [x] Fenster liest beim Start die Statusdatei und zeigt „Stand vom …“.
- [x] Test: Dateiname mit `;` und `"` korrekt maskiert, Fehler steht mit Text oben.
- [ ] Datei in LibreOffice öffnen und Spalten prüfen (Nutzer).

## Meilenstein 5: Auswertung und Massentauglichkeit

- [x] Knöpfe je Zustand mit Anzahl, „Alle“, Suchfeld.
- [x] Sortierung: Probleme zuerst, dann offene Arbeit, dann synchron; innerhalb Tag und Name.
- [x] Nur sichtbare Zeilen zeichnen (`ScrollArea::show_rows`), Filter nur bei Änderung neu
      berechnen.
- [ ] Export der gefilterten Liste als CSV.
- [ ] Massentest mit 200.000 kleinen Dateien: Laufzeit von Scan, Hash, Serverliste und Plan
      messen; Speicherbedarf; Fenster bleibt bedienbar. Engpässe hier festhalten.
      (Hochladen von 200.000 Dateien auf den echten Server vorher abstimmen.)

## Meilenstein 8: Anwendungs-Log, Bestätigungen und Fortschritt

Gehört zum Chat „Plan: Anwendungs-Log“. Umsetzung erst nach Meilenstein 6+7 (gleiche Dateien),
setzt auf deren Mehrkonto-Modell auf. Detailplan und Checklisten: [LOG-PLAN.md](LOG-PLAN.md)
(Teil 1 Log, Teil 2 Bestätigungen/Fortschritt/Konflikte/CLI). Schon da: Fehler pro Datei in
der Statusdatei, Konflikt-Zustand und Filterknöpfe im Fenster.

- [x] Plan Anwendungs-Log und Fehlerbericht (LOG-PLAN.md, Teil 1).
- [x] Plan Bestätigungen, Fortschritt, Konflikt-Anzeige, Kommandozeile (LOG-PLAN.md, Teil 2).
- [ ] Zwölf offene Entscheidungen klären (LOG-PLAN.md, „Entscheidungen für den Nutzer“).
      Stand 2026-12-21: vorläufig nach Vorschlag umgesetzt, der Nutzer bestätigt noch.
- [x] Annahmen über M6+7 gegen den fertigen Code prüfen (LOG-PLAN.md, Teil 2, erster Abschnitt).
      `--root` und `--ente-cli` bleiben (Entscheidung 12); `push`/`pull` ignorieren den
      Herunterladen-Schalter wie in M6+7 festgelegt.
- [x] Log-Grundgerüst und Geheimnisschutz (Checkliste A, B). Offen: Tests zu A2, A7; SIGTERM;
      `cargo clippy` lief nicht (nicht installiert).
- [x] Fortschritt mit Anhalten, Fenster und CLI (Checkliste H). Phasen, Restzeit, Anhalten
      (Fenster: Knopf, CLI: Strg+C), Rückfrage beim Schließen, CLI-Fortschritt. Fensterteile
      noch nicht im Fenster geprüft.
      Vorgezogen (2026-12-21, auf Wunsch): Fortschritt pro Datei im Fenster. `progress.rs` meldet
      Datei-Start, Bytes (Download im Strom, Upload als Strom in 64-KiB-Stücken) und Datei-Ende;
      Fenster zeigt Balken für die laufende Datei, Gesamtbalken, Balken in der Zeile und in der
      Kopfzeile; jede fertige Datei wechselt sofort auf ✓ oder Fehler. Behoben: das Fenster
      zeichnete sich während des Abgleichs nicht neu. Offen aus H: Phasen (Ordner lesen,
      Serverliste, Hashen), Restzeit, Anhalten, Kommandozeile, Log-Anbindung; der Empfänger ist
      vorerst prozessweit (ein Abgleich zur Zeit).
- [ ] Zusammenfassung vor dem Herunterladen (Checkliste G). Gebaut: Vorschau beim Einschalten,
      vor dem ersten Abgleich, Schwelle 500 Dateien / 1 GB. Offen: Prüfung im Fenster, G5.
- [ ] Konflikt-Anzeige: Konflikt-Kopien merken und zeigen (Checkliste J). Gebaut und per CLI
      gegen den Server getestet; Fenster („Erledigt“, Rechtsklick) noch nicht geprüft.
- [x] Kommandozeile für mehrere Konten, Exit-Codes (Checkliste K). Offen: Exit-Code 1 testen,
      englische clap-Überschriften.
- [ ] Bestehende Log-Lücken schließen, Netzwerk- und Abgleich-Log (Checkliste C, D). Offen:
      C1 (kaputte Einstellungen sichern), C3, Tests zu C2/C5/D1, Spans D2, Fenster-Layer D4.
- [ ] Fehlerbericht im Fenster und in der CLI (Checkliste E), Pflege-Regeln (F). CLI getestet,
      Fenster gebaut, aber noch nicht geprüft; F1 erledigt, F2 offen.
- [ ] Probe auf Linux Mint: drei absichtlich ausgelöste Fehler nur aus dem Bericht erklären (E5).

## Meilenstein 6 und 7: Konten, Roots und Tag-Auswahl

Ziel: ZIEL.md, Grundsätze 1–2 und „Was die App kann“ 2, 3, 8; Technik/Daten. Beide
Meilensteine werden zusammen umgesetzt.

### Datenmodell `settings.json` v2

`~/.config/ente-locker-sync/settings.json`, ohne Geheimnisse, atomar geschrieben (temporäre
Datei, dann umbenennen):

```json
{
  "version": 2,
  "accounts": [
    {
      "id": "3f9c1a2b7d4e8f60",
      "email": "person@example.com",
      "server": "https://api.enten.download",
      "name": "julian",
      "userId": 1580559962000001,
      "tags": { "mode": "allExcept", "list": ["Privat"] },
      "root": { "path": "/home/julian/Documents/EnteLocker", "download": true, "paused": false }
    }
  ],
  "suggestedRoot": null
}
```

- `id`: zufällig (8 Bytes, hex), nie die E-Mail. Name des Schlüsselbund-Eintrags.
- `userId`: kommt aus der Anmeldung. Damit bleibt `state::root_id(Pfad, userId)` gleich, und
  Zustands-, Status- und Versionsdateien gelten unverändert weiter (kein Umbenennen nötig).
- `name`: Anzeigename, vorbelegt mit dem Teil der E-Mail vor `@`.
- `root`: fehlt, solange kein Ordner gewählt ist. `download` ist für neue Roots `false`
  (ZIEL „Herunterladen ist zunächst aus“), `paused` sperrt den Abgleich dieses Roots.
- `tags.mode`: `allExcept` (Standard, Liste leer = alles) oder `onlyThese`.
- Eine kaputte `settings.json` wird nicht still durch Standardwerte ersetzt: Fehler anzeigen,
  Datei bleibt liegen (passt zu LOG-PLAN C1).

### Umzug (v1 → v2)

v1 ist `{"server", "folder"}` ohne `version`, Schlüsselbund-Eintrag `ente-locker-sync`/`konto`.
Beim ersten Start (Fenster oder Kommandozeile, gleiche Funktion `settings::load_or_migrate`):

1. v1 lesen; Kopie als `settings.v1.json` daneben legen (nichts wird gelöscht).
2. Alten Schlüsselbund-Eintrag lesen. Gibt es ihn: neues Konto mit zufälliger ID, E-Mail,
   Server und `userId` aus dem Eintrag, Root = alter `folder` (Herunterladen aus,
   Entscheidung 4 unten); Geheimnis unter der neuen ID speichern, zurücklesen und vergleichen,
   erst dann den alten Eintrag `konto` entfernen.
3. Gibt es keinen Eintrag: v2 ohne Konten; der alte Ordner wird beim Anlegen des ersten
   Kontos als Root vorgeschlagen (`suggestedRoot`).
4. v2 schreiben. Schlägt ein Schritt fehl, bleibt v1 unverändert und der Start meldet den Fehler.

### Regeln „ein Konto, ein Root“ (`settings.rs`, reine Funktionen mit Tests)

- Konto doppelt: gleiche `userId` (oder gleiche E-Mail auf demselben Server) → kein neues Konto;
  eine erneute Anmeldung erneuert nur die Sitzung des vorhandenen Kontos.
- Root: muss ein vorhandener Ordner sein; verglichen wird der kanonische Pfad. Nicht gleich einem
  anderen Root, nicht innerhalb eines anderen Roots und kein anderer Root innerhalb dieses.
  Nicht im Zustands- oder Versionsordner der App.
- Jedes Konto hat höchstens einen Root (Datenmodell erzwingt es).

### Konto entfernen (ZIEL 8)

Server-Abmeldung, Schlüsselbund-Eintrag löschen, Konto aus `settings.json`. Lokale Dateien und
Server bleiben unberührt. Die Zustandsdatei des Roots wird nicht gelöscht, sondern umbenannt in
`<root-id>.json.entfernt-<zeit>`: Beim Wiederanschließen wird so frisch gehasht und verglichen
(nichts gilt als „gelöscht auf Seite X“). Status-CSV und Versionsordner bleiben liegen. Dasselbe
gilt beim Wechsel des Root-Ordners eines Kontos nicht: Der alte Zustand gehört zum alten Pfad
(eigene `root_id`) und bleibt einfach liegen.

### Tag-Auswahl (Meilenstein 7)

- `TagSelection { mode, list }`; `includes(tag)` prüft das Haupt-Tag (erster Pfadteil,
  `Familie/Archiv` → `Familie`; `Uncategorized` ist ein eigenes Haupt-Tag).
- `engine::plan` bekommt die Auswahl: abgewählte Schlüssel werden nicht gehasht und nicht
  verglichen, bekommen den neuen Zustand **`nicht ausgewählt`** (Statusliste und CSV, ganz
  unten sortiert), und `run` tut nichts mit ihnen (weder hoch noch runter). Ihre Einträge in der
  Zustandsdatei bleiben unangetastet; wird der Tag wieder gewählt, gilt der alte gemeinsame Stand.
- Neue Haupt-Tags sind im Modus „alle außer …“ automatisch dabei, im Modus „nur diese“ nicht.
- Die Liste der Haupt-Tags im Fenster kommt aus der letzten Statusliste (lokal + Server).

### Arbeiter: mehrere Sitzungen

- Der Arbeiter ist der einzige, der `settings.json` schreibt; das Fenster schickt Befehle
  (`SetRoot`, `SetDownload`, `SetPaused`, `SetTags`, `Rename`, `RemoveAccount`) und bekommt
  nach jeder Änderung `Event::Settings(Settings)` zurück.
- `sessions: HashMap<KontoId, Session>`; beim Start werden alle Konten aus dem Schlüsselbund
  geöffnet. Ein Konto ohne gültigen Eintrag erscheint als „abgemeldet“ mit Knopf „Anmelden“.
- Befehle für Status und Abgleich tragen die Konto-ID; Ereignisse (`Status`) ebenso.
  Abgleiche laufen nacheinander (ein Arbeiter-Thread), „Alle abgleichen“ geht über alle nicht
  pausierten Roots.
- Die Anmeldung kennt ihr Ziel: neues Konto oder Neuanmeldung eines vorhandenen.

### Fenster (schlicht, UI-Design wird später besprochen)

- Links (`SidePanel`): Baum Konto → Root, je Konto Name, darunter der Root-Ordner mit
  Kurzstand (Probleme/offen aus der letzten Statusliste); Knopf „+ Konto hinzufügen“.
- Rechts, je nach Auswahl:
  - **Konto:** Anzeigename, E-Mail, Server, Tag-Auswahl (Modus, Haken je Haupt-Tag),
    „Konto entfernen“ mit Rückfrage und dem Hinweis „lokale Dateien und Server bleiben
    unberührt“.
  - **Root:** Ordner wählen/ändern (Regeln werden geprüft), Herunterladen an/aus, pausiert,
    „Aktualisieren“, „Jetzt abgleichen“, Filterknöpfe und Dateiliste wie bisher.
  - **Anmelden:** die bisherigen Anmeldeschritte, mit „Abbrechen“.

### Kommandozeile

- `--account NAME` wählt ein Konto aus `settings.json` (Anzeigename, E-Mail oder ID); ohne
  Angabe das einzige Konto. Root und Tag-Auswahl kommen aus den Einstellungen.
- `--root PFAD` überschreibt den Root (für Testordner); die Regeln gelten dann nicht, der
  Zustand ist trotzdem ein eigener (andere `root_id`).
- `--ente-cli [NAME]`: wie bisher das Login der Ente-CLI (kein Passwort nötig); die
  Tag-Auswahl wird übernommen, wenn ein Konto mit derselben `userId` eingerichtet ist.
- `sync` lädt nur herunter, wenn der Root `download` an hat oder `--download` angegeben ist.
- Neu: `accounts` listet Konten und Roots (ohne Geheimnisse).

### Checkliste

- [x] Detailplan in diesem Abschnitt.
- [x] `settings.json` v2 mit Laden/Speichern (atomar), kaputte Datei → Fehler, unbekannte
      Version → Fehler. Zum Testen lässt sich der Ordner mit `ENTE_LOCKER_SYNC_CONFIG` umlenken.
- [x] Umzug v1 → v2 inklusive Schlüsselbund-Eintrag (`konto` → Konto-ID). Der Schlüsselbund wird
      nur zusammen mit einer v1-Datei umgezogen (ein Testlauf mit leerem Konfigurationsordner
      fasst den echten Eintrag nicht an).
- [x] Regeln „ein Konto, ein Root“ (reine Funktionen `check_root`, `find_login`).
- [x] `TagSelection` und Zustand `nicht ausgewählt` in Plan, Lauf und Statusdatei.
- [x] Arbeiter mit mehreren Sitzungen und Befehlen für die Einstellungen.
- [x] Fenster: Baum links, Konto-/Root-Ansicht rechts, Konto hinzufügen und entfernen
      (gebaut; Bedienung noch nicht von Hand geprüft, siehe unten).
- [x] Kommandozeile: `--account`, `--root`, `--ente-cli`, `--download`, `accounts`.
      `push` und `pull` sind ausdrückliche Befehle und gelten unabhängig vom Schalter
      „Herunterladen“; `sync` lädt nur herunter, wenn er an ist oder `--download` angegeben ist.
- [x] Einheitstests: Umzug, Regeln, Tag-Filter, Root-ID unverändert, CSV mit neuem Zustand
      (16 Tests, `cargo test --lib`).
- [x] Rundtest gegen den Server mit Testordnern und Tag `SyncTest` (drei Roots über `--root`,
      Tag-Auswahl in beide Richtungen), siehe Testnachweise.
- [x] Umzug der echten Einstellungen (2026-12-21): Konto übernommen, Herunterladen aus,
      `settings.v1.json` gesichert, Sitzung aus dem neuen Schlüsselbund-Eintrag geöffnet,
      Root-ID `9579cba55fe1e4f8` unverändert (Zustandsdatei gilt weiter).
- [ ] Fenster von Hand prüfen (Nutzer): Baum, Konto hinzufügen (zweites Konto), Root wählen und
      Regeln (gleicher/innerer Ordner wird abgelehnt), Tag-Auswahl übernehmen, Herunterladen
      an/aus, Pause, „Alle abgleichen“, Konto entfernen (Zustand wird beiseitegelegt).
- [ ] Konto entfernen gegen den Server (Abmelden, Schlüsselbund, Zustand beiseite) mit einem
      Testkonto; nicht mit dem echten Konto.

**Stand 2026-12-21 (Pause):** Alles oben Abgehakte ist fertig, `cargo build` ohne Warnungen,
`cargo test --lib` 16/16 grün. Nichts ist halb fertig. Nicht committet.
Als Nächstes: Fenster von Hand prüfen (Nutzer), „Konto entfernen“ mit Testkonto, dann
Commit nach Freigabe. Keine offenen Entscheidungen zu M6/7 (4 und 5 unten sind entschieden).
Hinweis: Zeilenangaben in `LOG-PLAN.md` zu `gui.rs`, `settings.rs`, `account.rs` sind veraltet.

## Meilenstein 9: Hintergrunddienst und Symbol

Ziel: ZIEL.md, „Was die App kann“ 7. Der Abgleich läuft von selbst, auch ohne offenes Fenster;
ein Symbol im Systemabschnitt der Leiste zeigt den Zustand; das Fenster dient nur zum Steuern
und Ansehen.

### Entscheidungen (vorläufig nach Vorschlag, 2026-12-21, Nutzer bestätigt noch)

1. **Start über XDG-Autostart, keine systemd-User-Unit.** Ein Prozess
   `ente-locker-sync dienst` gleicht ab und zeigt das Symbol. Er startet bei der Anmeldung über
   `~/.config/autostart/ente-locker-sync-dienst.desktop`; diese Datei legt das Fenster an, wenn
   „Im Hintergrund abgleichen“ eingeschaltet wird, und entfernt sie beim Ausschalten.
   Begründung: Der Dienst braucht den entsperrten Schlüsselbund und die Leiste der
   Arbeitsfläche, und beides gibt es nur in der grafischen Sitzung. Autostart startet genau
   dann, ist unter Cinnamon Standard, braucht kein `systemctl` und wirkt pro Person. Eine
   `systemd --user`-Unit startet schon vor der Arbeitsfläche (bei `default.target` noch mit
   gesperrtem Schlüsselbund, ohne Leiste), bekommt unter Mint nicht sicher `DISPLAY`, und
   `graphical-session.target` setzt Cinnamon nicht zuverlässig. Nachteil: Nach einem Absturz
   startet nichts neu. Ausgleich: Das Fenster zeigt „Hintergrund eingeschaltet, läuft aber
   nicht“ mit dem Knopf „Starten“, und das Log hat den Absturz. Das Paket liefert deshalb keine
   Unit (RELEASE-PLAN R6 angepasst).
2. **Ein Abgleich pro Root zur Zeit, über eine Sperrdatei.**
   `~/.local/state/ente-locker-sync/<root-id>.lock` mit `flock` (nicht blockierend), genommen in
   `engine::run`. Das gilt für Fenster, Kommandozeile und Dienst gleich. Der Kern meldet dann
   „Für diesen Ordner läuft gerade ein Abgleich (Fenster, Dienst oder Kommandozeile)“. Die Sperre
   löst sich auch nach einem Absturz von selbst, weil das System sie freigibt. Für den Dienst
   selbst gilt `dienst.lock`: höchstens ein Dienst pro Person.
3. **Zeitpunkt des Abgleichs:** Lokale Änderungen werden über inotify (`notify`, rekursiv)
   erkannt; nach 20 s Ruhe wird dieser Root abgeglichen. Dazu kommt im gewählten Takt (Standard
   alle 10 Minuten, siehe Checkliste) ein ganzer Abgleich, der Änderungen auf dem Server und verpasste Ereignisse holt. Klappt die Überwachung
   nicht (z. B. Grenze `max_user_watches`), bleibt nur das Intervall, mit Hinweis im Log.
   Ereignisse während des eigenen Abgleichs werden verworfen.
4. **Was der Dienst nie allein tut:** Den ersten Abgleich eines Ordners führt er nicht aus
   (Zustand „wartet auf Bestätigung: erster Abgleich im Fenster“). Großes Herunterladen hält er
   immer zurück (`DOWNLOAD_LIMIT`, Zustand „wartet auf Bestätigung“). Herunterladen gibt es nur,
   wenn es für den Root an ist. Pausierte Roots und abgewählte Tags gelten wie im Fenster.
5. **Zustände und Fehler (wie die Exit-Codes aus M8):**
   - `synchron`: letzter Lauf ohne Fehler und ohne Konflikte.
   - `läuft`: Abgleich gerade aktiv.
   - `Problem`: Dateifehler, Konflikte in der Statusliste oder ein abgebrochener Lauf.
   - `wartet auf Bestätigung`: siehe Punkt 4.
   - `abgemeldet`: Server antwortet mit 401/403 oder es gibt keinen Schlüsselbund-Eintrag. Beim
     nächsten Intervall wird der Schlüsselbund neu gelesen (eine Neuanmeldung im Fenster wirkt
     so ohne Neustart des Dienstes).
   - `offline`: Netzfehler; neuer Versuch beim nächsten Intervall.
   - `pausiert`: alle Roots angehalten.

   Gelöschte Dateien und Dubletten machen das Symbol nicht rot; sie stehen nur in der Liste.
6. **Abstimmung mit dem Fenster:** Der Dienst schreibt nach jeder Änderung
   `~/.local/state/ente-locker-sync/dienst.json` (atomar). Darin stehen PID, Version, Zustand je
   Konto, letzter Lauf und nächster Lauf. Nach jedem Lauf schreibt er wie bisher die Status-CSV.
   Das Fenster liest `dienst.json` alle 3 s, zeigt den Stand oben und lädt die Statusliste eines
   Kontos neu, wenn der Dienst es frisch abgeglichen hat. Die Einstellungen schreibt weiterhin
   nur das Fenster; der Dienst liest sie vor jedem Lauf neu. Pausieren über das Symbol legt die
   Datei `~/.config/ente-locker-sync/dienst-pausiert` an. Fenster und Dienst sehen sie beide,
   und sie bleibt über einen Neustart erhalten.
7. **Symbol:** StatusNotifierItem über `ksni` (reines Rust mit zbus, keine libdbus- oder
   GTK-Pakete; Cinnamon zeigt es über `xapp-sn-watcher`). Es ist das App-Icon mit einem Punkt:
   grün synchron, blau läuft, rot Problem, gelb wartet, grau pausiert/offline/abgemeldet.
   Der Tooltip hat je Konto eine Zeile. Menü:
   - Zustandszeile
   - „Fenster öffnen“
   - „Jetzt abgleichen“
   - „Pausieren“ (Haken)
   - „Hintergrund beenden“ (bis zur nächsten Anmeldung)

   Ein Linksklick öffnet das Fenster. Fehlt die Leiste, läuft der Dienst ohne Symbol weiter.
8. **Einschalten pro Person** im Fenster oben: Schalter „Im Hintergrund abgleichen“. Beim
   Einschalten wird die Autostart-Datei angelegt und der Dienst sofort gestartet (eigene
   Prozessgruppe, überlebt das Schließen des Fensters). Beim Ausschalten wird die Datei entfernt
   und der Dienst mit SIGTERM beendet; ein laufender Abgleich hält sauber an.

### Checkliste

- [x] Plan und Entscheidungen (oben).
- [x] `lock.rs`: Sperre pro Root (`flock`), in `engine::run` (nicht beim Trockenlauf);
      Dienst-Sperre `dienst.lock`. Tests.
- [x] `daemon.rs`: `dienst.json` schreiben/lesen, Pausen-Datei, Autostart-Datei anlegen/entfernen,
      läuft-Prüfung (Dienst-Sperre belegt + PID), Beenden per SIGTERM. Tests.
- [x] Dienst-Schleife: Einstellungen vor jedem Lauf neu lesen, Sitzungen aus dem Schlüsselbund,
      Regeln aus Punkt 4, Zustände aus Punkt 5, inotify (`notify` 9) mit Ruhezeit, Intervall,
      SIGTERM/SIGINT halten einen laufenden Abgleich sauber an.
- [x] Kommandozeile `ente-locker-sync dienst [--ohne-symbol] [--intervall MIN] [--ruhe S]
      [--einmal]` und `ente-locker-sync hintergrund an|aus|status`.
- [x] `tray.rs`: Symbol (`ksni` 0.3, baut ohne libdbus/GTK-Pakete) mit Zustandspunkt aus dem
      App-Icon, Tooltip je Konto, Menü, Linksklick öffnet das Fenster.
- [x] Fenster: Zeile oben mit „Im Hintergrund abgleichen“, Zustand des Dienstes, „zuletzt …“,
      „pausiert“, „Starten“ wenn eingeschaltet, aber nicht laufend; lädt die Statusliste neu,
      wenn der Dienst ein Konto abgeglichen hat. Eine belegte Sperre erscheint als Meldung.
      Gebaut, im Fenster noch nicht geprüft.
- [x] RELEASE-PLAN R6 an Entscheidung 1 angepasst (keine Unit im Paket).
- [x] Test: Dienst mit Testordner und Tag `SyncTest` (siehe Testnachweise).
- [x] Test: Symbol meldet sich beim StatusNotifierWatcher an (D-Bus), Tooltip und Menü per
      `busctl` gelesen.
- [x] „Pausieren“ und „Fortsetzen“ im Fenster wirken innerhalb einer Minute: Der Dienst schläft
      höchstens 60 s am Stück und prüft dann Pause und Einstellungen neu.
- [x] Takt im Fenster wählbar (unten links, `settings.json` → `schedule`): jede Minute, alle
      10 Minuten (Standard), jede Stunde, einmal um Mitternacht (Ortszeit). Bei „Mitternacht“
      lösen lokale Änderungen keinen Abgleich aus; beim Start des Dienstes gleicht er trotzdem
      einmal ab, falls der Rechner um 0 Uhr aus war. Zeiten als Uhrzeit, nicht als `Instant`,
      damit der Ruhezustand des Rechners sie nicht verschiebt. `--intervall` überschreibt den
      Takt. Gebaut und mit Tests, gegen einen laufenden Dienst noch nicht geprüft.
- [ ] Offen: Hinweis nach einem Paket-Update (alter Dienst läuft weiter, RELEASE-PLAN R6).
- [ ] Offen: Doppelt geöffnetes Fenster (über das Symbol, wenn das Fenster schon offen ist).
- [ ] Nutzer: Schalter im Fenster, Symbol in der Leiste unter Cinnamon ansehen, Menü bedienen,
      Ab- und Wiederanmelden.

## Gelernt beim Testen

- **Objektspeicher nur über HTTP/1.1.** Mit HTTP/2 bricht der Hetzner-Speicher größere Uploads
  ab ("connection reset"). `transfer.rs` erzwingt HTTP/1.1.
- **Kein 30-Sekunden-Limit für Daten.** Der API-Client der Ente-Crates bricht nach 30 s ohne
  Antwort ab. Bei rund 0,9 Mbit/s Upload dauert eine 15-MB-Datei über 2 Minuten. Daten gehen
  deshalb über einen eigenen Client ohne Gesamtgrenze (`transfer.rs`).
- **Feldnamen beim Teil-Upload** heißen `partURLs` und `completeURL` (nicht camelCase).
  Teile werden ohne `Content-Type` gesendet, wie in der Web-App.
- **Keine signierten Adressen ins Protokoll.** Fehler werden mit `without_url()` gemeldet.

## Offene Entscheidungen

1. ~~Geänderte Datei auf den Server bringen.~~ **Entschieden 2026-12-21: einfach ersetzen**
   (`PUT /files/update`, alte Serverfassung ist weg).
2. ~~Lokale Sicherungskopien~~ **Umgesetzt:** `~/.local/share/ente-locker-sync/versionen/<root-id>/`.
3. **Eine Datei in mehreren Tags:** eine lokale Kopie pro Tag?
4. ~~Herunterladen für den übernommenen Root~~ **Entschieden 2026-12-21: aus.** Auch der beim
   Umzug übernommene Ordner lädt erst wieder herunter, wenn es eingeschaltet wird.
5. ~~Alter Schlüsselbund-Eintrag `konto`~~ **Entschieden 2026-12-21: nach erfolgreicher Kopie
   unter die Konto-ID entfernen.**

## Testnachweise

| Datum | Was | Ergebnis |
|---|---|---|
| 2026-12-21 | `push` von 2 Testdateien, Titel danach vom Server gelesen | ok |
| 2026-12-21 | `status`: in Locker umbenannte Datei erscheint mit neuem Titel (`editedName`) | ok |
| 2026-12-21 | `pull` einer Datei ohne Server-Hash, Vergleich mit Original | bytegleich, mtime erhalten |
| 2026-12-21 | `push` + `pull` einer neuen Datei, Server-Hash geprüft | bytegleich, Hash bestätigt |
| 2026-12-21 | 15-MB-Upload in einem Stück (nach HTTP/1.1-Fix) | ok, 2 min 18 s |
| 2026-12-21 | 25-MB-Upload in 2 Teilen, danach `pull` und Vergleich | bytegleich |
| 2026-12-21 | M3 mit zwei Test-Roots (A, B), Tag `SyncTest`: neu hochladen, auf B holen, in A ändern und ersetzen, B aktualisiert (alte Fassung im Versionsordner), beide ändern → Konflikt-Kopie auf beiden Seiten, danach beide synchron, lokal gelöscht wird nicht wieder geladen | alles wie geplant |
| 2026-12-21 | M6/7, eigener Konfigurationsordner, Auswahl „nur SyncTest“: `status` zeigt `SyncTestAus` und alle echten Tags als „nicht ausgewählt“; `sync` (Herunterladen aus) lädt nur `SyncTest/m67-eins.txt` hoch, lädt nichts herunter | ok |
| 2026-12-21 | M6/7, Root B über `--root`, `sync --download`: nur die 4 Dateien aus `SyncTest` geladen, 9 andere nicht ausgewählt | ok, bytegleich |
| 2026-12-21 | M6/7, Root C mit Auswahl „nur SyncTestAus“, `sync --download`: nichts geladen; B: `SyncTest` ab- und wieder angewählt → wieder „synchron“ (Zustand blieb erhalten); A mit allen Tags: `m67-zwei.txt` ist „neu lokal“, war also nie hochgeladen | ok |
| 2026-12-21 | Echter Umzug v1 → v2 (`accounts`), danach `status --root <Testordner>` über das Konto aus `settings.json` (neuer Schlüsselbund-Eintrag) | ok |
| 2026-12-21 | M9: `dienst --ohne-symbol --einmal` mit Testordner A (Auswahl „nur SyncTest“, Herunterladen aus) | „synchron“, `dienst.json` geschrieben |
| 2026-12-21 | M9: Dienst läuft (Ruhezeit 3 s), neue Datei `SyncTest/m9-auto.txt` angelegt | nach 14 s von selbst hochgeladen, danach „synchron“, `status` bestätigt |
| 2026-12-21 | M9: Sperre von A mit `flock` gehalten, dann `sync` | abgewiesen: „läuft gerade schon ein Abgleich“; zweiter `dienst` abgewiesen: „läuft schon“ |
| 2026-12-21 | M9: `hintergrund aus` beendet laufenden Dienst (SIGTERM) | beendet, `stopped` in `dienst.json` |
| 2026-12-21 | M9: neuer Ordner D ohne Zustand | „wartet auf Bestätigung: erster Abgleich“, `d.txt` nicht hochgeladen |
| 2026-12-21 | M9: Dienst mit Symbol unter Cinnamon (`xapp-sn-watcher`) | als `org.kde.StatusNotifierItem-<pid>-1` angemeldet; Tooltip „Locker-Sync: synchron / julian: synchron“; Menü mit 6 Einträgen; SIGTERM beendet, Exit 0 |
| 2026-12-21 | 15-MB-Download: erster Versuch brach im Strom ab; mit Wiederholung | bytegleich, Hash bestätigt, keine `.partial` übrig |
| 2026-12-21 | Upload als Strom mit Fortschritt (`progress.rs`, `upload.rs::put` mit `Content-Length`): 47-Byte-Datei einteilig und 22-MB-Datei mehrteilig hochgeladen (Tag `SyncTest`, Konto julian), in einen frischen Ordner heruntergeladen | beide bytegleich; Upload 2 min 58 s |
| 2026-12-21 | M8, CLI über `--ente-cli julian --root <Scratch> --tag SyncTest`: erster Abgleich ohne `--ja` und ohne Terminal | Vorschau (6 herunter, 1 hoch, größte Dateien, freier Platz), nichts verändert, Exit-Code 4 |
| 2026-12-21 | M8, derselbe Aufruf mit `--ja` | 1 hochgeladen, 6 heruntergeladen, Exit-Code 0 |
| 2026-12-21 | M8, zweiter Root: `pull --ja --leise`, dort ändern und `push`; im ersten Root ändern, `sync --download --konflikt-ist-fehler` | Konflikt-Kopie angelegt und gemeldet, Exit-Code 5; `status` zeigt „Konflikt-Kopie“ und am Original „Konflikt-Kopie daneben“ |
| 2026-12-21 | M8, Strg+C (SIGINT) beim Upload einer 80-MB-Datei | erster Versuch hielt erst nach 14 s an (Verschlüsseln ohne Prüfung); nach dem Fix nach 80 ms, Exit-Code 3, nichts auf dem Server |
| 2026-12-21 | M8, Strg+C mitten im Download einer 22-MB-Datei | nach 0,4 s angehalten, keine halbe Datei, Exit-Code 3 |
| 2026-12-21 | M8, Logdatei nach allen Läufen nach Geheimnissen durchsucht (signierte URLs, Token, Passwort, Klartext-E-Mail) | nichts gefunden; Speicherzeilen nur mit Host |
| 2026-12-21 | M8, `bericht` mit und ohne `--namen-verbergen` | ZIP vollständig; E-Mail und Teil vor dem @ maskiert; 29 bekannte Namen an 395 Stellen ersetzt; Namen, die nie in Status- oder Zustandsdatei standen, bleiben lesbar (bekannte Grenze) |
| 2026-12-21 | M8, leere Konfiguration: `konten`, `herunterladen an`, `sync --alle` | Exit-Codes 0, 2, 2 mit Fehlernummer und Hinweis auf den Protokoll-Ordner |
| 2026-12-21 | M8, Lauf-Marke mit toter PID hinterlegt, danach Start | WARN „vorheriger Lauf … endete unerwartet“ |
