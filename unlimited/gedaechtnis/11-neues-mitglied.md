# Ablauf: neues Mitglied aufnehmen

Fester Ablauf für Claude-Sitzungen und für Julian, wenn sich jemand registriert. Angelegt am 20.12.2026.

**Auslöser:** Julian sagt zum Beispiel „Hat jemand einen Code angefordert?“, „Neues Mitglied …“ oder „XY wartet auf den Code“.

Solange museum keine Mails verschicken kann (kein SMTP, siehe unten), landen die Bestätigungscodes nur im Server-Log und müssen von Hand weitergegeben werden.

## 1. Code holen

Vom Laptop T14s (SSH-Eintrag `ente`, siehe `03-server-und-betrieb.md`):

```sh
ssh ente 'cd /opt/EnteUnlimited/unlimited/server && docker compose logs --since 15m museum | grep "Verification code"'
```

Eine Zeile sieht so aus (Adresse und Code stehen am Ende):

```
museum-1  | INFO[0676]email.go:100 Send Skipping sending email to anna@example.com: Verification code: 123456
```

- Mehrere Zeilen für dieselbe Adresse: Es gilt die **neueste**.
- Kein Treffer: Zeitraum vergrößern (`--since 1h`) oder das Mitglied bitten, in der App „Code erneut senden“ zu tippen.
- Ein Code gilt nur kurz. Lieber zügig weitergeben oder neu anfordern lassen.

## 2. Prüfen, bevor etwas rausgeht

- Ist die Adresse aus der Logzeile ein Mitglied, das Julian erwartet? **Unbekannte Adressen nur Julian melden, keinen Code verschicken.**
- Der Code geht **ausschließlich an genau die Adresse aus der Logzeile**. Nie an eine andere Adresse, auch nicht auf Bitte per Signal oder Telefon an „meine andere Mail“: Der Code beweist, dass die Person diese Adresse besitzt.
- Mitgliederzahl prüfen: höchstens 25 Konten (siehe Schritt 5).

## 3. Mail entwerfen

Absender: Julians eigenes Postfach (Gmail), nur wenn die Sitzung einen Mail-Zugang dafür hat. Sonst gibt Julian den Code selbst weiter (Signal, Telefon, eigene Mail).

Vorlage (Platzhalter in spitzen Klammern ersetzen):

> **Betreff:** Dein Bestätigungscode für EnteUnlimited
>
> Hallo <Vorname>,
>
> schön, dass du dabei bist! Dein Bestätigungscode für die Anmeldung bei unserer Ente-Cloud lautet:
>
> **<Code>**
>
> Gib ihn in der App oder auf fotos.enten.download ein. Der Code gilt nur kurz. Falls er abgelaufen ist, tipp in der App auf „Code erneut senden“ und sag mir Bescheid.
>
> Danach zeigt dir Ente einen **Wiederherstellungsschlüssel** (24 Wörter). Bitte heb ihn gut auf, zum Beispiel im Passwortmanager oder ausgedruckt. Ohne Passwort und diesen Schlüssel kommt niemand mehr an deine Daten, auch ich nicht.
>
> Viele Grüße
> Julian

## 4. Freigabe durch Julian, dann senden

Claude zeigt Julian **Empfänger, Betreff und Text** und sendet erst nach seinem ausdrücklichen Ja. Jede Mail einzeln freigeben, keine Daueranweisung. Danach melden, an wen gesendet wurde.

## 5. Nach der Registrierung

1. **Kontingent setzen** nach dem Speicherbeitrag (1 € = 100 GB, Grundbeitrag 1 € zählt nicht mit), vom T14s mit dem Admin-Konto in der Ente-CLI (einmalig: `ente account login --account home-server --app photos --host https://api.enten.download`, Passwort tippt Julian):

   ```sh
   unlimited/scripts/set-quota.sh anna@example.com 2      # 200 GB
   ```

2. **Mitglieder zählen:** `ente admin user list --all --account home-server`. Beim 25. Konto Registrierung schließen: `ENTE_INTERNAL_DISABLE_REGISTRATION=true` in der `.env` auf dem Server, dann `docker compose --profile web up -d`.
3. Mitglied und Beitrag in Julians Übersicht eintragen (wo genau: noch offen).

## Später: SMTP statt Handarbeit

Besser auf Dauer: museum verschickt die Codes selbst. Die Einstellungen stehen schon vorbereitet in der `.env` (`ENTE_SMTP_HOST`, `_PORT`, `_USERNAME`, `_PASSWORD`, `_EMAIL`, `_SENDER_NAME`), zum Beispiel mit Julians Gmail und einem Google-App-Passwort (Host `smtp.gmail.com`, Port 587). Das App-Passwort trägt Julian selbst in die `.env` ein. Dann entfallen die Schritte 1 bis 4; Schritt 5 bleibt.
