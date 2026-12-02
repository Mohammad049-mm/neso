# Neso

**Neso** is a modern, open-source disc burning and audio CD ripping suite for Linux (based on Brasero), styled with a custom dark interface and flame-orange accents.

## Features

- **Data Projects:** Create data CDs, DVDs, and Blu-ray discs with ease.
- **Audio Projects:** Burn audio CDs from common audio formats using GStreamer.
- **Rip CD:** Extract tracks directly from audio CDs (`cdparanoia`) into **MP3**, **FLAC**, **AAC/M4A**, **OGG Vorbis**, or **WAV**.
- **Video Projects:** Create video DVDs and SVCDs.
- **Disc Copy & Image Burning:** Make 1:1 disc copies or burn/create ISO, CUE, and TOC disc images.
- **Built-in User Manual:** Full user documentation available directly via **Help → Contents (`F1`)** (German & English).

## Installation via Flatpak

Download the `.flatpak` bundle from the [Releases](https://github.com/Mohammad049-mm/neso/releases) page and install it locally:

```bash
flatpak install --user neso.flatpak
flatpak run org.neso.Neso
```

*(Note: If you installed the earlier `v1.0` release bundle, run it with `flatpak run io.github.Neso`.)*

## Build & Run from Source (No System Install Required)

Clone the repository and use the included launcher script `./run.sh`, which automatically builds the project, compiles GSettings schemas, sets up desktop/icon integration, and launches Neso:

```bash
git clone https://github.com
cd neso
./run.sh
```
