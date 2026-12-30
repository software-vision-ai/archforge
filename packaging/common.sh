#!/bin/sh

set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
case "$ROOT" in */packaging) ROOT=$(dirname -- "$ROOT") ;; esac
APP=archforge
CLI="$APP-cli"
APP_NAME="Archforge"
BUNDLE_ID="ai.software-vision.archforge"
LINUX_APP_ID="ai.software_vision.archforge"
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}

die() {
  echo "package: $*" >&2
  exit 1
}

need() {
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is required and not on PATH"
  done
}

artefact_name() {
  printf '%s-%s-%s-%s.%s' "$APP" "$1" "$2" "$3" "$4"
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

fetch_verified() {
  [ -n "$1" ] && [ -n "$2" ] || die "a download address and its SHA-256 are required (the pins in the calling script)"
  need curl
  curl -fsSL "$1" -o "$3"
  got=$(sha256_of "$3")
  if [ "$got" != "$2" ]; then
    rm -f "$3"
    die "$3: SHA-256 $got does not match the recorded $2"
  fi
}

require_icon() {
  [ -f "$ROOT/assets/app-icon/icon.png" ] || die "assets/app-icon/icon.png is missing: the application icon is scaled from it, with its row in ATTRIBUTION.toml"
}

ship_licences() {
  mkdir -p "$1"
  cp "$ROOT/LICENSE-MIT" "$ROOT/LICENSE-APACHE" "$ROOT/NOTICE" "$ROOT/ATTRIBUTION.md" "$1/"
  cp -R "$ROOT/licenses" "$1/"
}

mkdir -p "$ROOT/dist"
