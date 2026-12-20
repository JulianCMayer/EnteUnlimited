# Offene Punkte

## Als Nächstes

1. **Hetzner fertig mieten** (Julian): Server `ente`, Firewall und Bucket `enten-download` stehen (alles Nürnberg, siehe `03-…`). Es fehlen S3-Zugangsdaten + CORS und der AAAA-Eintrag bei Cloudflare. Storage Box BX11 (Nürnberg) bewusst verschoben: **vor echten Daten von Mitgliedern** mieten und `backup-db.sh`/`backup-fotos.sh` einrichten. Dann Ersteinrichtung vom T14s (Repo klonen, bauen, `einrichten.sh`, `.env`).
2. **Test mit den echten Apps** (Photos, Locker, Auth) gegen den laufenden Server, auch ob die Apps die Quotas wie erwartet anzeigen. Bekannt: Die Locker-App erlaubt bei selbst betriebenen Servern höchstens etwa 1000 Dateien pro Konto.
3. **Foto-Backup gegen echtes Hetzner testen** (`backup-fotos.sh --probe`), Snapshot-Plan der Storage Box anlegen.
4. **SMTP fehlt:** ohne E-Mail-Versand kommen Bestätigungscodes nur im Log. Entscheiden, ob und welcher Mailversand (z. B. SMTP-Dienst) eingerichtet wird.
5. **GitHub-Actions-Workflows bauen** (Update einspielen, Status prüfen, Backup anstoßen, Konto anlegen), sobald der Server läuft; SSH-Schlüssel als Secret.
6. **`UPSTREAM_SYNC_TOKEN` erneuern vor dem 20.03.2027.**

## Weitere Punkte

- **Überschuss:** Entscheidung offen (Spende an ente / Auszahlung / günstigere 100 GB).
- **Alte Grafiken im Plan-Doc:** Das ursprüngliche Artefakt „Self-hosted Ente-Backend: Konzept und Repo-Prüfung“ (claude.ai/code/artifact/8ab64a01-a8a5-4285-a921-047106cdb8e5) und „Familien-Cloud: Drei Wege im Vergleich“ (claude.ai/artifact/DHEZ1VjBTncaZebbXV2sGH) enthalten noch veraltete Grafiken und Zahlen (z. B. mit Storage Box/Object Store als feste Posten, 20-€-Modell). Entweder aktualisieren oder als Historie betrachten; maßgeblich ist `KOSTENTEILUNG.md`.
- Server-Upgrade-Stufen (ab 26 / 76 Mitgliedern) sind nur Schätzungen, nicht gebucht.
- Ente-Workflows nach Sync prüfen (neue werden automatisch deaktiviert).
- Überlegen, Ente selbst anzufragen, ob sie ein solches Angebot machen würden (Hinweis steht auf der Seite).
- Signal-Status mit dem Kurzsatz und Link teilen (Text siehe `01-…`).
- Weitere Admins/Patenonkel einbinden: Zugriff, Passwort-/Notfallplan, Wer hat `.env`-Backup.
