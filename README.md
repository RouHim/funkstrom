![Funkstrom Banner](.github/readme/banner.svg)

[![CI](https://github.com/RouHim/funkstrom/actions/workflows/ci.yml/badge.svg)](https://github.com/RouHim/funkstrom/actions/workflows/ci.yml)
[![Donate me](https://img.shields.io/badge/-buy_me_a%C2%A0coffee-gray?logo=buy-me-a-coffee)](https://buymeacoffee.com/rouhim)

_A fast, lightweight Icecast-compatible internet radio server written in Rust._

## Motivation

I wanted a simple, self-hosted radio streaming solution that could handle continuous audio streaming with automatic transcoding, metadata support, and Icecast compatibility—all while being fast and resource-efficient.

## How it works

Funkstrom reads audio files from your configured music directory, transcodes them to the configured output format (MP3/AAC/Opus/OGG) using FFmpeg, and streams them continuously to connected clients via the Icecast protocol. It maintains a circular buffer for smooth playback, extracts metadata from audio files, and serves multiple clients simultaneously. The server provides a web interface for monitoring, current track information, and API endpoints for integration.

## Features

- **Icecast Streaming**: Full Icecast protocol support for compatibility with VLC, iTunes, Winamp, and more
- **Automatic Transcoding**: Converts audio to the configured output format (MP3/AAC/Opus/OGG) via FFmpeg
- **Metadata Extraction**: Reads ID3 tags and other metadata from audio files
- **Circular Buffer**: Smooth continuous playback without gaps
- **Multiple Clients**: Serve unlimited simultaneous listeners
- **Web Interface**: Listener page with the current track and its artwork, a browser player, one row per stream, and API documentation
- **REST API**: JSON endpoints for status, metadata, and monitoring
- **Low Resource Usage**: Written in Rust for performance and efficiency
- **Multiple Format Support**: MP3, FLAC, WAV, OGG, AAC, M4A, OPUS, WMA

## Run the application

### Docker

Docker run example:

```bash
docker run -p 8284:8284 \
        -v /path/to/music:/music:ro \
        -v /path/to/config.toml:/config.toml:ro \
        -v /path/to/data:/app/data \
        ghcr.io/rouhim/funkstrom
```

> [!TIP]
> Mounting the `/app/data` directory is optional but highly recommended. It stores the SQLite database that indexes your music library. Without it, the server will perform a full library scan every time the container restarts, which can take several minutes for large libraries.

The container stores persistent data in `/app/data/`:

| File          | Purpose                                                                             |
| ------------- | ----------------------------------------------------------------------------------- |
| `database.db` | SQLite database with track metadata, file paths, and scan timestamps                |

Docker Compose example using bind mounts:

```yaml
services:
  funkstrom:
    image: ghcr.io/rouhim/funkstrom
    volumes:
      - /path/to/music:/music:ro
      - /path/to/config.toml:/config.toml:ro
      - /path/to/data:/app/data
    ports:
      - "8284:8284"
    environment:
      - RUST_LOG=info
    restart: unless-stopped
```

**Force a full library rescan:**

```bash
# Bind mount
rm /path/to/data/database.db
docker restart funkstrom

# Named volume
docker exec funkstrom rm /app/data/database.db
docker restart funkstrom
```

### Native execution

#### Prerequisites

- Rust 1.89+ (for building from source)
- FFmpeg **and ffprobe** (both are required: durations are read with `ffprobe`). ffmpeg is located via
  `[server].ffmpeg_path` or `FFMPEG_PATH`; ffprobe is resolved independently via `FFPROBE_PATH` — setting
  `ffmpeg_path` does not affect it.

#### Installation

Download the latest release for your system from the [releases page](https://github.com/RouHim/funkstrom/releases):

```bash
# Prebuilt binaries exist for Linux only: x86_64 and aarch64 (static musl).
# Adjust the asset name below for your architecture.
LATEST_VERSION=$(curl -L -s -H 'Accept: application/json' https://github.com/RouHim/funkstrom/releases/latest | \
sed -e 's/.*"tag_name":"\([^"]*\)".*/\1/') && \
curl -L -o funkstrom https://github.com/RouHim/funkstrom/releases/download/$LATEST_VERSION/funkstrom-x86_64-unknown-linux-musl && \
chmod +x funkstrom
```

#### Supported platforms

| Platform | Support |
| --- | --- |
| Linux x86_64 (static musl) | Prebuilt binary: `funkstrom-x86_64-unknown-linux-musl` |
| Linux aarch64 (static musl) | Prebuilt binary: `funkstrom-aarch64-unknown-linux-musl` |
| Container | OCI images for `linux/amd64` and `linux/arm64` |
| Windows / macOS | No prebuilt binary; build from source |

Or build from source:

```bash
cargo build --release
```

Start the server:

```bash
./target/release/funkstrom --config config.toml
```

Then open your browser at `http://127.0.0.1:8284/` or stream audio at `http://127.0.0.1:8284/standard`

> Stream URLs follow your stream names: the sample config below defines `[stream.standard]`, so the
> stream is served at `/standard`. The server binds `0.0.0.0`; there is no `bind_address` option.

### Configuration

> Detailed configuration reference: [`docs/configuration.md`](docs/configuration.md)
> How the broadcasting model works: [`docs/general.md`](docs/general.md)

Create a configuration file `config.toml`:

```toml
[server]
port = 8284

[library]
music_directory = "/path/to/music"
shuffle = true

[stream.standard]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true

[station]
name = "My Radio Station"
description = "Great music 24/7"
genre = "Various"
```

## End-to-End Tests

```bash
# Start the server first
nohup cargo run -- --config e2e/ci-config.toml &

# Basic suite (24 tests)
./e2e/test.sh

# Multi-listener sync suite
./e2e/test_sync.sh
```

Both use `e2e/ci-config.toml` (port 3002). Requires `curl`, `jq`, and a `test_music` directory.

## License

MIT - see [LICENSE](LICENSE). Bundled assets keep their own terms:

- [Archivo](https://fonts.google.com/specimen/Archivo) font - SIL Open Font License, see [archivo-LICENSE.txt](archivo-LICENSE.txt)
- [Swagger UI](https://swagger.io/tools/swagger-ui/) - Apache-2.0, see [swagger-ui-dist-LICENSE](swagger-ui-dist-LICENSE)
