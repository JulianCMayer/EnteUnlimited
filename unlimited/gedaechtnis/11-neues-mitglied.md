# Ablauf: neues Mitglied aufnehmen

Der Ablauf selbst (Code holen, prüfen, weitergeben, Kontingent setzen, zählen) steht als Skill in **[`unlimited/skills/neues-mitglied/SKILL.md`](../skills/neues-mitglied/SKILL.md)**. Er ist zum Lesen für Menschen gedacht und wird in Claude-Code-Sitzungen automatisch als Skill `neues-mitglied` erkannt (über den Verweis `.claude/skills` im Repo-Root). Angelegt am 20.12.2026, nachdem Julian den Ablauf mit seinem eigenen Nutzerkonto einmal durchgespielt hat.

Hier stehen nur die Entscheidungen dahinter.

## Registrierung offen, Code als Einlass (Entscheidung)

Die Registrierung bleibt offen (20.12.2026). Der Server legt ein Konto erst an, **nachdem der Bestätigungscode richtig eingegeben wurde**. Vorher gibt es nur eine offene Anfrage. Weil der Code nur im Log steht, kommt ohne Julian niemand hinein.

- Codes **nie** an unbekannte Adressen weitergeben; fremde Anfragen einfach verfallen lassen.
- Konten für andere anlegen geht nicht: Die Schlüssel entstehen beim Registrieren auf dem Gerät des Mitglieds aus dessen Passwort.
- Harte Sperre (`ENTE_INTERNAL_DISABLE_REGISTRATION=true`) erst beim 25. Konto oder wenn im Log viele fremde Anfragen auftauchen. Sie gilt für alle; für ein neues Mitglied müsste man sie kurz öffnen und wieder schließen. Bestehende Konten melden sich weiter normal an.

## Kein automatischer Mailversand (Entscheidung)

Julian will **bewusst keinen** automatischen Versand über SMTP (20.12.2026): Der Code aus dem Log ist unsere Einlasskontrolle. Julian sieht jede Registrierung, weiß, wer es ist, und gibt den Code selbst weiter, je nach Person per **Signal, WhatsApp oder Mail**. Schritt 3 und 4 (Mail über Claude) sind nur eine Möglichkeit davon.

Folge: Auch andere Codes von Ente (zum Beispiel E-Mail-Bestätigung bei Anmeldung auf einem neuen Gerät) stehen nur im Log und laufen über diesen Ablauf. Der Befehl aus Schritt 1 findet sie ebenso.
