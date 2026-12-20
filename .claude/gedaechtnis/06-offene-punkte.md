# Offene Punkte

## Als Nächstes

1. **Server läuft** (`api.enten.download/ping`). Als Nächstes: AAAA-Eintrag bei Cloudflare. Registrierung bleibt bewusst offen, der Code aus dem Log ist die Einlasskontrolle (siehe `01-…`). Storage Box bewusst verschoben: **vor echten Daten von Mitgliedern** mieten (die Webseite verspricht unter „Fair und ehrlich“ schon Sicherung auf zweiter Box mit 30 Tagen Historie; Text bleibt bewusst so, Entscheidung 20.12.2026) und `backup-db.sh`/`backup-fotos.sh` einrichten.
2. **Test mit den echten Apps** (Photos, Locker, Auth) gegen den laufenden Server, auch ob die Apps die Quotas wie erwartet anzeigen. Bekannt: Die Locker-App erlaubt bei selbst betriebenen Servern höchstens etwa 1000 Dateien pro Konto.
3. **Foto-Backup gegen echtes Hetzner testen** (`backup-fotos.sh --probe`), Snapshot-Plan der Storage Box anlegen.
4. ~~SMTP~~ **entschieden: kein Mailversand** (siehe `01-…`). Folge: Auch Codes für eine Anmeldung auf neuen Geräten (falls E-Mail-Bestätigung an ist) kommen nur ins Log und laufen über Julian.
5. **GitHub-Actions-Workflows bauen** (Update einspielen, Status prüfen, Backup anstoßen, Konto anlegen), sobald der Server läuft; SSH-Schlüssel als Secret.
6. **`UPSTREAM_SYNC_TOKEN` erneuern vor dem 20.03.2027.**

## Administration

- **Datenbank auswerten** (Julian, Postgres kennenlernen): siehe [10-administration.md](10-administration.md#to-do-administration).

## Weitere Punkte

- **Überschuss:** Entscheidung offen (Spende an ente / Auszahlung / günstigere 100 GB).
- **Alte Grafiken im Plan-Doc:** Das ursprüngliche Artefakt „Self-hosted Ente-Backend: Konzept und Repo-Prüfung“ (claude.ai/code/artifact/8ab64a01-a8a5-4285-a921-047106cdb8e5) und „Familien-Cloud: Drei Wege im Vergleich“ (claude.ai/artifact/DHEZ1VjBTncaZebbXV2sGH) enthalten noch veraltete Grafiken und Zahlen (z. B. mit Storage Box/Object Store als feste Posten, 20-€-Modell). Entweder aktualisieren oder als Historie betrachten; maßgeblich ist `KOSTENTEILUNG.md`.
- Server-Upgrade-Stufen (ab 26 / 76 Mitgliedern) sind nur Schätzungen, nicht gebucht.
- Ente-Workflows nach Sync prüfen (neue werden automatisch deaktiviert).
- Überlegen, Ente selbst anzufragen, ob sie ein solches Angebot machen würden (Hinweis steht auf der Seite).
- Signal-Status mit dem Kurzsatz und Link teilen (Text siehe `01-…`).
- Weitere Admins/Patenonkel einbinden: Zugriff, Passwort-/Notfallplan, Wer hat `.env`-Backup.
