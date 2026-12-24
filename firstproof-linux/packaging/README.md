# First Proof Linux Desktop Integration & Flatpak Packaging

Native FreeDesktop integration assets, install targets, and sandboxed Flatpak packaging for `firstproof-linux` (`photo.firstproof.App`).

## Standard FHS Install Layout

Build and install into the user prefix (`~/.local`) or stage into `DESTDIR`:

```bash
# Local user install (Dolphin / GNOME Files MIME registration without root)
make install-linux PREFIX="$HOME/.local"

# Staged distribution / package build
make install-linux DESTDIR=/tmp/firstproof-stage PREFIX=/usr

# Remove installed files
make uninstall-linux PREFIX="$HOME/.local"
```

Installed files:

| Destination | Source |
| :--- | :--- |
| `$(PREFIX)/bin/firstproof-linux` | Compiled release binary |
| `$(PREFIX)/share/applications/photo.firstproof.App.desktop` | `firstproof-linux/data/photo.firstproof.App.desktop` |
| `$(PREFIX)/share/metainfo/photo.firstproof.App.metainfo.xml` | `firstproof-linux/data/photo.firstproof.App.metainfo.xml` |
| `$(PREFIX)/share/icons/hicolor/{64x64,128x128,256x256,512x512}/apps/photo.firstproof.App.png` | Multi-resolution app icons exported from `FirstProofApp/Resources/AppIcon.icns` |
| `$(PREFIX)/share/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg` | Symbolic monochrome 35mm frame icon |

Validate all desktop metadata locally:

```bash
make validate-linux-packaging
```

## Single-Instance & Camera RAW MIME Activation

`photo.firstproof.App` registers `Gio::ApplicationFlags::HANDLES_OPEN`, so launching from a file manager passes `file://` URIs (`%U`) directly to an existing window or opens a fresh darkroom instance.

After `make install-linux PREFIX="$HOME/.local"`, verify MIME association queries:

```bash
xdg-mime query default image/x-adobe-dng
xdg-mime query default image/x-sony-arw
gio open /path/to/photo.dng
```

If an external distribution requires testing an already-running single-instance redirect, invoke `gtk-launch photo.firstproof.App /path/to/photo.dng` while First Proof is open.

## Flatpak Packaging (`org.gnome.Platform//49`)

Manifest: [`flatpak/photo.firstproof.App.json`](flatpak/photo.firstproof.App.json).

### Prerequisites

```bash
flatpak install flathub org.gnome.Platform//49 org.gnome.Sdk//49 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

### Local Development Build

Because the base manifest builds from the local checkout (`"type": "dir"`), local Cargo builds resolve crates normally when permitted or via a generated vendor manifest for offline Flathub builds:

```bash
flatpak-builder --force-clean --user --install build-dir \
  firstproof-linux/packaging/flatpak/photo.firstproof.App.json
flatpak run photo.firstproof.App
```

### Offline Flathub `cargo-sources.json` Release Workflow

For isolated offline builds without network access during compilation:

1. Generate vendored crate sources using Flatpak's cargo generator (`flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json`).
2. Add `cargo-sources.json` alongside `"cargo build --offline --release ..."` in a release copy of the manifest and point the source entry at the release tag.
3. Add a `<release version="..." date="YYYY-MM-DD">` entry in `firstproof-linux/data/photo.firstproof.App.metainfo.xml` when bumping versions via `scripts/bump_version.py`.

### Sandbox Permissions Rationale

| Permission | Purpose |
| :--- | :--- |
| `--share=ipc`, `--device=dri` | OpenGL / EGL viewport rendering and MIT-SHM |
| `--socket=wayland`, `--socket=fallback-x11` | Native Wayland with X11 fallback |
| `--filesystem=xdg-pictures` | Default Main Library root (`~/Pictures/First Proof Library`) |
| `--talk-name=org.freedesktop.UDisks2` | Camera SD card / removable volume detection |
| *(No `--share=network`)* | Enforces 100% local-first offline processing |

Ad-hoc folders outside `xdg-pictures` (external sessions, exports, PDF saves) are granted per-selection by `xdg-desktop-portal` via `gtk4::FileDialog`.

## Cross-DE Verification Matrix

Manual smoke checklist prior to release builds:

| Check | Kubuntu Plasma (Wayland) | Kubuntu Plasma (X11) | GNOME (Wayland) | Flatpak Sandbox |
| :--- | :--- | :--- | :--- | :--- |
| **App Icon & WM Class** (`photo.firstproof.App` icon in taskbar & About/Switcher) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **RAW MIME Open** (double-click `.DNG`/`.CR2`/`.ARW` in Dolphin / Files) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **Portal File/Folder Dialogs** (`Ctrl+O`, `Ctrl+Shift+O`, Library/Export pickers) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **Viewport OpenGL & ICC Calibration** (`GdkColorState` / `_ICC_PROFILE` AgX render) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **Focus-Shielded Shortcuts** (`1`–`5`, `P`/`X`/`U`, `G`/`E`, `C`, `Z`, `\` vs. IPTC fields) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **`udisks2` Removable Media** (insert SD card, card appears under `DEVICES`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **Export & Notification** (`Ctrl+E` archival 16-bit TIFF / JPEG + desktop toast) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
| **Print & Direct PDF** (`Ctrl+P` native print dialog + `Ctrl+Shift+P` `<stem>.pdf`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` |
