#!/usr/bin/env bash
set -euo pipefail

# Builds Kuizer.app (with iconset + Info.plist) and packages it into a .dmg.
# Signs ad-hoc by default (free, works on Apple Silicon without an Apple Developer account).
# When APPLE_SIGNING_IDENTITY is set, signs with Developer ID + hardened runtime, and when
# APPLE_ID / APPLE_TEAM_ID / APPLE_APP_PASSWORD are also set, notarizes and staples the DMG.
#
# Usage:
#   packaging/macos/build-bundle.sh <binary> <version> <target> <out-dir>

if [ $# -ne 4 ]; then
  printf 'usage: %s <binary> <version> <target> <out-dir>\n' "$0" >&2
  exit 64
fi

binary=$1
version=$2
target=$3
out_dir=$4
repo_root=$(cd "$(dirname "$0")/../.." && pwd)

if [ ! -f "$binary" ]; then
  printf 'binary not found: %s\n' "$binary" >&2
  exit 1
fi

python=
for candidate in "${PYTHON:-python3}" python3.14 python3.13 python3.12 python3.11 /opt/homebrew/bin/python3 /usr/local/bin/python3; do
  if "$candidate" -c 'import sys; sys.exit(sys.version_info < (3, 11))' 2>/dev/null; then
    python=$candidate
    break
  fi
done
if [ -z "$python" ]; then
  printf '%s\n' 'Python 3.11 or newer is required to build the DMG. Install it or set PYTHON.' >&2
  exit 1
fi

mkdir -p "$out_dir"
work=$(mktemp -d "${TMPDIR:-/tmp}/kuizer-macos-bundle.XXXXXX")
trap 'rm -rf "$work"' EXIT

app="$work/Kuizer.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

cp "$binary" "$app/Contents/MacOS/kuizer-gui"
chmod 755 "$app/Contents/MacOS/kuizer-gui"

sed "s/@VERSION@/${version}/g" "$repo_root/packaging/macos/Info.plist.in" \
  > "$app/Contents/Info.plist"

# Build Kuizer.icns from the brand PNGs. Each size is its own export: the small ones use a simpler drawing.
iconset="$work/Kuizer.iconset"
mkdir -p "$iconset"
icons="$repo_root/site/public/brand/sweep/icons"
for size in 16 32 128 256 512; do
  cp "$icons/app-$size.png" "$iconset/icon_${size}x${size}.png"
  cp "$icons/app-$((size * 2)).png" "$iconset/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Kuizer.icns"

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --deep --options runtime --timestamp \
    --sign "$APPLE_SIGNING_IDENTITY" "$app"
else
  # Ad-hoc signature: free and required on Apple Silicon so macOS executes the bundle.
  codesign --force --deep --sign - "$app"
fi
codesign --verify --deep --strict "$app"

background_2x="$repo_root/packaging/macos/dmg-background.png"
background_1x="$work/dmg-background-1x.png"
background="$work/dmg-background.tiff"
sips -z 400 660 "$background_2x" --out "$background_1x" >/dev/null
tiffutil -cathidpicheck "$background_1x" "$background_2x" -out "$background"

"$python" -m venv "$work/venv"
"$work/venv/bin/python" -m pip install --quiet --disable-pip-version-check \
  --no-index --find-links "$repo_root/packaging/macos/wheels" --require-hashes \
  -r "$repo_root/packaging/macos/requirements.txt"

dmg_name="kuizer-gui-${target}.dmg"
dmg_path="$out_dir/$dmg_name"
rm -f "$dmg_path"
"$work/venv/bin/dmgbuild" \
  -s "$repo_root/packaging/macos/dmg-settings.py" \
  -D app="$app" \
  -D background="$background" \
  "Kuizer ${version}" "$dmg_path" >/dev/null

mount_point="$work/mount"
mkdir -p "$mount_point"
hdiutil attach "$dmg_path" -readonly -nobrowse -noautoopen -mountpoint "$mount_point" >/dev/null
dmg_ok=true
codesign --verify --deep --strict "$mount_point/Kuizer.app" || dmg_ok=false
test -L "$mount_point/Applications" || dmg_ok=false
test -s "$mount_point/.background.tiff" || dmg_ok=false
test -s "$mount_point/.DS_Store" || dmg_ok=false
hdiutil detach "$mount_point" >/dev/null || hdiutil detach -force "$mount_point" >/dev/null
if [ "$dmg_ok" != true ]; then
  printf 'DMG contents are incomplete: %s\n' "$dmg_path" >&2
  exit 1
fi

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$dmg_path"
  if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then
    xcrun notarytool submit "$dmg_path" \
      --apple-id "$APPLE_ID" \
      --team-id "$APPLE_TEAM_ID" \
      --password "$APPLE_APP_PASSWORD" \
      --wait
    xcrun stapler staple "$dmg_path"
  fi
fi

(cd "$out_dir" && shasum -a 256 "$dmg_name" > "${dmg_name}.sha256")
printf 'Built %s\n' "$dmg_path"
