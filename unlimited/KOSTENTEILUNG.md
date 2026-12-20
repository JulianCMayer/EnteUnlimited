# Kostenteilung: Grundbeitrag plus Speicher

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Jedes Mitglied zahlt **zwei Teile**: einen kleinen **Grundbeitrag** für den gemeinsamen Server und dazu den **Speicher**, den es selbst belegt. Es gibt keinen Gewinn.

## Das Prinzip

> **Limit: höchstens 25 Mitglieder.** Vorerst nehmen wir nicht mehr als 25 Personen (Konten) auf. Das gilt generell. Damit reicht der kleine Server (8,44 € im Monat). Größere Server wären eine spätere Option, falls wir das Limit je anheben.

1. **Grundbeitrag: 1 € pro Mitglied und Monat.** Er deckt Server, Sicherung der Datenbank und Domain (siehe unten). Jedes Mitglied zahlt ihn einmal, egal wie viel Speicher es braucht.
2. **Speicherbeitrag: 1 € = 100 GB**, also 10 € pro TB. Jedes Mitglied trägt nur die **durchschnittlichen Kosten des Speichers, den es selbst als Quota bekommt**. Wer 1 TB will, zahlt 10 €. Wer weniger braucht, zahlt anteilig weniger.
3. **Sprungfixe Kosten trägt der Betreiber.** Hetzner berechnet den Object Storage nach tatsächlicher Belegung (ab dem ersten TB linear), aber die Storage Box nur in festen Stufen, und der Server wächst mit den Mitgliedern. Löst ein Mitglied so einen Sprung aus, bekommt es dafür keine Extrarechnung. Das Risiko liegt beim Betreiber.

**Warum 10 € pro TB?** Die Kosten steigen vor allem durch die Stufen der Storage Box. Wir haben den Preis so gewählt, dass die Beitragsgerade ungefähr **mittig durch die Stufen** geht (Ausgleichsgerade durch die Stufenmitten von 1 bis 20 TB, Steigung ca. 10,0 bis 10,3 € pro TB). Dann liegt der Betreiber nach einem Sprung mal darunter, mal darüber, und das Risiko verteilt sich. Die rechnerischen Einzelposten sind ca. 7,74 € für den Object Storage und ca. 2,4 € für die Foto-Sicherung, zusammen ca. 10,1 €.

Vorgeschlagene Stufen (jeder volle Euro dazwischen geht auch):

| Speicher | Speicherbeitrag | plus Grundbeitrag | Gesamt pro Monat | Pro Jahr |
| -------- | --------------- | ----------------- | ---------------- | -------- |
| 100 GB | 1 € | 1 € | 2 € | 24 € |
| 200 GB | 2 € | 1 € | 3 € | 36 € |
| 500 GB | 5 € | 1 € | 6 € | 72 € |
| 1000 GB | 10 € | 1 € | 11 € | 132 € |

- **Vergebener Speicher** = 100 GB × Summe aller Speicherbeiträge (in Euro).
- Der Speicher wird passend zur Vergabe gemietet.

## Die Kosten

Grundlage ist die Kostenrechnung unseres Servers (brutto, inklusive Steuern, Stand 20.12.2026). Quellen sind die Hetzner-Preisseiten für Object Storage und [Storage Box](https://www.hetzner.com/storage/storage-box) (Netto-Preise, mit 19 % Mehrwertsteuer gerechnet) und Cloudflare für die Domain.

**Fixkosten (Grundbeitrag):**

| Posten | Kosten pro Monat |
| ------ | ---------------- |
| Server mit Sicherung | 8,44 € |
| Sicherung der Datenbank (Storage Box BX11, 1 TB) | 3,81 € |
| Domain enten.download (Cloudflare, 5,18 $ pro Jahr) | ca. 0,40 € |
| **Zusammen** | **ca. 12,65 €** |

Die erste Storage Box (BX11, 1 TB) gehört zu den Fixkosten. Solange die Foto-Sicherung hineinpasst, kostet sie nichts extra.

**Speicherkosten, die in Sprüngen steigen:**

| Posten | Kosten pro Monat |
| ------ | ---------------- |
| Object Storage, erstes TB | 7,72 € |
| Object Storage, jedes weitere TB (nach tatsächlicher Belegung, in 100-MB-Schritten) | + 7,74 € |
| Storage Box BX11 (bis 1 TB) | 3,81 € (in den Fixkosten) |
| Storage Box BX21 (bis 5 TB) | 12,97 € |
| Storage Box BX31 (bis 10 TB) | 24,75 € |
| Storage Box BX41 (bis 20 TB) | 48,31 € |

**Server:** 8,44 € im Monat (CX23). Er reicht für das Limit von 25 Mitgliedern. *Spätere Option, nicht eingeplant:* Sollten wir das Limit je anheben, bräuchten wir bei mehr als 25 Mitgliedern vermutlich einen größeren Server (grob ca. 20 €) und bei mehr als 75 Mitgliedern grob ca. 40 €. Das würden wir dann gemeinsam neu rechnen.

## Die Treppe in Zahlen

Speicherkosten (Object Storage plus Foto-Box ohne die erste Box) gegen Speicherbeiträge zu 10 € pro TB. Gerechnet wird ohne Fixkosten und ohne Grundbeitrag, nur Speicher gegen Speicher. **Wichtig:** Hetzner berechnet den Object Storage nach der **tatsächlichen Belegung** (1 TB ist im Grundpreis enthalten, jedes weitere TB kostet 7,74 € anteilig, abgerechnet stundenweise). Eine vergebene Quota kostet also nichts, solange sie nicht belegt ist. Stufen gibt es nur bei der Storage Box. Die Tabelle zeigt zwei Fälle, jeweils mit **tatsächlich belegtem** Speicher:

- **Halb:** Belegt sind 0,5 TB weniger als in der Zeile, zum Beispiel 1,5 TB in der Zeile 2 TB. Beiträge: 15 €.
- **Voll:** Belegt sind genau so viele TB wie in der Zeile. Beispiel 2 TB: Beiträge 20 €.

Der **Saldo** ist Beiträge minus Kosten. Ein Minus ist eine **Unterdeckung** (der Betreiber legt drauf), ein Plus ein **Überschuss**. Rechenbeispiel 2 TB voll: Kosten 24,62 €, Beiträge 20 €, es fehlen 4,62 €. Die Tabelle ist der ungünstige Fall, bei dem alle vergebenen Quotas voll belegt sind. Im Alltag ist die Belegung meist deutlich niedriger als die Quota, dann sind auch die Kosten niedriger (die Beiträge bleiben gleich).

| Vergeben bis | Object Storage (voll) | Storage Box (zusätzlich) | Kosten halb / voll | Beiträge halb / voll | Saldo halb / voll |
| ------------ | --------------------- | ------------------------ | ------------------ | -------------------- | ----------------- |
| 1 TB | 7,72 € | 0,00 € | 7,72 € / 7,72 € | 5 / 10 € | −2,72 € / +2,28 € |
| 2 TB | 15,46 € | 9,16 € | 20,75 € / 24,62 € | 15 / 20 € | −5,75 € / −4,62 € |
| 3 TB | 23,20 € | 9,16 € | 28,49 € / 32,36 € | 25 / 30 € | −3,49 € / −2,36 € |
| 4 TB | 30,94 € | 9,16 € | 36,23 € / 40,10 € | 35 / 40 € | −1,23 € / −0,10 € |
| 5 TB | 38,68 € | 9,16 € | 43,97 € / 47,84 € | 45 / 50 € | +1,03 € / +2,16 € |
| 6 TB | 46,42 € | 20,94 € | 63,49 € / 67,36 € | 55 / 60 € | −8,49 € / −7,36 € |
| 7 TB | 54,16 € | 20,94 € | 71,23 € / 75,10 € | 65 / 70 € | −6,23 € / −5,10 € |
| 8 TB | 61,90 € | 20,94 € | 78,97 € / 82,84 € | 75 / 80 € | −3,97 € / −2,84 € |
| 9 TB | 69,64 € | 20,94 € | 86,71 € / 90,58 € | 85 / 90 € | −1,71 € / −0,58 € |
| 10 TB | 77,38 € | 20,94 € | 94,45 € / 98,32 € | 95 / 100 € | +0,55 € / +1,68 € |
| 11 TB | 85,12 € | 44,50 € | 125,75 € / 129,62 € | 105 / 110 € | −20,75 € / −19,62 € |

Die Beiträge liegen bei voller Vergabe ungefähr auf den Kosten und bei halber Vergabe darunter. Im Mittel bleibt eine Lücke von ca. 7 € im Monat. Genau diese Lücke deckt der Grundbeitrag zusätzlich zu den 12,65 € Fixkosten. Das macht zusammen ca. 20 €, also etwa **20 Mitglieder** mit 1 € Grundbeitrag. Ab dieser Größe geht die Beitragsgerade ungefähr mittig durch die Stufen. Darunter legt der Betreiber drauf.

## Rechenbeispiele

Alle Werte pro Monat, Speicher voll vergeben.

| Mischung | Beiträge | Kosten | Saldo |
| -------- | -------- | ------ | ----- |
| Start: 1×1 €, 3×2 €, 1×5 € (5 Mitglieder, 1200 GB) | 17 € | 37,27 € | −20,27 € |
| 10 Mitglieder: 3×1 €, 4×2 €, 2×5 €, 1×10 € (3100 GB) | 41 € | 52,75 € | −11,75 € |
| 20 Mitglieder, gleiche Mischung (6200 GB) | 82 € | 87,75 € | −5,75 € |
| 25 Mitglieder, gleiche Mischung (7750 GB, das Limit) | 102,50 € | 95,49 € | +7,01 € |

Break-even liegt je nach Mischung bei ca. **16 bis 25 Mitgliedern**, also innerhalb des Limits (Beispiel oben: schon vor dem Limit). Wer viele große Kontingente bucht, kann auch bei 25 Mitgliedern noch im Minus liegen. Bei weniger Mitgliedern trägt der Betreiber den Fehlbetrag, im Start-Beispiel ca. 20 € und im schlimmsten Fall (1 Mitglied) ca. 18 € im Monat. Einen frei einstellbaren Rechner mit Grafik gibt es auf der [Community-Seite](https://juliancmayer.github.io/EnteUnlimited/).

- **Offene Frage:** Was mit einem möglichen Überschuss passiert, ist noch nicht entschieden. Vorschlag: Spende an ente. Alternativen: Auszahlung an die Mitglieder oder Senkung des Grundbeitrags für alle. Beim Betreiber bleibt nichts hängen.
- Hetzner rechnet den Object Storage stundenweise nach tatsächlicher Belegung ab. Die Rechnung oben nimmt vorsichtig an, dass alle vergebenen Quotas voll belegt sind.

Die Werte sind gerundet. Ändern sich die Preise von Hetzner oder Cloudflare, passen wir die Rechnung an.

## Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir die Grenze entsprechend dem Beitrag für jedes Konto auf dem Server selbst. Dafür gibt es das Skript `unlimited/scripts/set-quota.sh`. Es rechnet den Speicherbeitrag in Speicher um (100 GB pro Euro) und ruft das [Ente CLI](../docs/docs/cli/admin.md#change-a-free-subscription) als Admin auf:

```sh
unlimited/scripts/set-quota.sh alice@example.com 2      # 2 € Speicherbeitrag = 200 GB (3 € im Monat mit Grundbeitrag)
unlimited/scripts/set-quota.sh bob@example.com 10        # 10 € Speicherbeitrag = 1000 GB (11 € im Monat)
```

Das entspricht diesem CLI-Befehl:

```sh
ente admin user update-subscription alice@example.com --storage 200GB --account home-server
```

- Der Speicheranteil ist 100 GB × Speicherbeitrag in Euro (bei 1 € sind es 100 GB, bei 2 € 200 GB, bei 10 € 1000 GB). Der Grundbeitrag von 1 € zählt dabei nicht mit.
- **Das Kontingent gilt gemeinsam für Photos und Locker.** Es gibt keine getrennten Grenzen pro App. Damit das bei Locker wirklich so ist, bauen wir den Server mit einem kleinen Patch (siehe [GOVERNANCE.md](GOVERNANCE.md#warum-dafür-ein-patch-nötig-ist)).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Ändert sich ein Beitrag, setzen wir den Anteil dieses Kontos mit demselben Befehl neu.

## Obergrenze und Sicherung der Fotos

- **Obergrenze der Kosten:** Hetzner hat kein einstellbares Budget-Limit und keine eigene Quota pro Bucket (nur feste Grenzen von 100 TB und 50 Mio. Objekten je Bucket). Die Grenze setzen wir in Ente: Jedes Konto bekommt seine Quota (siehe oben), mehr kann es nicht hochladen. Die Summe aller Quotas ist damit die höchste mögliche Belegung und damit der höchste mögliche Preis. Wer Quotas vergibt, vergibt Kosten, deshalb gilt die Regel „vergebener Speicher = bezahlte Beiträge“.
- **Größe der Sicherung:** Die Sicherung ist so groß wie die **tatsächliche Belegung**, nicht wie die Quota. Die Storage-Box-Stufe richtet sich nach der Belegung plus etwas Luft für Snapshots.
- **Versionen:** Die Sicherung der Fotos überschreibt nichts. Siehe [server/README.md](server/README.md#sicherung-der-fotos).
