#!/usr/bin/env bash
# Check the legacy AppImageUpdate filename without building an AppImage or contacting GitHub.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/zsync-compat.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/dist"

check_alias() {
  local basename="$1" legacy_glob="$2"
  local appimage="$work/dist/$basename.AppImage"
  local zsync="$appimage.zsync"
  local alias_name
  touch "$appimage"
  printf 'Fixture zsync metadata\nFilename: %s.AppImage\n' "$basename" >"$zsync"

  publish_legacy_appimage_zsync "$appimage" "$work/dist"
  alias_name="$(legacy_appimage_zsync_name "$(basename "$appimage")")"
  # $legacy_glob is an intentional glob pattern below; quoting it would break the match.
  # shellcheck disable=SC2254
  case "$alias_name" in
    $legacy_glob) ;;
    *) printf 'error: %s does not match legacy glob %s\n' "$alias_name" "$legacy_glob" >&2; exit 1 ;;
  esac
  cmp "$zsync" "$work/dist/$alias_name"
  grep -Fqx "Filename: $basename.AppImage" "$work/dist/$alias_name"
}

check_alias 'astroword-0.21.0-linux-x86_64' 'wordcraft-*-linux-x86_64.AppImage.zsync'
check_alias 'astroword-0.22.0-nightly.20261216.1.gabc123-linux-aarch64' 'wordcraft-*-nightly*-linux-aarch64.AppImage.zsync'

if legacy_appimage_zsync_name 'wordcraft-0.20.0-linux-x86_64.AppImage' >/dev/null 2>&1; then
  echo 'error: accepted a non-Astroword AppImage basename' >&2
  exit 1
fi

echo 'PASS: legacy AppImageUpdate globs resolve to sidecars targeting Astroword AppImages'
