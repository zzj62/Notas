# Notas

A native notes app and text editor for Windows 10 and 11 (x64). Notas runs offline and uses Rust, egui, DirectWrite and OpenGL. It requires no WebView2 runtime.

**[Download for Windows x64](https://github.com/zzj62/Notas/releases/latest)** · [User guide](nativa/README.md) · [Release history](https://github.com/zzj62/Notas/releases)

![Notas in dark mode showing a sample library and a checklist](docs/notas.png)

## Installation

1. Download `Notas-Setup-0.1.4-x64.exe` from Releases. The installer is unsigned. To check the download, run `Get-FileHash .\Notas-Setup-0.1.4-x64.exe` in PowerShell and compare the result with `SHA256SUMS.txt` from the same release.
2. Close Notas and run the installer for your Windows account. You can install over a previous version.
3. Launch **Notas** from Start or use **Open with** or **Send to** in File Explorer. Your default apps stay the same.

The app and installer are in English. The screenshot shows an earlier Spanish version. Windows controls the language of system dialogs. Transparency depends on your Windows settings and graphics driver.

## Getting started

| Shortcut | Action |
| --- | --- |
| Ctrl + N | Create a note or text document |
| Ctrl + O | Open files |
| Ctrl + F | Search |
| Ctrl + K | Link to a note or website |
| Ctrl + mouse wheel | Zoom in or out |
| Ctrl + Shift + F | Toggle focus mode |

Organize notes with folders, tags and filters. Add checklists, tables, pictures, sketches and recordings. When editing a file from disk, **Ctrl + S writes to the original file**. Choose **Create Note** to make an independent copy in your library.

## Local data

Notas stores ordinary notes in plain text under `%LOCALAPPDATA%\NotasNativa`. Close the app and copy the entire folder to back up your library. Uninstalling leaves the library in place. Use **Import Previous Notes** to bring in notes from the earlier edition.

## Building from source

Install stable Rust for Windows x64 (MSVC), Visual Studio C++ Build Tools and the Windows SDK. Run these commands in PowerShell from the repository root.

```powershell
cargo test --manifest-path nativa/Cargo.toml --release --locked
cargo build --manifest-path nativa/Cargo.toml --release --locked
.\nativa\target\release\Notas.exe
```

To build the installer and SHA-256 checksum in `dist`, install Inno Setup 6 and adjust the compiler path as needed.

```powershell
.\installer\build.ps1 -Compiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

For development, `.\windows.ps1 -Build` builds and registers Notas directly in the current Windows profile.

## Licensing

The original code is published without a license. Dependencies retain their respective licenses. See the [third-party notices](THIRD-PARTY-NOTICES.txt) and the [epaint license](nativa/vendor/epaint/LICENSE-MIT).
