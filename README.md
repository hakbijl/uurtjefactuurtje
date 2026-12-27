# Uurtje Factuurtje

[![build](https://github.com/hakbijl/uurtjefactuurtje/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/hakbijl/uurtjefactuurtje/actions/workflows/windows.yml)
[![coverage](https://github.com/hakbijl/uurtjefactuurtje/raw/badges/coverage.svg)](https://github.com/hakbijl/uurtjefactuurtje/actions/workflows/coverage.yml)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/hakbijl)

Eenvoudig factuurprogramma voor één Nederlandse ondernemer met de kleineondernemersregeling (KOR). Maak facturen en sla ze op als pdf, houd betalingen en kosten bij en zie je jaaromzet naast de KOR-grens.

Website: [hakbijl.github.io/uurtjefactuurtje](https://hakbijl.github.io/uurtjefactuurtje/)

## Schermen

Alle gegevens in deze afbeeldingen zijn verzonnen.

![Facturenlijst met jaaromzet en KOR-grens](docs/screenshots/facturen.png)

![Factuur opstellen](docs/screenshots/factuur.png)

![Factuur als pdf](docs/screenshots/pdf.png)

![Resultaat per jaar](docs/screenshots/resultaat.png)

## Installeren

Download het installatiebestand bij [Releases](https://github.com/hakbijl/uurtjefactuurtje/releases/latest) en start het. Voor Windows 10 en 11.

## Gegevens

Alles staat in één bestand op je eigen pc; het pad staat in Instellingen. Het programma maakt geen verbinding met internet.

Kom je van Moneybird? Neem je klanten, facturen en kosten over via Instellingen › Overnemen uit Moneybird.

## Ontwikkelen

Nodig: Rust (stable) en Bun.

```sh
bun install
bun run tauri dev        # app starten
cargo test --workspace   # tests
bun run tauri build      # installatiebestand
```

- `kern/`: rekenen, regels, opslag en pdf (Rust)
- `src-tauri/`: Tauri-schil
- `src/`: interface (TypeScript, zonder framework)

## Licentie

MIT. Lettertypen Inter en Geist: SIL Open Font License (`kern/fonts/`).
