# Verlauf (Chronik)

Alle Zeiten 19.–20.12.2026. Die PR-Nummern gehören zum Repo JulianCMayer/EnteUnlimited.

## 19.12.

- Projekt „Cloud-Storage“ gestartet. Ziel: eigener Server mit Docker als Backend für Ente. Analyse-Artefakt „Familien-Cloud: Drei Wege im Vergleich“ ins Projekt geholt; Repo `EnteUnlimited` als Kopie von Ente geprüft (einzige Änderung damals: Locker-Grenzen auf 100.000 Einträge / 500 GB). Konzept mit CX23 + Hetzner Object Storage + Storage Box ≈ 17–18 € netto/Monat.
- Neu gerechnet ohne Object Storage/Storage Box (alles in Docker): MinIO auf Volume ≈ 58 €/Monat bei 1 TB, ≈ 32 € bei 500 GB; ab 1,5–2 TB lohnt gebrauchter Dedicated-Server (≈ 87 €). Empfehlung: DB-Dump extern sichern (≈ 3 €).

## 20.12.

- **Projektregeln** festgelegt (Modellwahl, Review, Threads schließen).
- Idee: mit befreundetem IT-Berater zusammen betreiben, an Familie und Freunde ausrollen, 20 €/Jahr pro Konto. Kostenrechnung mit Grafiken im Artefakt (13 Nutzer für 1 TB, ≈ 21 €/Monat). Hetzner Object Storage statt MinIO.
- **Community-Webseite** (PR 7), Doku-Kostenteilung (PR 6), GitHub Pages (PR 8, 16, 17), Ente-Kudos/Hetzner-Links/Mail-Knopf (PR 10); Pages war erst nach Aktivieren von Actions und Pages-Source „GitHub Actions“ erreichbar; 26 Ente-Workflows deaktiviert.
- Preislogik: von „durch Nutzer teilen“ zu „pro Euro“; Betreiber trägt Risiko; Slogan „1 € = 100 GB“ (PR 18, 19); kurz „2 € = 100 GB“ mit Stufen 2–10 €; Rückerstattung des Überschusses (Beispiel 24 € → 2,40 €), dann Spende an Ente, dann offene Frage.
- Logos und Grafiken: Familien-Logo, „sichere Cloud“, Entenmarsch (mehrere Versionen), Header mit Entenschlange vor der Cloud.
- Persönlicher Webseitentext in Ich-Form (Julian C. Mayer), Boxen vereinheitlicht und zusammengelegt.
- Break-even-Grafik und flexibler Rechner (Startwerte 3× 2 €, 1× 4 €, 1× 6 €).
- Juliancmayer.github.io durch Linkliste ersetzt.
- **Code-Governance** und Umzug nach `unlimited/` (PR 38), Patch für gemeinsames Locker-Kontingent, nächtlicher Upstream-Sync; Token `UPSTREAM_SYNC_TOKEN` angelegt (Ablauf 20.03.2027), Testlauf grün; Dependabot-PRs #2–#5 geschlossen.
- **Hetzner-Deployment** vorbereitet und lokal getestet (Compose, Caddy, museum, Postgres, SeaweedFS, Quota, Backup/Restore).
- Domain **enten.download** bei Cloudflare gekauft.
- Neue Preislogik: Grundbeitrag 1 € + 1 € = 100 GB (Hetzner-Kosten ≈ 7,74 €/TB + Foto-Sicherung ≈ 2,40 €/TB); Alternativen mit 250/500/1000 GB-Stufen verworfen.
- **Limit 25 Mitglieder** (PR 41); Über-/Unterdeckung in der Treppen-Tabelle (PR 42); Zugangsplan T14s + GitHub Actions (PR 43); Object Storage nach Belegung gerechnet, Foto-Sicherung mit Historie (PR 44).
- CX23 bestätigt (CPX02 zu wenig RAM, Cost-Optimized ist erlaubt).
- Entscheidung: Claude-Projekte ungeeignet, Wissen als Markdown **im Repo** (dieser Ordner). Projekt-Memory war aus.
- **Projekt-Abschluss (20.12.2026):** Claude Doc „Self-hosted Ente-Backend“ als `09-konzept-selfhosted-backend.md` übernommen. Grafiken in `unlimited/assets/` waren bereits identisch vorhanden. Screenshots aus `uploads/` (Cloudflare-Checkout mit Privatadresse, Hetzner-Preisseite, Webseiten-Entwürfe, 404-Seite) bewusst nicht ins Repo übernommen (persönliche Daten, überholt). Chat-Verlauf bleibt nur im alten Claude-Projekt.
- **Server gemietet (20.12.2026, nachmittags):** CX23 `ente` in Nürnberg (`nbg1`), Projekt „Default“, Backups an, Docker installiert, SSH-Schlüssel auf dem T14s. DNS `api.` und `*.enten.download` bei Cloudflare (A, DNS only). Firewall, Object Storage, Storage Box und AAAA noch nicht angelegt. Stand mit Claude in Hetzner Console und Cloudflare geprüft, nichts geändert.
- **Firewall angelegt (20.12.2026):** `ente-firewall` (TCP 22/80/443, UDP 443, ICMP) dem Server zugewiesen, von außen geprüft.
- **Arbeitsregel gelockert (20.12.2026):** Änderungen nur in `unlimited/` gehen direkt per Commit und Push auf `main`, ohne PR. PR bleibt für alles außerhalb (`CLAUDE.md`, `unlimited-*`-Workflows) und für Web-Sitzungen. GitHub-Ruleset „main schuetzen“ (nur Löschen und Force-Push gesperrt) bleibt unverändert.
- **Standort Nürnberg, Bucket angelegt (20.12.2026):** Entscheidung: alles in Nürnberg (`nbg1`), wo der Server schon steht. Bucket `enten-download` (statt `enten-fotos`, weil er auch Locker-Dateien aufnimmt; Name passend zur Domain). `museum.yaml`, `.env.example` und Doku auf `nbg1` umgestellt.
- **Storage Box verschoben (20.12.2026):** Zum Ausprobieren erst ohne eigenes Backup (nur Hetzner-Server-Backups). Storage Box kommt, bevor echte Daten draufkommen.
- **Ente läuft (20.12.2026):** Image auf dem Server gebaut, `.env` angelegt, CORS gesetzt, Compose gestartet, `/ping` antwortet über HTTPS.
- **Administration (20.12.2026):** Neue Datei `10-administration.md` (Admin-Sicht, DB-Zugang per psql/SSH-Tunnel, Tabellen). Wunsch von Julian: Postgres-Datenbank auswerten.
- **Erstes Konto (20.12.2026):** Julian hat sich über `fotos.enten.download` registriert (Code aus dem Log) und ist als Admin eingetragen.
- **`.env` gesichert (20.12.2026):** die vier Schlüssel der `.env` im Passwortmanager von Julian.
- **Ablauf neues Mitglied (20.12.2026):** `11-neues-mitglied.md` angelegt: Code mit festem Befehl aus dem Log, nur an die Adresse aus der Logzeile, Mail aus Julians Postfach nur nach seiner Freigabe, danach Kontingent und Zählen. Julian hat zum Üben ein zweites, normales Nutzerkonto angelegt (Admin-Konto nur zur Verwaltung). Ente-CLI 0.4.9: `admin list-users` heißt jetzt `admin user list --all`.
- **Kein Mailversand (20.12.2026):** Entscheidung gegen SMTP. Codes bleiben im Log, Julian gibt sie selbst weiter (Signal, WhatsApp, Mail) und kontrolliert so jede Aufnahme.
- **Erstes Kontingent (20.12.2026):** Admin in der CLI angemeldet; Julians Nutzerkonto per `set-quota.sh` von 10 GB (Standard) auf 100 GB gesetzt. Ablauf funktioniert.
- **Registrierung bleibt offen (20.12.2026):** Im Server-Code geprüft: Konto entsteht erst nach richtigem Code. Der Code (nur im Log, Julian gibt ihn weiter) ist damit die Einlasskontrolle. Harte Sperre erst beim 25. Konto oder bei Spam.
- **Skill „neues-mitglied“ (20.12.2026):** Ablauf für neue Mitglieder als Skill in `unlimited/skills/neues-mitglied/SKILL.md`. Governance-Ausnahme: Symlink `.claude/skills` → `unlimited/skills` im Root (per PR), damit Claude Code ihn automatisch erkennt.
- **Direkt pushen erweitert (20.12.2026):** Ohne PR jetzt auch `.claude/` und `CLAUDE.md`. Per PR bleiben nur die Workflows `.github/workflows/unlimited-*.yml`.
- **KI-Sachen nach `.claude/` (20.12.2026):** Gedächtnis nach `.claude/gedaechtnis/`, Skills nach `.claude/skills/` (Symlink entfällt). GOVERNANCE, KOSTENTEILUNG und Server-Anleitung bleiben in `unlimited/`, weil Webseite, Skripte, Workflows und Server sie dort brauchen.
- **Skill „datenbank-abfrage“ (20.12.2026):** Abfragen per KI über SSH und psql, ohne Oberfläche, nur lesend (`default_transaction_read_only`). E-Mails werden über `ente admin user list` zugeordnet (temporäre Tabelle). Admin-Aktionen der CLI brauchen eine frische Anmeldung.
- **Handy-App verbunden (20.12.2026):** Julian ist mit seinem Nutzerkonto in der Photos-App angemeldet. Lehren: Server-Adresse **mit `https://`** eintragen; das Passwort ist unter `enten.download` gespeichert, die App wird aber mit `ente.io` verknüpft, also von Hand kopieren. Steht im Skill `neues-mitglied`.
- **Onboarding auf der Webseite (20.12.2026):** Abschnitt „So meldest du dich an“ (`#anmelden`) nach „Mach mit!“, mit `https://`-Hinweis und Passwort-Tipp. Mitglieder bekommen den Link `…/EnteUnlimited/#anmelden`.
- **Datensicherung läuft (20.12.2026):** Storage Box BX11 `ente-backup` in Falkenstein, Zugang per Server-Schlüssel, Cron 3:00/3:30 UTC, Snapshots täglich 05:00 UTC (max. 10). Erste DB- und Foto-Sicherung erfolgreich. `backup-fotos.sh` korrigiert (Archivordner beim ersten Lauf anlegen).
- **Rücksicherung geübt (20.12.2026):** Archiv von der Storage Box geholt, `.env` darin identisch, in Test-Datenbank `ente_restore_test` zurückgespielt: 2 Konten, 36 Dateien, 4 Sammlungen, 165 MB belegt, 88 Tabellen, wie im Original. Test-DB wieder gelöscht. `restore-db.sh` selbst überschreibt die echte DB und wurde bewusst nicht benutzt.
- **IPv6 (20.12.2026):** AAAA-Einträge für `api` und `*` bei Cloudflare auf `2a01:4f8:1c1b:8931::1` (DNS only). api, fotos, alben und accounts antworten über IPv6 mit 200.
- **Linux-App, Web und Locker-Web (20.12.2026):** Julian ist in der Photos-Desktop-App (Linux) und auf `fotos.enten.download` angemeldet. Locker-Web-App (Port 3009 im Ente-Web-Image) unter `locker.enten.download` eingebunden (`LOCKER_DOMAIN`, Caddy, compose); Zertifikat geholt, Login-Seite zeigt `api.enten.download`.
- **Korrektur Locker-Grenzen (20.12.2026):** Die Locker-Web-App hat bei uns keine feste 1000-Dateien-/10-GB-Grenze; sie richtet sich nach den Server-Werten (Patch + Kontingent). Frühere Aussagen dazu (Web-Patch nötig) sind überholt.
- **Webseite Anmelden (20.12.2026):** Onboarding in Laptop-Weg und Handy-Weg aufgeteilt, gemeinsame Schritte darunter.
- **Webseite Reihenfolge (20.12.2026):** Anmelde-Abschnitt nach oben verschoben (dritter Abschnitt), auf Julians Wunsch.
- **Korrektur Locker-Handy-App (20.12.2026):** Die Handy-App liest die Dateigrenze nicht vom Server, sondern hat 100/1000 fest eingebaut (bei eigenem Server mindestens 1000). Julian sieht „1 von 1000“. Nur die Web-App übernimmt die 1.000.000 des Patches. Die frühere Aussage „Handy-App übernimmt Server-Grenze“ war falsch.
- **Hinweiskasten App-Menüs (20.12.2026):** Infoseite und Skill `neues-mitglied` erklären, welche ente-Menüs Mitglieder nicht nutzen sollen. Korrektur: „Familie“ funktioniert auf unserem Server (Server wertet alle Konten als bezahlt, `IsLikelySelfHosted`); Julian: bitte nicht nutzen.
- **Anfragen an Ente (20.12.2026):** Neue Datei `12-anfragen-an-ente.md`. Erster Punkt: Locker-Handy-App soll `fileLimit` aus `/users/locker-usage` nutzen wie die Web-App. Entwurf auf Englisch; Julian reicht über sein eigenes Konto ein.
- **Erstes Mitglied (20.12.2026):** Konto `1580559962386440` registriert, Code über das Log, Kontingent 500 GB (5 € Speicherbeitrag). Julians Nutzerkonto auf 300 GB (3 €). Damit 3 Konten.
- **Admin-Konto 1 MB (20.12.2026):** Kontingent des Admin-Kontos `1580559962386438` von 10 GB auf 1 MB gesetzt (0 lehnt die CLI ab). Das Admin-Konto ist nur für Verwaltung, nicht für eigene Daten.
- **Token-Ablauf (20.12.2026):** `UPSTREAM_SYNC_TOKEN` läuft nach Julians Erinnerung schon am 19.01.2027 ab, nicht erst am 20.03.2027. To-do ans Ende von `06-offene-punkte.md` gesetzt, Datum auf GitHub noch zu prüfen.
- **Mail an Ente (20.12.2026):** Anfrage zur festen 1000-Dateien-Grenze der Locker-Handy-App an den Ente-Support geschickt, mit Angebot eines Pull Requests. Antwort steht aus.
- **Keine Personen im Repo (20.12.2026):** Mitglieder stehen im öffentlichen Repo nur noch mit ihrer Konto-ID; Namen, Adressen und Verwandtschaft entfernt. Regel in `04-arbeitsregeln.md`. Danach die letzten 6 Commits auf `main` bereinigt ersetzt (Inhalt gleich, neue Commit-Nummern). Ältere Klone müssen frisch ziehen.
- **iPhone-Zugang (20.12.2026):** Termius-Schlüssel von Julians iPhone auf dem Server eingetragen (root).
- **Startkontingent 100 GB (20.12.2026):** Neue Konten starten mit 100 GB statt 10 GB (Patch `0002-startkontingent-100-gb.patch`), bestehende unverändert. Server mitten in einem laufenden Upload umgeschaltet: rund 0,5 s Ausfall. Altes Image zum Zurückrollen: `ente-unlimited/museum:vor-100gb`.
- **Subadmin-Zugang (21.12.2026):** Konzept für einen eingeschränkten SSH-Admin-Zugang beschlossen: Rollen Superadmin (Julian) und Subadmin, eigener Benutzer `ente-admin`, Schlüssel mit forced command und Wrapper mit fester Befehlsliste, keine Löschbefehle. Schlüsselpaar für Claude erzeugt (privat im Projektordner). Wrapper, Doku und Skill-Entwurf `subadmin-zugang` im Repo; Einrichtung auf dem Server steht aus.
