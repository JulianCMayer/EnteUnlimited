# Administration

Wie wir den laufenden Server verwalten und was wir als Admins sehen können. Angelegt am 20.12.2026.

## Was Admins sehen können (und was nicht)

- **Sichtbar:** Konten mit E-Mail-Adresse, Anlagedatum, belegtem Speicher und Kontingent, Anzahl Dateien, Sitzungen und Geräte (Tokens), Zwei-Faktor an/aus, Freigaben (wer mit wem teilt, nicht was).
- **Nicht sichtbar:** Inhalte. Fotos, Dokumente, Notizen, Dateinamen, Albennamen, Auth-Codes sind Ende-zu-Ende verschlüsselt. In der Datenbank stehen davon nur verschlüsselte Blöcke.
- E-Mail-Adressen liegen in `users.encrypted_email` verschlüsselt mit `key.encryption` aus der `.env`, plus `email_hash` zum Suchen. Lesbar werden sie über museum bzw. die Ente-CLI (`ente admin user list --all`), nicht direkt per SQL.
- Die E-Mail-Adresse ist zurzeit nur Login-Name: Ohne SMTP gehen keine Mails raus, Bestätigungscodes stehen im Log (`docker compose logs museum | grep "Verification code"`).

## Zugang zur Datenbank (Postgres)

Postgres läuft nur im Docker-Netz auf dem Server, Port 5432 ist von außen durch die Firewall gesperrt. **Das soll so bleiben.**

- **Schnell auf dem Server (psql):**

  ```sh
  ssh ente
  cd /opt/EnteUnlimited/unlimited/server
  docker compose exec postgres psql -U ente -d ente_db
  ```

- **Grafisch vom Laptop (DBeaver oder pgAdmin) über SSH-Tunnel:** Postgres dafür nur an `127.0.0.1` des Servers freigeben (z. B. `ports: ["127.0.0.1:5432:5432"]` in einer `compose.override.yaml`, die nicht ins Repo gehört, oder ein eigener Eintrag in `compose.yaml`), dann im Client „SSH-Tunnel“ mit Host `ente` (Schlüssel `~/.ssh/id_ed25519_ente_server`) und als DB-Host `127.0.0.1:5432`, Benutzer `ente`, Passwort `ENTE_DB_PASSWORD` aus der `.env`. **Noch nicht eingerichtet.**
- Für Auswertungen am besten einen eigenen Postgres-Benutzer nur mit Leserechten anlegen, statt mit `ente` zu arbeiten.

## Was in der Datenbank steckt

88 Tabellen (Stand 20.12.2026). Die wichtigsten für Auswertungen:

| Tabelle | Inhalt |
| --- | --- |
| `users` | Konten: `user_id`, `creation_time`, verschlüsselte E-Mail, 2FA, gesperrt |
| `usage` | belegter Speicher pro Konto |
| `subscriptions` | Kontingent (von `set-quota.sh` gesetzt); `storage_bonus` für Zusatzspeicher |
| `files`, `collection_files`, `collections` | Dateien und Alben/Locker-Sammlungen (nur Metadaten wie Größe, Zeit, Besitzer; Inhalt verschlüsselt) |
| `object_keys`, `object_copies` | welche Objekte im Bucket liegen |
| `tokens`, `push_tokens` | Anmeldungen und Geräte |
| `collection_shares`, `public_collection_tokens`, `public_file_tokens` | Freigaben und öffentliche Links |
| `trash` | Papierkorb |
| `authenticator_entity` | Auth-Einträge (verschlüsselt) |
| `two_factor`, `passkeys` | zweiter Faktor |

Login-Daten im Sinne von Passwörtern gibt es keine: Ente nutzt SRP (`srp_auth`), der Server kennt das Passwort nie.

## Rollen: Superadmin und Subadmin (Entwurf, 21.12.2026)

Entschieden am 21.12.2026, **noch nicht auf dem Server eingerichtet**. Technik und Einrichtung: [`unlimited/server/admin-zugang/README.md`](../../unlimited/server/admin-zugang/README.md), Ablauf als Skill-Entwurf: [`../skills/subadmin-zugang/SKILL.md`](../skills/subadmin-zugang/SKILL.md).

| | **Superadmin** | **Subadmin** |
| --- | --- | --- |
| Wer | Julian | von Julian bestätigte Personen und Claude-Sitzungen |
| Zugang | SSH als root (`ssh ente`), Admin-Konto der Ente-CLI (`home-server`) | SSH als `ente-admin` mit eigenem Schlüssel; **nur** feste Befehle über einen Wrapper |
| Darf | alles, inkl. `.env`, Datenbank, Löschen, Updates, Rechte vergeben | Kontingent setzen, Dienste starten/stoppen/neu starten, Logs und Bestätigungscodes lesen, Konten und Backup-Status ansehen |
| Darf nicht | – | Shell, Root, Daten/Konten/Volumes löschen, `.env`, freies SQL, andere Admins einsetzen |
| Entzug | – | Zeile in `authorized_keys` löschen (sofort) |

Grundsätze: minimale Rechte, ein eigener Schlüssel pro Person und Gerät (nie der Schlüssel des privaten Kontos oder des Superadmins), privater Schlüssel verlässt das Gerät nie, Vergabe nur nach ausdrücklichem Ja des Superadmins, jeder Aufruf im Journal (`journalctl -t ente-admin`). Die Ente-CLI nutzt der Subadmin nur mit seinem eigenen Mitgliedskonto; Admin-Befehle der CLI bleiben beim Superadmin, das Kontingent setzt der Subadmin über den Wrapper.

**Schlüssel für Claude-Sitzungen:** eigener ed25519-Schlüssel `ente-admin-claude-2026-12-21`, privater Teil im Projektordner (`/mnt/project-files/ssh/`), nie im Repo und nie im Chat. Der Projektordner ist auf dem Dateisystem nicht auf Rechte 600 beschränkbar; wer Zugriff auf das Projekt hat, kommt an den Schlüssel. Beim Verdacht: Zeile löschen, neuen Schlüssel erzeugen.

**Aktive Subadmins:** noch keine (Server nicht eingerichtet).

## To-do Administration

- [ ] **Datenbank auswerten** (Julian, Wunsch: Postgres kennenlernen, Erfahrung aus SAP HANA Cloud): Leserechte-Benutzer anlegen, SSH-Tunnel + DBeaver einrichten, erste Abfragen (Konten, Speicher pro Konto, Dateien pro App, Wachstum über Zeit). Erste Hilfe: Skill `.claude/skills/datenbank-abfrage/SKILL.md` (nur lesend per SSH und psql, E-Mails über die CLI zugeordnet).
- [x] Admin-Konto angelegt (Julian, über die Web-App `fotos.enten.download`, 20.12.2026), `ENTE_INTERNAL_ADMIN=1580559962386438` in der `.env` gesetzt.
- [x] Ente-CLI 0.4.9 auf dem T14s installiert (20.12.2026): offizielles Release von GitHub, Prüfsumme geprüft, in `~/.local/opt/ente-cli/bin` (im PATH über `~/.bashrc`; `/usr/bin/ente` ist die Desktop-App). Als Admin angemeldet (20.12.2026, CLI-Konto `home-server`).
- [x] Zweites Konto zum Üben: Julians Nutzerkonto (ID 1580559962386439), Kontingent mit `set-quota.sh … 1` auf 100 GB gesetzt, später auf 300 GB (3 €) erhöht (20.12.2026). Erstes Mitglied: ID 1580559962386440, 500 GB (5 €).
- [ ] Registrierung hart schließen (`ENTE_INTERNAL_DISABLE_REGISTRATION=true`) erst beim 25. Konto oder bei vielen fremden Code-Anfragen im Log. Bis dahin bleibt sie offen (Entscheidung 20.12.2026, siehe `01-…`).
- [x] Admin-Konto (ID 1580559962386438) nur für Verwaltung: Kontingent 1 MB (20.12.2026). Genau 0 lehnt die CLI ab (`size must be positive`).
- [ ] **Subadmin-Zugang einrichten** (Entwurf 21.12.2026): Benutzer `ente-admin`, Wrapper und sudo-Regel auf dem Server installieren, Prüfungen aus `unlimited/server/admin-zugang/README.md` durchspielen, Claude-Schlüssel eintragen, danach Skill `subadmin-zugang` fertigstellen.
