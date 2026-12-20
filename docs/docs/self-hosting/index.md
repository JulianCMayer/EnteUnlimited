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

## Kostenteilung: Speicher nach Beitrag {#kostenteilung}

Bei unserer Community-Instanz zahlt niemand ein Abo bei Ente. Stattdessen teilen wir **alle Betriebskosten** über die Beiträge der Mitglieder und verteilen den **gesamten verfügbaren Speicher nach Beitrag**. Es gibt keinen Gewinn: Jeder Euro bringt gleich viel Speicher, wer mehr beiträgt, bekommt entsprechend mehr.

### Das Prinzip

Jedes Mitglied wählt eine Stufe: **2 €, 5 € oder 10 € im Monat**. Bezahlt werden kann gern jährlich (24 €, 60 € oder 120 € auf einmal).

- **Speicher pro Euro** = gemieteter Speicher ÷ Summe aller monatlichen Beiträge
- **Speicher pro Mitglied** = Speicher pro Euro × eigener Monatsbeitrag

Jeder weitere Euro hilft allen:

- Mit mehr Beiträgen können wir mehr Speicher mieten, oder es bleibt ein größerer Puffer.
- Wird der Speicher auf das nächste Terabyte erweitert, bekommt jeder mehr Speicher.

### Die Kosten

Grundlage ist die Kostenrechnung unseres Servers (brutto, inklusive Steuern):

| Speicher | Kosten pro Monat |
| -------- | ---------------- |
| 1 TB | ca. 20,97 € |
| jedes weitere TB | ca. 7,74 € dazu |

Daraus ergibt sich zum Beispiel für 3 TB: 20,97 € + 2 × 7,74 € = ca. 36,45 € im Monat, also ca. **437 € im Jahr**.

### Unser Ziel: 20 Mitglieder zu je 2 € im Monat

20 × 2 € = 40 € im Monat, also 480 € im Jahr (24 € pro Mitglied). Das deckt die Serverkosten für 2 TB (ca. 345 € im Jahr) und lässt einen Puffer. Je mehr Beiträge zusammenkommen, desto mehr Speicher können wir mieten.

### Beispielrechnung: 22 Mitglieder zahlen alle 2 €, 3 TB

- Beiträge: 22 × 2 € = 44 € im Monat (528 € im Jahr)
- Kosten: ca. 36,45 € im Monat, der Rest ist Puffer
- Speicher pro Euro: 3.000 GB ÷ 44 € = ca. **68 GB pro Euro**

| Beitrag | Pro Jahr | Speicher |
| ------- | -------- | -------- |
| 2 € im Monat | 24 € | ca. 136 GB |
| 5 € im Monat | 60 € | ca. 341 GB |
| 10 € im Monat | 120 € | ca. 682 GB |

### Gemischtes Beispiel: 7 TB

16 Mitglieder zahlen 2 €, 4 zahlen 5 € und 2 zahlen 10 €. Zusammen sind das 72 € im Monat. Dafür können wir 7 TB mieten (20,97 € + 6 × 7,74 € = ca. 67,41 € im Monat).

- Speicher pro Euro: 7.000 GB ÷ 72 € = ca. **97 GB pro Euro**
- 2 €: ca. 194 GB, 5 €: ca. 486 GB, 10 €: ca. 972 GB

Die Werte sind gerundet und gelten für den Stand der Kostenrechnung. Ändern sich die Serverpreise, ändern sich auch die Beiträge.

### Speichergrenze pro Nutzer in Ente festlegen

Damit niemand mehr als seinen Anteil belegt, setzen wir die Grenze entsprechend dem Beitrag für jedes Konto auf dem Server selbst. Das geht mit dem [Ente CLI](/cli/admin#change-a-free-subscription) als Admin:

```sh
ente admin user update-subscription alice@example.com --storage 136GB --account home-server
```

- `--storage` ist der Speicheranteil des Mitglieds, also Speicher pro Euro × Monatsbeitrag (im Beispiel 68 GB × 2 € ≈ 136 GB; bei 5 € wären es `--storage 341GB`).
- Mit `--expires 2027-12-31` kann zusätzlich ein Ablaufdatum gesetzt werden, zum Beispiel passend zum Beitragsjahr. Ohne diese Angabe bleibt der bisherige Wert.
- Wer sein Limit erreicht hat, kann nichts mehr hochladen, bis Platz frei wird. So kann kein Konto über seine Grenze hinausgehen.

Ändern sich die Beiträge oder der Speicher, rechnen wir den Wert pro Euro neu aus und setzen den Anteil für **alle** Konten mit demselben Befehl neu. Bei einem Sprung auf das nächste Terabyte bekommen so alle automatisch mehr Speicher.

## If I self-host Ente, do I still pay a subscription? {#self-host-subscription}

Self-hosting is free. You don't need an Ente subscription. You pay only for your own server and storage. To give accounts on your server more storage, use the Ente CLI. See [Change a free subscription](/cli/admin#change-a-free-subscription).

## Queries?

If you need support, please ask on our community [Discord](https://ente.com/discord) or start a discussion on [GitHub](https://github.com/ente/ente/discussions/).
