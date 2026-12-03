#!/usr/bin/env bash
# Tidy a published release after every platform has uploaded its files:
#
# 1. Delete the *.sig assets. CHAMP's updater never downloads them: each
#    signature is already embedded in latest.json, which tauri-action wrote
#    from them during the build.
# 2. Rename the macOS disk images from Tauri's arch names (aarch64, x64) to
#    CHAMP_<version>_macOS_Apple-Silicon.dmg / _macOS_Intel.dmg. Safe: the
#    updater uses the .app.tar.gz files on macOS, and latest.json does not
#    name the .dmg files.
# 3. Put a "Which file do I download?" table and macOS install steps at the
#    top of the release notes. Done here, not in the build, so the in-app
#    update notes (latest.json) stay the plain CHANGELOG text.
#
# Every step is safe to run again. Usage:
#   tidy-release.sh <tag> [--dry-run]   (needs GH_TOKEN and GITHUB_REPOSITORY)
set -euo pipefail

tag="$1"
dry_run="${2:-}"
repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
version="${tag#v}"
marker="<!-- champ-download-guide -->"

# "<api url>\t<name>" per asset.
assets_with_urls="$(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[] | "\(.apiUrl)\t\(.name)"')"
assets="$(cut -f2 <<< "$assets_with_urls")"

while IFS=$'\t' read -r api_url name; do
  [[ -n "$name" ]] || continue
  new_name=""
  case "$name" in
    *.sig)
      if [[ "$dry_run" == "--dry-run" ]]; then
        echo "would delete $name"
      else
        gh release delete-asset "$tag" "$name" --repo "$repo" --yes
        echo "deleted $name"
      fi
      assets="$(grep -vxF "$name" <<< "$assets" || true)"
      continue
      ;;
    *_aarch64.dmg) new_name="CHAMP_${version}_macOS_Apple-Silicon.dmg" ;;
    *_x64.dmg) new_name="CHAMP_${version}_macOS_Intel.dmg" ;;
    *) continue ;;
  esac
  if [[ "$dry_run" == "--dry-run" ]]; then
    echo "would rename $name -> $new_name"
  else
    gh api --method PATCH "$api_url" -f name="$new_name" --silent
    echo "renamed $name -> $new_name"
  fi
  assets="$(awk -v old="$name" -v new="$new_name" '$0 == old { $0 = new } 1' <<< "$assets")"
done <<< "$assets_with_urls"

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
add_row "Windows, portable (no install, runs from any folder or USB drive)" '_x64_portable\.zip$'
add_row "Windows, managed installs (MSI)" '\.msi$'
add_row "Mac with Apple Silicon (M1 or newer)" '_macOS_Apple-Silicon\.dmg$'
add_row "Mac with an Intel processor" '_macOS_Intel\.dmg$'
add_row "Ubuntu / Debian" '\.deb$'
add_row "Fedora / RHEL / openSUSE" '\.rpm$'
add_row "Any other Linux" '\.AppImage$'

guide="$marker
### Which file do I download?

| Your computer | Download |
| --- | --- |
${rows}
The \`.app.tar.gz\` files and \`latest.json\` are used by CHAMP's built-in updater; you do not need to download them.

<details>
<summary><b>Installing on macOS</b></summary>

1. Not sure which Mac you have? Apple menu → **About This Mac**: \"Chip: Apple M…\" is Apple Silicon, \"Processor: Intel\" is Intel.
2. Open the \`.dmg\` and drag **CHAMP** into **Applications**.
3. Open CHAMP from Applications. CHAMP is not notarized by Apple, so the first time macOS says it cannot verify the app: click **Done**, open **System Settings → Privacy & Security**, scroll down, click **Open Anyway** next to CHAMP, and confirm. (On macOS 14 or older you can instead right-click CHAMP → **Open**.)
4. If macOS says CHAMP \"is damaged\", run this once in Terminal, then open it again:
   \`xattr -dr com.apple.quarantine /Applications/CHAMP.app\`

After the first open, CHAMP starts normally and installs its own updates.
</details>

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
