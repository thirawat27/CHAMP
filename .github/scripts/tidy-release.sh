#!/usr/bin/env bash
# Tidy a published release after every platform has uploaded its files:
#
# 1. Delete the *.sig assets. CHAMP's updater never downloads them: each
#    signature is already embedded in latest.json, which tauri-action wrote
#    from them during the build.
# 2. Put a "Which file do I download?" table at the top of the release notes.
#    Done here, not in the build, so the in-app update notes (latest.json)
#    stay the plain CHANGELOG text.
#
# Usage: tidy-release.sh <tag> [--dry-run]   (needs GH_TOKEN and GITHUB_REPOSITORY)
set -euo pipefail

tag="$1"
dry_run="${2:-}"
repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
marker="<!-- champ-download-guide -->"

assets="$(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[].name')"

while IFS= read -r name; do
  [[ "$name" == *.sig ]] || continue
  if [[ "$dry_run" == "--dry-run" ]]; then
    echo "would delete $name"
  else
    gh release delete-asset "$tag" "$name" --repo "$repo" --yes
    echo "deleted $name"
  fi
done <<< "$assets"

# First asset whose name matches the pattern, as a download link.
link() {
  local name
  name="$(grep -E "$1" <<< "$assets" | grep -v '\.sig$' | head -n 1 || true)"
  [[ -n "$name" ]] && printf '[`%s`](https://github.com/%s/releases/download/%s/%s)' "$name" "$repo" "$tag" "$name"
}

rows=""
add_row() {
  local file
  file="$(link "$2")"
  [[ -n "$file" ]] && rows+="| $1 | $file |"$'\n'
  return 0
}
add_row "Windows 10/11 (64-bit)" '_x64-setup\.exe$'
add_row "Windows, managed installs (MSI)" '\.msi$'
add_row "macOS, Apple Silicon (M1 and newer)" '_aarch64\.dmg$'
add_row "macOS, Intel" '_x64\.dmg$'
add_row "Ubuntu / Debian" '\.deb$'
add_row "Fedora / RHEL / openSUSE" '\.rpm$'
add_row "Any other Linux" '\.AppImage$'

guide="$marker
### Which file do I download?

| Your computer | Download |
| --- | --- |
${rows}
The \`.app.tar.gz\` files and \`latest.json\` are used by CHAMP's built-in updater; you do not need to download them.

---
"

body="$(gh release view "$tag" --repo "$repo" --json body --jq .body)"
if [[ "$body" == *"$marker"* ]]; then
  echo "download guide already present"
elif [[ "$dry_run" == "--dry-run" ]]; then
  printf '%s\n' "--- release notes would start with ---" "$guide"
else
  notes_file="$(mktemp)"
  printf '%s\n%s\n' "$guide" "$body" > "$notes_file"
  gh release edit "$tag" --repo "$repo" --notes-file "$notes_file"
  rm -f "$notes_file"
  echo "added download guide"
fi
