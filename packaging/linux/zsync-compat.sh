#!/usr/bin/env bash
# Compatibility sidecars let pre-rename AppImages match their embedded wordcraft-* update glob.
# The copied zsync metadata still names the astroword-*.AppImage target.

legacy_appimage_zsync_name() {
  local appimage_basename="$1"
  case "$appimage_basename" in
    astroword-*.AppImage)
      printf 'wordcraft-%s.zsync\n' "${appimage_basename#astroword-}"
      ;;
    *)
      printf 'error: expected an Astroword AppImage basename, got %s\n' "$appimage_basename" >&2
      return 2
      ;;
  esac
}

publish_legacy_appimage_zsync() {
  local appimage_path="$1" dist="$2"
  local zsync_path="$appimage_path.zsync"
  [[ -s "$zsync_path" ]] || {
    printf 'error: cannot create compatibility sidecar without %s\n' "$zsync_path" >&2
    return 2
  }

  local alias_name
  alias_name="$(legacy_appimage_zsync_name "$(basename "$appimage_path")")" || return
  cp -- "$zsync_path" "$dist/$alias_name"
  printf 'wrote %s (legacy AppImage updater compatibility)\n' "$dist/$alias_name"
}
