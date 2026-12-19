# Neso

**Neso** is a modern, open-source disc burning, audio CD ripping, and cover design suite for Linux built with **Rust, GTK 4, and Libadwaita**, styled with a custom dark interface and flame-orange accents.

## Features

- **Data Projects & ISO Creation:** Create data CDs, DVDs, and Blu-ray discs or save files and entire folders directly as a custom-labeled `.iso` image (Joliet & Rock Ridge).
- **Audio Projects:** Burn audio CDs from common audio formats using GStreamer, complete with playlist export/import (`.m3u`), drag-and-drop track reordering, and built-in audio preview.
- **Rip CD:** Extract tracks directly from audio CDs (`cdparanoia`) into **FLAC**, **MP3**, **Opus**, **AAC/M4A**, **OGG Vorbis**, or **WAV**.
- **Video Projects:** Create video DVDs and SVCDs.
- **Disc Copy & Image Burning:** Make 1:1 disc copies or burn/create ISO, CUE, and TOC disc images.
- **Cover Designer (Booklet, Inlay & Disc Label):** Design front booklets (120×120 mm), back inlays with rotated spine text (150×118 mm), and circular CD labels (Ø 116 mm). Includes interactive drag-and-drop positioning, curved disc text, automatic 2-column tracklists for long albums, built-in color presets, one-click track import from Audio CD projects, crop marks, and combined DIN A4 printing / PDF export.
- **Native Wayland & Localization Support:** Integrates cleanly with modern Wayland desktops (GNOME 47+).

## Installation via Flatpak

1. Download the `.flatpak` bundle (e.g., `Neso-x86_64.flatpak`) from the [Releases](https://github.com) page.
2. Make sure Flathub is configured (for the required GNOME runtime) and install the bundle locally:

```bash
flatpak install --user ./Neso-x86_64.flatpak
flatpak run org.neso.Neso
```

## Build & Run from Source

Make sure you have Rust (`cargo`), GTK 4, Libadwaita, and PangoCairo development libraries installed, then clone and run the project:

```bash
git clone https://github.com/Mohammad049-mm/neso.git
cd neso
cargo run --release
```

### Building the Flatpak Bundle Locally

To build the Flatpak package yourself from the included manifest (`org.neso.Neso.yml`):

```bash
flatpak-builder --user --repo=repo --force-clean build-dir org.neso.Neso.yml
flatpak build-bundle repo Neso-x86_64.flatpak org.neso.Neso
flatpak install --user ./Neso-x86_64.flatpak
```

## License

Neso is licensed under the **GNU General Public License v2.0 (GPL-2.0)** — see the [COPYING](COPYING) file for details.
