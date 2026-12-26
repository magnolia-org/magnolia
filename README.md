> [!NOTE]
> Upcoming redesign and feature update for Magnolia. Might not be stable on all platforms.
<div align="center">
  <img src="src/media/magnolia.png" alt="Magnolia Logo" height="110"/>
  <p>
  <h1>Magnolia</h1>
  <p><strong>A beautiful, fast, feature-rich torrent streaming client</strong></p>
  <p><img height=800 alt="Magnolia's home page" src="https://github.com/user-attachments/assets/38d8ef78-5001-4501-8c1d-1cb9df29c991"/></p>
</div>

## Features

- Direct streaming of torrents
- Search for media from multiple torrent providers directly in-app
- Extension support for adding custom torrent providers, subtitle sources and debrid services
- Video playback via mpv
- Download media to watch offline
- Miniplayer
- Support for embedded subtitles, audio sources and HDR/DV
- Auto-skip intros, outros, eyecatches etc.
- Manage multiple torrents per season/episode for episodic media
- Built-in subtitle search that picks what fits your release and removes ads
- Automatic subtitle sync that listens to the speech in the video, even while it streams
- Import subtitles individually or from a folder for a full series
- Modern user interface
- Watch progress tracking
- Recommendations based on your "my list"

## Download
### Get the latest build [here](https://github.com/magnolia-org/magnolia/releases/latest)
(Windows, MacOS (Apple Silicon) and Linux (.deb, .rpm, .AppImage) support.)<br>
You can also get it through the AUR if using Arch.
```bash
yay -S magnolia-bin
```

## Building

### Prerequisites

- Node.js 18+
- Rust 1.75+
- pnpm/npm

### Setup

```bash
# Clone the repository
git clone https://github.com/magnolia-org/magnolia.git
cd magnolia

# Install dependencies
npm install

# Download libmpv (built in https://github.com/magnolia-org/mpv)
npm run setup:libs

# Run dev server
npm run tauri:dev

# Build for production
npm run tauri:build
```

## Acknowledgments

- [TMDB](https://www.themoviedb.org/)
- [rqbit](https://github.com/ikatson/rqbit)
- [mpv](https://github.com/mpv-player/mpv)
- [Tauri](https://tauri.app/)

## License

Magnolia is licensed under the [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`).

## Disclaimer

Magnolia doesn't host any files or torrents. It is the user's responsibility to ensure they have the legal right to download and stream any content accessed through the application. Please adhere to your local copyright laws and regulations.

Screenshots contain footage/assets from **Blender Open Movies**<br>
(CC) Blender Foundation | Blender Studio, studio.blender.org<br>
Licensed under Creative Commons Attribution 4.0 International (CC BY 4.0) (or CC BY 3.0 / 2.5 for earlier films). Excerpts were trimmed/edited from the originals.
