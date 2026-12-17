#!/usr/bin/env bash
# Copies the launcher and the built binaries into both plugins. Usage: scripts/sync-bin.sh [dir with kit-<os>-<arch> files]
# With no argument, copies a local release build as the binary of this machine (for development).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
src="${1:-}"
for p in wf starter; do
  install -m 755 "$root/launcher/kit.sh" "$root/plugins/$p/bin/kit.sh"
  if [ -n "$src" ]; then
    cp "$src"/kit-* "$root/plugins/$p/bin/"
  else
    case "$(uname -s)-$(uname -m)" in
      Linux-x86_64) name=kit-linux-x64 ;;
      Darwin-arm64) name=kit-macos-arm64 ;;
      Darwin-x86_64) name=kit-macos-x64 ;;
      MINGW*-x86_64|MSYS*-x86_64) name=kit-windows-x64.exe ;;
      *) echo "sync-bin: unknown machine $(uname -s)-$(uname -m)" >&2; exit 1 ;;
    esac
    ext=""; [[ "$name" == *.exe ]] && ext=".exe"
    install -m 755 "$root/target/release/kit$ext" "$root/plugins/$p/bin/$name"
  fi
done
