# Webseite, Logos und Grafiken

## Webseite

- Live: <https://juliancmayer.github.io/EnteUnlimited/> (Quelle `unlimited/website/index.html`, Deploy per `unlimited-pages.yml` bei jedem Push auf `main`, der den Ordner ändert).
- Aufbau: Kopf mit Entenmarsch-Logo und Cloud-Grafik; weiße Box „Worum geht es?“ (Anrede „An meine Familie, Freunde meiner Familie und die Familien meiner Freunde“, Vorstellung, Angebot); „Wie funktioniert es?“ (Ente als Grundlage, Photos/Locker/Auth mit App-Store- und Play-Store-Symbolen); Kosten mit Treppe, Rechner und Break-even-Grafik; „Mach mit“ als mailto-Link; „So meldest du dich an“ (`#anmelden`, Onboarding in 6 Schritten: App, Server mit `https://`, Konto, Code von Julian, Wiederherstellungsschlüssel, Speicher; Passwort-Tipp); Hetzner-Links (Server, Object Storage, Storage Box, Rechenzentren in der EU/Falkenstein); Kudos an Ente mit englischem Abschnitt.
- Persönlicher Ton, Ich-Form; „Ich oder einer meiner Admins sorgen dafür“. Aus „Betreiber“ wurde „ich“.
- Die zwei gelben Slogans unter dem Logo wurden wieder entfernt.
- Die Seite `https://juliancmayer.github.io/` ist eine schlichte Linkliste aller öffentlichen Projekte (separates Repo `JulianCMayer.github.io`).

## Logos und Grafiken

Alle Entwürfe liegen unter `unlimited/assets/` (SVG plus PNG-Vorschauen):

| Ordner | Inhalt |
| --- | --- |
| `assets/logo/familien-logo*.svg` | Europäisch-deutsche Familien-Ente (EU-Sterne, Fahnen), Versionen v1–v7; die Seite nutzte zuletzt diese Linie |
| `assets/logo/entenmarsch*/` | Entenmarsch-Entwürfe: vorne die IT-Ente mit Krawatte und Brille, dahinter Oma, Opa mit Stock, Kinder und Freunde; v4 enthält `generator.py` und `entenmarsch-cloud.svg` (Entenschlange vor der Cloud, aktuelles Header-Bild) |
| `assets/grafik/` | „Sichere Cloud“: Wolke mit Schloss, darin Aktenschrank „Locker“, Fotogalerie „Photos“ und Schlüssel „Auth“; Varianten A–C |
| `assets/preise/treppe-neu.png` | Break-even-Treppe der gestaffelten Preisvariante (überholt, Rechenbasis siehe `02-…`) |

Die im Betrieb verwendeten Dateien liegen in `unlimited/website/` (`logo.svg`, `entenmarsch-cloud.svg`, `sichere-cloud.svg`, Store-Badges).

## Gestaltungswünsche

Einfach, gezeichnet, simplifiziert; Logo soll auch klein funktionieren; Familienaspekt, Zero-Knowledge, kein kommerzielles Angebot; Boxen einheitlich weiß; Ente (das Unternehmen) im Fließtext kleingeschrieben.
- **Anmelden in zwei Wegen (20.12.2026):** Abschnitt `#anmelden` teilt sich in „Am Laptop im Browser“ (fotos.enten.download, Server schon eingestellt) und „Am Handy“ (7-mal tippen, `https://api.enten.download`), darunter „Für beide Wege“ (Code, 24 Wörter, Speicher) und der Passwort-Tipp. CSS-Klassen `.wege`, `.weg`.
- **Reihenfolge (20.12.2026):** „So meldest du dich an“ steht als dritter Abschnitt direkt nach „Worum geht es?“ und „Wie funktioniert es?“; danach folgen Zero-Knowledge, Versprechen, Rechnung usw.
- **Hinweiskasten „Gut zu wissen“ (20.12.2026):** Am Ende von `#anmelden` (Klasse `.achtung`): nichts kaufen, „Familie“ und „Empfehlungen“ nicht nutzen, 100 GB am Anfang, Locker-Handy „von 1000“ → Browser. Jeweils „sprich mit mir (Julian)“.
