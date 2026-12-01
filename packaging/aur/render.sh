#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 3 ]; then
  printf 'usage: %s <version> <checksums-dir> <repo-root>\n' "$0" >&2
  exit 64
fi

version=$1
checksums=$2
root=$3
templates=$(dirname "$0")

if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([.+-][0-9A-Za-z.+-]+)?$ ]]; then
  printf 'not a version: %s\n' "$version" >&2
  exit 1
fi

checksum_file() {
  local file="$checksums/$1.sha256"
  local value
  value=$(cut -d ' ' -f 1 "$file")
  if [[ ! $value =~ ^[0-9a-f]{64}$ ]]; then
    printf 'no sha256 in %s\n' "$file" >&2
    return 1
  fi
  printf '%s' "$value"
}

checksum_icon() {
  local name=$1
  local file="$root/packaging/icons/$name"
  local value
  if git -C "$root" rev-parse --verify "refs/tags/v$version^{commit}" >/dev/null 2>&1 \
    && git -C "$root" cat-file -e "v$version:packaging/icons/$name" 2>/dev/null; then
    value=$(git -C "$root" show "v$version:packaging/icons/$name" | sha256sum | cut -d ' ' -f 1)
  elif [ -f "$file" ]; then
    value=$(sha256sum "$file" | cut -d ' ' -f 1)
  else
    printf 'missing icon %s\n' "$file" >&2
    return 1
  fi
  if [[ ! $value =~ ^[0-9a-f]{64}$ ]]; then
    printf 'failed to hash %s\n' "$file" >&2
    return 1
  fi
  printf '%s' "$value"
}

render() {
  local template=$1
  local output=$2
  local text asset value assets icons icon
  text=$(<"$template")
  text=${text//@VERSION@/$version}

  mapfile -t assets < <(grep -o '@SHA256([^)]*)@' "$template" | sed -e 's/^@SHA256(//' -e 's/)@$//' | sort -u)
  for asset in "${assets[@]}"; do
    value=$(checksum_file "$asset")
    text=${text//"@SHA256($asset)@"/$value}
  done

  mapfile -t icons < <(grep -o '@ICON_SHA256([^)]*)@' "$template" | sed -e 's/^@ICON_SHA256(//' -e 's/)@$//' | sort -u)
  for icon in "${icons[@]}"; do
    value=$(checksum_icon "$icon")
    text=${text//"@ICON_SHA256($icon)@"/$value}
  done

  if [[ $text =~ @[A-Z0-9_]+(\([^\)]*\))?@ ]]; then
    printf 'unfilled placeholder %s in %s\n' "${BASH_REMATCH[0]}" "$template" >&2
    return 1
  fi
  mkdir -p "$(dirname "$output")"
  printf '%s\n' "$text" > "$output"
}

render "$templates/kuizer/PKGBUILD.in" "$root/packaging/aur/kuizer/PKGBUILD"
render "$templates/kuizer-bin/PKGBUILD.in" "$root/packaging/aur/kuizer-bin/PKGBUILD"
