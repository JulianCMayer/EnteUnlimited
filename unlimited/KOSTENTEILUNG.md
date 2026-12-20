# Kostenteilung: Grundbeitrag plus Speicher

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Jedes Mitglied zahlt **zwei Teile**: einen kleinen **Grundbeitrag** für den gemeinsamen Server und dazu den **Speicher**, den es selbst belegt, zum Selbstkostenpreis. Es gibt keinen Gewinn.

## Das Prinzip

1. **Grundbeitrag: 1 € pro Mitglied und Monat.** Er deckt Server, Sicherung der Datenbank und Domain (siehe unten). Jedes Mitglied zahlt ihn einmal, egal wie viel Speicher es braucht.
2. **Speicherbeitrag: 1 € = 90 GB.** Das sind ca. 11,11 € pro TB. Darin stecken der Object Storage (ca. 7,74 € pro TB) und die Sicherung der Fotos auf einer Storage Box (ca. 2,5 bis 3 € pro TB) plus ein kleiner Puffer. Wer ein volles TB für sich will, zahlt also genau die Kosten dafür. Wer weniger braucht, zahlt weniger.

Vorgeschlagene Stufen (jeder Euro dazwischen geht auch):

| Speicher | Speicherbeitrag | plus Grundbeitrag | Gesamt pro Monat | Pro Jahr |
| -------- | --------------- | ----------------- | ---------------- | -------- |
| 90 GB | 1 € | 1 € | 2 € | 24 € |
| 180 GB | 2 € | 1 € | 3 € | 36 € |
| 360 GB | 4 € | 1 € | 5 € | 60 € |
| 720 GB | 8 € | 1 € | 9 € | 108 € |

- **Vergebener Speicher** = 90 GB × Summe aller Speicherbeiträge (in Euro).
- Wer weniger als ein TB braucht, teilt sich den Speicher rechnerisch mit anderen. Das Risiko, dass dabei mal ein Stück übrig oder zu wenig gedeckt ist, trägt der Betreiber.
- Der Speicher wird passend zur Vergabe gemietet.

## Die Kosten

Grundlage ist die Kostenrechnung unseres Servers (brutto, inklusive Steuern, Stand 20.12.2026).

**Fixkosten (Grundbeitrag):**

| Posten | Kosten pro Monat |
| ------ | ---------------- |
| Server mit Sicherung | 8,44 € |
| Sicherung der Datenbank (Storage Box BX11, 1 TB) | 3,81 € |
| Domain enten.download (Cloudflare, 5,18 $ pro Jahr) | ca. 0,40 € |
| **Zusammen** | **ca. 12,65 €** |

Die Sicherung der Datenbank liegt auf der Storage Box BX11 (1 TB). Solange die Foto-Sicherung in dieselbe Box passt, kostet sie nichts extra.

**Variable Kosten (Speicherbeitrag):**

| Posten | Kosten pro Monat |
| ------ | ---------------- |
| Object Storage, erstes TB | ca. 7,72 € |
| Object Storage, jedes weitere TB | ca. 7,74 € |
| Foto-Sicherung (Storage Box): 1 TB / 5 TB / 10 TB / 20 TB | 3,81 € / 12,97 € / 24,75 € / 48,31 € (BX11 / BX21 / BX31 / BX41) |

Die Storage Box wird in festen Stufen gebucht, ab etwa 2,4 bis 2,6 € pro TB. Die 11,11 € pro TB decken das im Schnitt, direkt nach einem Sprung ist es knapp.

**Server wächst mit den Mitgliedern (Planwerte, nicht fest gebucht):**

| Mitglieder | Server mit Sicherung | Fixkosten gesamt |
| ---------- | -------------------- | ---------------- |
| bis 25 | 8,44 € | ca. 12,65 € |
| 26 bis 75 | ca. 20 € | ca. 24 € |
| 76 bis 200 | ca. 40 € | ca. 44 € |

Der Grundbeitrag von 1 € bleibt dabei gleich. Bei 25 Mitgliedern kommen 25 € zusammen, bei 75 sind es 75 €, bei 200 sind es 200 €. Das deckt auch einen größeren Server und lässt einen Puffer.

## Rechenbeispiele

Alle Werte pro Monat, bei voll vergebenem Speicher und Platz auf den Stufen oben.

| Mischung | Beiträge | Kosten | Saldo |
| -------- | -------- | ------ | ----- |
| Start: 1×1 €, 3×2 €, 1×4 € (5 Mitglieder, 990 GB) | 16 € | 20,37 € | −4,37 € |
| 10 Mitglieder: 3×1 €, 4×2 €, 2×4 €, 1×8 € (2430 GB) | 37 € | 45,01 € | −8,01 € |
| 20 Mitglieder, gleiche Mischung (4860 GB) | 74 € | 60,49 € | +13,51 € |
| 50 Mitglieder, gleiche Mischung (12.150 GB) | 185 € | 169,31 € | +15,69 € |

Break-even liegt je nach Mischung bei ca. **11 bis 20 Mitgliedern**. Bei weniger Mitgliedern trägt der Betreiber den Fehlbetrag, im Start-Beispiel ca. 4 €, im schlimmsten Fall ca. 20 € im Monat. Eine Grafik und einen frei einstellbaren Rechner gibt es auf der [Community-Seite](https://juliancmayer.github.io/EnteUnlimited/).

- **Offene Frage:** Was mit einem möglichen Überschuss passiert, ist noch nicht entschieden. Vorschlag: Spende an ente. Alternativen: Auszahlung an die Mitglieder oder Senkung des Grundbeitrags für alle. Beim Betreiber bleibt nichts hängen.
- Hetzner rechnet Object Storage stundenweise ab. Wir rechnen trotzdem vorsichtig mit ganzen TB.

Die Werte sind gerundet. Ändern sich die Preise von Hetzner oder Cloudflare, passen wir die Rechnung an.

## Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir die Grenze entsprechend dem Beitrag für jedes Konto auf dem Server selbst. Dafür gibt es das Skript `unlimited/scripts/set-quota.sh`. Es rechnet den Speicherbeitrag in Speicher um (90 GB pro Euro) und ruft das [Ente CLI](../docs/docs/cli/admin.md#change-a-free-subscription) als Admin auf:

```sh
unlimited/scripts/set-quota.sh alice@example.com 2      # 2 € Speicherbeitrag = 180 GB (3 € im Monat mit Grundbeitrag)
unlimited/scripts/set-quota.sh bob@example.com 8        # 8 € Speicherbeitrag = 720 GB (9 € im Monat)
```

Das entspricht diesem CLI-Befehl:

```sh
ente admin user update-subscription alice@example.com --storage 180GB --account home-server
```

- Der Speicheranteil ist 90 GB × Speicherbeitrag in Euro (bei 1 € sind es 90 GB, bei 2 € 180 GB, bei 8 € 720 GB). Der Grundbeitrag von 1 € zählt dabei nicht mit.
- **Das Kontingent gilt gemeinsam für Photos und Locker.** Es gibt keine getrennten Grenzen pro App. Damit das bei Locker wirklich so ist, bauen wir den Server mit einem kleinen Patch (siehe [GOVERNANCE.md](GOVERNANCE.md#warum-dafür-ein-patch-nötig-ist)).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Ändert sich ein Beitrag, setzen wir den Anteil dieses Kontos mit demselben Befehl neu.
