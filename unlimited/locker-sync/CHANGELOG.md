# Änderungen an Locker-Sync

Je Version ein Abschnitt in einfacher Sprache. Der Release-Workflow übernimmt den Abschnitt der
Version in den Text des GitHub-Release und bricht ab, wenn er fehlt.

## Unveröffentlicht

## 0.1.0

Erste Fassung für die Familie (noch nicht veröffentlicht).

### Neu

- Fenster „Locker-Sync“ mit Anmeldung, mehreren Konten, je Konto ein Ordner, Auswahl der
  Ordner, die abgeglichen werden.
- Abgleich in beide Richtungen; nichts wird heimlich gelöscht, alte Fassungen bleiben erhalten.
- Liste mit dem Stand jeder Datei, mit Filtern; Protokoll und Fehlerbericht zum Verschicken.
- Kommandozeile `ente-locker-sync` mit `status`, `sync`, `push`, `pull`.
- Menüeintrag mit Icon; Version im Fenster und mit `--version`.
- Abgleich im Hintergrund: Auf Wunsch gleicht Locker-Sync nach der Anmeldung von selbst ab,
  auch ohne offenes Fenster. Ein Symbol in der Leiste zeigt den Stand (grün, blau, rot, gelb)
  und hat ein kleines Menü zum Öffnen, Abgleichen und Pausieren.
