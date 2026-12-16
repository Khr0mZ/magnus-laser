# Building Magnus Laser

This guide explains how to build Magnus Laser for different platforms.

## Prerequisites

- Node.js 24 LTS (or 22.15+)
- Rustup. Tauri requires Rust 1.92 or newer. The client pins Rust 1.100.1 in `rust-toolchain.toml`.
- System dependencies (see platform-specific sections)

For a native build, run the commands below from `client/Magnus-Laser` so Rustup selects the desktop toolchain. Check it with `rustup show active-toolchain`. Install the client dependencies with `npm ci --no-audit` before the first build.

## Quick Build

### Windows
```bash
npm run tauri:build:windows
```

### Linux (requires Linux environment)
```bash
npm run tauri:build:linux
```

### macOS
```bash
npm run tauri:build:macos
```

## Building for Linux from Windows

Cross-compiling Rust from Windows to Linux is complex and requires additional setup. We recommend using one of these approaches:

### Option 1: GitHub Actions (Recommended)

The project includes a GitHub Actions workflow that automatically builds Linux binaries. Simply push your changes to the repository, and the workflow will build Linux artifacts.

1. Push your changes to GitHub
2. Go to the "Actions" tab in your repository
3. Download the Linux artifacts from the completed workflow

### Option 2: WSL2 (Windows Subsystem for Linux)

If you have WSL2 installed:

1. Open WSL2 terminal
2. Navigate to the project directory
3. Install dependencies:
   ```bash
   sudo apt-get update
   sudo apt-get install -y libwebkit2gtk-4.1-dev \
     build-essential \
     curl \
     wget \
     file \
     libssl-dev \
     libgtk-3-dev \
     libayatana-appindicator3-dev \
     librsvg2-dev
   ```
4. Install Rust and Node.js in WSL2
5. Run: `npm run tauri:build:linux`

### Option 3: Docker

Run this command from the repository root in a Bash shell. Docker uses its own volumes for Linux dependencies and writes the bundles into the checkout.

```bash
docker run --rm -v "$PWD:/workspace" -w /workspace/client/Magnus-Laser \
  -v /workspace/client/Magnus-Laser/node_modules \
  node:24-bookworm bash -ec '
    apt-get update && \
    apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev && \
    curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none && \
    source "$HOME/.cargo/env" && \
    npm ci --no-audit --ignore-scripts && \
    npm run tauri:build:linux
  '
```

## Build Outputs

After building, you'll find the executables in:

- **Windows**: `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/`
- **Linux**: `src-tauri/target/x86_64-unknown-linux-gnu/release/bundle/`
- **macOS**: `src-tauri/target/x86_64-apple-darwin/release/bundle/`

The bundle directory contains:
- `.deb` files (Debian/Ubuntu)
- `.AppImage` files (Universal Linux)
- `.tar.gz` archives (Portable)

## Troubleshooting

### Linux Build Fails

If building for Linux fails, ensure you have all required system dependencies installed. See the GitHub Actions workflow (`.github/workflows/build-linux.yml`) for the complete list.

### Cross-compilation Issues

If you're trying to cross-compile from Windows to Linux and encounter issues, use one of the recommended options above (GitHub Actions, WSL2, or Docker).

