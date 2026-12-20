# Kostenteilung: 2 € = 100 GB

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Der Betreiber garantiert: **2 € im Monat = 100 GB Speicher**, egal wie viele mitmachen. Wir teilen die Betriebskosten über die Beiträge der Mitglieder. Es gibt keinen Gewinn.

## Das Prinzip

Jedes Mitglied wählt eine Stufe: **2, 4, 6, 8 oder 10 € im Monat** (jährlich 24, 48, 72, 96 oder 120 €).

| Beitrag | Pro Jahr | Speicher |
| ------- | -------- | -------- |
| 2 € im Monat | 24 € | 100 GB |
| 4 € im Monat | 48 € | 200 GB |
| 6 € im Monat | 72 € | 300 GB |
| 8 € im Monat | 96 € | 400 GB |
| 10 € im Monat | 120 € | 500 GB |

- **Vergebener Speicher** = 50 GB × Summe aller monatlichen Beiträge (in Euro)
- Der Speicher wird passend zur Vergabe gemietet. Das Risiko trägt der Betreiber.

## Die Kosten

Grundlage ist die Kostenrechnung unseres Servers (brutto, inklusive Steuern):

| Speicher | Kosten pro Monat |
| -------- | ---------------- |
| 1 TB | ca. 20,97 € |
| jedes weitere TB | ca. 7,74 € dazu |

Die Fixkosten (Server mit Sicherung 8,44 €, Datenbank-Sicherung 3,81 €, Domain 1,00 €) betragen ca. 13 € im Monat.

## Wie sich die Kosten verteilen

- Jedes zusätzlich vergebene TB kostet ca. 7,74 € und bringt bei 100 GB pro 2 € rund 20 € Beitrag ein. Es trägt sich selbst und zahlt gut 12 € an die Fixkosten.
- Erst ab ca. **1,44 TB vergebenem Speicher** (rund 28,71 € Beiträge im Monat, bei zwei gemieteten TB) entsteht ein Überschuss. Darunter gibt es eine Unterdeckung.
- Kommt weniger zusammen, legt der Betreiber drauf (im schlimmsten Fall etwa 21 € im Monat).
- Anfangs müssen wir eine kritische Masse erreichen, denn Speicher kann nur in ganzen Terabytes gemietet werden (sprungfixe Kosten). Bei genau 1 TB reichen selbst voll vergebene 20 € Beitrag nicht für die 20,97 € Kosten. Erst ab dem zweiten TB (Kosten 28,71 €) und rund 1,44 TB vergebenem Speicher entsteht ein Überschuss. Eine Grafik dazu und einen frei einstellbaren Rechner gibt es auf der [Community-Seite](https://juliancmayer.github.io/EnteUnlimited/).
- **Offene Frage:** Was mit einem möglichen Überschuss passiert, ist noch nicht entschieden. Vorschlag: Spende an ente. Alternativen: Auszahlung an die Mitglieder oder niedrigere Kosten pro 100 GB für alle. Beim Betreiber bleibt nichts hängen.
- Bei sehr vielen Mitgliedern kann ein größerer Server nötig werden, das kostet ein paar Euro mehr.

Die Werte sind gerundet und gelten für den Stand der Kostenrechnung. Ändern sich die Serverpreise, passen wir die Rechnung an.

## Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir die Grenze entsprechend dem Beitrag für jedes Konto auf dem Server selbst. Dafür gibt es das Skript `unlimited/scripts/set-quota.sh`. Es rechnet den Monatsbeitrag in Speicher um (50 GB pro Euro) und ruft das [Ente CLI](../docs/docs/cli/admin.md#change-a-free-subscription) als Admin auf:

```sh
unlimited/scripts/set-quota.sh alice@example.com 2      # 2 € im Monat = 100 GB
unlimited/scripts/set-quota.sh bob@example.com 6        # 6 € im Monat = 300 GB
```

Das entspricht diesem CLI-Befehl:

```sh
ente admin user update-subscription alice@example.com --storage 100GB --account home-server
```

- Der Speicheranteil ist 50 GB × Monatsbeitrag in Euro (bei 2 € sind es 100 GB, bei 4 € 200 GB, bei 10 € 500 GB).
- **Das Kontingent gilt gemeinsam für Photos und Locker.** Es gibt keine getrennten Grenzen pro App. Damit das bei Locker wirklich so ist, bauen wir den Server mit einem kleinen Patch (siehe [GOVERNANCE.md](GOVERNANCE.md#warum-dafür-ein-patch-nötig-ist)).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Ändert sich ein Beitrag, setzen wir den Anteil dieses Kontos mit demselben Befehl neu.
