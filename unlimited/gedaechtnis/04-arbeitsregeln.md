# Arbeitsregeln

## Git und Deploy

- Änderungen im Repo `JulianCMayer/EnteUnlimited` werden **immer direkt per PR in `main` gemergt**, danach wird der Deploy (Pages-Workflow) geprüft. Ohne Rückfrage (Entscheidung von Julian am 20.12.2026).
- Neue Branches heißen `claude/<thema>`; PR-Texte beginnen mit den Attributionszeilen, die das Tool vorgibt.

## Code-Governance (Kurzfassung, Details in `unlimited/GOVERNANCE.md`)

1. **Ente-Dateien nicht verändern.** Alles außerhalb von `unlimited/` und `.github/workflows/unlimited-*.yml` gehört Ente. Einzige Ausnahme: die kleine `CLAUDE.md` im Repo-Root als Einstieg für Claude Code (Ente hat dort keine).
2. Alles Eigene liegt in `unlimited/`.
3. Konfiguration und Admin-Skripte vor Code.
4. Code-Änderungen nur als Patch in `unlimited/patches/`, angewendet beim Bauen. Patches klein halten, mit `unlimited:`-Kommentar.
5. Upstream wird nachts automatisch gemergt.
6. Keine Geheimnisse im Repo oder Chat.

Checkliste je Änderung: nur `unlimited/` geändert? Ente-Dateien unverändert? Patch nötig und `apply-patches.sh --check .` grün? Doku angepasst?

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
