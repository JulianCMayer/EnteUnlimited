# Self-hosted Ente-Backend: Konzept und Repo-Prüfung

> Übernommen am 20.12.2026 aus dem Claude Doc „Self-hosted Ente-Backend: Konzept und Repo-Prüfung“ (früheres Claude-Projekt „Cloud-Storage“). Abschnitt 10 ist überholt (siehe dort). Die zwei Diagramme in Abschnitt 10 ließen sich nicht exportieren; ihre Aussage steht im Text darunter. Maßgeblich für aktuelle Zahlen bleibt [`../KOSTENTEILUNG.md`](../../unlimited/KOSTENTEILUNG.md).

Stand: 20.12.2026. Grundlage: Analyse „Familien-Cloud: Drei Wege im Vergleich“ (Weg 3, selbst betrieben) und das Repository JulianCMayer/EnteUnlimited.

## 1. Beschlossener Stand

Die Eckdaten sind im Projekt festgelegt. Maßgeblich sind die Dateien im Repository unter `unlimited/` (`KOSTENTEILUNG.md`, `server/README.md`, `GOVERNANCE.md`).

| Thema | Stand |
| --- | --- |
| Domain | `enten.download` bei Cloudflare, DNS-Einträge „DNS only“ (keine orange Wolke) |
| Adressen | `api.enten.download` (Server, in der App eintragen), `fotos.`, `alben.`, `accounts.` (optional) |
| Hosting | Hetzner Falkenstein: Cloud-Server CX23, Object Storage (ein Bucket), Storage Box BX11 |
| Mitglieder | höchstens 25 Konten, danach Registrierung schließen (`ENTE_INTERNAL_DISABLE_REGISTRATION=true`) |
| Preismodell | 1 € Grundbeitrag je Mitglied und Monat plus Speicher zu 1 € = 100 GB (10 € je TB). Sprungkosten trägt Julian |
| Fixkosten | ca. 12,65 € brutto im Monat (Server mit Backup 8,44 €, Storage Box 3,81 €, Domain ca. 0,40 €) |
| Ente-Code | unverändert im Fork, eigene Änderungen nur als Patch beim Bau des Images |

## 2. Prüfung des Repositorys

EnteUnlimited ist eine vollständige Kopie von ente-io/ente. Alle Hauptordner sind vorhanden (`server`, `web`, `mobile`, `desktop`, `cli`, `docs`, `rust`). Ein nächtlicher Workflow holt Upstream-Änderungen in `main`.

- **Geprüft am 19.12.2026:** Gegenüber ente-io/ente unterschieden sich 23 Dateien. 22 davon lagen in `mobile/` und `rust/` und waren neuere Upstream-Änderungen. Die eine bewusste Änderung war in `server/pkg/controller/usage.go` (angehobene Locker-Grenzen).
- **Seitdem geändert:** Eigene Änderungen an Ente-Dateien gelten nicht mehr. Die Locker-Regel (ein gemeinsames Kontingent für Photos und Locker, gesetzt pro Konto) liegt als Patch in `unlimited/patches/server/` und wird beim Bau des Images angewendet. Passt ein Patch nicht mehr, bricht der Bau ab und der Server läuft mit dem alten Image weiter.
- **Workflows:** Alle Ente-Workflows sind im Fork deaktiviert, aktiv sind nur die mit Präfix `unlimited-`. Neue Ente-Workflows schaltet der Sync bei jedem Lauf wieder ab.
- **Nicht geprüft:** Ob die Handy- und Desktop-Apps die Kontingente korrekt anzeigen. Das gehört in den Test mit echten Apps.

## 3. Architektur

Ein Ente-Backend besteht aus drei Teilen: **Museum** (API-Server), **PostgreSQL** (Konten, Dateiverzeichnis, verschlüsselte Dateischlüssel) und **S3-Objektspeicher** (verschlüsselte Fotos). Die Fotos sind ohne die Datenbank wertlos, die Datenbank ist also das wichtigste Backup-Ziel.

Auf dem Cloud-Server laufen per Docker Compose Museum (eigenes Image), Postgres und Caddy (HTTPS mit Let’s Encrypt), optional die Web-Apps. Die Apps laden Fotos direkt in den Hetzner Object Storage hoch, nicht über den Server. Die Konfiguration steht in `unlimited/server/` (`compose.yaml`, `museum.yaml`, `.env`, `einrichten.sh`).

- **Object Storage:** ein Bucket, intern `b2-eu-cen` genannt (der Name hat nichts mit Backblaze zu tun), Adressierung über Bucket-Subdomains (`use_path_style_urls: false`), Replikation aus, CORS-Regel aus `s3-cors.json`.
- **Verworfene Variante:** Alles in einem Docker-Stack mit eigenem MinIO auf einem Volume kostet für 1 TB etwa 58 € netto im Monat und ist damit weit teurer als Hetzner Object Storage. Sie wird nicht verfolgt.

## 4. Kosten

Die gültige Rechnung steht in `unlimited/KOSTENTEILUNG.md` (brutto, Stand 20.12.2026).

| Posten | Kosten pro Monat |
| --- | --- |
| Server CX23 mit Backups | 8,44 € |
| Storage Box BX11 (Datenbank-Sicherung) | 3,81 € |
| Domain enten.download | ca. 0,40 € |
| **Fixkosten** | **ca. 12,65 €** |
| Object Storage, erstes TB | 7,72 € |
| jedes weitere angefangene TB | + 7,74 € |

Break-even liegt je nach Mischung der gebuchten Kontingente bei etwa 16 bis 25 Mitgliedern. Darunter legt Julian drauf, im Start-Beispiel etwa 20 € im Monat. Ein Überschuss ist noch nicht verplant (Vorschlag: an Ente spenden).

## 5. Konten und Kontingente

- Jede Person legt ihr Konto selbst an (E-Mail, Passwort, Wiederherstellungsschlüssel auf Papier). Der Server sieht nur verschlüsselte Daten.
- Das Kontingent setzt der Admin pro Konto mit `unlimited/scripts/set-quota.sh <E-Mail> <Euro>`: 1 € Speicherbeitrag sind 100 GB. Das Skript ruft das Ente-CLI (`ente admin user update-subscription`) auf.
- Das Kontingent gilt gemeinsam für Photos und Locker.
- Admin ist das Konto, dessen Benutzer-ID in `ENTE_INTERNAL_ADMIN` steht.
- Ohne E-Mail-Versand stehen die Bestätigungscodes nur im Log des Servers. Für Familien ohne IT-Erfahrung ist das unpraktisch, siehe offene Punkte.

## 6. Sicherung

- **Datenbank und `.env`:** nachts um 3 Uhr per `backup-db.sh` auf die Storage Box, 30 Tage lang. Ohne den Schlüssel `key.encryption` in der `.env` ist die Datenbank wertlos, deshalb wird sie mitgesichert.
- **Ganzer Server:** Hetzner-Backups (täglich, 7 Stück).
- **Fotos im Object Storage:** keine zweite Kopie. Wer ganz sicher gehen will, exportiert die eigenen Fotos zusätzlich (Desktop-App oder CLI). Eine volle Foto-Sicherung auf die Storage Box (BX21, 5 TB) kostet etwa 9 € im Monat mehr und ist als spätere Variante vorgesehen.
- Wiederherstellung mit `restore-db.sh`. Ein vollständiger Restore auf einem zweiten Server gehört vor dem Umzug der Familie getestet.

## 7. Zugang und Betrieb

- **Ersteinrichtung** vom Laptop T14s aus: SSH-Schlüssel, Hetzner-API-Token (einziger Schritt im Browser), Server, Object Storage und Storage Box per `hcloud`, danach Einrichtung per SSH und Prüfung von `https://api.enten.download/ping`. Mieten und Bezahlen bestätigt Julian selbst.
- **Laufender Betrieb** über GitHub Actions, die von Hand startbar sind (Update einspielen, Status prüfen, Backup anstoßen, Konto anlegen). Der SSH-Schlüssel liegt als Repository-Secret, jeder Lauf ist protokolliert. Diese Abläufe sind geplant und noch nicht gebaut.
- Keine Zugangsdaten im Chat. Sie stehen nur in den Repository-Secrets und in der `.env` auf dem Server.
- Aufwand realistisch 1 bis 2 Stunden im Monat. Weil in Zukunft ein zweiter Betreiber im Gespräch ist, sollte Zugang und Anleitung mit ihm geteilt werden.

## 8. Updates

Ente-Updates kommen nachts per Sync (Token `UPSTREAM_SYNC_TOKEN`) in den Fork. Auf dem Server: `git pull`, `unlimited/scripts/build-server.sh`, `docker compose up -d`. Vorher immer eine Datenbank-Sicherung. Der lokale Testlauf `unlimited/server/test/testlauf.sh` prüft das ganze Setup mit SeaweedFS statt Hetzner.

## 9. Offene Punkte

- Hetzner Object Storage zusammen mit Museum ist nur im Testlauf mit SeaweedFS geprüft, nicht gegen echtes Hetzner. Adressierung und CORS sind beim ersten echten Lauf zu bestätigen. Ausweichlösung: Scaleway (Paris).
- Neukunden bei Hetzner bekommen laut früherer Prüfung teils keine Server. Vor der Bestellung kontrollieren.
- E-Mail-Versand (SMTP) fehlt im Setup. Ohne ihn muss der Admin jeden Bestätigungscode aus dem Log weitergeben.
- Verwendung eines Überschusses ist nicht entschieden.
- Alle Preise stammen aus `KOSTENTEILUNG.md` und gelten für Hetzner Stand 20.12.2026. Vor Bestellung im Hetzner-Preisrechner gegenprüfen.
- Die ursprüngliche Analyse: [Familien-Cloud: Drei Wege im Vergleich](https://claude.ai/artifact/DHEZ1VjBTncaZebbXV2sGH).

## 10. Frühere Kostenrechnung (überholt): Kostenrechnung für den Betrieb mit mehreren Familien

**Bei 20 € pro Nutzer und Jahr decken die Beiträge die Hetzner-Kosten bei 100 GB je Nutzer dauerhaft ab 22 zahlenden Nutzern. Jedes weitere Terabyte Speicher braucht rund 5 Nutzer mehr.** Gerechnet ist brutto (19 % MwSt.), weil eine Privatperson keine Vorsteuer abzieht. Preise geprüft am 19.12.2026.

### Setup und Preise

Das Setup bleibt wie in Abschnitt 3: ein CX23 mit Docker Compose, Hetzner Object Storage für die Fotos, eine Storage Box für die Sicherung von Datenbank und Konfiguration. Nur der Objektspeicher wächst, und zwar in 1-TB-Schritten. Server, Box und Domain bleiben gleich.

| Baustein | Wahl | Netto €/Monat | Brutto €/Monat | Verhalten |
| --- | --- | --- | --- | --- |
| Server | CX23 mit IPv4 und automatischen Backups | 7,09 | 8,44 | fix |
| Objektspeicher, erstes TB | Object Storage, 1 TB Speicher und 1 TB Traffic inklusive | 6,49 | 7,72 | fix |
| Objektspeicher, jedes weitere TB | Object Storage | ≈ 6,50 | 7,74 | je 1 TB |
| Sicherung | Storage Box BX11 (1 TB) für Datenbank und Konfiguration | 3,20 | 3,81 | fix |
| Domain | eigene Domain, ca. 12 € im Jahr | ≈ 0,84 | ≈ 1,00 | fix |
| **Summe bei 1 TB** |  | **17,62** | **20,97** |  |

### Kosten je Speicherstufe

*Diagramm (nicht exportierbar, nur Beschriftung): Jedes weitere Terabyte kostet 7,74 € im Monat, die Fixkosten bleiben (Preise Hetzner, Stand 19.12.2026 (siehe Quellen); Brutto = Netto × 1,19)*

Die Fixkosten betragen 13,25 € im Monat. Ab 2 TB bestimmt der Objektspeicher den Preis.

### Einnahmen und Break-even

*Diagramm (nicht exportierbar, nur Beschriftung): Ab 22 Nutzern deckt der Beitrag die Kosten dauerhaft (Preise Hetzner, Stand 19.12.2026; Annahme 100 GB je Nutzer, Variante A)*

Bei 18 bis 20 Nutzern ist es schon einmal gedeckt, bei 21 Nutzern springt der Bedarf auf 3 TB und es fehlt wieder knapp. Ab 22 Nutzern liegt die Einnahmenlinie dauerhaft über den Kosten.

### Annahmen und Hinweise

- **Speicher je Nutzer:** Fotos einer Familie liegen oft bei 50 bis 150 GB je Person, mit Videos deutlich höher. Allein für den Speicher zahlt ein Beitrag von 20 € im Jahr etwa 215 GB (7,74 € × 12 = 92,88 € je TB und Jahr). Wer mehr belegt, sollte mehr zahlen oder ein Kontingent bekommen (siehe Abschnitt 6).
- **Variante mit voller Foto-Sicherung:** Die Storage Box sichert dann auch die Fotos, nicht nur die Datenbank. Dafür braucht es BX21 mit 5 TB statt BX11 (12,97 € statt 3,81 € brutto), also 9,16 € mehr im Monat, etwa 6 Nutzer mehr. Ab 6 TB Fotos wird es BX31 (24,75 € brutto). Empfehlung: einführen, sobald die Familie ihre Fotos nur noch bei Ente hat.
- **Server:** Der CX23 reicht für diese Größenordnung. Ein CX33 (zusätzlich 3,60 € netto, 4,28 € brutto) ist erst bei deutlich mehr Last nötig und kostet etwa 2 Nutzer mehr.
- **Dedicated Server:** Ein Server aus der Serverbörse (2 × 4 TB, laut Hauptchat ca. 87 € netto, rund 104 € brutto) bietet im RAID nur 4 TB nutzbar. Mit Object Storage kosten 4 TB hier 44,19 €. Er lohnt sich in diesem Bereich nicht.
- **Puffer:** Hetzner hat die Preise 2026 erhöht. Ein Puffer von 10 % verschiebt die Schwelle um 2 bis 3 Nutzer, bei 2 TB etwa von 22 auf 25.
- **Traffic:** 1 TB Egress im Monat ist inklusive, jedes weitere kostet 1,19 € brutto. Für Fotos und Dokumente ist das unkritisch.
- **Rechtliches:** Beiträge, die nur die Kosten decken, sind etwas anderes als ein Geschäft mit Gewinn. Wenn der Betrieb mit dem Freund zusammen auf Dauer Einnahmen bringt, vorher steuerlich klären. Außerdem: Mit Fremden (Familie des Trauzeugen) übernehmt ihr Verantwortung für deren Daten, am besten eine kurze schriftliche Nutzungsvereinbarung.

### Quellen

- [Hetzner Object Storage](https://www.hetzner.com/de/storage/object-storage/): Brutto 7,72 € Grundpreis mit 1 TB, 0,0104 € je TB-Stunde zusätzlich, Netto aus Brutto berechnet.
- [Hetzner Storage Box](https://www.hetzner.com/de/storage/storage-box?country=at): BX11 3,81 €, BX21 12,97 €, BX31 24,75 € brutto.
- [CX23, CX33 laut bitdoze.com](https://www.bitdoze.com/de/hetzner-cloud-guenstige-tarife/): Preise ab 15.06.2026, Backup-Aufschlag von ca. 20 % ist dort berechnet. Nicht direkt bei Hetzner geprüft. Neukunden konnten die CX-Tarife laut dieser Quelle im Herbst 2026 teils nicht bestellen.
- Domain und Dedicated-Preis: Schätzung bzw. Angabe aus dem Hauptchat, nicht geprüft.
