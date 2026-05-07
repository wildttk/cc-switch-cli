#!/usr/bin/env bash

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${TAURI_OUTPUT_DIR:-$ROOT_DIR/docker-out/bin}"

mkdir -p "$OUTPUT_DIR"

cd "$ROOT_DIR"

docker compose run --rm \
  -v "$OUTPUT_DIR:/artifacts/bin" \
  tauri-builder \
  bash -lc '
    set -euo pipefail
    pnpm install --frozen-lockfile
    pnpm run build:renderer
    cargo build --release --manifest-path src-tauri/Cargo.toml --bin cc-switch --bin cc-switch-cli
    rm -rf /artifacts/bin/*
    cp -a src-tauri/target/release/cc-switch /artifacts/bin/
    cp -a src-tauri/target/release/cc-switch-cli /artifacts/bin/
  '

cat > "$OUTPUT_DIR/README.txt" <<'EOF'
These binaries were built inside Docker and copied to this host directory.

- cc-switch: Linux GUI desktop binary for the Tauri app.
- cc-switch-cli: companion CLI binary.

Important runtime note:
- cc-switch-cli is the easier binary to run directly on the host.
- cc-switch is not a fully self-contained Linux executable. It may still require
  runtime desktop libraries on the host, such as GTK/WebKitGTK-related libs.

If cc-switch fails at runtime with missing shared library errors, use a packaged
artifact such as AppImage instead of the raw binary.
EOF

echo "Copied release binaries to: $OUTPUT_DIR"