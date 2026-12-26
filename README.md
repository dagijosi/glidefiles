# GlideFiles

A fast, modern, customizable file explorer written in **Rust** for **Windows** (and cross-platform) that never freezes.

Inspired by RustyFiles, built clean and modular so you can easily read, edit, and customize every part of it.

## Features

- **Never freezes:** All directory listing, sorting, recursive search, ZIP archive reading, file copying/moving, deleting, and previews run on background worker threads with instant cancellation.
- **Tabs & Dual Pane:** Open multiple tabs (`Ctrl+T` / `Ctrl+W`) and toggle side-by-side dual pane (`F3`) with fast Copy (`F5`) and Move (`F6`) between panes.
- **Customizable RustyFiles-style UI:** Switch live between **Midnight Mica**, **Obsidian Dark**, **Slate Frost**, and **Clean Light** presets, pick your accent color, adjust corner radius, font scale, and row height. Changes save automatically to your config JSON (`%APPDATA%\glidefiles\config.json` on Windows).
- **DirectLook Preview (`Space` or Preview Pane):** Preview text/code, images, ZIP archive contents, and folder summaries without leaving the window.
- **Archives as folders:** Open `.zip` archives directly to browse contents and extract with one click.
- **Instant Filter & Deep Search:** Type to filter the current folder immediately, or press **Enter** to search subfolders recursively in the background (supports wildcards like `*.rs` or `report*pdf`).
- **Command Palette (`Ctrl+Shift+P`):** Keyboard-first access to every action.
- **Safe File Ops & Undo (`Ctrl+Z`):** Parallel copy/move engine, Recycle Bin / Trash delete, conflict-safe naming (`KeepBoth`), and undo for rename, new folder, copy, and move.
- **Details & Grid Views:** Switch smoothly between a virtualized Details table and a modern card Grid view.

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+T` / `Ctrl+W` | New tab / Close tab |
| `Ctrl+L` | Edit address bar path |
| `Ctrl+Shift+P` | Open Command Palette |
| `Ctrl+Shift+N` | New Folder |
| `Ctrl+Z` | Undo last action |
| `F2` | Rename selected item |
| `F3` | Toggle Dual Pane |
| `F5` | Copy selected to other pane (in Dual Pane) or Refresh |
| `F6` | Move selected to other pane (in Dual Pane) |
| `Space` | Quick Look Preview |
| `Enter` | Open folder, archive, or file |
| `Backspace` | Go up one folder |
| `Delete` | Move to Recycle Bin / Trash (`Shift+Delete` = permanent) |
| `Esc` | Close modal / exit path editing |

## Getting it on Windows

### Option 1: Download the prebuilt `.exe` from GitHub Actions
1. Go to the **Actions** tab of this repository.
2. Click the latest green **CI & Windows Build** run.
3. Download **`glidefiles-windows-x64`** (contains `glidefiles.exe` and its SHA-256 hash).

### Option 2: Build from source
You need [Rust](https://rustup.rs/) installed:

```bash
git clone https://github.com/dagijosi/glidefiles.git
cd glidefiles
cargo run --release
```

## Project Structure

- `crates/glidefiles-core/` — Pure Rust headless engine (async loader, parallel copy/move, Trash delete, undo, ZIP browsing, recursive search, preview loader, config).
- `crates/glidefiles-app/` — Pure Rust `eframe`/`egui` UI (customizable theme engine, sidebar, tabs, dual pane, virtualized table & grid, command palette, DirectLook preview).

## License

MIT
