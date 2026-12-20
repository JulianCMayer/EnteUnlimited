# Unser Ente-Server auf Hetzner

Dieser Ordner enthält alles, um unseren Ente-Server auf einem Hetzner-Cloud-Server zu betreiben. Die Fotos liegen verschlüsselt im Hetzner Object Storage, die Datenbank auf dem Server, und die Datenbank-Sicherung geht jede Nacht auf eine Hetzner Storage Box. Die Kosten dazu stehen in [KOSTENTEILUNG.md](../KOSTENTEILUNG.md).

| Datei | Zweck |
| --- | --- |
| `compose.yaml` | Docker Compose: museum (unser gepatchter Ente-Server), Postgres, Caddy (HTTPS), optional die Web-Apps |
| `museum.yaml` | Einstellungen von museum, ohne Geheimnisse |
| `.env.example` | Vorlage für `.env` mit Domains, Passwörtern, Schlüsseln und S3-Zugangsdaten |
| `einrichten.sh` | legt `.env` an und erzeugt die Schlüssel |
| `caddy/` | Reverse Proxy, holt die Zertifikate von Let's Encrypt selbst |
| `backup-db.sh`, `restore-db.sh` | Datenbank sichern (Storage Box) und zurückspielen |
| `backup-fotos.sh` | Fotos aus dem Object Storage auf die Storage Box sichern (mit Historie) |
| `s3-cors.json` | CORS-Regel für den Bucket |
| `test/` | lokaler Testlauf ohne Hetzner (`test/testlauf.sh`) |

**`.env` kommt nie ins Repository.** Sie enthält `key.encryption`: ohne diesen Schlüssel ist die Datenbank wertlos. `backup-db.sh` sichert sie deshalb mit.

## Adressen

Domain: `enten.download` (bei Cloudflare).

| Adresse | Wofür |
| --- | --- |
| `api.enten.download` | der Server. Diese Adresse tragen alle in der App ein. |
| `fotos.enten.download` | Ente Photos im Browser (optional) |
| `alben.enten.download` | öffentliche Album-Links für Leute ohne Konto (optional) |
| `accounts.enten.download` | nur für Passkeys nötig (optional) |
| `locker.enten.download` | Ente Locker im Browser, z. B. für Linux (optional; Grenzen kommen vom Server: unser Patch und das Kontingent, nur 10 GB pro Einzeldatei sind fest) |

Die Fotos selbst laden die Apps direkt in den Object Storage hoch (`enten-download.nbg1.your-objectstorage.com`), nicht über unseren Server.

## Zugang zum Server (geplant)

Dieser Abschnitt hält fest, wie wir auf den Server kommen. Die Abläufe unten sind **geplant, noch nicht gebaut**. Die Workflows entstehen, sobald der Server läuft.

### Ersteinrichtung vom T14s

Die Ersteinrichtung macht der Laptop T14s, am besten in einer Remote-Sitzung mit Kommandozeile:

1. Auf dem T14s entsteht ein SSH-Schlüssel. Der private Schlüssel bleibt auf dem Laptop, nur der öffentliche Teil geht an den Server.
2. In der Hetzner Console legt man einmal ein API-Token an. Das ist der einzige Schritt, der im Browser gemacht werden muss.
3. Mit dem Werkzeug `hcloud` werden Server, Object Storage und Storage Box vom Terminal aus angelegt. Der SSH-Schlüssel wird dabei gleich hinterlegt.
4. Die Einrichtung per SSH folgt dem getesteten Ablauf aus den Schritten 3 bis 7 dieser Anleitung. Danach prüft man `https://api.enten.download/ping`.
5. Mieten und Bezahlen bestätigt der Nutzer selbst. Die DNS-Einträge bei Cloudflare geht man gemeinsam durch.

### Laufender Betrieb über GitHub Actions

Nach der Ersteinrichtung läuft der Betrieb über GitHub Actions. Der Laptop muss dafür nicht eingeschaltet sein.

- Der SSH-Schlüssel für den Server liegt als Repository-Secret, so wie schon das Sync-Token.
- Es gibt feste, von Hand startbare Abläufe (`workflow_dispatch`): **Update einspielen**, **Status prüfen**, **Backup anstoßen**, **Konto anlegen**.
- Gestartet werden sie aus Cloud-Sitzungen oder in der GitHub-App.
- Jeder Lauf ist in den Actions protokolliert.
- Keine Geheimnisse im Chat. Zugangsdaten stehen nur in den Repository-Secrets und in `.env` auf dem Server.

### Warum kein direkter Zugang aus der Cloud und keine temporären Schlüssel

- **Direkt per SSH aus einer Cloud-Sitzung:** Ob eine Cloud-Sitzung einen fremden Server erreichen darf, hängt von den Netzwerkregeln der Umgebung ab. Oft ist das gesperrt. Zudem lägen Schlüssel und Token in einem Container, der spätestens nach 30 Tagen gelöscht wird. Ist er weg, bleibt nur die Hetzner Console.
- **Temporäre Schlüssel, die pro Sitzung erzeugt und wieder gelöscht werden:** Um einen neuen Schlüssel auf den Server zu bringen, braucht man schon einen Zugang. Am Ende landet man bei einem dauerhaften Schlüssel, der irgendwo liegt. Deshalb nehmen wir gleich einen dauerhaften Schlüssel, als Secret im Repository, mit protokollierten Läufen.
- **Geheimnisse im Chat:** Token und Schlüssel werden nie in einen Chat geschrieben, weil der Verlauf sie dauerhaft speichert.

## Schritt für Schritt

### 1. Bei Hetzner mieten

In der [Hetzner Console](https://console.hetzner.com) ein Projekt anlegen, zum Beispiel „EnteUnlimited“. Alles in **demselben Standort**, wir nehmen Nürnberg (`nbg1`). (Ursprünglich war Falkenstein geplant; der Server landete in Nürnberg, deshalb liegt jetzt alles dort.)

1. **Server:** *Server hinzufügen* → Standort Nürnberg → Typ **CX23** (2 vCPU, 4 GB RAM, 40 GB) → Image **Ubuntu 24.04** → eigenen **SSH-Schlüssel** hinterlegen → **Backups** einschalten → IPv4 und IPv6 an.
2. **Firewall:** *Firewalls* → neue Firewall mit eingehend TCP 22, 80, 443 und UDP 443, dem Server zuweisen.
3. **Object Storage:** *Object Storage* → *Bucket erstellen* → Standort Nürnberg, Name `enten-download` (muss weltweit eindeutig sein; der Bucket nimmt Photos und Locker auf), Sichtbarkeit **privat**. Danach unter *Security → S3-Zugangsdaten* ein Schlüsselpaar erzeugen und Access Key und Secret Key sofort notieren (der Secret Key wird nur einmal angezeigt).
4. **Storage Box:** *Storage Boxes* → **BX11** → Standort **Falkenstein** (Nürnberg gibt es dafür nicht) → unter *Zugriff* den öffentlichen SSH-Schlüssel des Servers hinzufügen (vorher auf dem Server mit `ssh-keygen -t ed25519 -N '' -f ~/.ssh/id_ed25519` erzeugen) → **SSH-Support** an, äußere Erreichbarkeit aus. Benutzername (`u123456`) und Adresse (`u123456.your-storagebox.de`) notieren. Danach unter *Snapshots* automatische Snapshots täglich 05:00 UTC einrichten.

### 2. Domain bei Cloudflare

Sobald der Server seine IP-Adressen hat (Hetzner Console → Server → *Netzwerk*), in Cloudflare unter *enten.download → DNS → Records → Add record* diese Einträge anlegen. `203.0.113.10` und `2001:db8::1` stehen hier für die IPv4- und IPv6-Adresse des Servers:

| Type | Name | Content (IPv4 / IPv6 des Servers) | Proxy status | TTL |
| --- | --- | --- | --- | --- |
| A | `api` | `203.0.113.10` | DNS only (graue Wolke) | Auto |
| AAAA | `api` | `2001:db8::1` | DNS only | Auto |
| A | `fotos` | `203.0.113.10` | DNS only | Auto |
| AAAA | `fotos` | `2001:db8::1` | DNS only | Auto |
| A | `alben` | `203.0.113.10` | DNS only | Auto |
| AAAA | `alben` | `2001:db8::1` | DNS only | Auto |
| A | `accounts` | `203.0.113.10` | DNS only | Auto |
| AAAA | `accounts` | `2001:db8::1` | DNS only | Auto |

- Hetzner gibt IPv6 als Netz an (z. B. `2001:db8::/64`). Einzutragen ist die erste Adresse daraus, also mit `1` am Ende (`2001:db8::1`).
- Ohne Web-Apps reicht `api`. Die anderen schaden aber nicht.
- **Proxy-Status muss „DNS only“ sein.** Mit Cloudflare-Proxy (orange Wolke) bricht Cloudflare Anfragen über 100 MB ab und schaltet sich zwischen App und Server. Die Zertifikate holt Caddy selbst bei Let's Encrypt, dafür muss der Name direkt auf den Server zeigen.
- Prüfen (nach ein paar Minuten): `dig +short api.enten.download` zeigt die IPv4-Adresse des Servers.

### 3. Server einrichten

Mit `ssh root@<server-ip>` anmelden, dann:

```sh
# Docker installieren (offizielles Skript von Docker)
curl -fsSL https://get.docker.com | sh

# Repository holen und unser museum-Image bauen (dauert einige Minuten)
git clone https://github.com/JulianCMayer/EnteUnlimited.git /opt/EnteUnlimited
cd /opt/EnteUnlimited
unlimited/scripts/build-server.sh

# .env mit frischen Schlüsseln anlegen
cd unlimited/server
./einrichten.sh
nano .env
```

In `.env` eintragen: die Zugangsdaten und den Bucket-Namen des Object Storage (`ENTE_S3_B2_EU_CEN_...`) und die Storage-Box-Daten (`STORAGEBOX_...`). Die Domains stehen schon drin.

**CORS für den Bucket** setzen, damit Browser hochladen dürfen (einmalig, mit dem AWS-CLI im Docker-Container):

```sh
docker run --rm --env-file .env -v "$PWD/s3-cors.json:/cors.json:ro" --entrypoint sh amazon/aws-cli -c '
  export AWS_ACCESS_KEY_ID=$ENTE_S3_B2_EU_CEN_KEY AWS_SECRET_ACCESS_KEY=$ENTE_S3_B2_EU_CEN_SECRET
  aws s3api put-bucket-cors --endpoint-url https://$ENTE_S3_B2_EU_CEN_ENDPOINT --region $ENTE_S3_B2_EU_CEN_REGION \
    --bucket $ENTE_S3_B2_EU_CEN_BUCKET --cors-configuration file:///cors.json'
```

Starten:

```sh
docker compose up -d                   # nur der Server
# oder mit Web-Apps:
cp caddy/web.caddy.example caddy/web.caddy
docker compose --profile web up -d
```

Prüfen: <https://api.enten.download/ping> zeigt `{"id":"unlimited-…","message":"pong"}`.

### 4. Admin-Konto anlegen

1. In der Ente-Photos-App auf dem Startbildschirm **7-mal tippen**, als Server `https://api.enten.download` eintragen, Konto registrieren.
2. Ohne E-Mail-Versand steht der Bestätigungscode im Log: `docker compose logs museum | grep "Verification code"`.
3. Die Benutzer-ID herausfinden und als Admin eintragen:

   ```sh
   docker compose exec postgres psql -U ente -d ente_db -Atc 'select user_id from users'
   nano .env                     # ENTE_INTERNAL_ADMIN=<die ID>
   docker compose up -d
   ```

### 5. Kontingente setzen

Das Ente-CLI ab Version 0.4 installieren (siehe [docs/docs/cli/install.md](../../docs/docs/cli/install.md)) und einmal als Admin anmelden:

```sh
ente account login --account home-server --app photos --host https://api.enten.download
unlimited/scripts/set-quota.sh alice@example.com 2       # 2 € = 100 GB
```

Das CLI fragt vor jeder Änderung nach. Mit `--yes` am Ende geht es ohne Nachfrage.

**Limit: höchstens 25 Konten.** Ente selbst hat keine Obergrenze für Konten, wir halten das Limit per Hand ein: Neue Konten registrieren sich wie in Schritt 4 selbst, und sobald 25 Konten erreicht sind, schließen wir die Registrierung (siehe unten). Die Anzahl zeigt `ente admin user list --all`. Haben alle ihr Konto oder ist das Limit von 25 erreicht, lässt sich die Registrierung mit `ENTE_INTERNAL_DISABLE_REGISTRATION=true` in `.env` und `docker compose up -d` schließen.

### 6. Nächtliche Sicherung

Wurde der Server-Schlüssel schon beim Anlegen der Box hinterlegt (Schritt 4), entfällt `ssh-copy-id`; dann nur den Hostschlüssel holen (`ssh-keyscan -p 23 u123456.your-storagebox.de >> ~/.ssh/known_hosts`). Sonst den Schlüssel auf die Box bringen (fragt einmal nach dem Storage-Box-Passwort) und testen:

```sh
test -f ~/.ssh/id_ed25519 || ssh-keygen -t ed25519 -N '' -f ~/.ssh/id_ed25519
ssh-copy-id -p 23 -s u123456@u123456.your-storagebox.de
./backup-db.sh
```

Dann jede Nacht um 3 Uhr laufen lassen (`crontab -e`):

```
0 3 * * * /opt/EnteUnlimited/unlimited/server/backup-db.sh >> /var/log/ente-backup.log 2>&1
```

Zurückspielen: `./restore-db.sh backups/ente-<datum>.tar.gz`. Auf einem neuen Server zuerst die `.env` aus der Sicherung übernehmen.

**Rücksicherung üben, ohne etwas zu überschreiben:** Archiv von der Box holen und in eine eigene Test-Datenbank spielen, dann mit der echten vergleichen und wieder löschen (zuletzt geübt am 20.12.2026, Zahlen identisch):

```sh
scp -P 23 u123456@u123456.your-storagebox.de:ente-backup/ente-<datum>.tar.gz /tmp/ && tar -xzf /tmp/ente-<datum>.tar.gz -C /tmp
docker compose exec -T postgres psql -U ente -d postgres -c "create database ente_restore_test"
docker compose exec -T postgres pg_restore -U ente -d ente_restore_test --no-owner < /tmp/ente-<datum>/ente_db.dump
# zählen, z. B. select count(*) from users; / files; in ente_db und ente_restore_test vergleichen
docker compose exec -T postgres psql -U ente -d postgres -c "drop database ente_restore_test"
rm -rf /tmp/ente-<datum>*
```

Was wo gesichert ist:

- **Datenbank und `.env`:** nachts auf die Storage Box, 30 Tage lang.
- **ganzer Server:** Hetzner-Backups (täglich, 7 Stück).
- **Fotos im Object Storage:** mit `backup-fotos.sh` auf die Storage Box (siehe unten). Ohne dieses Skript gibt es keine zweite Kopie.

### Sicherung der Fotos

Die Fotos sind in Ente Ende-zu-Ende verschlüsselt, die Sicherung enthält also nur verschlüsselte Objekte. Sie ist nur zusammen mit der Datenbank-Sicherung (`.env` mit `key.encryption`) nutzbar. Die Größe richtet sich nach der **tatsächlichen Belegung**, nicht nach den vergebenen Quotas.

**Nichts wird einfach überschrieben.** Es gibt zwei Ebenen:

1. `backup-fotos.sh` kopiert neue Objekte und verschiebt im Object Storage gelöschte in `fotos-geloescht/<Datum>/` (30 Tage, `FOTO_KEEP_DAYS`).
2. **Snapshots der Storage Box** (Hetzner Console → Storage Box → *Snapshots* → automatischen Plan anlegen, zum Beispiel täglich nach dem Backup). Snapshots kosten nichts extra, zählen aber zum Speicherplatz, sobald sich Daten ändern oder gelöscht werden. Es gibt höchstens 10 (BX11), 20 (BX21), 30 (BX31) bzw. 40 (BX41). Einzelne Dateien holt man ohne Rücksetzen der ganzen Box aus dem Ordner `.zfs/snapshot/<name>/` (per SSH/SFTP, Port 23). Ein Zurücksetzen der Box auf einen Snapshot dagegen macht alles Neuere rückgängig.

Dasselbe gilt für die Datenbank: `backup-db.sh` legt jede Nacht ein eigenes Archiv mit Datum an, das 30 Tage bleibt. Eine schlechte Version lässt sich also durch ein älteres Archiv ersetzen (`restore-db.sh`), Dateien im Archiv überschreibt es nicht. Eine einzelne Datei oder ein einzelnes Foto kann man nicht aus der Datenbank herauslösen, das geht nur über den Stand der ganzen Datenbank. Einzelne Fotos holt man mit den Nutzerexporten bzw. aus `fotos-geloescht/` und den Snapshots.

Täglich nach der Datenbank laufen lassen (`crontab -e`):

```
30 3 * * * /opt/EnteUnlimited/unlimited/server/backup-fotos.sh >> /var/log/ente-backup-fotos.log 2>&1
```

Beim ersten Mal mit `./backup-fotos.sh --probe` prüfen. Hetzner Object Storage kann zusätzlich Versionierung und Object Lock (laut Hetzner-Preisseite), das nutzen wir bisher nicht: versionierte Objekte zählen als belegter Speicher und würden die Kosten erhöhen.

### 7. Updates

Ente-Updates kommen jede Nacht automatisch in unser Repository. Auf dem Server:

```sh
cd /opt/EnteUnlimited && git pull
unlimited/scripts/build-server.sh
cd unlimited/server && docker compose pull postgres caddy && docker compose up -d
```

Passt ein Patch nicht mehr, bricht `build-server.sh` ab und der Server läuft auf dem alten Image weiter (siehe [GOVERNANCE.md](../GOVERNANCE.md)).

## Testlauf ohne Hetzner

`test/testlauf.sh` startet das ganze Setup lokal mit Docker, ersetzt den Object Storage durch SeaweedFS (S3-kompatibel) und prüft: museum antwortet über HTTPS, Konten lassen sich anlegen, `set-quota.sh` setzt 100 GB, ein Upload landet im Speicher, Photos und Locker teilen sich das Kontingent (unser Patch), Sicherung und Wiederherstellung klappen. Danach räumt es alles weg. Voraussetzung: Docker und das Ente-CLI ab 0.4 im `PATH`.
