# Ziel: Locker-Sync für Linux

Ein Familienmitglied ohne technische Kenntnisse soll Dateien auf einem Linux-Rechner (Mint)
mit seinem Ente-Locker auf unserem Server abgleichen können. Es installiert die App, meldet
sich einmal an, wählt einen Ordner aus und muss sich danach um nichts mehr kümmern. Auf einem
Rechner können mehrere Personen mit je eigenem Konto und eigenem Ordner eingerichtet sein.

## Grundsätze

1. **Ein Konto, ein Root-Ordner.** Jedes Ente-Konto (z. B. Julian, Carina) bekommt genau einen
   Root-Ordner, und jeder Root-Ordner gehört genau einem Konto. Roots überlappen sich nie. Die
   App erzwingt das: kein Ordner doppelt, kein Root innerhalb eines anderen Roots, jedes Konto
   nur einmal.
2. **Abbildung Ordner ↔ Locker (unverändert):** Die erste Ebene unter dem Root ist der
   Locker-Tag (die Sammlung). Alle tieferen Ebenen werden zum Ordnerpfad im Dateititel
   (`Unterordner/Datei.pdf`). Locker kennt selbst keine Ordnerpfade. Dateien direkt im Root
   landen im Tag `Uncategorized`.
3. **Tags entstehen von selbst.** Legt man lokal einen neuen Ordner auf erster Ebene an und
   legt eine Datei hinein, entsteht der Tag beim Hochladen automatisch.
4. **Nur Dateien.** Locker kennt auch Notizen, Zugangsdaten, physische Dokumente und
   Notfallkontakte. Diese Einträge werden immer ignoriert, nie heruntergeladen, nie angezeigt
   (höchstens als Zahl: „12 Einträge werden nicht synchronisiert“).
5. **Nichts geht heimlich verloren.** Es wird nie etwas automatisch gelöscht. Wird eine Datei
   überschrieben, bleibt die alte Fassung erhalten und es steht im Protokoll.

## Was die App kann

1. **Einrichten und Anmelden:** E-Mail, Passwort und E-Mail-Code in einem Fenster der App.
   Keine Ente-CLI und keine Terminal-Befehle nötig. Das Passwort wird nicht gespeichert, nur
   die Sitzung, im System-Schlüsselbund.
2. **Mehrere Konten:** Pro Konto werden die Zugangsdaten im Schlüsselbund gehalten. Jedes Konto
   hat seinen Root-Ordner.
3. **Tags wählen:** Je Konto legt man fest, welche Tags (oberste Ebene) synchronisiert werden
   und welche nicht (Modus „alle außer …“ oder „nur diese“). Neue Tags sind standardmäßig dabei.
   Die Auswahl gilt für beide Richtungen. Eine Auswahl von Unterordnern kommt später.
4. **Hochladen und herunterladen:** Der Abgleich geht in beide Richtungen. Was lokal liegt und
   auf dem Server fehlt, wird hochgeladen. Was auf dem Server liegt und lokal fehlt, wird
   heruntergeladen (Tag = erste Ebene, Rest = Pfad). **Herunterladen ist zunächst aus** und
   muss pro Root bewusst eingeschaltet werden. Beim Einschalten zeigt die App vorher eine
   Zusammenfassung („37 Dateien, 1,2 GB werden geladen“).
5. **Änderungen erkennen:** Jede lokale Datei wird gehasht (SHA-256) und mit dem Stand auf dem
   Server verglichen. Hat sich eine Datei geändert, wird sie aktualisiert. Die alte Fassung
   bleibt erhalten (siehe „Änderungen und Konflikte“).
6. **Status sehen:** Das Fenster zeigt, was gerade synchronisiert wird, was fertig ist und was
   nicht synchronisiert oder fehlgeschlagen ist, mit Stand pro Datei und Ordner: nur lokal,
   nur auf dem Server, auf beiden, geändert, Konflikt.
7. **Hintergrund:** Der Abgleich läuft von selbst, auch ohne offenes Fenster. Ein Symbol im
   Systemabschnitt der Leiste zeigt den Zustand. Das Fenster dient nur zum Steuern und Ansehen.
8. **Konto entfernen:** Es passiert nichts mit den lokalen Dateien und nichts auf dem Server.
   Wird das Konto später wieder angeschlossen, werden die Hashes neu gebildet, verglichen und
   mögliche Änderungen synchronisiert.

## Änderungen und Konflikte

Pro Datei (Schlüssel: Tag + Titel) wird der lokale Stand mit dem Server und dem zuletzt
gemeinsamen Stand (Zustandsdatei) verglichen:

| lokal | Server | Folge |
|---|---|---|
| neu | fehlt | hochladen |
| fehlt | neu | herunterladen (nur wenn Herunterladen an ist) |
| gleich | gleich | nichts |
| geändert | unverändert | auf den Server aktualisieren, alte Serverfassung bleibt erhalten |
| unverändert | geändert | lokal aktualisieren, alte lokale Fassung bleibt als Kopie |
| geändert | geändert | **Konflikt**: beide Fassungen bleiben, die andere als `Name (Konflikt 2026-12-21).ext` |
| gelöscht | vorhanden | **bleibt**: nichts wird gelöscht, die Datei erscheint als „nur Server“ |
| vorhanden | gelöscht | **bleibt**: nichts wird gelöscht, die Datei erscheint als „nur lokal“ |

Ohne bekannten gemeinsamen Stand (zum Beispiel nach dem Wiederanschließen eines Kontos) gilt
„beide geändert“, solange die Hashes nicht übereinstimmen. Es wird nie automatisch entschieden,
welche Fassung gewinnt.

## Technik

- **Kern:** Rust-Bibliothek mit den Ente-Crates (`rust/crates`) für Verschlüsselung und
  Server-Protokoll. Oberfläche und Kommandozeile nutzen denselben Kern. Ente-Dateien werden
  nicht verändert (siehe `../GOVERNANCE.md`).
- **Oberfläche:** egui, ganz schlank, ohne Systempakete. Links ein Baum (Konto → Root), rechts
  Tag-Auswahl und Dateiliste mit Filter.
- **Hintergrunddienst:** `systemd --user`. Später Nemo-Menüeinträge und Symbole im Dateimanager.

### Daten

- **Schlüsselbund:** ein Eintrag pro Konto (Token und Schlüssel), mit zufälliger Konto-ID als Name,
  nicht der E-Mail. Das Passwort wird nie gespeichert.
- **`settings.json`** (ohne Geheimnisse): Liste der Konten (ID, E-Mail, Server, Anzeigename,
  Tag-Auswahl) und je Konto sein Root (Pfad, Herunterladen an/aus, pausiert). Die frühere
  Einstellung mit einem Server und einem Ordner wird beim ersten Start übernommen.
- **Zustandsdatei pro Root** unter `~/.local/state/ente-locker-sync/`, nicht im Sync-Ordner
  selbst (der soll ein ganz normaler Ordner bleiben): je Datei Tag, Titel, Server-ID, Größe,
  Änderungszeit, Hash und Stand des Servers beim letzten Abgleich. Geht sie verloren, folgt
  daraus nur ein erneuter Vergleich, nie ein Löschen.

### Was Ente dafür schon bietet

- Locker speichert **keinen Inhalts-Hash**. Hochgeladen werden nur Titel, Zeiten und Dateityp.
  Den Hash berechnet die App selbst. Damit er auch auf einem frisch angeschlossenen Rechner
  zur Verfügung steht, wird er beim Hochladen verschlüsselt in den öffentlichen Magic-Metadaten
  der Datei mitgeschrieben. Dateien ohne diesen Hash (zum Beispiel aus der Web-App) werden
  einmal heruntergeladen und gehasht.
- Der Server kennt `GET /files/download/v3/{id}` (Download) und `PUT /files/update` (Datei
  ersetzen). Die Rust-Crates haben dafür noch keine Funktionen; der Download folgt dem Ablauf
  der Locker-Web-App (`download.ts`), das Hochladen dem bestehenden `upload.rs`.
- Offen: Ob eine geänderte Datei am selben Datei-ID ersetzt werden kann oder als neue Datei
  hochgeladen werden muss (und die alte in den Papierkorb kommt), klärt ein früher Test.

## Meilensteine

1. **Lesen reparieren:** Info-Einträge erkennen und ausschließen, umbenannte Titel
   (`editedName`) beachten, doppelte Titel nicht verschlucken, nur eigene Sammlungen.
2. **Download und Änderungs-Test:** Datei herunterladen (über `.partial`, dann umbenennen),
   Hash prüfen; Test, wie eine geänderte Datei auf dem Server ersetzt werden kann.
3. **Zustand und Abgleich:** Zustandsdatei, ein Plan (was würde passieren) getrennt von der
   Ausführung, die Tabelle oben für einen Root.
4. **Einstellungen und Konten:** Datenmodell mit Konto und Root, Umzug der alten Einstellungen,
   mehrere Konten und Sitzungen in der Oberfläche, Regeln „ein Konto, ein Root“.
5. **Tag-Auswahl** pro Konto, in beiden Richtungen wirksam.
6. **Bestätigungen und Fortschritt:** Zusammenfassung vor dem ersten Herunterladen,
   Konflikt-Anzeige, Kommandozeile auf Mehrkonto angepasst.
7. **Hintergrunddienst und Symbol** im Systemabschnitt.

## Nicht Teil des Ziels

Kein Windows und kein Mac. Kein Teilen und keine Versionsverwaltung über die Konflikt-Kopien
hinaus. Keine Fotos (die laufen über Ente Photos). Keine Notizen und Zugangsdaten.

## Offene Punkte

- **Löschen:** Ein lokal oder auf dem Server gelöschtes Dokument verschwindet zunächst nie auf
  der anderen Seite.
- **Unterordner-Auswahl:** Einzelne Unterordner abwählen kommt später.
- **Installation:** Zunächst eine startbare Datei; ein Installationspaket mit Menüeintrag später.
