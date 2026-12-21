# Offene Punkte

## Als Nächstes

1. **Server läuft** (`api.enten.download/ping`). IPv6 (AAAA) eingetragen und geprüft (20.12.2026). Registrierung bleibt bewusst offen, der Code aus dem Log ist die Einlasskontrolle (siehe `01-…`). Storage Box und nächtliche Sicherung laufen seit 20.12.2026 (siehe `03-…`); damit stimmt auch das Versprechen auf der Webseite.
2. **Test mit den echten Apps** (Photos, Locker, Auth) gegen den laufenden Server, auch ob die Apps die Quotas wie erwartet anzeigen. Locker-Web übernimmt die Server-Grenze (1.000.000). Die Locker-**Handy-App** hat 1000 Dateien fest eingebaut (Anzeige „x von 1000“ und Upload-Sperre), siehe GOVERNANCE.
3. ~~Foto-Backup testen, Snapshot-Plan anlegen~~ erledigt 20.12.2026. Rücksicherung geübt (20.12.2026, Test-Datenbank, Zahlen identisch); Ablauf in `unlimited/server/README.md`. Gelegentlich wiederholen.
4. ~~SMTP~~ **entschieden: kein Mailversand** (siehe `01-…`). Folge: Auch Codes für eine Anmeldung auf neuen Geräten (falls E-Mail-Bestätigung an ist) kommen nur ins Log und laufen über Julian.
5. **GitHub-Actions-Workflows bauen** (Update einspielen, Status prüfen, Backup anstoßen, Konto anlegen), sobald der Server läuft; SSH-Schlüssel als Secret.

- **Locker im Browser:** läuft seit 20.12.2026 unter `locker.enten.download`. Im Code geprüft: Die Web-App sperrt nach den Werten des Servers (`/users/locker-usage`: `fileLimit` aus unserem Patch = 1.000.000, Speicher = Kontingent). Die Konstanten 1000 Dateien / 10 GB in `web/apps/locker/src/services/locker-limits.ts` wählen nur den Fehlertext. Fest bleibt 10 GB pro Einzeldatei. **Kein Web-Patch nötig.** Test mit echtem Upload steht aus.

- **Anfrage an Ente: Locker-Handy-App soll die Dateigrenze vom Server nehmen** (statt fest 1000). Mail an den Ente-Support am 20.12.2026 geschickt, Antwort steht aus; Stand in [12-anfragen-an-ente.md](12-anfragen-an-ente.md).

## Administration

- **Datenbank auswerten** (Julian, Postgres kennenlernen): siehe [10-administration.md](10-administration.md#to-do-administration).
- **Subadmin-Zugang einrichten** (Entwurf liegt vor, Server noch nicht eingerichtet): siehe [10-administration.md](10-administration.md#rollen-superadmin-und-subadmin-entwurf-21122026).

## Weitere Punkte

- **Überschuss:** Entscheidung offen (Spende an ente / Auszahlung / günstigere 100 GB).
- **Alte Grafiken im Plan-Doc:** Das ursprüngliche Artefakt „Self-hosted Ente-Backend: Konzept und Repo-Prüfung“ (claude.ai/code/artifact/8ab64a01-a8a5-4285-a921-047106cdb8e5) und „Familien-Cloud: Drei Wege im Vergleich“ (claude.ai/artifact/DHEZ1VjBTncaZebbXV2sGH) enthalten noch veraltete Grafiken und Zahlen (z. B. mit Storage Box/Object Store als feste Posten, 20-€-Modell). Entweder aktualisieren oder als Historie betrachten; maßgeblich ist `KOSTENTEILUNG.md`.
- Server-Upgrade-Stufen (ab 26 / 76 Mitgliedern) sind nur Schätzungen, nicht gebucht.
- Ente-Workflows nach Sync prüfen (neue werden automatisch deaktiviert).
- Überlegen, Ente selbst anzufragen, ob sie ein solches Angebot machen würden (Hinweis steht auf der Seite).
- Signal-Status mit dem Kurzsatz und Link teilen (Text siehe `01-…`).
- Weitere Admins einbinden: Zugriff, Passwort-/Notfallplan, Wer hat `.env`-Backup.
- **`UPSTREAM_SYNC_TOKEN` erneuern, vor dem 19.01.2027.** Nach Julians Erinnerung läuft das Token schon am 19.01.2027 ab; früher notiert war der 20.03.2027. Genaues Datum auf GitHub prüfen: *Settings → Developer settings → Fine-grained tokens*.
