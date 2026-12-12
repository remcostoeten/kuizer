#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 1 ]; then
  printf 'usage: %s <output-dir>\n' "$0" >&2
  exit 64
fi

output=$1
source=$(dirname "$0")/kuizer-bin/PKGBUILD
build=$(mktemp -d)

useradd --create-home builder
cp "$source" "$build/PKGBUILD"
chown -R builder:builder "$build"
su - builder -c "cd '$build' && makepkg --nodeps --noconfirm"

cd "$build"
repo-add kuizer.db.tar.gz ./*.pkg.tar.zst
cp ./*.pkg.tar.zst "$output/"
cp --dereference kuizer.db kuizer.files "$output/"
