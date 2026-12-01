# Neso

An open-source disc burning software project for Linux (based on Brasero).

## Features
- **Data Projects:** Create data CDs and DVDs with ease.
- **Audio Projects:** Burn audio CDs from common audio formats using GStreamer.
- **Video Projects:** Create video DVDs and SVCDs.
- **Disc Copy:** Make 1:1 copies of existing CDs and DVDs.
- **Image Burning:** Burn ISO, CUE, and TOC disc images directly to media.

## Installation via Flatpak (Recommended)

Download `neso.flatpak` from the [Releases](../../releases) page and install it on any Linux PC without needing extra dependencies:

```bash
flatpak install --user neso.flatpak
flatpak run io.github.neso.Neso
```

## Building Flatpak Locally

```bash
flatpak-builder --force-clean --repo=flatpak-repo flatpak-build io.github.neso.Neso.yml
flatpak build-bundle flatpak-repo neso.flatpak io.github.neso.Neso
```

## Building from Source (Fedora)

```bash
sudo dnf builddep brasero
sudo dnf install gsound-devel
meson setup build --prefix=/usr
ninja -C build
sudo ninja -C build install
```

## License
This project is licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).  
Based on Brasero (Copyright © 2005–2010 Philippe Rouquier).  
Copyright © 2026 Neso Project.
