<p align="center">
  <img src="assets/logo.png" alt="RustAutoClicker logo" width="128">
</p>

<h1 align="center">RustAutoClicker</h1>

<p align="center">
  <b>Free, open-source, lightweight auto clicker for Windows, written in Rust, with key combinations,<br>
  hold and toggle modes, per-app control, up to 5,000 clicks per second and tray support.</b>
</p>

<p align="center">
  <a href="https://github.com/aroxwex/RustAutoClicker/releases/latest">Download</a> |
  <a href="https://github.com/aroxwex/RustAutoClicker/releases">Releases</a> |
  <a href="https://github.com/aroxwex/RustAutoClicker/issues">Issues</a>
</p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/aroxwex/RustAutoClicker?label=version" alt="Latest version">
  <img src="https://img.shields.io/github/downloads/aroxwex/RustAutoClicker/total" alt="Downloads">
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D6" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/Rust-2021-CE422B" alt="Rust 2021">
  <img src="https://img.shields.io/badge/UI-egui-6c6c6c" alt="egui">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license">
</p>

---

## Overview

RustAutoClicker is a Rust version of SpeedAutoClicker: the familiar window and options, built as a single
small `RustAutoClicker.exe` with no installer.

<p align="center">
  <img src="docs/screenshot.png" alt="RustAutoClicker main window" width="517">
</p>

> RustAutoClicker is an independent project written from scratch. It is not affiliated with or endorsed by
> the original SpeedAutoClicker and contains none of its code.

## Why RustAutoClicker

- **Fast** - up to 5,000 clicks per second, timed with a high-resolution timer and sent in batches.
- **Light** - native code with no runtime to install. While idle it does not poll; it waits for input.
- **Portable** - one exe, settings in your user folder.

## Features

- **Activation key** - one key, a combination of up to three keys (for example `Ctrl + Shift + F6`),
  or a mouse button (middle, `XButton1`, `XButton2`). Default: `MButton` (middle mouse button).
- **Activation mode** - *hold* (click while the key is held down) or *toggle* (press to start, press to stop).
- **Choose apps** - work everywhere, or only in the apps you tick.
- **Clicks** - left, middle or right mouse button.
- **Click rate** - 1 to 5000 clicks per second, *unlimited* (maximum rate), *random* (up to 25 % random
  variation of the interval) and *click duty cycle* (how long the button stays pressed).
- **Click limit** - stop automatically after a set number of clicks.
- Autostart with Windows (starts hidden in the tray), tray icon, **OK** hides the window, **EXIT** quits.
- Languages: English and German.
- The **?** button in the title bar shows the version, license and project page.

Settings are saved automatically in `%APPDATA%\RustAutoClicker\settings.json`.

## Download

Download `RustAutoClicker.exe` from the [latest release](../../releases/latest) and run it. No unzipping or installation needed.

## Build from source

Requirements: Windows 10 or 11, the [Rust toolchain](https://rustup.rs) (MSVC) and a graphics driver with
OpenGL support (any current GPU driver).

```
cargo build --release
```

The executable is created at `target/release/RustAutoClicker.exe`. It is linked statically, so it runs on
any Windows PC without extra runtimes.

Run the tests with `cargo test`.

## Usage

1. Click **SELECT...**, then press the key, key combination or mouse button you want. Release the keys to
   confirm. A lone `Esc` cancels. Assigning a key works in every situation, no matter which apps are selected.
2. Choose *hold* or *toggle*.
3. Choose the mouse button and the click rate.
4. Press your activation key to start clicking.

### Apps

*Activate RustAutoClicker in all apps* is ticked by default and RustAutoClicker works everywhere.
Untick it and tick one or more apps to restrict it to those apps: it then starts clicking only while one
of them is in front (stopping always works). If the box is unticked but no app is ticked, it still works
everywhere.

The activation key itself is not blocked: it still reaches the app you are using, so choose a key that
does not get in your way.

## Troubleshooting

- **Windows SmartScreen warns about the exe** - the exe is not code signed. Choose
  *More info* and then *Run anyway*.
- **Nothing happens in some programs or games** - programs running as administrator ignore input from
  normal programs. Start RustAutoClicker with *Run as administrator* as well.
- **The antivirus reports the exe** - auto clickers read global keyboard input and simulate mouse input,
  which some antivirus programs flag as suspicious. The full source code is in this repository.
- **The window disappeared** - it is in the system tray. Click the tray icon, or start
  `RustAutoClicker.exe` again to bring it back.
- **Crashes** are written to `%APPDATA%\RustAutoClicker\crash.log`. Please attach it to bug reports.

## Disclaimer

Many online games forbid auto clickers and may ban accounts that use them. Use RustAutoClicker
responsibly and only where it is allowed.

## License

MIT - see [LICENSE](LICENSE).
