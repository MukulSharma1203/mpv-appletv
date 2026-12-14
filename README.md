# MPV Apple TV

A lightweight, Apple TV-inspired media library and video player for Linux, built with Rust, GTK4, Libadwaita and MPV.

Designed to provide a clean, modern interface for browsing and watching locally stored movies and TV shows without compromising MPV's performance.

## Features

- Apple TV-inspired dark interface.
- Automatic movie and TV series posters.
- Automatic episode thumbnail generation.
- Responsive media library layout.
- Custom artwork support.
- Custom MPV playback controls.
- Timeline thumbnail previews.
- Seamless episode switching.
- Next episode button.
- Watch history and playback progress.
- Resume playback from the last watched position.
- Persistent audio and subtitle preferences.
- Playback speed and subtitle controls.
- Independent MPV configuration.
- Native Linux application launcher.

## Installation

### Supported distributions

- Fedora
- Ubuntu
- Debian
- Arch Linux

### Install

Clone the repository and open the project directory.

```bash
git clone https://github.com/MukulSharma1203/mpv-appletv.git
cd mpv-appletv
chmod +x install.sh
./install.sh
```

The installation script automatically installs dependencies, compiles the application and registers the application launcher and icon.

Once installed, search for **MPV Apple TV** in your application menu.

Alternatively, launch it from the terminal:

```bash
~/.local/bin/mpv-appletv
```

## Update

```bash
git pull
./install.sh
```

Watch history and preferences are preserved during updates.

## Uninstall

```bash
./uninstall.sh
```

You can choose whether to preserve or remove your watch history, preferences and cached artwork.

## Build from Source

Make sure Rust and the required system dependencies are installed.

```bash
cargo build --release
```

Run the application in development mode:

```bash
cargo run
```

## Technologies Used

- Rust
- GTK4
- Libadwaita
- MPV
- Lua
- FFmpeg
- SQLite

## Privacy

Your media files, watch history and playback preferences are stored locally.

An internet connection is required for automatic poster retrieval. No API keys are required.

The application uses its own bundled MPV configuration and does not modify your existing MPV setup.

## Compatibility

Developed primarily on Fedora GNOME.

The application is not designed to be GNOME-exclusive. Installation scripts are provided for other major Linux distributions, although compatibility has not been fully tested.

Feel free to modify the application for your distribution or desktop environment.

## Contributing

Contributions, bug reports, feature suggestions and improvements are welcome.

## Acknowledgements

- MPV
- Thumbfast
- GTK and Libadwaita
- FFmpeg
- TVmaze
- Jikan
- Wikipedia
- iTunes Search API

This is an independent project inspired by Apple TV and is not affiliated with Apple Inc.# mpv-appletv
