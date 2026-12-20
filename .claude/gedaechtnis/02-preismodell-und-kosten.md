# Preismodell und Kosten

Maßgebliche Quelle mit allen Tabellen: [`unlimited/KOSTENTEILUNG.md`](../../unlimited/KOSTENTEILUNG.md). Hier die Kurzfassung. Preise brutto (19 % MwSt), Stand 20.12.2026; ändern sich Hetzner-/Cloudflare-Preise, wird nachgerechnet.

## Prinzip

1. **Grundbeitrag 1 € pro Mitglied und Monat** (Server, Datenbank-Backup, Domain; Fixkosten ≈ 12,65 €).
2. **Speicherbeitrag: 1 € = 100 GB** (10 € pro TB), gemeinsam für Photos und Locker. Jeder volle Euro geht.
3. Wer 1 TB will, zahlt 10 € (+1 € Grundbeitrag). Wer weniger braucht, zahlt anteilig weniger.
4. Sprungfixe Kosten (Storage-Box-Stufen, größerer Server) trägt Julian.

Beispiele: 100 GB = 2 €/Monat (24 €/Jahr), 200 GB = 3 €, 500 GB = 6 €, 1000 GB = 11 € (132 €/Jahr). Zahlung gern jährlich.

Warum 10 €/TB: Die Beitragsgerade geht ungefähr mittig durch die Kostentreppe (Ausgleichsgerade 1–20 TB, Steigung ≈ 10,0–10,3 €/TB). Einzelposten: Object Storage ≈ 7,74 €/TB, Foto-Sicherung ≈ 2,4 €/TB.

## Fixkosten pro Monat

| Posten | Kosten |
| --- | --- |
| Server CX23 mit Hetzner-Backups | 8,44 € |
| Storage Box BX11 (1 TB, Datenbank- und erste Foto-Sicherung) | 3,81 € |
| Domain enten.download | ≈ 0,40 € |
| **Summe** | **≈ 12,65 €** |

## Variable Kosten

- **Hetzner Object Storage** rechnet nach **tatsächlicher Belegung** (stundenweise, 100-MB-Schritte): erstes TB 7,72 €, jedes weitere TB +7,74 €. Eine vergebene, aber unbelegte Quota kostet nichts. Max. 100 TB und 50 Mio. Objekte je Bucket, kein einstellbares Budget-Limit.
- **Storage Box** in festen Stufen: BX11 (1 TB) 3,81 €, BX21 (5 TB) 12,97 €, BX31 (10 TB) 24,75 €, BX41 (20 TB) 48,31 €.
- **Server später** (nicht eingeplant, Schätzung): >25 Mitglieder ≈ 20 €/Monat, >75 ≈ 40 €/Monat.

## Break-even

- Beiträge decken die Kosten bei voller Vergabe etwa ab **~1,5 TB vergebenem Speicher (≈ 29 € Beiträge)**, mit Grundbeitrag je nach Mischung bei **16–25 Mitgliedern**.
- Die „Treppe in Zahlen“ (in KOSTENTEILUNG.md und auf der Webseite) zeigt je TB-Stufe Kosten, Beiträge und Saldo bei **halb voller** und **voller** Belegung. Beispiel 2 TB voll: Kosten 24,62 €, Beiträge 20 €, Fehlbetrag 4,62 €.
- Rechenbeispiele: Start (5 Mitglieder, 1200 GB) −20,27 €/Monat; 10 Mitglieder −11,75 €; 20 Mitglieder −5,75 €; 25 Mitglieder +7,01 €.
- Schlimmster Fall (kaum Mitglieder): Julian legt etwa 18–21 €/Monat drauf (≈ 250 €/Jahr).

## Offene Frage Überschuss

Siehe `01-ziel-und-entscheidungen.md`. Früher stand im „Versprechen“ eine Rückerstattung pro Beitragseuro (Beispiel: 24 €/Jahr bei 10 Cent Überschuss pro Euro = 2,40 € zurück), dann Spende an Ente, aktuell als offene Frage formuliert.

## Webseiten-Rechner

Frei einstellbar: Anzahl Personen je Beitragsstufe, Grafik mit Kostentreppe (Rot = Unterdeckung, Grün = Überschuss). Standardstart: 3× 2 €, 1× 4 €, 1× 6 €. Alle Regler gehen bis 20 Personen, Gesamtlimit 25 Mitglieder, fester Server 8,44 €.
