# App-Icon ente-locker-sync

Eigener Entwurf (Entwurf „A – Ordner“), kein Bezug zum Ente- oder Ente-Locker-Logo.

## Motiv

Ein grünes Feld mit runden Ecken. Darauf ein weißer Ordner mit hellgelbem
Reiter, in dem zwei Pfeile einen Kreis bilden (Abgleich). Das farbige Feld sorgt
dafür, dass das Icon auf hellen und dunklen Leisten gleich gut sichtbar ist.
Bei 16 px sind die Pfeile nur angedeutet, Feld und Ordner bleiben erkennbar.

## Farben

| Teil              | Farbe     |
|-------------------|-----------|
| Feld, Pfeile      | `#1F8A70` |
| Ordner (vorn)     | `#FFFFFF` |
| Ordner-Reiter     | `#F6D58E` |

## Dateien

- `icon.svg` – Quelle (viewBox 128 × 128)
- `icon-16.png` … `icon-512.png` – 16, 32, 48, 64, 128, 256, 512 px, transparenter Rand

## So wurden die PNGs erzeugt

Auf dem Rechner gab es weder `rsvg-convert`, Inkscape noch ImageMagick. Deshalb:

1. `icon.svg` mit Google Chrome headless in 1024 × 1024 px gerendert
   (HTML-Seite mit `<img src="icon.svg" width="1024">`,
   `google-chrome --headless=new --default-background-color=00000000 --window-size=1024,1024 --screenshot=big.png seite.html`).
2. Mit Python/Pillow (`Image.resize(..., Image.LANCZOS)`) auf jede Größe
   verkleinert und als `icon-<n>.png` gespeichert.

Wer `rsvg-convert` hat, kann stattdessen direkt
`rsvg-convert -w <n> -h <n> icon.svg -o icon-<n>.png` nehmen.

## Offen

- Ob die 16-px-Fassung reicht oder eine eigene, vereinfachte Variante bekommt
  (z. B. nur Ordner mit einem dicken Pfeil), ist noch nicht entschieden.
- Noch nicht eingebaut: Fenster-Icon (`ViewportBuilder::with_icon`, z. B. mit
  `icon-256.png`), `.desktop`-Eintrag, Installationspaket (siehe `RELEASE-PLAN.md`).
