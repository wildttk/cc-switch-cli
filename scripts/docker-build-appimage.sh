#!/usr/bin/env bash

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MIRROR_PORT="${TAURI_MIRROR_PORT:-8123}"
MIRROR_ROOT="${TAURI_MIRROR_ROOT:-/tmp/cc-switch-tauri-mirror}"
OUTPUT_DIR="${TAURI_OUTPUT_DIR:-$ROOT_DIR/docker-out/appimage}"
APP_RUN_DIR="$MIRROR_ROOT/tauri-apps/binary-releases/releases/download/apprun-old"
LINUXDEPLOY_DIR="$MIRROR_ROOT/tauri-apps/binary-releases/releases/download/linuxdeploy"
PLUGIN_DIR="$MIRROR_ROOT/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous"

download() {
  local url="$1"
  local output_path="$2"

  mkdir -p "$(dirname "$output_path")"
  curl --http1.1 -fsSL -o "$output_path" "$url"
}

download \
  "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64" \
  "$APP_RUN_DIR/AppRun-x86_64"

download \
  "https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy/linuxdeploy-x86_64.AppImage" \
  "$LINUXDEPLOY_DIR/linuxdeploy-x86_64.AppImage"

download \
  "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage" \
  "$PLUGIN_DIR/linuxdeploy-plugin-appimage-x86_64.AppImage"

python3 -m http.server "$MIRROR_PORT" --directory "$MIRROR_ROOT" >/tmp/cc-switch-tauri-mirror.log 2>&1 &
SERVER_PID=$!
cleanup() {
  kill "$SERVER_PID" >/dev/null 2>&1 || true
}
trap cleanup EXIT

cd "$ROOT_DIR"

mkdir -p "$OUTPUT_DIR"

docker compose run --rm \
  -v "$OUTPUT_DIR:/artifacts/appimage" \
  -e HTTP_PROXY= \
  -e HTTPS_PROXY= \
  -e ALL_PROXY= \
  -e http_proxy= \
  -e https_proxy= \
  -e all_proxy= \
  -e TAURI_BUNDLER_TOOLS_GITHUB_MIRROR_TEMPLATE="http://127.0.0.1:${MIRROR_PORT}/<owner>/<repo>/releases/download/<version>/<asset>" \
  tauri-builder \
  bash -lc 'pnpm install --frozen-lockfile && pnpm tauri build --bundles appimage && rm -rf /artifacts/appimage/* && cp -a src-tauri/target/release/bundle/appimage/. /artifacts/appimage/'