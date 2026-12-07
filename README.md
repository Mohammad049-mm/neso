# Neso

**Neso** is a modern, open-source disc burning and audio CD ripping suite for Linux (based on Brasero), styled with a custom dark interface and flame-orange accents.

## Features

- **Data Projects:** Create data CDs, DVDs, and Blu-ray discs with ease.
- **Audio Projects:** Burn audio CDs from common audio formats using GStreamer.
- **Rip CD:** Extract tracks directly from audio CDs (`cdparanoia`) into **MP3**, **FLAC**, **AAC/M4A**, **OGG Vorbis**, or **WAV**.
- **Video Projects:** Create video DVDs and SVCDs.
- **Disc Copy & Image Burning:** Make 1:1 disc copies or burn/create ISO, CUE, and TOC disc images.
- **Native Localization & Wayland Integration:** Automatically adapts to your system language and integrates cleanly with Wayland desktops.

## Installation via Flatpak

1. Download the `.flatpak` bundle (e.g., `Neso-x86_64.flatpak`) from the [Releases](https://github.com/Mohammad049-mm/neso/releases) page.
2. Make sure Flathub is configured (for the required GNOME runtime) and install the bundle locally:

```bash
flatpak remote-add --user --if-not-exists flathub https://flathub.org
flatpak install --user ./Neso-x86_64.flatpak
flatpak run org.neso.Neso
```

*(Note: If you installed an earlier `v1.0` release bundle, run it with `flatpak run io.github.Neso`.)*

## Build & Run from Source

Clone the repository and use the included launcher script `./run.sh`, which automatically builds the project, compiles GSettings schemas, sets up desktop/icon integration, and launches Neso:

```bash
git clone https://github.com/Mohammad049-mm/neso.git
cd neso
./run.sh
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
