# Kostenteilung: nach belegtem Speicher

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Wir teilen uns Server und Speicher und **verteilen die echten Kosten nach belegtem Speicher**. Es gibt keinen Gewinn.

## Das Prinzip

> **Limit: höchstens 25 Mitglieder.** Vorerst nehmen wir nicht mehr als 25 Personen (Konten) auf.

1. Die echten Hetzner-Rechnungen (Server, Object Storage, Storage Box) und die Domain werden vollständig auf die Konten verteilt.
2. **Nur der belegte Speicher zählt**, es gibt keinen Grundbeitrag je Konto.
3. Abgerechnet wird jeden Monat rückwirkend. Überweisen kannst du monatlich oder mehrere Monate zusammen.
4. Sprungfixe Kosten werden mitgeteilt, jeder nach seinem Anteil.

Dein Anteil = Kosten × dein belegter Speicher ÷ belegter Speicher aller Konten.

## Die Kosten

Brutto, inklusive Steuern, Stand 20.12.2026. Quellen sind die Hetzner-Preisseiten für Object Storage und [Storage Box](https://www.hetzner.com/storage/storage-box) und Cloudflare für die Domain.

| Posten | Kosten pro Monat |
| ------ | ---------------- |
| Server CX23 mit Sicherung | 8,44 € |
| Domain enten.download (5,18 $ pro Jahr) | ca. 0,40 € |
| Object Storage, erstes TB | 7,72 € |
| Object Storage, jedes weitere TB (nach tatsächlicher Belegung) | + 7,74 € |
| Storage Box BX11 (bis 1 TB) | 3,81 € |
| Storage Box BX21 (bis 5 TB) | 12,97 € |

## Gesamtkosten je Größe

Volle Belegung der jeweiligen Größe:

| Speicher | Kosten pro Monat | je 100 GB |
| -------- | ---------------- | --------- |
| 1 TB | 20,37 € | 2,04 € |
| 2 TB | 37,27 € | 1,86 € |
| 3 TB | 45,01 € | 1,50 € |
| 4 TB | 52,75 € | 1,32 € |
| 5 TB | 60,49 € | 1,21 € |

**Beispiel:** Fünf Mitglieder belegen zusammen 1 TB, eines davon 200 GB. Es zahlt 20,37 € × 0,2 = 4,07 € im Monat.

Einen Rechner gibt es auf der Infoseite unter [„Mitmachen“](https://juliancmayer.github.io/EnteUnlimited/mitmachen.html#rechner).

## Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir für jedes Konto auf dem Server eine Obergrenze. Sie bestimmt nicht den Preis, bezahlt wird nach Belegung. Dafür gibt es das Skript `scripts/set-quota.sh`. Es nimmt eine Zahl und rechnet sie in Speicher um (1 = 100 GB) und ruft das [Ente CLI](../docs/docs/cli/admin.md#change-a-free-subscription) als Admin auf:

```sh
scripts/set-quota.sh alice@example.com 2      # 200 GB
scripts/set-quota.sh bob@example.com 10        # 1000 GB
```

Das entspricht diesem CLI-Befehl:

```sh
ente admin user update-subscription alice@example.com --storage 200GB --account home-server
```

- Die Obergrenze ist 100 GB mal die angegebene Zahl.
- **Das Kontingent gilt gemeinsam für Photos und Locker.** Es gibt keine getrennten Grenzen pro App. Damit das bei Locker wirklich so ist, bauen wir den Server mit einem kleinen Patch (siehe [GOVERNANCE.md](GOVERNANCE.md#warum-dafür-ein-patch-nötig-ist)).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Braucht jemand mehr oder weniger, setzen wir die Grenze mit demselben Befehl neu.

## Obergrenze und Sicherung der Fotos

- **Obergrenze der Kosten:** Hetzner hat kein einstellbares Budget-Limit und keine eigene Quota pro Bucket (nur feste Grenzen von 100 TB und 50 Mio. Objekten je Bucket). Die Grenze setzen wir in Ente: Jedes Konto bekommt seine Quota (siehe oben), mehr kann es nicht hochladen. Die Summe aller Quotas ist damit die höchste mögliche Belegung und damit der höchste mögliche Preis. Wer Quotas vergibt, begrenzt damit die Kosten.
- **Größe der Sicherung:** Die Sicherung ist so groß wie die **tatsächliche Belegung**, nicht wie die Quota. Die Storage-Box-Stufe richtet sich nach der Belegung plus etwas Luft für Snapshots.
- **Versionen:** Die Sicherung der Fotos überschreibt nichts. Siehe [server/README.md](server/README.md#sicherung-der-fotos).
