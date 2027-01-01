# Usage Guide

[Back to README](../README.en.md) · [Variables and Templates](variables.en.md) · [Development and Build](development.en.md) | [简体中文](usage.md)

This guide covers item management, rule ordering and presets, execution and undo, the rename log, settings, and configuration/data directories in MRenamer.

## Table of Contents

- [Adding and Managing Items](#adding-and-managing-items)
- [Rule Order, Sorting, and Presets](#rule-order-sorting-and-presets)
- [Execution, Undo, and Crash Recovery](#execution-undo-and-crash-recovery)
- [Rename Log](#rename-log)
- [Settings and Window Appearance](#settings-and-window-appearance)
- [Configuration and Data Directories](#configuration-and-data-directories)

## Adding and Managing Items

- **How to add**: The **File** menu provides **Add files**, **Add folders**, and **Add folder contents**. You can also drag files and folders directly into the main window.
- **Folder scan preferences**: **Add folder contents** includes both files and folders without recursion by default. You can adjust this under **Settings → Add preferences**.
- **Removing items from the list**: When the list is non-empty, **Remove selected** and **Clear** appear on the right side of the file list header. Both actions only affect the current list and do not delete files from disk.
- **Symbolic links**: You can add files or folders through symlinked directories; previews, renames, and undo operations use the resolved real paths. **Add folder contents** also accepts an explicitly selected symlinked directory. Recursive scans skip links discovered along the way, and link entries themselves are marked as unsupported.

## Rule Order, Sorting, and Presets

- **Action types and order**: Six rename actions are available—Add and pad, Replace, Remove and keep, Numbering, Move, and Letter case. Multiple actions run sequentially from top to bottom.
- **Reordering rules**: Drag an action card directly to reorder it, use the Move up/Move down buttons, or focus the card and press Space with the arrow keys.
- **Numbering**: Supports digits, uppercase letters, and lowercase letters. Letter sequences increment continuously as `A…Z`, `AA…AZ` or `a…z`, `aa…az`, and you can enter a letter starting value directly.
- **Sorting the preview list**: Drag rows directly in the preview list (an insertion line indicates where the item will be placed), or focus a row, press Space to pick it up, move with the Up/Down arrow keys, and press Space to confirm or `Escape` to cancel. The resulting order drives numbering. Click a column header to re-sort by that column.
- **Rule presets**: Save the current **Execution** rule sequence as a preset (stored under `presets/` in the configuration directory). Supports overwrite confirmation, replacing or appending when loading, and deleting presets.

## Execution, Undo, and Crash Recovery

- **Execution and failure isolation**: After verifying the preview names, click **Rename**. Successful items are renamed directly to their preview names. Items that fail due to file locks, permissions, or target conflicts keep their original names while independent items continue to process. Same-directory name swaps require atomic swap support from the file system and are intercepted during preview if unsupported.
- **History and undo**: Click **History** in the top toolbar to open the dialog, view batches from the current session, undo successful items, or clear finished records. Undo only applies to items that actually succeeded.
- **Session scope and crash recovery**: Closing the app discards the current session's history and undo data. If execution is interrupted unexpectedly, unfinished operations remain recoverable after restart.
- **Upgrading from older versions**: Before upgrading from a version that used `history.sqlite3`, finish recovering any pending operations in the old version. The old database file is left in place.

## Rename Log

- The desktop app writes `renamed.log` to the data directory, recording the timestamp and before/after paths for each successful rename or undo on its own line.
- When the log file exists, you can click **Open log file** inside the **History** dialog.
- Logs are retained for 7 days by default. You can change retention in **Settings** to 1 day, 30 days, 3 months, 1 year, Forever, or Off. Choosing **Off** immediately deletes the existing log file.
- Clearing batches in the **History** dialog only removes records from the current session and does not affect `renamed.log`.

## Settings and Window Appearance

Open Settings from **Edit → Settings** or with the shortcut (`Command+,` on macOS, `Ctrl+,` on Windows and Linux). Changes take effect immediately:

| Group             | Setting                       | Description                                                                                                   |
| ----------------- | ----------------------------- | ------------------------------------------------------------------------------------------------------------- |
| General           | Appearance                    | Light, Dark, or System (default). Follows system accent color on macOS and Windows, falling back to `#3478F7` |
| General           | Language                      | Simplified Chinese, English, or System (default)                                                              |
| Add preferences   | Folder contents preferences   | Include files, Include folders, and Recursive                                                                 |
| General / History | Log retention                 | 1 day, 7 days (default), 30 days, 3 months, 1 year, Forever, or Off                                           |
| Media             | Interpret video time as local | Off by default (converts MP4 `mvhd` creation time from UTC to local time). Enable to skip UTC conversion      |

The main window places menus and quick-action buttons on the same row:

- **Linux**: Uses the native system title bar, with menus and quick actions positioned below it.
- **macOS**: Uses system rounded corners and native traffic-light buttons; drag empty space on the toolbar to move the window.
- **Windows**: Displays custom window control buttons in the top-right corner; drag empty space on the toolbar to move the window.

## Configuration and Data Directories

The desktop app stores settings (`settings.json`), UI layout (`ui-state.json`), window state (`window-state.json`), and rule presets (`presets/`) in the configuration directory, and stores the rename log (`renamed.log`) and crash recovery records in the data directory.

| Platform | Default Configuration Directory                    | Default Data Directory              |
| -------- | -------------------------------------------------- | ----------------------------------- |
| Windows  | `%APPDATA%\dev.govo\mrenamer\`                     | `%LOCALAPPDATA%\dev.govo\mrenamer\` |
| macOS    | `~/Library/Application Support/dev.govo/mrenamer/` | Same as configuration directory     |
| Linux    | `~/.config/dev.govo/mrenamer/`                     | `~/.local/share/dev.govo/mrenamer/` |

- On Linux, `XDG_CONFIG_HOME` and `XDG_DATA_HOME` take precedence when set.
- After upgrading, the app uses the new directories directly and leaves old directory files untouched.
- If a configuration file is corrupted, a backup is preserved and a warning is shown.
- Browser preview mode uses browser local storage instead.
