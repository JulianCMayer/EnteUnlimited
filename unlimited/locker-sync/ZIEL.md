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
2. **Abbildung Ordner ↔ Locker:** Es gilt das Ordnermodell der Web-App: Jeder Ordner unter dem
   Root ist eine Sammlung, die nach dem **ganzen Ordnerpfad** heißt (`Familie / Archiv / 2024`),
   und eine Datei darin gehört auch zu allen Ordnern darüber. Lokal liegt sie nur einmal, im
   tiefsten Ordner. Weil der Name den ganzen Pfad enthält, sind gleich benannte Unterordner
   verschiedene Sammlungen (`Anna / Archiv` und `Ben / Archiv`). Dateien direkt im Root landen in
   `Uncategorized`. Favoriten sind kein Ordner. Sammlungen, die frühere Fassungen ohne
   Leerzeichen angelegt haben (`A/B`), werden als derselbe Ordner gelesen und nicht verändert.
   Das „Haupt-Tag“ ist der erste Pfadteil (für die Tag-Auswahl).
3. **Tags entstehen von selbst.** Legt man lokal einen neuen Ordner (auf beliebiger Ebene) an
   und legt eine Datei hinein, entsteht der Tag beim Hochladen automatisch. Wird ein Ordner
   umbenannt oder verschoben, ist das für Locker ein neuer Tag; die Dateien werden dort neu
   hochgeladen, die alten bleiben (es wird nichts gelöscht).
4. **Nur Dateien.** Locker kennt auch Notizen, Zugangsdaten, physische Dokumente und
   Notfallkontakte. Diese Einträge werden immer ignoriert, nie heruntergeladen, nie angezeigt
   (höchstens als Zahl: „12 Einträge werden nicht synchronisiert“).
5. **Nichts geht heimlich verloren.** Es wird nie etwas automatisch gelöscht. Wird eine Datei
   überschrieben, bleibt die alte Fassung erhalten und es steht im Protokoll.
6. **Sammlungstyp statt Name.** `Uncategorized` wird immer am Sammlungstyp `uncategorized`
   erkannt, nie am Namen (der kann je Sprache anders sein).
7. **Leer bleibt leer.** Locker kennt keinen Tag ohne Datei: Ein leerer lokaler Ordner erzeugt
   nichts auf dem Server, und ein Server-Tag ohne Dateien legt lokal keinen Ordner an.

## Was die App kann

1. **Einrichten und Anmelden:** E-Mail, Passwort und E-Mail-Code in einem Fenster der App.
   Keine Ente-CLI und keine Terminal-Befehle nötig. Das Passwort wird nicht gespeichert, nur
   die Sitzung, im System-Schlüsselbund.
2. **Mehrere Konten:** Pro Konto werden die Zugangsdaten im Schlüsselbund gehalten. Jedes Konto
   hat seinen Root-Ordner.
3. **Tags wählen:** Je Konto legt man fest, welche Ordner der obersten Ebene synchronisiert
   werden und welche nicht (Modus „alle außer …“ oder „nur diese“); sie gilt für alle Tags, die
   mit diesem Ordner beginnen. Neue Tags sind standardmäßig dabei. Die Auswahl gilt für beide
   Richtungen. Eine Auswahl einzelner Unterordner kommt später (gleiche Regel, längerer Pfad).
4. **Hochladen und herunterladen:** Der Abgleich geht in beide Richtungen. Was lokal liegt und
   auf dem Server fehlt, wird hochgeladen. Was auf dem Server liegt und lokal fehlt, wird
   heruntergeladen (Tag = Ordnerpfad, Titel = Dateiname). **Herunterladen ist zunächst aus** und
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
9. **Gespeicherter Sync-Stand:** Der Stand jeder Datei (synchron, nicht synchron, Konflikt,
   Fehler) liegt als Datei vor und lässt sich im Fenster mit einem Klick filtern, auch bei
   200.000 Dokumenten (siehe „Statusdatei“).

## Statusdatei

**Ziel:** Der Sync-Stand jeder Datei ist gespeichert, nicht nur angezeigt. Auch nach einem
großen Abgleich (200.000 Dokumente, viele Stunden) sieht man nach dem Öffnen des Fensters sofort
den letzten Stand, ohne neuen Vergleich: was synchron ist und was nicht, mit Konflikten und
Fehlern ganz oben. Das Konsolen-Protokoll im Fenster wird nicht gespeichert.

**Datei:**
- `~/.local/state/ente-locker-sync/<root-id>-status.csv`, eine Datei pro Root und Konto, neben
  der Zustandsdatei.
- CSV, UTF-8, Trennzeichen `;` (öffnet sich in einem deutschen LibreOffice oder Excel direkt in
  Spalten), erste Zeile mit Spaltennamen.
- Eine Zeile pro Datei: `zustand`, `tag`, `titel`, `groesse`, `geaendert` (lokale Änderungszeit),
  `server_id`, `detail` (Fehlertext), `geprueft` (Zeit der Prüfung, ISO 8601, UTC).
- Zustände: `synchron`, `neu lokal`, `lokal geändert`, `neu auf dem Server`,
  `auf dem Server geändert`, `Konflikt`, `wird geprüft`, `lokal gelöscht`,
  `auf dem Server gelöscht`, `doppelt auf dem Server`, `Fehler`.
- Wird nach jedem Abgleich und jedem „Aktualisieren“ vollständig neu geschrieben, immer erst in
  eine temporäre Datei und dann umbenannt: Es liegt nie eine halbe Liste da. Fehler beim
  Abgleich einer Datei erscheinen dort als Zustand `Fehler` mit Text.

**Anzeige im Fenster:**
- Beim Start wird die Statusdatei gelesen und mit ihrem Zeitpunkt angezeigt („Stand vom …“).
- Über der Liste eine Reihe Knöpfe, je Zustand einer mit Anzahl („Konflikte 3“, „Fehler 12“,
  „Synchron 180.233“ …), dazu „Alle“. Ein Klick filtert. Dazu ein Suchfeld für Tag und Name.
- Sortierung: Probleme zuerst (Konflikt, Fehler, gelöscht, Dubletten, wird geprüft), dann was
  noch zu tun ist (hoch- und herunterzuladen), dann synchron; innerhalb nach Tag und Name.
- Bleibt mit Hunderttausenden Zeilen flüssig: nur sichtbare Zeilen zeichnen, Zählungen und
  Filter nur bei Änderung neu berechnen.
- Später: die gefilterte Liste als CSV exportieren.

## Änderungen und Konflikte

Pro Datei (Schlüssel: Tag + Titel) wird der lokale Stand mit dem Server und dem zuletzt
gemeinsamen Stand (Zustandsdatei) verglichen:

| lokal | Server | Folge |
|---|---|---|
| neu | fehlt | hochladen |
| fehlt | neu | herunterladen (nur wenn Herunterladen an ist) |
| gleich | gleich | nichts |
| geändert | unverändert | auf den Server aktualisieren; alte Serverfassung nach Regel „Serverfassungen“ unten |
| unverändert | geändert | lokal aktualisieren; alte lokale Fassung wandert in den Versionsordner (siehe unten) |
| geändert | geändert | **Konflikt**: beide Fassungen bleiben, die andere als `Name (Konflikt 2026-12-21).ext` **im Root** (wird bewusst mit hochgeladen) |
| gelöscht | vorhanden | Zustand sagt „war synchron“: **gelöscht auf Seite lokal**, siehe unten |
| vorhanden | gelöscht | Zustand sagt „war synchron“: **gelöscht auf Seite Server**, siehe unten |

Ohne bekannten gemeinsamen Stand (zum Beispiel nach dem Wiederanschließen eines Kontos oder auf
einem neuen Rechner) gilt „beide geändert“, solange die Hashes nicht übereinstimmen; fehlt eine
Seite ganz, ist es „nur Server“ bzw. „nur lokal“. Es wird nie automatisch entschieden, welche
Fassung gewinnt.

### Löschen ohne Wiederauferstehung

Sagt der Zustand „war synchron“ und fehlt die Datei jetzt auf einer Seite, gilt sie als
„gelöscht auf Seite X“. Sie wird weder geladen noch hochgeladen, nur angezeigt; der Nutzer kann
sie per Klick wiederherstellen. Sonst würde eine lokal gelöschte Datei sofort wieder
heruntergeladen und eine auf dem Server gelöschte sofort wieder hochgeladen.

### Alte Fassungen

- **Lokal:** Die alte Fassung wird nie im Root abgelegt (sonst würde sie als neue Datei
  hochgeladen), sondern außerhalb: `~/.local/share/ente-locker-sync/versionen/<konto>/…`, mit
  Hinweis im Protokoll. Konflikt-Kopien dagegen liegen bewusst im Root.
- **Server:** `PUT /files/update` ersetzt die Datei unter derselben ID und löscht die alten
  Objekte; die alte Serverfassung ist danach weg. **Entschieden (2026-12-21): einfach
  ersetzen.** Bei einem Konflikt bleibt die Serverfassung trotzdem als Konflikt-Kopie erhalten.

### Besondere Fälle

- **Doppelte Titel auf dem Server** (gleicher Tag, gleicher Titel): lokal `Name (2).ext`, die
  Zuordnung läuft über die Server-ID im Zustand. Ein Push mit einem Titel, der auf dem Server
  doppelt vorkommt, wird nicht automatisch aufgelöst, sondern angezeigt.
- **Pfadsicherheit:** Titel und Tag-Namen vom Server können `/`, `..` oder lokal nicht erlaubte
  Zeichen enthalten. Beim Herunterladen wird bereinigt und geprüft, dass das Ziel im Root bleibt.
  Der echte Titel bleibt im Zustand.
- **Eine Datei in mehreren Tags** (Locker erlaubt das): lokal eine Kopie pro Tag, im Zustand über
  dieselbe Datei-ID verknüpft. Wird eine Kopie geändert und die andere weicht ab, ist das ein
  Konflikt.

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
- **Statusdatei pro Root** unter `~/.local/state/ente-locker-sync/<root-id>-status.csv`
  (siehe „Statusdatei“).
- **Alte lokale Fassungen** unter `~/.local/share/ente-locker-sync/versionen/`.

### Was Ente dafür schon bietet

- Locker speichert **keinen Inhalts-Hash**. Hochgeladen werden nur Titel, Zeiten und Dateityp.
  Den Hash berechnet die App selbst. Damit er auch auf einem frisch angeschlossenen Rechner
  zur Verfügung steht, wird er beim Hochladen verschlüsselt in den öffentlichen Magic-Metadaten
  der Datei mitgeschrieben. Dateien ohne diesen Hash (zum Beispiel aus der Web-App) werden
  einmal heruntergeladen und gehasht.
- Der Server kennt `GET /files/download/v3/{id}` (Download) und `PUT /files/update` (Datei
  ersetzen). Die Rust-Crates haben dafür noch keine Funktionen; der Download folgt dem Ablauf
  der Locker-Web-App (`download.ts`), das Hochladen dem bestehenden `upload.rs`.
- `PUT /files/update` ersetzt eine Datei unter derselben ID (geprüft in `server/pkg/controller/file.go`),
  löscht dabei aber die alten Objekte. Eine alte Serverfassung bleibt so nicht erhalten.
- Die Locker-Web-App behält beim Umbenennen bestehende Felder der öffentlichen Magic-Metadaten
  (`items.ts`), unser Hash überlebt also Web-Bearbeitungen. Die Handy-App ist nicht geprüft.

## Meilensteine

1. **Lesen reparieren:** Info-Einträge erkennen und ausschließen, umbenannte Titel
   (`editedName`) beachten, doppelte Titel nicht verschlucken, nur eigene Sammlungen.
2. **Download und Änderungs-Test:** Datei herunterladen (über `.partial`, dann umbenennen),
   Hash prüfen; Test, wie eine geänderte Datei auf dem Server ersetzt werden kann.
3. **Zustand und Abgleich:** Zustandsdatei, ein Plan (was würde passieren) getrennt von der
   Ausführung, die Tabelle oben für einen Root.
4. **Statusdatei:** Sync-Stand als CSV wie unter „Statusdatei“ beschrieben, aus Fenster und
   Kommandozeile gleich; Fenster zeigt beim Start den letzten Stand.
5. **Auswertung und Massentauglichkeit:** Filterknöpfe und Sortierung der Statusliste, flüssig
   bei 200.000 Zeilen; Massentest mit 200.000 Dateien.
6. **Einstellungen und Konten:** Datenmodell mit Konto und Root, Umzug der alten Einstellungen,
   mehrere Konten und Sitzungen in der Oberfläche, Regeln „ein Konto, ein Root“.
7. **Tag-Auswahl** pro Konto, in beiden Richtungen wirksam.
8. **Bestätigungen und Fortschritt:** Zusammenfassung vor dem ersten Herunterladen,
   Konflikt-Anzeige, Kommandozeile auf Mehrkonto angepasst.
9. **Hintergrunddienst und Symbol** im Systemabschnitt.

## Nicht Teil des Ziels

Kein Windows und kein Mac. Kein Teilen und keine Versionsverwaltung über die Konflikt-Kopien
hinaus. Keine Fotos (die laufen über Ente Photos). Keine Notizen und Zugangsdaten.

## Grenzen und Risiken

- Fest 10 GB pro Einzeldatei. Die Locker-Handy-App sperrt Uploads ab 1000 Dateien pro Konto
  (siehe `../GOVERNANCE.md`); große Roots können Handy-Nutzer dort aussperren. Größere Mengen
  gehen nur über die Web-App oder diese App.
- Der Hash im Metadatenfeld ist ein eigenes Feld; die Handy-App könnte es beim Bearbeiten
  verwerfen. Dann wird die Datei einmal neu gehasht.

## Offene Punkte

- **Löschen:** Ein lokal oder auf dem Server gelöschtes Dokument verschwindet zunächst nie auf
  der anderen Seite.
- **Unterordner-Auswahl:** Einzelne Unterordner abwählen kommt später.
- **Installation:** Zunächst eine startbare Datei; ein Installationspaket mit Menüeintrag später.
