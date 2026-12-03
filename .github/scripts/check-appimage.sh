#!/usr/bin/env bash
# Fail when a built AppImage cannot start: its launcher (AppRun, or the
# AppRun.wrapped that linuxdeploy's GTK hook execs) or the CHAMP binary is
# not an ELF program. v2.2.0 shipped with AppRun.wrapped holding an HTML
# "jwt:expired" error page that the bundler had saved as the AppRun download.
#
# Usage: check-appimage.sh <file.AppImage>   (Linux; needs no FUSE)
set -euo pipefail

appimage="$(readlink -f "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

chmod +x "$appimage"
(cd "$work" && "$appimage" --appimage-extract >/dev/null)
root="$work/squashfs-root"

is_elf() {
  [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ]
}

failed=0
check() {
  if [ ! -f "$root/$1" ]; then
    echo "::error::$1 is missing from $(basename "$appimage")"
    failed=1
  elif ! is_elf "$root/$1"; then
    echo "::error::$1 in $(basename "$appimage") is not a program; it starts with:"
    head -c 200 "$root/$1"; echo
    failed=1
  else
    echo "ok: $1"
  fi
}

if [ -e "$root/AppRun.wrapped" ]; then
  check AppRun.wrapped
else
  check AppRun
fi
check usr/bin/champ

exit "$failed"
