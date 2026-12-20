# Ziel und Entscheidungen

## Ziel

Ein eigener, selbst betriebener **Ente-Server** (Ende-zu-Ende-verschlüsselte Fotos „Photos“, Dokumente „Locker“, Authenticator „Auth“) für **Familie, Freunde der Familie und Freunde von Freunden**. Kein kommerzielles Angebot, sondern **private Kostenteilung** in einer kleinen Community. Betrieben von Julian (IT-Berater) mit Unterstützung von Admins (ein befreundeter IT-Berater aus dem Studium, Patenonkel der Tochter, soll mitmachen). Motiv: Sorge um Hackerangriffe und Phishing; Daten, Bilder und die Authenticator-App sicher ablegen können. Ton auf der Webseite: persönlich, kein Marketing-Sprech.

Ursprünglich: „eigener Server mit Docker als Backend für Ente“.

## Entscheidungen (Stand 20.12.2026)

| Thema | Entscheidung |
| --- | --- |
| Basis | Repo `JulianCMayer/EnteUnlimited` ist ein Fork von `ente-io/ente`. Ente-Code bleibt unverändert, Eigenes liegt in `unlimited/`. |
| Domain | `enten.download`, gekauft bei **Cloudflare** (4,18 $ im 1. Jahr, danach 5,18 $/Jahr, Auto-Renew an). DNS-Einträge später auf **„DNS only“** (graue Wolke), sonst 100-MB-Upload-Grenze. |
| Hosting | **Hetzner**: Cloud-Server **CX23** (2 vCPU, 4 GB RAM, Nürnberg `nbg1`), **Object Storage** für die Fotos, **Storage Box BX11** für Backups. Kein MinIO (zu teuer, siehe Kosten). |
| Preismodell | **1 € Grundbeitrag** pro Mitglied und Monat plus **1 € = 100 GB** Speicher (10 € pro TB). Siehe `02-preismodell-und-kosten.md`. |
| Mitgliederlimit | **Höchstens 25 Mitglieder**, vorerst und generell. Beim 25. Konto Registrierung schließen (`ENTE_INTERNAL_DISABLE_REGISTRATION=true`). Anhebung nur gemeinsam. |
| Risiko | Das Risiko von Unter-/Überdeckung trägt Julian als Betreiber. Hetzner hat kein Budget-Limit, die Grenze setzen die Ente-Quotas (Summe der Quotas = höchster möglicher Preis). Regel: vergebener Speicher = bezahlte Beiträge. |
| Überschuss | **Offene Frage.** Vorschlag: Spende an „ente“ (klein geschrieben). Alternativen: Auszahlung an Mitglieder oder Preissenkung. Erst mal erwartet niemand einen Überschuss. |
| Quota | Gemeinsames Kontingent für Photos **und** Locker, keine getrennten Grenzen. Dafür ein kleiner Server-Patch (`unlimited/patches/server/0001-locker-teilt-kontingent.patch`), der nur beim Bauen angewendet wird. |
| Speicher-Setzen | Per Admin-Skript `unlimited/scripts/set-quota.sh <email> <euro>` über die Ente-CLI. |
| Upstream | Nächtlicher Sync von `ente-io/ente` `main` per GitHub Action (`unlimited-upstream-sync.yml`) mit Secret `UPSTREAM_SYNC_TOKEN`. |
| Ente-Workflows | Alle ~26 selbst startenden Ente-Workflows sind deaktiviert; nur `unlimited-*`-Workflows laufen. Der Sync deaktiviert neue automatisch. |
| Dependabot | PRs würden Ente-Dateien ändern und werden geschlossen, nie gemerged. |
| Zugang zum Server | Ersteinrichtung vom Laptop **T14s** (Linux, Remote-Sitzung) mit SSH-Schlüssel und `hcloud`. Laufender Betrieb über **GitHub Actions** (feste `workflow_dispatch`-Abläufe, SSH-Schlüssel als Repo-Secret). Keine Geheimnisse im Chat. |
| Server-Typ | CX23 reicht für ≤25 Mitglieder (Fotos laufen direkt zum Object Storage, Rechenarbeit machen die Geräte). CPX02 nicht (nur 1 GB RAM). Cost-Optimized ist von Hetzner auch für Produktion erlaubt. |
| Namensgebung Web | Auf der Seite „Julian C. Mayer“ (Zweitname mit C, weil es viele mit dem Namen gibt). Mail-Knopf öffnet `mailto:` an juliancmayer@gmail.com. |
| Kudos an Ente | Webseite verlinkt Ente, spricht Dank aus, hat einen kurzen englischen Abschnitt und lädt Ente zur Zusammenarbeit ein (gern auch mit eigenem Angebot, dann müssten wir nicht selbst betreiben). |
| Kein Mailversand (SMTP) | Bewusst **kein** automatischer Mailversand (20.12.2026). Bestätigungscodes stehen nur im Server-Log; Julian holt sie und gibt sie selbst per Signal, WhatsApp oder Mail weiter. So entscheidet er bei jeder Registrierung, wer reinkommt. Ablauf: `11-neues-mitglied.md`. |
| Registrierung offen, Code als Einlass | Registrierung bleibt offen (20.12.2026). Ein Konto entsteht erst nach richtig eingegebenem Bestätigungscode (`server/pkg/controller/user/userauth.go`, `onVerificationSuccess`), und den gibt nur Julian weiter, nie an unbekannte Adressen. Konten für andere anlegen geht nicht (Schlüssel entstehen auf dem Gerät des Mitglieds). Harte Sperre `ENTE_INTERNAL_DISABLE_REGISTRATION=true` erst beim 25. Konto oder bei vielen fremden Anfragen; sie kennt keine Ausnahmen für einzelne Adressen. |
| Signal-Satz | „Ich möchte Fotos und Daten sicher, privat und günstig speichern. Das geht nur gemeinsam. Machst du mit?“ (plus Link, Alternative: „…und das möglichst günstig. Das klappt nur als Gemeinschaft. Machst du mit?“) |

## Verworfene oder überholte Varianten

- MinIO auf Hetzner-Volume (≈58 €/Monat bei 1 TB): zu teuer, Hetzner Object Storage ist ≈ 17 € bei 1 TB.
- Preis „2 € = 100 GB“, Stufen 2/4/6/8/10 €, gestaffelte Mengen (250/500/1000 GB): geprüft, wegen Treppe/Risiko verworfen. Aktuell gilt 1 € = 100 GB.
- Preis pro Nutzer geteilt durch Anzahl: ersetzt durch „Speicher pro gezahltem Euro“.
- Temporäre SSH-Schlüssel pro Sitzung: verworfen (Henne-Ei-Problem), stattdessen dauerhafter Schlüssel als Secret mit GitHub-Actions-Abläufen.
- Direkter SSH-Zugang aus Cloud-Sitzungen: nicht empfohlen (Netzwerk, Schlüssel im flüchtigen Container, Geheimnisse im Chat).
- Zusätzlich: Eigene Ente-Apps zu bauen, um das Locker-Limit (~1000 Dateien) zu heben: nicht geplant. Nachtrag 20.12.2026: Die Locker-Web-App übernimmt die Server-Grenze; die Locker-Handy-App bleibt bei fest eingebauten 1000 Dateien.
- **App-Menüs für ente-Kunden (20.12.2026):** Abo/Kaufen, „Familie“ und „Empfehlungen“ sollen Mitglieder nicht nutzen, sondern sich an Julian wenden. „Familie“ funktioniert auf unserem Server zwar (alle Konten gelten als bezahlt), teilt aber den Speicher des Einladenden. Hinweiskasten auf der Infoseite, Antworten im Skill `neues-mitglied`.
