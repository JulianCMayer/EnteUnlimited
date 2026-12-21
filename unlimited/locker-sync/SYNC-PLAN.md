# Umsetzungsplan Sync

Arbeitsplan zu [ZIEL.md](ZIEL.md). Hier stehen Schritte, Entscheidungen und Testnachweise.
Haken setzen, wenn ein Schritt gebaut **und** gegen den Server getestet ist.

## Abbildung (Stand ZIEL.md, Grundsatz 2)

Tag = ganzer Ordnerpfad unter dem Root (`Familie/Archiv/2024`), Titel = nur Dateiname. Dateien
direkt im Root: Tag `Uncategorized` (erkannt über den Sammlungstyp, nicht den Namen). Beim
Herunterladen wird der Tag an `/` in Ordner zerlegt; ein `/` im Titel wird zu `_`. Umgesetzt in
`local.rs` (`scan`, `local_path`) mit Tests.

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
- [ ] Zweiter Test mit einer harmlosen Datei, die über die Web- oder Handy-App hochgeladen wurde
      (die vorhandenen `Backup-Codes` sind dafür zu sensibel).
- [ ] Test `PUT /files/update` an einer Testdatei. Geprüft im Server-Code: ersetzt Objekt und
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

## Meilenstein 4 bis 7

Kommen aus ZIEL.md: Einstellungen v2 mit Konten und Roots, Tag-Auswahl, Bestätigungen und
Fortschritt, Hintergrunddienst und Symbol. Werden hier ausgeplant, sobald 1 bis 3 stehen.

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
| 2026-12-21 | 15-MB-Download: erster Versuch brach im Strom ab; mit Wiederholung | bytegleich, Hash bestätigt, keine `.partial` übrig |
