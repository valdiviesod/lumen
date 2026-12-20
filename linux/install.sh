#!/usr/bin/env bash
# Compila e instala Lumen para el usuario actual, con la regla udev para los HID.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release
if ! cmp -s linux/70-lumen.rules /etc/udev/rules.d/70-lumen.rules; then
  echo "Instalando regla udev (pide sudo)…"
  sudo install -m 644 linux/70-lumen.rules /etc/udev/rules.d/70-lumen.rules
  sudo udevadm control --reload-rules
  sudo udevadm trigger --subsystem-match=hidraw
fi
./target/release/lumen --install
echo "Lumen instalado en ~/.local/bin/lumen"
