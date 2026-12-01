# Neso

An open-source disc burning software project for Linux (based on Brasero).

## Features
- **Data Projects:** Create data CDs and DVDs with ease.
- **Audio Projects:** Burn audio CDs from common audio formats using GStreamer.
- **Video Projects:** Create video DVDs and SVCDs.
- **Disc Copy:** Make 1:1 copies of existing CDs and DVDs.
- **Image Burning:** Burn ISO, CUE, and TOC disc images directly to media.

## Building & Installation (Fedora)

### 1. Install Dependencies
```bash
sudo dnf builddep brasero
sudo dnf install gsound-devel
```

### 2. Compile & Install
```bash
meson setup build --prefix=/usr
ninja -C build
sudo ninja -C build install
sudo gtk-update-icon-cache -f /usr/share/icons/hicolor/
sudo update-desktop-database /usr/share/applications/
```

### 3. Run
```bash
neso
```

## License
This project is licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).  
Based on Brasero (Copyright © 2005–2010 Philippe Rouquier).  
Copyright © 2026 Neso Project.
