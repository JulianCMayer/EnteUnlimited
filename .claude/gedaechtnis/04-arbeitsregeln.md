# Arbeitsregeln

## Git und Deploy

- **Nur `unlimited/`, `.claude/` oder `CLAUDE.md` geändert: direkt committen und nach `main` pushen**, ohne PR und ohne Rückfrage (Entscheidung von Julian am 20.12.2026, erweitert um `.claude/` und `CLAUDE.md` am selben Tag). Das gilt vor allem für Gedächtnis, Doku, Webseite, Skripte und Skills. Bei Patches vorher `unlimited/scripts/apply-patches.sh --check .` laufen lassen.
- **Workflows `.github/workflows/unlimited-*.yml`:** über Branch und PR, dann direkt in `main` mergen, ohne Rückfrage. Dort hängen Deploy und Sync, der PR macht Fehler sichtbar.
- Danach den Deploy prüfen: Pages-Workflow bei `unlimited/website/`, Patch-Check bei `unlimited/patches/` und `unlimited/scripts/` (beide laufen auch bei direktem Push auf `main`).
- Web-Sitzungen (claude.ai/code) dürfen nur auf ihren eigenen Branch pushen. Dort bleibt es bei Branch und PR.
- GitHub selbst verlangt keinen PR: Das Ruleset „main schuetzen“ verbietet nur Löschen von `main` und Force-Push. Eine technische Sperre „direkt nur in `unlimited/`“ gibt es bewusst nicht, weil sie auch den nächtlichen Upstream-Sync (Ente-Dateien) treffen würde. Die Regel gilt also per Absprache.
- Neue Branches heißen `claude/<thema>`; PR-Texte beginnen mit den Attributionszeilen, die das Tool vorgibt.

## Code-Governance (Kurzfassung, Details in `unlimited/GOVERNANCE.md`)

1. **Ente-Dateien nicht verändern.** Alles außerhalb von `unlimited/` und `.github/workflows/unlimited-*.yml` gehört Ente. Einzige Ausnahme: die kleine `CLAUDE.md` im Repo-Root als Einstieg für Claude Code (Ente hat dort keine).
2. Alles Eigene liegt in `unlimited/`.
3. Konfiguration und Admin-Skripte vor Code.
4. Code-Änderungen nur als Patch in `unlimited/patches/`, angewendet beim Bauen. Patches klein halten, mit `unlimited:`-Kommentar.
5. Upstream wird nachts automatisch gemergt.
6. Keine Geheimnisse im Repo oder Chat.

Checkliste je Änderung: nur `unlimited/` geändert? Ente-Dateien unverändert? Patch nötig und `apply-patches.sh --check .` grün? Doku angepasst?

## Datenschutz: keine Personen im Repo

Das Repo ist **öffentlich**, auch `.claude/`. Entscheidung von Julian (20.12.2026):

- Mitglieder stehen im Repo **nur mit ihrer Konto-ID** aus der Datenbank, zum Beispiel `1580559962386440`. Keine Namen, E-Mail-Adressen, Telefonnummern oder Verwandtschaftsverhältnisse. Das gilt auch für Commit-Texte, Branch-Namen und PRs.
- Übersetzen kann nur, wer Admin-Zugang hat: `ente admin user list --all --account home-server` (ID → E-Mail). Die Zuordnung nie ins Repo schreiben.
- Ausnahme: Julian selbst als Betreiber, mit Namen und der Kontaktadresse auf der Webseite.
- Die Historie von `main` wurde am 20.12.2026 einmalig bereinigt (die letzten 6 Commits, Force-Push mit kurz gelockertem Ruleset, danach wieder aktiv). Das ist eine Ausnahme, kein normaler Weg: Besser gar nicht erst eintragen.

## Modellwahl und Threads (aus dem alten Claude-Projekt)

- Der Koordinator (Opus) wählte je Aufgabe das Modell: **Haiku** für einfache, mechanische Aufgaben, **Sonnet** für normale Entwicklung und Recherche, **Opus** nur für komplexe Architektur, Analyse oder schwieriges Debugging. Ziel: Tokens sparen.
- Ergebnisse wurden reviewt, bei Missfallen nachgearbeitet.
- Erledigte Aufgaben wurden geschlossen, keine lang offenen Threads.
- In Claude Code übersetzt: kleine Aufgaben mit einem günstigen Modell, schwierige mit einem stärkeren; pro Aufgabe eine Sitzung; am Ende Ergebnis zusammenfassen und dieses Gedächtnis aktualisieren.

## Kommunikation

- Sprache: Deutsch. Antworten kurz, mit Ergebnis zuerst.
- Julian ist kein Spezialist für jedes Detail der Ente-Interna, will aber Entscheidungen verstehen; Ergebnisse knapp erklären.
- Zum Server: Bezahlen/Mieten bestätigt Julian selbst. Browser-Schritte (Cloudflare, Hetzner Console, GitHub-Token) macht Julian, Claude leitet an.
- Webseite für Nicht-IT-Leute: einfache Sprache, persönlicher Ton, kein Marketing.

## Bekannte Stolpersteine

- `gh pr`/GraphQL sind in Cloud-Sitzungen gesperrt: PRs über `gh api repos/.../pulls`.
- Neue Ente-Workflows aus dem Sync sind zunächst aktiv, der Sync deaktiviert sie; sonst von Hand unter *Actions → Disable workflow*.
- GitHub Pages braucht die Source „GitHub Actions“; ein erster Lauf scheitert sonst mit „Get Pages site failed“.
- Der Passkey funktioniert im eingebauten Claude-Browser nicht; für GitHub-Bestätigungen „GitHub Mobile“ oder Authenticator nehmen.
