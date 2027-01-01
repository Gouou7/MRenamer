# Development and Build

[Back to README](../README.en.md) · [Usage Guide](usage.en.md) · [Variables and Templates](variables.en.md) | [简体中文](development.md)

This guide covers local development prerequisites, common commands, startup latency diagnostics, and installer packaging and release workflows for MRenamer.

## Requirements

- **Git**
- **Node.js 24**
- **pnpm 12** (see `package.json#packageManager`)
- **Rust stable toolchain**
- **[Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/)**

## Quick Start

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

- Run `pnpm dev` to preview the frontend UI in a browser; file scanning, renaming, and undo require the desktop app.
- Run `pnpm tauri build --no-bundle` to compile the desktop binary without creating an installer package.

## Common Commands

| Command                        | Description                                            |
| ------------------------------ | ------------------------------------------------------ |
| `pnpm tauri dev`               | Launch the desktop app in development mode             |
| `pnpm dev`                     | Start the browser UI preview (no file operations)      |
| `pnpm build`                   | Type-check and build the frontend bundle into `dist/`  |
| `pnpm tauri build --no-bundle` | Compile the desktop binary without bundling installers |
| `pnpm typecheck`               | Run TypeScript type checks for the frontend            |
| `pnpm test`                    | Run Vitest unit tests and version resolution tests     |
| `pnpm format:check`            | Check code and documentation formatting with Prettier  |
| `pnpm check:rust`              | Run Rust backend tests (`--no-default-features`)       |
| `pnpm test:e2e`                | Run Playwright end-to-end browser tests                |

## Startup Performance Troubleshooting

To investigate startup delays in the desktop dev build, open the WebView DevTools console and look for `[MRenamer startup]` entries to compare initial Vite response, page load, and React mount timings.

## Packaging Installers and Releases

### Automated Releases via GitHub Actions

Pushing a new `vMAJOR.MINOR.PATCH` tag triggers the GitHub Actions Release workflow. It runs the full CI suite on the tagged commit and starts packaging only after every check passes. The GitHub Release becomes public once all four installers have been uploaded and verified:

- `macOS arm64` (`.dmg`)
- `Linux x86_64` (`.deb`, `.rpm`)
- `Windows x64` (`*-setup.exe`)

You can also trigger the Release workflow manually in GitHub Actions to build the installers directly and download the artifacts from that run.

### Local Packaging

From the repository root on the target operating system, run `pnpm install --frozen-lockfile` first, then run the packaging command for that platform. The version is derived from Git tags, and installers are output under `target/release/bundle/`.

#### Windows

```bash
pnpm tauri build --bundles nsis
```

The `*-setup.exe` installer is written to `target/release/bundle/nsis/`.

#### macOS

```bash
pnpm tauri build --bundles dmg
```

The `.dmg` installer is written to `target/release/bundle/dmg/`.

#### Linux (Debian / Ubuntu)

```bash
pnpm tauri build --bundles deb
```

The `.deb` package is written to `target/release/bundle/deb/`.

#### Linux (Fedora)

```bash
sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel
pnpm tauri build --bundles rpm \
  --config '{"bundle":{"linux":{"rpm":{"depends":["webkit2gtk4.1","gtk3"]}}}}'
```

The `.rpm` package is written to `target/release/bundle/rpm/`. Run `sudo dnf install ./actual-filename.rpm` in that directory to install or upgrade; DNF will resolve any missing runtime dependencies.
