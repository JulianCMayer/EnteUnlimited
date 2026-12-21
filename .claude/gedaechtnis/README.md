# Gedächtnis: Projektwissen von EnteUnlimited

Dieser Ordner ist das **zentrale Gedächtnis** des Projekts. Er ersetzt die Projekt-Memory und den Verlauf des früheren Claude-Projekts „Cloud-Storage“. Wer (Mensch oder Claude) neu einsteigt, liest zuerst diese Datei und dann die Themen darunter. Das Repo ist das einzige Verzeichnis, das man behalten muss.

Stand: 20.12.2026. Gepflegt von Julian (GitHub: `JulianCMayer`) mit Claude.

## Inhalt

| Datei | Thema |
| --- | --- |
| [01-ziel-und-entscheidungen.md](01-ziel-und-entscheidungen.md) | Wofür das Projekt da ist, alle getroffenen Entscheidungen |
| [02-preismodell-und-kosten.md](02-preismodell-und-kosten.md) | Beiträge, Hetzner-Kosten, Treppe, Risiko, Überschuss |
| [03-server-und-betrieb.md](03-server-und-betrieb.md) | Hetzner-Setup, Domain, Backup, Zugang, Upstream-Sync |
| [04-arbeitsregeln.md](04-arbeitsregeln.md) | Wie wir mit Claude arbeiten (merge, Modelle, Governance) |
| [05-webseite-und-grafiken.md](05-webseite-und-grafiken.md) | Community-Webseite, Logos, Grafiken, Texte |
| [06-offene-punkte.md](06-offene-punkte.md) | Was noch zu tun ist |
| [07-verlauf.md](07-verlauf.md) | Chronik: was wann und warum entschieden wurde |
| [08-links.md](08-links.md) | Wichtige Links und Orte |
| [10-administration.md](10-administration.md) | Administration: Rollen Superadmin/Subadmin, was Admins sehen, Datenbank-Zugang, To-dos |
| [11-neues-mitglied.md](11-neues-mitglied.md) | Entscheidungen zur Aufnahme neuer Mitglieder; der Ablauf selbst ist der Skill [`../skills/neues-mitglied/SKILL.md`](../skills/neues-mitglied/SKILL.md) |
| [12-anfragen-an-ente.md](12-anfragen-an-ente.md) | Feature-Wünsche und Fragen an das Ente-Team, mit Entwürfen und Status |
| [09-konzept-selfhosted-backend.md](09-konzept-selfhosted-backend.md) | Konzept und Repo-Prüfung „Self-hosted Ente-Backend“ (aus dem früheren Claude Doc; Abschnitt 10 überholt) |

## Wo liegt was im Repo

- `unlimited/GOVERNANCE.md`: Regeln zur Trennung von Ente-Code und Eigenem. **Vor jeder Änderung lesen.**
- `unlimited/KOSTENTEILUNG.md`: die maßgebliche Kostenrechnung (Zahlen im Zweifel dort nachsehen).
- `unlimited/server/README.md`: Anleitung zum Server (Hetzner, Docker, Backup).
- `unlimited/website/`: die Community-Webseite.
- `.claude/skills/`: Abläufe als Claude-Code-Skills (lesbar für Menschen, automatisch erkannt). Bisher: `neues-mitglied`, `datenbank-abfrage`, `subadmin-zugang` (Entwurf).
- `.claude/gedaechtnis/`: dieser Ordner.
- `unlimited/assets/`: Logos, Grafiken und Preisbild aus dem früheren Projekt (Entwürfe und Varianten).
- `CLAUDE.md` im Repo-Root verweist auf diesen Ordner, damit jede Claude-Code-Sitzung ihn automatisch lädt.

## So arbeitet man hier weiter (Claude Code)

- **Lokal:** Repo klonen (`git clone https://github.com/JulianCMayer/EnteUnlimited`), im Ordner `claude` starten. `CLAUDE.md` wird automatisch gelesen und führt hierher.
- **Web:** auf claude.ai/code das Repo `JulianCMayer/EnteUnlimited` auswählen und eine Sitzung starten. Eine Sitzung arbeitet auf einem eigenen Branch, öffnet einen PR und merged ihn nach `main`. Lokal reicht für Änderungen in `unlimited/`, `.claude/` und `CLAUDE.md` ein direkter Commit mit Push auf `main`.
- **Gedächtnis pflegen:** Wichtige neue Entscheidungen am Ende einer Aufgabe in die passende Datei hier schreiben und in `07-verlauf.md` mit Datum eintragen. Das ist jetzt die Aufgabe, die früher Projekt-Memory und Hauptchat hatten.
