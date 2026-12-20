# Lumen

Lightweight Windows app (Rust, a single `.exe`) that replaces Logitech G HUB for the **Logitech G203 LIGHTSYNC** and manages the **Royal Kludge R65** keyboard. The lighting on both devices follows the colors on the screen.

## Features

**G203 mouse** (native HID++ 2.0, no G HUB)
- Screen sync on 3 zones, plus static, breathing, cycle and wave effects.
- Button remapping, DPI (5 levels) and polling rate, saved to the mouse's onboard memory.

**RK R65 keyboard** (QMK/VIA)
- Stock firmware: effect, color, speed and brightness. Writes only the values that changed, to protect the flash.
- With the **Lumen firmware** (QMK, `firmware/qmk`): per-key screen sync streamed over raw HID, without writing to flash. When Lumen closes, the keyboard goes back to its saved effect.

**App**
- G HUB-style dark interface, system tray, start with Windows.
- Single-file installer (`Lumen-Setup.exe`), uninstallable from Settings.

## Build

Requirements: Rust (`x86_64-pc-windows-gnu`) and MinGW (`windres`, `dlltool`).

```powershell
cargo build --release
```

Run the generated `.exe` to open the installer. Flags:
- `--install`: silent install
- `--portable`: run without installing
- `--uninstall`: uninstall

## R65 firmware (optional, at your own risk)

`firmware/qmk/keyboards/rk/r65_ansi` targets the **tri-mode ANSI R65** (WB32FQ95, PID `342D:E453`). It is based on [nnoally/rk-r65-trimode-qmk](https://github.com/nnoally/rk-r65-trimode-qmk), with:
- the ANSI matrix and LED map taken from the stock firmware;
- a host RGB mode (`lumen_host.c`).

It keeps 2.4 GHz and Bluetooth.

1. Copy `keyboards/rk/r65_ansi` and `keyboards/linker` into QMK 0.34.8.
2. Build:
   ```bash
   qmk compile -kb rk/r65_ansi -km default
   ```
3. Flash with [wb32-dfu-updater](https://github.com/WestberryTech/wb32-dfu-updater). Enter the bootloader by holding Esc while plugging in the cable, or by sending VIA command `0x0B`:
   ```bash
   wb32-dfu-updater_cli -U backup.bin -Z 262144
   wb32-dfu-updater_cli -s 0x08000000 -D rk_r65_ansi_default.bin
   wb32-dfu-updater_cli -R
   ```
   The first command backs up your current firmware, so do it before flashing.

Lumen host protocol (raw HID, usage page `0xFF60`):

| Command | Bytes | Reply |
|---|---|---|
| Frame | `F0 start n rgb×n` (n ≤ 9) | none |
| Stop streaming | `F1` | echo |
| Info | `F2` | `F2 'L' 'M' proto leds active` |
| LED positions | `F3 start n` | x, y, flags per LED |

## License

- The app (`src/`): MIT.
- The firmware (`firmware/qmk`): GPL-2.0-or-later, as a derivative of QMK and nnoally's port.

Not affiliated with Logitech or Royal Kludge.
