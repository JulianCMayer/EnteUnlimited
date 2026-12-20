---
name: neues-mitglied
description: Neues Mitglied in EnteUnlimited aufnehmen – Bestätigungscode aus dem Server-Log holen und prüfen, Code von Julian weitergeben lassen, danach das Speicherkontingent mit set-quota.sh setzen und Mitglieder zählen. Verwenden bei „Hat jemand einen Code angefordert?“, „XY wartet auf den Code“, „neues Mitglied“, „Konto freigeben“, „Kontingent / Quota setzen“ oder einem Ente-Bestätigungscode, auch für Codes bei Anmeldung auf neuen Geräten.
---

# Neues Mitglied aufnehmen

Ablauf für Julian und für Claude-Sitzungen. Zum Nachlesen für Menschen ebenso gedacht wie zum Ausführen mit Claude. Erstmals durchgespielt am 20.12.2026 mit Julians eigenem Nutzerkonto.

Hintergrund und Entscheidungen: `.claude/gedaechtnis/11-neues-mitglied.md`.

## Grundregeln

- **Kein Mailversand:** museum verschickt keine Mails. Bestätigungscodes stehen nur im Server-Log. Das ist gewollt: Der Code ist die Einlasskontrolle.
- **Ein Konto entsteht erst mit dem richtigen Code.** Die Registrierung ist offen, aber ohne Julian kommt niemand hinein.
- **Julian gibt den Code selbst weiter** (Signal, WhatsApp, Telefon oder eigene Mail). Claude sendet nichts ohne sein ausdrückliches Ja zu genau dieser Nachricht.
- **Nur an die Adresse aus der Logzeile.** Unbekannte Adressen meldet Claude nur; der Code verfällt dann.
- **Konten für andere anlegen geht nicht:** Die Schlüssel entstehen auf dem Gerät des Mitglieds aus seinem Passwort.
- **Im Repo nur die Konto-ID:** Das Repo ist öffentlich. Ins Gedächtnis und in Commit-Texte kommt die ID aus Schritt 4, nie Name, E-Mail-Adresse oder Verwandtschaft.
- **Geheimnisse nie in den Chat:** Passwörter tippt Julian selbst ins Terminal.
- **Julian lernt mit:** Er führt die Befehle gern selbst aus. Claude gibt dann den Befehl als Codeblock, erklärt kurz die Teile und liest das Ergebnis im Terminal mit.

Alle Befehle laufen auf Julians Laptop (T14s) im Repo-Ordner `~/Repo/JulianCMayer/EnteUnlimited`.

## Schritt 1: Das Mitglied registriert sich

Das Mitglied macht das selbst:

- **App (Ente Photos oder Locker):** Auf dem Startbildschirm 7-mal tippen, als Server `https://api.enten.download` eintragen, **mit `https://`** (ohne hängt die App beim Verbinden), dann „Konto erstellen“ oder bei bestehendem Konto „Anmelden“.
- **Browser:** `https://fotos.enten.download` öffnen, „Signup“.

E-Mail und Passwort eingeben. Die App wartet dann auf den Bestätigungscode.

**Passwort-Trick:** Wer sich zuerst im Browser auf `fotos.enten.download` registriert, hat das Passwort im Passwortmanager unter `enten.download` gespeichert. Die Handy-App gehört aber zu Ente und wird mit `ente.io` verknüpft, das automatische Ausfüllen schlägt das Passwort dort deshalb nicht vor. Lösung: Passwort im Passwortmanager öffnen, kopieren und in der App einfügen (oder beim ersten App-Login einen zweiten Eintrag für die App speichern lassen). Das allen Mitgliedern gleich mitsagen.

## Schritt 2: Code aus dem Log holen

```bash
ssh ente 'cd /opt/EnteUnlimited/unlimited/server && docker compose logs --since 15m museum | grep "Verification code"'
```

- `ssh ente`: anmelden auf dem Server (Eintrag in `~/.ssh/config`)
- `docker compose logs --since 15m museum`: Protokoll des Ente-Servers der letzten 15 Minuten
- `grep "Verification code"`: nur die Zeilen mit Code

Eine Zeile sieht so aus, Adresse und Code stehen am Ende:

```
museum-1  | INFO[0676]email.go:100 Send Skipping sending email to anna@example.com: Verification code: 123456
```

- Mehrere Zeilen für dieselbe Adresse: Es gilt die **neueste**.
- Kein Treffer: `--since 1h` nehmen oder das Mitglied „Code erneut senden“ tippen lassen.
- Ein Code gilt nur kurz.

## Schritt 3: Prüfen und weitergeben

1. Kennt Julian die Adresse und erwartet er diese Person? Wenn nicht: **nichts weitergeben**, nur melden.
2. Julian gibt den Code an genau diese Person weiter.
3. Nach der Eingabe zeigt Ente dem Mitglied den **Wiederherstellungsschlüssel** (24 Wörter). Das Mitglied muss ihn sichern. Ohne Passwort und Schlüssel kommt niemand mehr an die Daten, auch die Admins nicht.

Textvorlage, falls Julian per Mail oder Messenger schreibt:

> Hallo <Vorname>, schön, dass du dabei bist! Dein Bestätigungscode für unsere Ente-Cloud: **<Code>**. Er gilt nur kurz; falls er abgelaufen ist, tipp auf „Code erneut senden“ und sag mir Bescheid. Danach zeigt dir Ente einen Wiederherstellungsschlüssel (24 Wörter). Bitte gut aufheben, zum Beispiel im Passwortmanager. Ohne ihn kommt niemand mehr an deine Daten, auch ich nicht. Viele Grüße, Julian

Soll Claude die Mail senden (nur mit Zugang zu Julians Postfach): Empfänger, Betreff und Text zeigen, auf Julians Ja zu genau dieser Mail warten, dann senden und melden.

## Schritt 4: Prüfen, ob das Konto da ist

```bash
ente admin user list --all --account home-server
```

Zeigt alle Konten mit ID, E-Mail und Anlagedatum. Das neue Konto muss dort stehen.

## Schritt 5: Kontingent setzen

Ein neues Konto startet mit **100 GB** (unser Patch 0002, seit 20.12.2026) und kann sofort hochladen. Das Kontingent richtet sich nach dem Speicherbeitrag: **1 € = 100 GB**, der Grundbeitrag von 1 € zählt nicht mit. Es gilt für Photos und Locker gemeinsam.

Einmalig vorher: Die Ente-CLI muss mit dem **Admin-Konto** angemeldet sein (ID `1580559962386438`, nicht mit Julians Nutzerkonto):

```bash
ente account login --account home-server --app photos --host https://api.enten.download
```

Danach steht im Terminal die Adresse des Admin-Kontos und `ID 1580559962386438`. In einem neuen Terminal öffnen, sonst findet es die CLI nicht (`/usr/bin/ente` ist die Desktop-App).

Kontingent setzen:

```bash
unlimited/scripts/set-quota.sh anna@example.com 2
```

- `anna@example.com`: die Adresse des Mitglieds
- `2`: Speicherbeitrag in Euro, also 200 GB

Die CLI zeigt alt → neu (`Storage: 100 GB -> 200 GB`) und fragt nach. Mit `y` bestätigen. `Plan free` und `Expires 2126-…` sind richtig so: Ente rechnet nichts ab, die Beiträge sammeln wir selbst.

## Schritt 6: Mitglieder zählen

Höchstens **25 Konten**. Beim 25. Konto oder wenn im Log viele fremde Code-Anfragen auftauchen, die Registrierung hart schließen:

```bash
ssh ente
cd /opt/EnteUnlimited/unlimited/server
nano .env          # ENTE_INTERNAL_DISABLE_REGISTRATION=true
docker compose --profile web up -d
```

Bestehende Konten melden sich danach weiter normal an.

## Menüs, die Mitglieder nicht nutzen sollen

Die Apps sind die normalen Apps von ente. Entscheidung Julian (20.12.2026): **bitte nicht nutzen, an Julian wenden.** Steht auch auf der Infoseite im Kasten unter „So meldest du dich an“. Bei Rückfragen so antworten:

- **Abo / Speicher kaufen** (hinter der Speicheranzeige): nichts kaufen. Ein Kauf ginge über Google Play oder App Store an ente, unser Server merkt davon nichts, es gibt keinen Speicher dazu. Mehr Speicher: Julian fragen, dann Schritt 5.
- **„Familie“:** funktioniert auf unserem Server (er wertet alle Konten als bezahlt, `IsLikelySelfHosted`), aber Mitglieder nutzen dann den Speicher des Einladenden statt ihres eigenen Kontingents. Nicht nutzen; zum Teilen geteilte Alben. Gemeinsamer Haushalts-Speicher nur nach Absprache mit Julian.
- **„Empfehlungen“:** bringt keinen Speicher (Bonus gibt es nur bei einem Kauf bei ente).
- **Speicheranzeige 100 GB:** normal, bis Schritt 5 erledigt ist.
- **Locker am Handy „x von 1000“:** fest in der Handy-App eingebaut, nicht änderbar. Für mehr Dateien `locker.enten.download` im Browser.

## Andere Codes

Auch die E-Mail-Bestätigung bei Anmeldung auf einem neuen Gerät (falls ein Mitglied sie eingeschaltet hat) landet nur im Log. Schritt 2 findet sie genauso; dieselben Regeln gelten.
