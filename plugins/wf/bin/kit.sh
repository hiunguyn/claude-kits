#!/usr/bin/env bash
# Runs the kit binary built for this OS. Exit 2 when it cannot, so a PreToolUse hook blocks the tool call (fail closed).
# Uses bash's own $OSTYPE/$HOSTTYPE, not uname: every fork costs time on each tool call, most of all in Git Bash.
dir="${BASH_SOURCE[0]%/*}"
[ "$dir" = "${BASH_SOURCE[0]}" ] && dir=.  # called as "bash kit.sh" from its own folder
case "$OSTYPE" in
  linux*) os=linux ;;
  darwin*) os=macos ;;
  msys*|cygwin*) os=windows ;;
  *) echo "kit: unsupported OS '$OSTYPE'." >&2; exit 2 ;;
esac
case "$HOSTTYPE" in
  x86_64|amd64) arch=x64 ;;
  arm64|aarch64) arch=arm64 ;;
  *) echo "kit: unsupported CPU '$HOSTTYPE'." >&2; exit 2 ;;
esac
bin="$dir/kit-$os-$arch"
[ "$os" = windows ] && bin="$bin.exe"
if [ ! -f "$bin" ]; then
  echo "kit: no binary for $os-$arch at $bin. Run /plugin update; if it persists, report it to the kit owners." >&2
  exit 2
fi
"$bin" "$@"
code=$?
# 126/127: the file exists but cannot run. Anything the binary itself returns is passed through.
if [ $code -eq 126 ] || [ $code -eq 127 ]; then
  echo "kit: $bin cannot run (exit $code). Run /plugin update." >&2
  exit 2
fi
exit $code
