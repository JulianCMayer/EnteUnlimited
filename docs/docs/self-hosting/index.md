---
title: Quickstart - Self-hosting
description: Getting started with self-hosting Ente
---

# Quickstart

If you're looking to spin up Ente on your server, you are in the right place!

Our entire source code, [including the server](https://ente.com/blog/open-sourcing-our-server/) is open source. This is the same code we use on production.

For a quick preview, make sure your system meets the requirements mentioned below. After trying the preview, you can explore other ways of self-hosting Ente on your server as described in the documentation.

## Requirements

- A system with at least 1 GB of RAM and 1 CPU core
- [Docker Compose](https://docs.docker.com/compose/)

> For more details, check out the [requirements page](/self-hosting/installation/requirements).

## Set up the server

Run this command on your terminal to setup Ente.

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/ente/ente/main/server/quickstart.sh)"
```

This creates a directory `my-ente` in the current working directory, prompts to start the cluster with needed containers after pulling the images required to run Ente.

> [!NOTE]
>
> Make sure to modify the default values in `compose.yaml` and `museum.yaml` if you wish to change endpoints, bucket configuration or server configuration.

## Try the web apps

Open Ente Photos web app at `http://<machine-ip>:3000` (or `http://localhost:3000` if using on same local machine). Select **Don't have an account?** to create a new user.

Follow the prompts to sign up.

Public album links are served by the separate Albums app at `http://<machine-ip>:3002` (or `http://localhost:3002` on the same machine).

<div style="display: flex; gap: 10px;">
  <img alt="Onboarding screen" src="/onboarding.png" style="width: 50%; height: auto;">
  <img alt="Sign up page" src="/sign-up.png" style="width: 50%; height: auto;">
</div>

Enter the verification code by checking the cluster logs using `sudo docker compose logs`.

![Verification Code](/otp.png)

Upload a picture via the web user interface.

Alternatively, if using Ente Auth, get started by adding an account (assuming you are running Ente Auth at `http://<machine-ip>:3003` or `http://localhost:3003`).

## Try the mobile app

You can install Ente Photos from [here](/photos/faq/installing) and Ente Auth from [here](/auth/faq/installing).

Connect to your server from [mobile apps](/self-hosting/installation/post-install/#step-6-configure-apps-to-use-your-server).

## What next?

You may wish to install using a different way for your needs. Check the "Installation" section for information regarding that.

You can import your pictures from Google Takeout or from other services to Ente Photos. For more information, check out our [migration guide](/photos/migration/) for more information.

You can import your codes from other authenticator providers to Ente Auth. Check out our [migration guide](/auth/migration/) for more information.

## Kostenteilung: 2 € = 100 GB {#kostenteilung}

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Der Betreiber garantiert: **2 € im Monat = 100 GB Speicher**, egal wie viele mitmachen. Wir teilen die Betriebskosten über die Beiträge der Mitglieder. Es gibt keinen Gewinn.

### Das Prinzip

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

### Die Kosten

Grundlage ist die Kostenrechnung unseres Servers (brutto, inklusive Steuern):

| Speicher | Kosten pro Monat |
| -------- | ---------------- |
| 1 TB | ca. 20,97 € |
| jedes weitere TB | ca. 7,74 € dazu |

Die Fixkosten (Server mit Sicherung 8,44 €, Datenbank-Sicherung 3,81 €, Domain 1,00 €) betragen ca. 13 € im Monat.

### Wie sich die Kosten verteilen

- Jedes zusätzlich vergebene TB kostet ca. 7,74 € und bringt bei 100 GB pro 2 € rund 20 € Beitrag ein. Es trägt sich selbst und zahlt gut 12 € an die Fixkosten.
- Erst ab ca. **1,44 TB vergebenem Speicher** (rund 28,71 € Beiträge im Monat, bei zwei gemieteten TB) entsteht ein Überschuss. Darunter gibt es eine Unterdeckung.
- Kommt weniger zusammen, legt der Betreiber drauf (im schlimmsten Fall etwa 21 € im Monat).
- Anfangs müssen wir eine kritische Masse erreichen, denn Speicher kann nur in ganzen Terabytes gemietet werden (sprungfixe Kosten). Bei genau 1 TB reichen selbst voll vergebene 20 € Beitrag nicht für die 20,97 € Kosten. Erst ab dem zweiten TB (Kosten 28,71 €) und rund 1,44 TB vergebenem Speicher entsteht ein Überschuss. Eine Grafik dazu und einen frei einstellbaren Rechner gibt es auf der Community-Seite.
- **Offene Frage:** Was mit einem möglichen Überschuss passiert, ist noch nicht entschieden. Vorschlag: Spende an ente. Alternativen: Auszahlung an die Mitglieder oder niedrigere Kosten pro 100 GB für alle. Beim Betreiber bleibt nichts hängen.
- Bei sehr vielen Mitgliedern kann ein größerer Server nötig werden, das kostet ein paar Euro mehr.

Die Werte sind gerundet und gelten für den Stand der Kostenrechnung. Ändern sich die Serverpreise, passen wir die Rechnung an.

### Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir die Grenze entsprechend dem Beitrag für jedes Konto auf dem Server selbst. Das geht mit dem [Ente CLI](/cli/admin#change-a-free-subscription) als Admin:

```sh
ente admin user update-subscription alice@example.com --storage 100GB --account home-server
```

- `--storage` ist der Speicheranteil des Mitglieds, also 50 GB × Monatsbeitrag in Euro (bei 2 € sind es 100 GB, bei 4 € `--storage 200GB`, bei 10 € `--storage 500GB`).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Ändert sich ein Beitrag, setzen wir den Anteil dieses Kontos mit demselben Befehl neu.

## If I self-host Ente, do I still pay a subscription? {#self-host-subscription}

Self-hosting is free. You don't need an Ente subscription. You pay only for your own server and storage. To give accounts on your server more storage, use the Ente CLI. See [Change a free subscription](/cli/admin#change-a-free-subscription).

## Queries?

If you need support, please ask on our community [Discord](https://ente.com/discord) or start a discussion on [GitHub](https://github.com/ente/ente/discussions/).
