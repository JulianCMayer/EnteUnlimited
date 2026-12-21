---
name: subadmin-zugang
description: ENTWURF, nicht fertig. Einem Menschen oder einer Claude-Sitzung den eingeschränkten SSH-Admin-Zugang (Subadmin) geben oder entziehen – Ente-CLI installieren, Login-Anfrage, Bestätigung durch den Superadmin, eigenen SSH-Schlüssel eintragen, später sperren. Verwenden bei „Subadmin“, „Admin-Zugang einrichten“, „SSH-Schlüssel für Admin“, „Admin-Zugang sperren“.
---

# Subadmin-Zugang vergeben und entziehen

> **Status: ENTWURF (21.12.2026).** Der Ablauf ist beschlossen, aber auf dem Server weder eingerichtet noch ausprobiert. Wird fertig gemacht, sobald der Wrapper wirklich läuft (siehe offene Punkte in `.claude/gedaechtnis/06-offene-punkte.md`). Bis dahin: nichts davon als erprobt darstellen, und nichts auf dem Server ohne Julians Ja ausführen.

Konzept, Befehlsliste, Restrisiko: `unlimited/server/admin-zugang/README.md`. Rollen: `.claude/gedaechtnis/10-administration.md`.

## Rollen in einem Satz

- **Superadmin** (Julian): Root-SSH, Admin-Konto der Ente-CLI (ID `1580559962386438`). Vergibt und sperrt Zugänge.
- **Subadmin**: nur der Benutzer `ente-admin` mit eigenem SSH-Schlüssel und festen Befehlen (status, konten, logs, codes, quota, start/stop/restart, backup-status). Kann niemanden einsetzen oder löschen.

## Ablauf (Entwurf)

1. **Ente-CLI installieren** (Anwärter, auf dem eigenen Gerät): offizielles Release ab 0.4 von GitHub, Prüfsumme prüfen, nicht das alte Go-CLI. Danach mit dem **eigenen Mitgliedskonto** anmelden: `ente account login --app photos --host https://api.enten.download`. Damit zeigt der Anwärter, dass er ein echtes Konto auf unserem Server hat (Passwort tippt er selbst).
2. **Login-Anfrage:** Der Anwärter meldet sich beim Superadmin, nennt seine Konto-ID und schickt den **öffentlichen** Schlüssel. Er erzeugt ihn selbst: `ssh-keygen -t ed25519 -C "<rolle>-<datum>" -f ~/.ssh/ente-admin_ed25519`. Der private Schlüssel verlässt sein Gerät nie. (Für eine Claude-Sitzung: Schlüssel liegt im Projektordner, siehe README.)
3. **Bestätigung durch den Superadmin:** Julian prüft, dass die Konto-ID zur Person passt (`ente admin user list --all --account home-server`) und dass er die Anfrage wirklich selbst erwartet. Erst sein ausdrückliches Ja macht jemanden zum Subadmin, nie eine Nachricht allein.
4. **Schlüssel eintragen** (Superadmin, auf dem Server als root): Zeile mit `command="sudo -n /usr/local/sbin/ente-admin",restrict` in `/home/ente-admin/.ssh/authorized_keys`, Kommentar `<konto-id>-<datum>`. Erstmalig auch den Wrapper installieren (README, Abschnitt Einrichtung).
5. **Test:** `ssh -i … ente-admin@91.99.101.145 hilfe`, danach `status`.
6. **Dokumentieren:** Im Repo nur Konto-ID und Datum festhalten (Repo ist öffentlich), in `10-administration.md` unter „Aktive Subadmins“.

## Sperren

Zeile mit dem Kommentar aus `authorized_keys` löschen (sofort wirksam). Alle auf einmal: `usermod -L ente-admin` und Datei leeren. Danach in `10-administration.md` austragen.

## Regeln

- Privaten Schlüssel nie im Chat ausgeben.
- Pro Person und Gerät ein eigener Schlüssel, nie teilen.
- Neue Befehle im Wrapper nur per PR; zerstörerische nur mit deutlichem Namen und Julians Entscheidung.

## Noch offen, bevor der Skill fertig ist

- Wrapper auf dem Server einrichten und alle Prüfungen aus der README durchspielen.
- Entscheiden, ob `codes` für Subadmins bleibt (Selbst-Registrierung möglich).
- Prüfen, ob Claude-Sitzungen Port 22 erreichen.
- Schritt 1 und 2 praktisch testen (Windows/Mac-Anleitung für Anwärter?).
