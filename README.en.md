<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="MRenamer" width="96" height="96" />
  <h1>MRenamer</h1>
  <p><strong>Cross-platform local batch renaming tool supporting files and folders, composable rules, variable templates, live preview, and safe undo.</strong></p>

  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-00C387?style=flat-square" alt="License: GPL-3.0-only" /></a>
    <a href="https://github.com/gouou7/MRenamer/releases"><img src="https://img.shields.io/github/v/release/gouou7/MRenamer?style=flat-square&label=Release&color=3478F7" alt="GitHub Release" /></a>
    <a href="https://v2.tauri.app/"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" /></a>
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-555555?style=flat-square" alt="macOS | Windows | Linux" />
  </p>

  <p>
    <a href="README.md">简体中文</a> · <strong>English</strong>
  </p>

  <p>
    <a href="#features">Features</a> ·
    <a href="#download-and-installation">Download and Installation</a> ·
    <a href="#quick-start">Quick Start</a> ·
    <a href="#documentation">Documentation</a> ·
    <a href="https://github.com/gouou7/MRenamer/issues">Issues</a>
  </p>
</div>

Built with Tauri 2 and Rust, MRenamer performs all scanning, rule previewing, and renaming completely offline on your device, balancing smooth live previews for large batches with safe file name changes.

## Features

- **Six composable rename actions**: Combine Add and pad, Replace, Remove and keep, Numbering, Move, and Letter case in any order, and save frequently used sequences as reusable rule presets.
- **Variable templates and media metadata**: Use `<Variable:Param>` syntax, custom date formats, live autocomplete, and syntax highlighting in Add and pad and Replace fields, with read-only photo EXIF, video container, and audio tag extraction. See [Variables and Templates](docs/variables.en.md).
- **Live preview and flexible sorting**: Preview target names in real time with conflict detection. Reorder rules and items via drag-and-drop or keyboard, and use continuous numbering with digits or uppercase/lowercase letters.
- **Safe renaming and recovery**: Each item is renamed directly to its preview name; failed items keep their original names without blocking independent items. Supports session-scoped undo, crash recovery, and configurable `renamed.log` retention.
- **Native desktop experience**: Available in Simplified Chinese and English, following system appearance and language by default. Supports system accent color on macOS and Windows (falling back to `#3478F7`) and persists panel layouts and window state.

## Download and Installation

Download the installer for your platform from [GitHub Releases](https://github.com/gouou7/MRenamer/releases):

- **macOS (Apple Silicon)**: Download the `.dmg` installer. The app uses ad-hoc signing, so you may need to allow it under Privacy & Security on first launch.
- **Windows (x64)**: Download the `*-setup.exe` installer. It is currently unsigned and may trigger a SmartScreen warning on first run.
- **Linux (x86_64)**: Download `.deb` for Debian/Ubuntu or `.rpm` for Fedora, then install with `sudo apt install ./filename.deb` or `sudo dnf install ./filename.rpm`.

## Quick Start

1. Add files, folders, or folder contents via the **File** menu or drag-and-drop.
2. Select rename actions on the left and configure their parameters; save common sequences as presets.
3. Drag action cards to adjust execution order, or reorder items in the preview list to control numbering.
4. Review the live preview and conflict indicators, then click **Rename** in the top toolbar to apply changes.
5. Open **History** to undo successful items from the current session if needed.

For detailed instructions and directory paths, see the [Usage Guide](docs/usage.en.md). For variable and date format references, see [Variables and Templates](docs/variables.en.md). For local development and packaging, see [Development and Build](docs/development.en.md).

## Tech Stack

- **Desktop framework**: Tauri 2
- **Frontend**: React, TypeScript, Vite, shadcn/ui (Base UI), Tailwind CSS, Lucide
- **Core engine**: Rust (rule evaluation, conflict checks, safe file operations, metadata extraction)
- **Platforms**: macOS (Apple Silicon), Windows (x64), Linux (x86_64)

## Documentation

- [Usage Guide](docs/usage.en.md): Item management, rule order and presets, execution and undo, rename log, settings, and directory paths
- [Variables and Templates](docs/variables.en.md): `<Variable:Param>` syntax, available variables, date format placeholders, and time zone rules
- [Development and Build](docs/development.en.md): Local setup, common commands, startup performance checks, and platform packaging
- [Changelog](CHANGELOG.md): Release notes covering additions, changes, and fixes

## FAQ

<details>
<summary>What if macOS cannot verify the developer or Windows shows SmartScreen?</summary>

The macOS build uses ad-hoc signing and the Windows installer is currently unsigned. Verify that you downloaded the installer from the official GitHub Releases page, then allow it in macOS Privacy & Security or choose "Run anyway" in Windows SmartScreen.

</details>

<details>
<summary>What happens if some renames fail or the app exits unexpectedly?</summary>

Items that fail due to file locks, permissions, or conflicts keep their original names while independent items continue to process. History and undo only include items that succeeded. If an operation is interrupted, you can recover pending items from **History** after restarting the app.

</details>

<details>
<summary>Where are settings, rule presets, and the rename log stored?</summary>

The desktop app stores `settings.json`, `ui-state.json`, `window-state.json`, and `presets/` in the configuration directory, and `renamed.log` in the data directory. See [Configuration and Data Directories](docs/usage.en.md#configuration-and-data-directories) for platform-specific paths.

</details>

<details>
<summary>Why is the capture time of some MP4 videos offset by several hours?</summary>

MP4 `mvhd` creation times are converted from UTC to local time by default, whereas some cameras and phones write local time directly. You can enable **Interpret video time as local** under **Settings → Media**. See [Time Zones, Fallbacks, and Error Handling](docs/variables.en.md#time-zones-fallbacks-and-error-handling).

</details>

## License and Acknowledgments

This project is licensed under the [GNU General Public License v3.0 (GPL-3.0-only)](LICENSE). Third-party dependencies retain their respective licenses.

Design inspiration for this software came in part from [FFRenamer](http://www.ffhome.com/works/ffrenamepro/1.html). Thank you!
