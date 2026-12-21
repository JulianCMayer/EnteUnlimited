# Eingeschränkter Admin-Zugang per SSH (Subadmin)

Konzept und Einrichtung für einen SSH-Schlüssel, der **nur** feste Verwaltungsbefehle erlaubt (Kontingent setzen, Dienste starten/stoppen/neu starten, Logs lesen, Backup-Status). Kein freies Shell, kein Root, kein Löschen. Stand: Entwurf vom 21.12.2026, **noch nicht auf dem Server eingerichtet und nicht getestet**.

Rollen, Ablauf und Entscheidungen: `.claude/gedaechtnis/10-administration.md`. Ablauf als Skill-Entwurf: `.claude/skills/subadmin-zugang/SKILL.md`.

## Prinzip

- Eigener Benutzer **`ente-admin`** ohne Passwort, nicht in der Gruppe `docker` (diese Gruppe wäre faktisch Root).
- Jeder Schlüssel in `authorized_keys` hat `command="sudo -n /usr/local/sbin/ente-admin"` und die Optionen `restrict` (schaltet Port-, Agent- und X11-Forwarding, PTY und Benutzer-RC aus). Egal was der Client schickt: Es läuft immer nur der Wrapper.
- Der Wrapper (`ente-admin`, gehört root, wird per `sudo` gestartet) liest den Wunsch aus `SSH_ORIGINAL_COMMAND`, vergleicht ihn mit einer festen Liste und prüft jede Angabe streng (nur Ziffern, nur bekannte Dienstnamen). Kein `eval`, keine Shell-Auslegung der Eingabe.
- `sudo` erlaubt dem Benutzer genau dieses eine Programm ohne Argumente (`sudoers-ente-admin`).
- Jeder Aufruf wird im Journal protokolliert: `journalctl -t ente-admin`.

## Befehle

```sh
ssh -i <schluessel> ente-admin@91.99.101.145 hilfe      # Liste
... status                      # Container, Platz, Alter der Backup-Logs
... konten                      # Konto-ID, Kontingent, Belegung (ohne E-Mail)
... logs museum 200             # museum|postgres|caddy|web, höchstens 1000 Zeilen
... codes 15                    # Bestätigungscodes der letzten 15 Minuten
... quota 1580559962386440 5    # Kontingent: 5 € Speicherbeitrag = 500 GB
... restart museum              # start | stop | restart, je ein Dienst
... backup-status
```

Bewusst **nicht** enthalten: Konten oder Dateien löschen, Volumes, `docker compose down`, freie SQL-Befehle, `.env` lesen. Wer sowas braucht, nimmt den Superadmin-Zugang (root). Sollen später zerstörerische Befehle dazukommen, dann nur als eigener, deutlich benannter Befehl (z. B. `loesche-konto-JA-WIRKLICH`) mit eigener Rückfrage und nach Entscheidung des Superadmins.

Hinweise zu den Befehlen:

- `quota` schreibt direkt in die Spalte `subscriptions.storage` (1 GB = 1024³ Byte, wie die Ente-CLI), ohne den Admin-Weg über museum. Dabei entsteht kein Eintrag in `subscription_logs`; das Journal ist das Protokoll. Das Admin-Konto `1580559962386438` ist gesperrt (bleibt bei 1 MB).
- `logs` und `codes` zeigen auch E-Mail-Adressen der Mitglieder. Wer den Zugang hat, sieht sie. Das gehört zur Rolle.
- `stop` auf `postgres` oder `museum` legt den Dienst lahm, bis jemand `start` sagt. Das ist gewollte Fähigkeit, kein Fehler.

## Einrichtung auf dem Server (einmal, als root)

```sh
# 1. Benutzer ohne Passwort, ohne Docker-Gruppe
adduser --disabled-password --gecos "" ente-admin

# 2. Wrapper und sudo-Regel aus dem Repo
install -o root -g root -m 755 /opt/EnteUnlimited/unlimited/server/admin-zugang/ente-admin /usr/local/sbin/ente-admin
install -o root -g root -m 440 /opt/EnteUnlimited/unlimited/server/admin-zugang/sudoers-ente-admin /etc/sudoers.d/ente-admin
visudo -c        # muss "parsed OK" melden

# 3. Schlüssel eintragen (eine Zeile pro Person/Gerät, Kommentar = Wer und Wann)
install -d -m 700 -o ente-admin -g ente-admin /home/ente-admin/.ssh
cat >> /home/ente-admin/.ssh/authorized_keys <<'KEY'
command="sudo -n /usr/local/sbin/ente-admin",restrict ssh-ed25519 AAAA… kommentar
KEY
chown ente-admin:ente-admin /home/ente-admin/.ssh/authorized_keys
chmod 600 /home/ente-admin/.ssh/authorized_keys
# Wrapper und authorized_keys dürfen für ente-admin nicht schreibbar sein: authorized_keys gehört
# ente-admin, ist aber nur zum Lesen nötig. Wer es strenger will:
#   chown root:ente-admin ... && chmod 640 ...   (und /home/ente-admin/.ssh root:root 755)
```

Prüfen (vom Laptop, mit dem neuen Schlüssel):

```sh
ssh -i <schluessel> ente-admin@91.99.101.145 hilfe       # zeigt die Liste
ssh -i <schluessel> ente-admin@91.99.101.145 bash        # muss "unbekannter Befehl" melden
ssh -i <schluessel> ente-admin@91.99.101.145 'stop museum; id'   # muss abgelehnt werden
ssh -i <schluessel> -L 5432:localhost:5432 -N ente-admin@91.99.101.145   # Forwarding muss scheitern
```

Zuerst `status` und `konten` (nur lesend) ausprobieren, `quota` zuerst an einem Testkonto.

Optional: `from="1.2.3.4"` vor `command=` beschränkt den Schlüssel auf eine feste Absenderadresse. Bei wechselnden Adressen (Handy, Claude-Sitzung) nicht sinnvoll.

## Widerruf

- **Ein Schlüssel:** Zeile mit dem Kommentar aus `/home/ente-admin/.ssh/authorized_keys` löschen. Wirkt sofort für neue Anmeldungen; laufende Befehle enden von selbst.
- **Alle Subadmins auf einmal:** `usermod -L ente-admin` und `: > /home/ente-admin/.ssh/authorized_keys`, oder `passwd -l` plus `sshd`-Zeile `DenyUsers ente-admin`.
- Wer aufhört, dessen Schlüssel fliegt raus. Wer den Schlüssel verliert, meldet es sofort.

## Restrisiko

- **Der private Schlüssel ist nicht passwortgeschützt**, damit Claude-Sitzungen ihn nutzen können. Wer ihn kopiert (zum Beispiel jeder, der Zugriff auf den Projektordner hat), kann alle Befehle oben ausführen: Dienste stoppen (= Ausfall), Kontingente ändern, Logs mit E-Mail-Adressen und Codes lesen. Schlimmer nicht, denn Daten löschen, Root-Rechte und die `.env` sind nicht erreichbar. Notfalls: Zeile löschen, neuen Schlüssel erzeugen.
- **Fehler im Wrapper** wären ein Weg zu Root, weil er per sudo läuft. Deshalb ist er kurz, ohne `eval`, mit strengen Mustern. Änderungen am Wrapper nur per PR und mit Prüfung.
- **Mit `codes` kann man sich als neues Mitglied selbst Zugang verschaffen** (Konto registrieren, Code aus dem Log). Das ist der Preis dafür, dass Subadmins neue Mitglieder aufnehmen können. Wer das nicht will, entfernt den Befehl.
- Ob Claude-Sitzungen den Server überhaupt erreichen, hängt von deren Netzwerkregeln ab (Port 22 nach außen). Das ist ungeprüft.
