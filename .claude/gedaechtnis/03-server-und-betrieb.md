# Server und Betrieb

Detailanleitung: [`unlimited/server/README.md`](../../unlimited/server/README.md). Hier der Überblick.

## Architektur

- **museum** (Ente-Server, aus dem Fork mit unserem Patch gebaut: `unlimited/scripts/build-server.sh`, Image `ente-unlimited/museum:latest`), **Postgres**, **Caddy** (HTTPS, Zertifikate von Let's Encrypt), optional Web-Apps. Docker Compose in `unlimited/server/compose.yaml`, Einstellungen `museum.yaml` (ohne Geheimnisse), `.env` nie im Repo (enthält `key.encryption`, ohne den ist die Datenbank wertlos).
- Fotos liegen verschlüsselt im Hetzner Object Storage (`enten-download.nbg1.your-objectstorage.com`), Apps laden direkt dorthin.
- Adressen: `api.enten.download` (Server, in der App einzutragen), `fotos.` (Web-Photos), `alben.` (öffentliche Alben), `accounts.` (Passkeys), `locker.` (Locker im Browser, seit 20.12.2026), alle optional.
- Server-Admin: `ENTE_INTERNAL_ADMIN=<user_id>` in `.env`. Ohne SMTP steht der Bestätigungscode im Log (`docker compose logs museum | grep "Verification code"`).

## Aufbau bei Hetzner

1. Projekt „Default“, alles in Nürnberg (`nbg1`); ursprünglich war Falkenstein geplant.
2. Server CX23, Ubuntu 24.04, SSH-Schlüssel, Backups an, Firewall TCP 22/80/443 und UDP 443.
3. Object Storage Bucket (privat, z. B. `enten-fotos`), S3-Zugangsdaten, CORS aus `s3-cors.json` setzen.
4. Storage Box BX11 mit SSH-Support.
5. DNS bei Cloudflare: A/AAAA für `api`, `fotos`, `alben`, `accounts`, **DNS only**. IPv6 ist die erste Adresse des Netzes (`…::1`).
6. Docker installieren, Repo nach `/opt/EnteUnlimited` klonen, bauen, `einrichten.sh`, `.env` füllen, `docker compose up -d`, `https://api.enten.download/ping` prüfen.
7. Admin-Konto anlegen (in der App 7× auf den Startbildschirm tippen, Server eintragen), Quotas mit `set-quota.sh` setzen, CLI ab 0.4.

## Stand bei Hetzner (20.12.2026, nachmittags)

- **Server `ente` läuft:** CX23 (#181905101), Ubuntu 24.04, IPv4 `91.99.101.145`, IPv6 `2a01:4f8:1c1b:8931::/64` (Server `…::1`). Standort **Nürnberg (`nbg1-dc3`)**, nicht wie geplant Falkenstein. Hetzner-Backups sind an (8,44 €/Monat: Server 6,53 €, Backups 1,31 €, IPv4 0,60 €). Docker 27.5 und Compose 2.32 sind installiert. **Ente läuft seit 20.12.2026:** Repo flach geklont nach `/opt/EnteUnlimited`, Image `ente-unlimited/museum:latest` auf dem Server gebaut, `.env` mit `einrichten.sh` erzeugt (S3-Schlüssel von Julian eingetragen), CORS am Bucket gesetzt, `docker compose --profile web up -d` (postgres, museum, caddy und Web-Apps; `caddy/web.caddy` aus der Vorlage kopiert, danach Caddy einmal neu gestartet). Erreichbar: `fotos.`, `alben.`, `accounts.enten.download`. `https://api.enten.download/ping` antwortet, Zertifikat von Let's Encrypt. Harmlose Log-Meldung: `parsePricingFile … pricing data unavailable` (keine Bezahlung bei uns).
- **Hetzner-Projekt** heißt „Default“ (nicht „EnteUnlimited“).
- **SSH vom T14s:** Schlüssel `~/.ssh/id_ed25519_ente_server`, Eintrag `Host ente` in `~/.ssh/config` (root). `ssh ente` genügt.
- **SSH vom iPhone (Termius):** eigener, gerätegebundener Schlüssel (SSH ID, ECDSA), seit 20.12.2026 in `/root/.ssh/authorized_keys` mit Kommentar `iphone-termius-2026-12-20`. Bei Verlust des iPhones genau diese Zeile löschen. Bewusst nicht mit sshid.io verknüpft.
- **Cloud Firewall `ente-firewall`** (seit 20.12.2026, dem Server `ente` zugewiesen): eingehend TCP 22, 80, 443, UDP 443 und ICMP, jeweils IPv4 und IPv6; alles andere blockiert (von außen geprüft: 5432 und 8080 gefiltert). ufw im Server bleibt aus.
- **Object Storage:** Bucket `enten-download` (Nürnberg, privat, ohne Object Lock), seit 20.12.2026. Er nimmt alle Dateien auf, Photos **und** Locker. S3-Zugangsdaten (Projekt-weit, im Google-Passwortmanager von Julian) und CORS (`s3-cors.json`) gesetzt.
- **Storage Box `ente-backup` läuft** (20.12.2026): BX11 (#739856), **Falkenstein** (`FSN1-BX2559`, Nürnberg gibt es für Storage Boxes nicht; anderes Rechenzentrum als Server und Bucket ist gewollt), 3,81 €/Monat. Benutzer `u758376`, Adresse `u758376.your-storagebox.de` (in der `.env`). Zugang per SSH-Schlüssel des Servers (`/root/.ssh/id_ed25519`, in Hetzner „ente-server-backup“) und Julians Laptop-Schlüssel, kein Passwort. SSH-Support an, SMB/WebDAV aus, **äußere Erreichbarkeit aus** (nur aus dem Hetzner-Netz erreichbar, also nicht direkt vom Laptop). Cron auf dem Server (UTC): `backup-db.sh` 3:00, `backup-fotos.sh` 3:30. Automatische Snapshots täglich 05:00 UTC, höchstens 10. Erste Läufe erfolgreich (DB-Archiv 88 KB, Fotos 159 MB).
- **DNS bei Cloudflare:** `api.enten.download` und `*.enten.download` als A-Eintrag auf `91.99.101.145`, DNS only. Dazu seit 20.12.2026 je ein AAAA-Eintrag auf `2a01:4f8:1c1b:8931::1`, ebenfalls DNS only; alle vier Adressen über IPv6 geprüft (200).

## Backup-Konzept

- **Datenbank + `.env`:** `backup-db.sh` nachts 3:00 auf die Storage Box, Tagesarchive 30 Tage. Zurück mit `restore-db.sh` (nur als ganze DB, auf älteren Tag).
- **Ganzer Server:** Hetzner-Backups (täglich, 7 Stück).
- **Fotos:** `backup-fotos.sh` nachts 3:30 vom Object Storage auf die Storage Box. Neue Objekte werden kopiert, gelöschte wandern in `fotos-geloescht/<Datum>/` (30 Tage, `FOTO_KEEP_DAYS`). Zusätzlich **Storage-Box-Snapshots** (kostenlos, zählen aber zum Platz; max. 10/20/30/40 je nach Stufe), Einzeldateien aus `.zfs/snapshot/<name>/`.
- Backup-Größe = **tatsächliche Belegung**, nicht Quota. Die Fotos sind verschlüsselt, nutzbar nur zusammen mit der DB-Sicherung (`key.encryption`).
- Hetzner-Versionierung/Object Lock nicht genutzt (würde Kosten erhöhen).
- Foto-Backup gegen echtes Hetzner getestet (20.12.2026). Stolperstein: Eine neue Box ist im Hetzner-DNS für Container ein paar Minuten unbekannt (NXDOMAIN-Cache); einfach kurz warten.

## Zugang

- **Ersteinrichtung:** vom Laptop **T14s** (Linux, `/home/julian/Repo/JulianCMayer`) in einer Remote-Sitzung. SSH-Schlüssel dort erzeugen, Hetzner-API-Token einmal in der Console anlegen, `hcloud` legt Server, Object Storage und Storage Box an. Mieten und Bezahlen bestätigt Julian selbst, DNS gemeinsam.
- **Laufender Betrieb:** geplante GitHub-Actions-Workflows (`workflow_dispatch`): Update einspielen, Status prüfen, Backup anstoßen, Konto anlegen. SSH-Schlüssel als Repo-Secret. Auch vom Handy startbar. **Noch nicht gebaut**, kommen nach dem Server.
- Nie Geheimnisse in Chats schreiben.

## Updates

Ente-Updates kommen nachts ins Repo (Sync). Auf dem Server: `git pull`, `unlimited/scripts/build-server.sh`, `docker compose pull postgres caddy && docker compose up -d`. Passt der Patch nicht mehr, bricht der Build ab und der alte Server läuft weiter.

## Upstream-Sync

- Workflow `.github/workflows/unlimited-upstream-sync.yml`, nachts, manuell startbar. Merged `ente-io/ente` `main` in unser `main`, prüft Patches, deaktiviert neue Ente-Workflows.
- Secret **`UPSTREAM_SYNC_TOKEN`**: Fine-grained PAT, nur für dieses Repo, Contents + Workflows „Read and write“. **Vor dem 19.01.2027 erneuern** (Kalendereintrag!; Datum nach Julians Erinnerung, früher notiert: 20.03.2027, auf GitHub noch zu prüfen). Ohne Token scheitert der Sync, sobald Upstream Workflow-Dateien ändert. Fehlschläge melden sich per Mail.
- Testlauf war erfolgreich (20.12.2026).
- Weitere Workflows: `unlimited-pages.yml` (Webseite auf GitHub Pages, Pages-Source „GitHub Actions“), `unlimited-patch-check.yml`.
- Ein hängender Alt-Lauf #1 des Pages-Workflows steht auf „Queued“ und stört nicht.

## Lokaler Testlauf

`unlimited/server/test/testlauf.sh`: ganzes Setup lokal mit SeaweedFS statt Object Storage; prüft HTTPS, Konten, Quota, Upload, gemeinsames Kontingent Photos/Locker, DB-Backup/Restore. Lief erfolgreich.
