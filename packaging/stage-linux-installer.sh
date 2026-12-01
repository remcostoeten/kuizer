#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$root/target/extra-artifacts"
install -m 755 "$root/packaging/install-linux.sh" "$root/target/extra-artifacts/kuizer-gui-linux-installer.sh"
